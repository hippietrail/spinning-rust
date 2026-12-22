# Other `.dsk` Format Families & Streaming Catalog Feasibility

| Format Family | Identification (Header / Size + Boot Sector) | Streaming Catalog Feasibility |
| :--- | :--- | :--- |
| **MSX / Atari ST / PC FAT12** | Multiple of `512`B (`360K`, `720K`, `1.44M`, etc.) + boot jump (`0xEB`/`0xE9`) + `0x55AA` at `0x1FE` + valid BPB (`bytes_per_sec == 512`, `media` `0xF0` or `0xF8..0xFF`) | **Yes:** Root directory sits immediately after the FAT tables (typically sectors `5..19`, within the first ~10 KB). |
| **Apple II `.2mg` (Universal 2IMG)** | Magic `b"2IMG"` at byte `0` (`64`-byte header with format code `0` = DOS 3.3, `1` = ProDOS, `2` = NIB) | **Yes:** Skip the 64-byte header and reuse `apple2::prodos` or `apple2::dos3`. |
| **Commodore 1541 (`D64`)** | Size `174,848`B (35 tracks) or `175,531`B (+error bytes); BAM at Track `18` Sector `0` (`offset 0x16500`, byte `2 == 0x41` `'A'`) | **Yes:** Track `18` (`offset 0x16500`) holds the BAM + all 18 directory sectors (`4,864` bytes total). |
| **TRS-80 (`DMK` / `JV1` / `JV3`)** | `DMK`: 16-byte header (`byte 0` `0x00`/`0xFF`, `tracks` `1..=96`, `track_len` LE `128..16384`); `JV1`: exact multiple of `2,560`B | **Yes:** TRSDOS / LDOS / NewDOS directory sits on Track `17` (`0x11`), mid-disk. |
| **Classic Mac 400K / 800K** | Size `409,600`B or `819,200`B (or Disk Copy 4.2 header `0x0100` at `0x52`), volume signature `0xD2D7` (MFS) or `0x4244` (`"BD"`, HFS) at offset `0x400` | **Partial:** MFS flat directory is small and near the start; HFS catalog is a B-tree scattered across the volume. |
