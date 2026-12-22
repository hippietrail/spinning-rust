![spinning-rust banner](assets/banner.jpg)

# spinning-rust

Tell all your retrocomputer emulator `.dsk` files apart.

`sr` is a Rust CLI tool for identifying vintage disk images and listing their contents—recursively walking directories and peeking straight inside `.zip` and tarball archives without extracting them to disk.

## Capabilities

* **Format Identification:** Apple II, Amstrad CPC, ZX Spectrum +3, Tandy CoCo, Dragon 32/64, TRS-80 (JV1/JV3), Oric, and TI-99/4A
* **File Listing:** Apple II (DOS 3.3, ProDOS), Amstrad CPC (AMSDOS), and ZX Spectrum +3 (+3DOS)

## Usage

```bash
sr <file-or-directory>
```
