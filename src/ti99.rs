use std::io::{self, Read};

use crate::formats::{DiskReport, Platform, Variant};

const PC99_FM_TRACK_BYTES: usize = 3253;
const PC99_MFM_TRACK_BYTES: usize = 6872;

pub fn probe_ti99(header: &[u8], reader: &mut dyn Read) -> io::Result<Option<DiskReport>> {
    // 1. V9T9 raw sector dump: Sector 0 starts at byte offset 0x00
    if let Some(summary) = parse_vib(header, 0) {
        return Ok(Some(DiskReport {
            platform: Platform::Ti99,
            variant: Variant::Ti99V9t9,
            summary,
            entries: Vec::new(),
        }));
    }

    // 2. PC99 track-dump format: Track 0 starts with an FM (0x00) or MFM (0x4E) pre-index gap
    let is_pc99_fm = header.len() >= 16 && header[..16].iter().all(|&b| b == 0x00);
    let is_pc99_mfm = header.len() >= 16 && header[..16].iter().all(|&b| b == 0x4e);

    if is_pc99_fm || is_pc99_mfm {
        let track_len = if is_pc99_fm {
            PC99_FM_TRACK_BYTES
        } else {
            PC99_MFM_TRACK_BYTES
        };

        let mut track0 = vec![0u8; track_len];
        let mut read_total = 0;
        while read_total < track_len {
            match reader.read(&mut track0[read_total..])? {
                0 => break,
                n => read_total += n,
            }
        }
        let track0 = &track0[..read_total];

        for offset in 1..track0.len().saturating_sub(0x38) {
            if matches!(track0[offset - 1], 0xfb | 0xf8) {
                if let Some(summary) = parse_vib(track0, offset) {
                    return Ok(Some(DiskReport {
                        platform: Platform::Ti99,
                        variant: Variant::Ti99Pc99,
                        summary,
                        entries: Vec::new(),
                    }));
                }
            }
        }
    }

    Ok(None)
}

fn parse_vib(buf: &[u8], base: usize) -> Option<String> {
    if buf.len() < base + 0x38 {
        return None;
    }
    let vib = &buf[base..base + 0x38];

    // TI-99/4A VIB magic signature "DSK" at offset 0x0D..0x10
    if &vib[0x0d..0x10] != b"DSK" {
        return None;
    }

    // Bytes 0x00..0x0A: 10-character space-padded ASCII volume name
    let raw_name = &vib[0x00..0x0a];
    if !raw_name.iter().all(|&b| (0x20..=0x7e).contains(&b)) {
        return None;
    }
    let vol_name = String::from_utf8_lossy(raw_name).trim_end().to_string();

    let total_sectors = u16::from_be_bytes([vib[0x0a], vib[0x0b]]);
    let sectors_per_track = vib[0x0c];
    let tracks_per_side = vib[0x11];
    let sides = vib[0x12];
    let density = vib[0x13];

    if total_sectors == 0
        || sectors_per_track == 0
        || tracks_per_side == 0
        || !(1..=2).contains(&sides)
    {
        return None;
    }

    let dens_label = match density {
        1 => "SD",
        2 => "DD",
        3 => "HD",
        _ => "?",
    };

    Some(format!(
        "vol=\"{vol_name}\", {tracks_per_side}T/{sides}S/{sectors_per_track}sec {dens_label} ({total_sectors}s)"
    ))
}
