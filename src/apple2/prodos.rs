use crate::apple2::SECTOR_SIZE;
use crate::formats::{CatalogEntry, DiskReport, Platform, Variant};

pub fn try_parse(track0_mid: &[u8], list_files: bool) -> Option<DiskReport> {
    for (idx, order, is_prodos_order) in [(0usize, "ProDOS", true), (7usize, "DOS 3.3", false)] {
        let sector = &track0_mid[idx * SECTOR_SIZE..(idx + 1) * SECTOR_SIZE];
        let vdh = &sector[4..43];
        let storage_type = vdh[0] >> 4;
        let name_len = (vdh[0] & 0x0f) as usize;

        if storage_type == 0x0f && is_valid_name(&vdh[1..16], name_len) {
            let volume_name = String::from_utf8_lossy(&vdh[1..1 + name_len]).into_owned();
            let file_count = u16::from_le_bytes([vdh[0x21], vdh[0x22]]) as usize;
            let entries = if list_files {
                parse_entries(track0_mid, is_prodos_order, file_count)
            } else {
                Vec::new()
            };
            return Some(DiskReport {
                platform: Platform::Apple2,
                variant: Variant::ProDos,
                summary: format!("vol=\"{volume_name}\", {order} order"),
                entries,
            });
        }
    }
    None
}

fn is_valid_name(field15: &[u8], name_len: usize) -> bool {
    if !(1..=15).contains(&name_len) || field15.len() < 15 {
        return false;
    }
    let raw = &field15[..name_len];
    let valid_first = raw[0].is_ascii_uppercase();
    let valid_rest = raw[1..]
        .iter()
        .all(|&b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'.' || b == b'-');
    let valid_pad = field15[name_len..15].iter().all(|&b| b == 0);
    valid_first && valid_rest && valid_pad
}

fn parse_entries(
    track0_mid: &[u8],
    is_prodos_order: bool,
    expected_count: usize,
) -> Vec<CatalogEntry> {
    let order: [usize; 8] = if is_prodos_order {
        [0, 1, 2, 3, 4, 5, 6, 7]
    } else {
        [7, 6, 5, 4, 3, 2, 1, 0]
    };

    let mut out = Vec::new();
    for (block_idx, &sec_idx) in order.iter().enumerate() {
        if out.len() >= expected_count {
            break;
        }
        let sector = &track0_mid[sec_idx * SECTOR_SIZE..(sec_idx + 1) * SECTOR_SIZE];
        let start_slot = if block_idx == 0 { 1 } else { 0 };
        for slot in start_slot..13 {
            if out.len() >= expected_count {
                break;
            }
            let off = 4 + slot * 39;
            if off + 39 > SECTOR_SIZE {
                break;
            }
            let raw = &sector[off..off + 39];
            let storage_type = raw[0] >> 4;
            let name_len = (raw[0] & 0x0f) as usize;

            if !matches!(storage_type, 0x01 | 0x02 | 0x03 | 0x05 | 0x0d) {
                continue;
            }
            if !is_valid_name(&raw[1..16], name_len) {
                continue;
            }

            let name = String::from_utf8_lossy(&raw[1..1 + name_len]).into_owned();
            let file_type = raw[0x10];
            out.push(CatalogEntry {
                name,
                is_dir: storage_type == 0x0d,
                detail: Some(type_name(file_type)),
            });
        }
    }
    out
}

fn type_name(ft: u8) -> String {
    match ft {
        0x04 => "TXT".into(),
        0x06 => "BIN".into(),
        0x0f => "DIR".into(),
        0x19 => "ADB".into(),
        0x1a => "AWP".into(),
        0x1b => "ASP".into(),
        0xfc => "BAS".into(),
        0xfd => "VAR".into(),
        0xfe => "REL".into(),
        0xff => "SYS".into(),
        other => format!("${other:02X}"),
    }
}
