# Open, save and share WDoc projects

`game.wdoc` carries the complete project. The working directory exposes `src`, `include`, `assets`, `pixelronin.json` and `README.md` for editing. Build artifacts go in `build`. Save the project before copying the WDoc file. A WDoc reader can display its cover and attachments.

```sh
pixelronin save
pixelronin open game.wdoc ../copy
pixelronin history
pixelronin restore REVISION_ID ../older-version
```

`open` creates a new working directory. `history` lists revision hashes and dates in archive order. `restore` writes the chosen revision to a new copy and preserves the archive history. Both `save` and `build` record local edits. Saving identical files keeps the same revision history.

## Resolve a conflict after an external edit

If `game.wdoc` changes after you open it and your working files also diverge, the CLI reports a conflict. Keep your working directory. Open the external WDoc in a new directory, compare the copies, apply your edits in that directory and run `pixelronin save`. Successful saves replace the archive atomically.

## Archive format and limits

PixelRonin uses WDoc 0.1. Its cover is `index.html` and game files live under `wdoc-attachment/project/`. The `manifest.json` inventory identifies original files by SHA-256 in base64url. Content revisions use WDoc's canonical scope hash and the `revisions/` prefix. Hashes protect file integrity. The editable profile supports unsigned local projects. Open a project document without a manifest and run `save` to migrate it. The CLI identifies signatures, form drafts and embedded Git history that require handling in WDoc.

Binary assets stay in the archive. The reader checks ZIP metadata before decompression, then verifies the actual sizes and CRCs. This profile allows up to 1,000 entries, 10 MB per file and 30 MB of uncompressed content including revisions. Your working files remain available if the archive reaches a limit.
