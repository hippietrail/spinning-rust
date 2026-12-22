use crate::apple2::{SECTOR_SIZE, TRACKS};
use crate::formats::{CatalogEntry, DiskReport, Platform, Variant};

pub fn try_parse(track17: &[u8], list_files: bool) -> Option<DiskReport> {
    let vtoc = &track17[0..SECTOR_SIZE];
    let first_cat_track = vtoc[1];
    let dos_version = vtoc[3];
    let volume_number = vtoc[6];
    let max_ts_pairs = vtoc[0x27];
    let last_alloc_track = vtoc[0x30];
    let alloc_dir = vtoc[0x31] as i8;
    let num_tracks = vtoc[0x34];
    let num_sectors = vtoc[0x35];
    let bytes_per_sector = u16::from_le_bytes([vtoc[0x36], vtoc[0x37]]);

    if first_cat_track != 17
        || max_ts_pairs != 122
        || last_alloc_track >= TRACKS as u8
        || (alloc_dir != 1 && alloc_dir != -1)
        || num_tracks != 35
        || num_sectors != 16
        || bytes_per_sector != 256
    {
        return None;
    }

    let next_sec = &track17[SECTOR_SIZE..SECTOR_SIZE * 2];
    let (sector_order, is_dos_order) = match (next_sec[1], next_sec[2]) {
        (0, 0) => ("DOS 3.3", Some(true)),
        (17, 13) => ("ProDOS", Some(false)),
        _ => ("unknown", None),
    };
    let entries = if list_files {
        parse_entries(track17, is_dos_order)
    } else {
        Vec::new()
    };

    Some(DiskReport {
        platform: Platform::Apple2,
        variant: Variant::Dos3,
        summary: format!("DOS 3.{dos_version} vol=#{volume_number}, {sector_order} order"),
        entries,
    })
}

fn parse_entries(track17: &[u8], is_dos_order: Option<bool>) -> Vec<CatalogEntry> {
    let mut out = Vec::new();
    let mut t = track17[1];
    let mut s = track17[2];
    let mut visited = 0;

    while t == 17 && s < 16 && visited < 16 {
        visited += 1;
        let phys = match is_dos_order {
            Some(true) | None => s as usize,
            Some(false) => {
                if s == 0 || s == 15 {
                    s as usize
                } else {
                    (15 - s) as usize
                }
            }
        };
        let sector = &track17[phys * SECTOR_SIZE..(phys + 1) * SECTOR_SIZE];
        let next_t = sector[1];
        let next_s = sector[2];

        for slot in 0..7 {
            let off = 0x0b + slot * 35;
            let entry = &sector[off..off + 35];
            let first_ts_track = entry[0];
            if first_ts_track == 0 {
                return out;
            }
            if first_ts_track == 0xff {
                continue;
            }
            let flags = entry[2];
            let locked = (flags & 0x80) != 0;
            let ftype = match flags & 0x7f {
                0x00 => "T",
                0x01 => "I",
                0x02 => "A",
                0x04 => "B",
                0x08 => "S",
                0x10 => "R",
                _ => "?",
            };
            let name: String = entry[3..33]
                .iter()
                .map(|&b| (b & 0x7f) as char)
                .collect::<String>()
                .trim_end()
                .to_string();
            let sectors = u16::from_le_bytes([entry[33], entry[34]]);
            let lock_prefix = if locked { "*" } else { "" };
            out.push(CatalogEntry {
                name,
                is_dir: false,
                detail: Some(format!("{lock_prefix}{ftype} ({sectors}s)")),
            });
        }

        t = next_t;
        s = next_s;
    }

    out
}
