# Tandy Color Computer (CoCo) `.dsk` Formats (`RS-DOS` & `OS-9`)

Both CoCo disk filesystems share raw unheadered `.dsk` sector dumps (`18` sectors/track × `256` bytes/sector = `4,608` bytes/track; `161,280` bytes for 35 tracks or `184,320` bytes for 40 tracks):

* **`OS-9` (`LSN 0` Identification Sector at byte offset `0x0000`):**
  * Bytes `0x00..0x03`: `DD.TOT` (`24`-bit BE total sectors, e.g., `630` for 35T SS, `720` for 40T SS, `1440` for 40T DS)
  * Byte `0x03`: `DD.TKS` (`18` sectors per track)
  * Bytes `0x06..0x08`: `DD.BIT` (`u16` BE sectors per cluster, power of 2)
  * Byte `0x10`: `DD.FMT` (bit `0` = sides, bit `1` = density)
  * Bytes `0x1F..0x3F`: `DD.NAM` (`32`-byte ASCII volume label with bit `7` set on the final character)
* **`RS-DOS` (Disk Extended Color BASIC — Track `17` directory track):**
  * No header at byte `0`; Track `17` (offset `17 * 18 * 256 = 78,336` bytes) is reserved for the filesystem:
  * **Track `17`, Sector `2`:** Granule Allocation Table (GAT) — `68` bytes (35T) or `78` bytes (40T), where each byte is `0xFF` (free) or `0x00..=0x11` (next granule / used sectors), padded with `0xFF` to byte `255`.

## Future File Listing Feasibility (Streaming-Compatible)

**Yes—both CoCo filesystems can be listed without full-disk buffering:**

1. **`RS-DOS` (Track `17`, Sectors `3..=11`):**
   * Immediately follows the GAT sector we already read on Track `17` (`9` sectors = `72` directory entries × `32` bytes each):
     * Bytes `0x00..0x08`: Filename (space-padded ASCII; `0xFF` = unused end-of-dir, `0x00` = deleted)
     * Bytes `0x08..0x0B`: Extension (`BAS`, `DAT`, `BIN`, `TXT`)
     * Byte `0x0B`: File type (`0` = BASIC, `1` = Data, `2` = Machine code, `3` = Text)
     * Byte `0x0C`: ASCII flag (`0x00` = binary, `0xFF` = ASCII)
     * Byte `0x0D`: First granule number
     * Bytes `0x0E..0x10`: Bytes used in last sector (`u16` BE)
2. **`OS-9` (Root Directory File Descriptor at `DD.DIR`):**
   * Bytes `0x08..0x0B` of `LSN 0` (`DD.DIR`, 24-bit BE LSN, typically LSN `2`–`5` right inside Track `0`) point to the root directory's File Descriptor sector, whose segment list points to `32`-byte directory entries (`29`-byte high-bit-terminated name + `3`-byte BE LSN pointer).
