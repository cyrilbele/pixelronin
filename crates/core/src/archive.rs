//! The bounded, single-disk ZIP subset used by WDoc and game cartridges.
use anyhow::{bail, ensure, Context, Result};
use flate2::{write::DeflateEncoder, Compression, Decompress, FlushDecompress, Status};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;

pub type Files = BTreeMap<String, Vec<u8>>;
pub const MAX_ARCHIVE: usize = 32_000_000;
const MAX_TOTAL: usize = 30_000_000;
const MAX_FILE: usize = 10_000_000;
const MAX_ENTRIES: usize = 1000;

fn slice(bytes: &[u8], at: usize, len: usize) -> Result<&[u8]> {
    bytes
        .get(at..at.checked_add(len).context("ZIP offset overflow")?)
        .context("truncated ZIP record")
}
fn u16at(bytes: &[u8], pos: usize) -> Result<usize> {
    Ok(u16::from_le_bytes(slice(bytes, pos, 2)?.try_into()?) as usize)
}
fn u32at(bytes: &[u8], pos: usize) -> Result<u32> {
    Ok(u32::from_le_bytes(slice(bytes, pos, 4)?.try_into()?))
}

pub fn safe_path(name: &str) -> bool {
    !name.is_empty()
        && name.encode_utf16().count() <= 512
        && !name
            .chars()
            .any(|c| c < ' ' || c == '\u{7f}' || "\\:%?#".contains(c))
        && name.split('/').all(|s| {
            !matches!(
                s,
                "" | "." | ".." | "__proto__" | "constructor" | "prototype"
            )
        })
}

fn extras(mut extra: &[u8], name: &[u8]) -> Result<()> {
    while !extra.is_empty() {
        let id = u16at(extra, 0)?;
        let n = u16at(extra, 2)?;
        let data = slice(extra, 4, n)?;
        ensure!(id != 1, "ZIP64 entries are unsupported");
        if id == 0x7075 {
            ensure!(
                data.first() == Some(&1)
                    && u32at(data, 1)? == crc32fast::hash(name)
                    && data.get(5..) == Some(name),
                "conflicting ZIP Unicode path"
            );
        }
        extra = &extra[4 + n..];
    }
    Ok(())
}

struct Entry<'a> {
    name: &'a str,
    compressed: &'a [u8],
    method: usize,
    size: usize,
    crc: u32,
}

/// Parse headers before inflating any data. No files are extracted to disk.
/// The editing profile deliberately omits WDoc's optional large Git allowance.
pub fn unpack(bytes: &[u8]) -> Result<Files> {
    ensure!(
        (22..=MAX_ARCHIVE).contains(&bytes.len()),
        "ZIP size outside supported bounds"
    );
    let last = bytes.len() - 22;
    let eocd = (last.saturating_sub(65535)..=last)
        .rev()
        .find(|&i| {
            bytes[i..].starts_with(b"PK\x05\x06") && u16at(bytes, i + 20).ok() == Some(last - i)
        })
        .context("missing ZIP end record")?;
    ensure!(
        u32at(bytes, eocd + 4)? == 0,
        "multi-disk ZIP is unsupported"
    );
    let count = u16at(bytes, eocd + 10)?;
    ensure!(
        count <= MAX_ENTRIES && count == u16at(bytes, eocd + 8)?,
        "invalid ZIP entry count"
    );
    let central = u32at(bytes, eocd + 16)? as usize;
    ensure!(
        central <= eocd && u32at(bytes, eocd + 12)? as usize == eocd - central,
        "invalid ZIP central directory"
    );
    let mut cursor = central;
    let mut total = 0usize;
    let mut names = BTreeMap::new();
    let mut regions = Vec::new();
    let mut entries = Vec::new();
    for _ in 0..count {
        let h = slice(bytes, cursor, 46)?;
        ensure!(
            h.starts_with(b"PK\x01\x02") && u16at(h, 34)? == 0,
            "invalid ZIP central record"
        );
        let flags = u16at(h, 8)?;
        let method = u16at(h, 10)?;
        ensure!(
            matches!(method, 0 | 8) && flags & !0x080e == 0 && (method == 8 || flags & 6 == 0),
            "unsupported ZIP flags or compression"
        );
        let crc = u32at(h, 16)?;
        let packed = u32at(h, 20)? as usize;
        let size = u32at(h, 24)? as usize;
        let name_len = u16at(h, 28)?;
        let extra_len = u16at(h, 30)?;
        let name_bytes = slice(bytes, cursor + 46, name_len)?;
        let name = std::str::from_utf8(name_bytes)?;
        let directory = name.ends_with('/');
        let path = name.strip_suffix('/').unwrap_or(name);
        ensure!(
            safe_path(path) && (name.is_ascii() || flags & 0x800 != 0),
            "unsafe ZIP path {name:?}"
        );
        ensure!(
            names.insert(path, directory).is_none(),
            "duplicate ZIP path {name}"
        );
        let mode = u32at(h, 38)? >> 16 & 0xf000;
        ensure!(
            mode == 0 || (directory && mode == 0x4000) || (!directory && mode == 0x8000),
            "unsupported ZIP file type for {name}"
        );
        ensure!(
            !directory || (size == 0 && packed == 0 && crc == 0),
            "nonempty ZIP directory"
        );
        total = total.checked_add(size).context("ZIP expansion overflow")?;
        ensure!(
            size <= MAX_FILE && total <= MAX_TOTAL,
            "ZIP expanded data exceeds limit at {name}"
        );
        extras(slice(bytes, cursor + 46 + name_len, extra_len)?, name_bytes)?;
        cursor += 46 + name_len + extra_len + u16at(h, 32)?;
        ensure!(cursor <= eocd, "ZIP directory outside archive");
        let start = u32at(h, 42)? as usize;
        let lh = slice(bytes, start, 30)?;
        ensure!(
            lh.starts_with(b"PK\x03\x04")
                && u16at(lh, 6)? == flags
                && u16at(lh, 8)? == method
                && u16at(lh, 26)? == name_len,
            "mismatched local header for {name}"
        );
        ensure!(
            slice(bytes, start + 30, name_len)? == name_bytes,
            "mismatched local name"
        );
        let local_extra = u16at(lh, 28)?;
        extras(
            slice(bytes, start + 30 + name_len, local_extra)?,
            name_bytes,
        )?;
        let data_pos = start + 30 + name_len + local_extra;
        let compressed = slice(bytes, data_pos, packed)?;
        let mut end = data_pos + packed;
        for (offset, value) in [(14, crc), (18, packed as u32), (22, size as u32)] {
            let local = u32at(lh, offset)?;
            ensure!(
                local == value || (flags & 8 != 0 && local == 0),
                "mismatched local size/CRC for {name}"
            );
        }
        if flags & 8 != 0 {
            if bytes.get(end..end + 4) == Some(b"PK\x07\x08") {
                end += 4;
            }
            ensure!(
                u32at(bytes, end)? == crc
                    && u32at(bytes, end + 4)? == packed as u32
                    && u32at(bytes, end + 8)? == size as u32,
                "invalid ZIP descriptor"
            );
            end += 12;
        }
        regions.push((start, end));
        if !directory {
            entries.push(Entry {
                name,
                compressed,
                method,
                size,
                crc,
            });
        }
    }
    ensure!(cursor == eocd, "unexpected ZIP central data");
    regions.sort_unstable();
    let mut end = 0;
    for (start, next) in regions {
        ensure!(start == end, "gap or overlap in ZIP");
        end = next;
    }
    ensure!(end == central, "unindexed ZIP data");
    for name in names.keys() {
        for (index, _) in name.match_indices('/') {
            ensure!(
                names.get(&name[..index]) != Some(&false),
                "ZIP file used as directory"
            );
        }
    }
    let mut files = Files::new();
    for e in entries {
        let data = if e.method == 0 {
            ensure!(
                e.compressed.len() == e.size,
                "invalid stored length for {}",
                e.name
            );
            e.compressed.to_vec()
        } else {
            let mut d = Decompress::new(false);
            // One extra output byte permits end-of-stream processing and detects overflow.
            let mut out = vec![0; e.size + 1];
            let status = d.decompress(e.compressed, &mut out, FlushDecompress::Finish)?;
            ensure!(
                status == Status::StreamEnd
                    && d.total_in() == e.compressed.len() as u64
                    && d.total_out() == e.size as u64,
                "invalid DEFLATE stream for {}",
                e.name
            );
            out.truncate(e.size);
            out
        };
        ensure!(
            crc32fast::hash(&data) == e.crc,
            "ZIP CRC mismatch for {}",
            e.name
        );
        files.insert(e.name.to_owned(), data);
    }
    Ok(files)
}

fn w16(out: &mut Vec<u8>, value: u16) {
    out.extend_from_slice(&value.to_le_bytes());
}
fn w32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

/// Sorted names, fixed 1980-01-01 timestamp, no host metadata.
pub fn pack(files: &Files) -> Result<Vec<u8>> {
    ensure!(files.len() <= MAX_ENTRIES, "too many archive entries");
    let mut body = Vec::new();
    let mut cd = Vec::new();
    let mut total = 0;
    let mut parents = BTreeSet::new();
    for (name, data) in files {
        ensure!(safe_path(name), "invalid archive name {name:?}");
        for (i, _) in name.match_indices('/') {
            parents.insert(&name[..i]);
        }
        total += data.len();
        ensure!(
            data.len() <= MAX_FILE && total <= MAX_TOTAL,
            "archive expanded size limit"
        );
        let mut encoder = DeflateEncoder::new(Vec::new(), Compression::fast());
        encoder.write_all(data)?;
        let compressed = encoder.finish()?;
        let (method, payload) = if compressed.len() < data.len() {
            (8, compressed.as_slice())
        } else {
            (0, data.as_slice())
        };
        let offset = body.len() as u32;
        let mut header = Vec::new();
        for value in [20, 0x800, method, 0, 33] {
            w16(&mut header, value);
        }
        w32(&mut header, crc32fast::hash(data));
        w32(&mut header, payload.len() as u32);
        w32(&mut header, data.len() as u32);
        w16(&mut header, name.len() as u16);
        w16(&mut header, 0);
        body.extend_from_slice(b"PK\x03\x04");
        body.extend_from_slice(&header);
        body.extend_from_slice(name.as_bytes());
        body.extend_from_slice(payload);
        cd.extend_from_slice(b"PK\x01\x02");
        w16(&mut cd, 0x0314);
        cd.extend_from_slice(&header);
        cd.extend_from_slice(&[0; 6]);
        w32(&mut cd, 0o100644 << 16);
        w32(&mut cd, offset);
        cd.extend_from_slice(name.as_bytes());
    }
    if parents.iter().any(|p| files.contains_key(*p)) {
        bail!("archive file used as a directory")
    }
    let offset = body.len() as u32;
    body.extend_from_slice(&cd);
    body.extend_from_slice(b"PK\x05\x06");
    w32(&mut body, 0);
    w16(&mut body, files.len() as u16);
    w16(&mut body, files.len() as u16);
    w32(&mut body, cd.len() as u32);
    w32(&mut body, offset);
    w16(&mut body, 0);
    ensure!(
        body.len() <= MAX_ARCHIVE,
        "compressed ZIP exceeds size limit"
    );
    Ok(body)
}
