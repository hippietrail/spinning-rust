# Oric Disk Image Formats (`ORICDISK` & `MFM_DISK`)

Both Oric disk image container formats use the `.dsk` extension and begin with a 256-byte header:

* **`ORICDISK` (Legacy raw-sector format):**
  * Bytes `0..8`: `b"ORICDISK"`
  * Bytes `8..12`: `sides` (`u32` LE)
  * Bytes `12..16`: `tracks` (`u32` LE)
  * Bytes `16..20`: `geometry` (`u32` LE, e.g., `17` sectors/track)
  * Track data follows sequentially as raw `256`-byte sectors (`sides * tracks * sectors * 256` bytes).
* **`MFM_DISK` (Modern MFM track-stream format):**
  * Bytes `0..8`: `b"MFM_DISK"`
  * Bytes `8..12`: `sides` (`u32` LE)
  * Bytes `12..16`: `tracks` (`u32` LE)
  * Bytes `16..20`: `geometry` (`u32` LE, typically `1`)
  * Track data follows as raw MFM bitstreams (`6,250` or `6,400` bytes per track), preserving copy-protection gaps, address marks, and CRCs.

## Future File Listing Feasibility (Streaming-Compatible)

Yes—all three major Oric DOS filesystems can be listed without buffering the entire disk image:

1. **Sedoric (`SEDORIC3.DSK`, `SEDORIC4.DSK`):**
   * **Directory location:** Track `20`, Side `0` (Sectors `1–2` = volume descriptor & allocation bitmap; Sectors `3+` = `16`-byte file entries with `9.3` filename, file type/protection flags, and start track/sector).
2. **Oric-DOS / Jasmin (`oricdos.dsk`):**
   * **Directory location:** Track `20`, Side `0` (Sector `1` = system descriptor, Sector `2` = bitmap, Sectors `3–17` = `16`-byte directory entries).
3. **FTDOS (`ftdos.dsk`):**
   * **Directory location:** Track `0`, Side `0` (Sectors `2–4` = `16`-byte directory entries).

### Streaming Cost
* In **`ORICDISK`**, seeking/skipping forward to Track `20` reads at most ~`87 KB` (`20 * 17 * 256` bytes).
* In **`MFM_DISK`**, skipping forward to Track `20` reads at most ~`128 KB` (`20 * 6,400` bytes), then scans Track `20` for MFM ID address marks (`0xA1 0xA1 0xA1 0xFE`) and data marks (`0xA1 0xA1 0xA1 0xFB`) to extract the directory sectors.
