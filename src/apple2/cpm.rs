use std::collections::BTreeSet;

use crate::apple2::SECTOR_SIZE;
use crate::formats::CatalogEntry;

/// Apple II CP/M 2.2 logical-to-physical sector skew table on 16-sector tracks.
const SKEW: [usize; 16] = [
    0, 6, 12, 3, 9, 15, 14, 5, 11, 2, 8, 7, 13, 4, 10, 1,
];

pub fn try_parse(track3: &[u8]) -> Option<Vec<CatalogEntry>> {
    let mut seen = BTreeSet::new();
    let mut entries = Vec::new();
    let mut valid_slots = 0usize;

    for &phys_sec in &SKEW[..8] {
        let sector = &track3[phys_sec * SECTOR_SIZE..(phys_sec + 1) * SECTOR_SIZE];
        for chunk in sector.chunks_exact(32) {
            if chunk.iter().all(|&b| b == 0xe5) {
                valid_slots += 1;
                continue;
            }
            let user = chunk[0];
            let ex = chunk[12];
            let s1 = chunk[13];
            let rc = chunk[15];
            if user > 15 || ex > 31 || s1 != 0 || rc > 128 {
                continue;
            }
            let raw_name = &chunk[1..12];
            if !raw_name.iter().all(|&b| is_valid_char(b & 0x7f)) {
                continue;
            }
            valid_slots += 1;

            let read_only = (chunk[9] & 0x80) != 0;
            let system = (chunk[10] & 0x80) != 0;
            let stem = decode_ascii(&raw_name[..8]);
            let ext = decode_ascii(&raw_name[8..]);
            if stem.is_empty() {
                continue;
            }

            let full_name = if ext.is_empty() {
                stem
            } else {
                format!("{stem}.{ext}")
            };

            if seen.insert((user, full_name.clone())) {
                let mut flags = Vec::new();
                if user > 0 {
                    flags.push(format!("u{user}"));
                }
                if read_only {
                    flags.push("RO".into());
                }
                if system {
                    flags.push("SYS".into());
                }
                entries.push(CatalogEntry {
                    name: full_name,
                    is_dir: false,
                    detail: if flags.is_empty() {
                        None
                    } else {
                        Some(flags.join(","))
                    },
                });
            }
        }
    }

    if !entries.is_empty() && valid_slots >= 32 {
        Some(entries)
    } else {
        None
    }
}

fn decode_ascii(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|&b| (b & 0x7f) as char)
        .collect::<String>()
        .trim_end()
        .to_string()
}

fn is_valid_char(b: u8) -> bool {
    matches!(
        b,
        b'A'..=b'Z'
            | b'0'..=b'9'
            | b' '
            | b'_'
            | b'-'
            | b'$'
            | b'#'
            | b'@'
            | b'!'
            | b'%'
            | b'&'
            | b'('
            | b')'
    )
}
