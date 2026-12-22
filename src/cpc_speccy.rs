use std::collections::BTreeSet;
use std::io::{self, Read};

use crate::formats::{CatalogEntry, DiskReport, Platform, Variant};

pub fn probe_cpc_or_plus3(
    header: &[u8],
    reader: &mut dyn Read,
    list_files: bool,
) -> io::Result<Option<DiskReport>> {
    if header.len() < 0x100 {
        return Ok(None);
    }

    let is_standard = header.starts_with(b"MV - CPC");
    let is_extended = header.starts_with(b"EXTENDED CPC DSK");
    if !is_standard && !is_extended {
        return Ok(None);
    }

    let creator = String::from_utf8_lossy(&header[0x22..0x30])
        .trim_end_matches(|c: char| c == '\0' || c.is_ascii_control() || c == ' ')
        .to_string();
    let tracks = header[0x30];
    let sides = header[0x31];
    let std_track_size = u16::from_le_bytes([header[0x32], header[0x33]]) as usize;

    // Advance stream past the 256-byte Disk Information Block to Track 0
    let mut dib = [0u8; 256];
    reader.read_exact(&mut dib)?;

    let track0_total = if is_extended {
        (header[0x34] as usize) * 256
    } else {
        std_track_size
    };

    let mut is_plus3 = false;
    let mut entries = Vec::new();

    if tracks > 0 && track0_total >= 256 {
        let mut t0 = vec![0u8; track0_total];
        if reader.read_exact(&mut t0).is_ok() && t0.starts_with(b"Track-Info\r\n") {
            let num_sectors = t0[0x15] as usize;
            let first_sec_id = if num_sectors > 0 && 0x1a < t0.len() {
                t0[0x1a]
            } else {
                0
            };

            // Spectrum +3 uses sector IDs 0x01..0x09; Amstrad CPC uses 0xC1..0xC9 (Data) or 0x41..0x49 (System)
            is_plus3 = (0x01..=0x09).contains(&first_sec_id);

            if list_files {
                if first_sec_id == 0x41 && tracks >= 3 {
                    // CPC System format reserves Tracks 0 & 1; directory is on Track 2
                    let t1_size = if is_extended {
                        (header[0x35] as usize) * 256
                    } else {
                        std_track_size
                    };
                    let t2_size = if is_extended {
                        (header[0x36] as usize) * 256
                    } else {
                        std_track_size
                    };
                    if t1_size > 0 && t2_size >= 256 {
                        let mut skip_t1 = vec![0u8; t1_size];
                        let mut t2 = vec![0u8; t2_size];
                        if reader.read_exact(&mut skip_t1).is_ok()
                            && reader.read_exact(&mut t2).is_ok()
                        {
                            entries = parse_cpm_track(&t2);
                        }
                    }
                } else {
                    entries = parse_cpm_track(&t0);
                }
            }
        }
    }

    let (platform, variant) = match (is_plus3, is_extended) {
        (true, true) => (Platform::ZxSpectrumPlus3, Variant::Plus3Extended),
        (true, false) => (Platform::ZxSpectrumPlus3, Variant::Plus3Standard),
        (false, true) => (Platform::AmstradCpc, Variant::CpcExtended),
        (false, false) => (Platform::AmstradCpc, Variant::CpcStandard),
    };

    let summary = if is_extended {
        format!("{tracks}T/{sides}S, creator=\"{creator}\"")
    } else {
        format!("{tracks}T/{sides}S, track={std_track_size}B, creator=\"{creator}\"")
    };

    Ok(Some(DiskReport {
        platform,
        variant,
        summary,
        entries,
    }))
}

fn parse_cpm_track(track_buf: &[u8]) -> Vec<CatalogEntry> {
    if !track_buf.starts_with(b"Track-Info\r\n") || track_buf.len() < 0x100 {
        return Vec::new();
    }
    let num_sectors = track_buf[0x15] as usize;
    let mut sectors: Vec<(u8, &[u8])> = Vec::new();
    let mut data_off = 0x100;

    for s in 0..num_sectors {
        let info_off = 0x18 + s * 8;
        if info_off + 8 > 0x100 {
            break;
        }
        let sec_id = track_buf[info_off + 2];
        let size_code = track_buf[info_off + 3];
        let sec_len = if info_off + 7 < 0x100 {
            let explicit =
                u16::from_le_bytes([track_buf[info_off + 6], track_buf[info_off + 7]]) as usize;
            if explicit > 0 {
                explicit
            } else {
                128usize << size_code.min(6)
            }
        } else {
            128usize << size_code.min(6)
        };

        if data_off + sec_len > track_buf.len() {
            break;
        }
        sectors.push((sec_id, &track_buf[data_off..data_off + sec_len]));
        data_off += sec_len;
    }

    // Sort by sector ID so interleaved physical sectors are read in logical directory order
    sectors.sort_by_key(|(id, _)| *id);

    let mut seen = BTreeSet::new();
    let mut out = Vec::new();

    // First 4 directory sectors (2,048 bytes = 64 directory extents)
    for (_, sec_data) in sectors.into_iter().take(4) {
        for chunk in sec_data.chunks_exact(32) {
            let user = chunk[0];
            let ex = chunk[12];
            let s1 = chunk[13];
            let rc = chunk[15];
            if user > 15 || ex > 31 || s1 != 0 || rc > 128 {
                continue;
            }
            let raw_name = &chunk[1..12];
            if !raw_name.iter().all(|&b| {
                matches!(
                    b & 0x7f,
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
            }) {
                continue;
            }
            let read_only = (chunk[9] & 0x80) != 0;
            let system = (chunk[10] & 0x80) != 0;

            let stem: String = raw_name[0..8]
                .iter()
                .map(|&b| (b & 0x7f) as char)
                .collect::<String>()
                .trim_end()
                .to_string();
            let ext: String = raw_name[8..11]
                .iter()
                .map(|&b| (b & 0x7f) as char)
                .collect::<String>()
                .trim_end()
                .to_string();

            let full_name = if ext.is_empty() {
                stem
            } else {
                format!("{stem}.{ext}")
            };
            if full_name.is_empty() || !seen.insert((user, full_name.clone())) {
                continue;
            }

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

            out.push(CatalogEntry {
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

    out
}
