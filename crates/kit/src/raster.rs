//! Bounded, unpremultiplied RGBA pixels shared by sprite resources and the ROM packer.
use anyhow::{bail, ensure, Context, Result};
use png::{BitDepth, ColorType, Decoder, Encoder, Transformations};
use std::io::Cursor;

pub struct Raster {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u8>,
}

impl Raster {
    pub fn blank(width: usize, height: usize) -> Result<Self> {
        ensure!(
            width > 0 && height > 0 && width.checked_mul(height).is_some_and(|n| n <= 2_097_152),
            "image exceeds 2097152 pixels or has empty dimensions"
        );
        Ok(Self {
            width,
            height,
            pixels: vec![0; width * height * 4],
        })
    }

    pub fn decode(bytes: &[u8]) -> Result<Self> {
        let mut decoder = Decoder::new(Cursor::new(bytes));
        decoder.set_transformations(Transformations::EXPAND | Transformations::STRIP_16);
        decoder.set_limits(png::Limits { bytes: 24_000_000 });
        let mut reader = decoder.read_info().context("invalid PNG header")?;
        ensure!(
            reader.info().animation_control.is_none(),
            "provide a single PNG image for each frame"
        );
        let mut image = Self::blank(reader.info().width as usize, reader.info().height as usize)?;
        let mut data = vec![0; reader.output_buffer_size()];
        let info = reader.next_frame(&mut data)?;
        ensure!(
            info.bit_depth == BitDepth::Eight,
            "PNG decoder must produce 8-bit channels"
        );
        for (dst, src) in image
            .pixels
            .chunks_exact_mut(4)
            .zip(data[..info.buffer_size()].chunks_exact(info.color_type.samples()))
        {
            let rgba = match info.color_type {
                ColorType::Grayscale => [src[0], src[0], src[0], 255],
                ColorType::GrayscaleAlpha => [src[0], src[0], src[0], src[1]],
                ColorType::Rgb => [src[0], src[1], src[2], 255],
                ColorType::Rgba => [src[0], src[1], src[2], src[3]],
                ColorType::Indexed => bail!("unexpanded indexed PNG"),
            };
            dst.copy_from_slice(&rgba);
        }
        Ok(image)
    }

    pub fn encode(&self) -> Result<Vec<u8>> {
        let mut data = Vec::new();
        {
            let mut encoder = Encoder::new(&mut data, self.width as u32, self.height as u32);
            encoder.set_color(ColorType::Rgba);
            encoder.set_depth(BitDepth::Eight);
            encoder.write_header()?.write_image_data(&self.pixels)?;
        }
        Ok(data)
    }

    pub fn crop(&self, x: usize, y: usize, w: usize, h: usize) -> Result<Self> {
        ensure!(
            x <= self.width && w <= self.width - x && y <= self.height && h <= self.height - y,
            "frame extends beyond the atlas"
        );
        let mut crop = Self::blank(w, h)?;
        for row in 0..h {
            let at = ((y + row) * self.width + x) * 4;
            crop.pixels[row * w * 4..(row + 1) * w * 4]
                .copy_from_slice(&self.pixels[at..at + w * 4]);
        }
        Ok(crop)
    }

    pub fn paste(&mut self, src: &Self, x: usize, y: usize) -> Result<()> {
        ensure!(
            x <= self.width
                && src.width <= self.width - x
                && y <= self.height
                && src.height <= self.height - y,
            "frame outside destination"
        );
        for row in 0..src.height {
            let at = ((y + row) * self.width + x) * 4;
            self.pixels[at..at + src.width * 4]
                .copy_from_slice(&src.pixels[row * src.width * 4..(row + 1) * src.width * 4]);
        }
        Ok(())
    }
}
