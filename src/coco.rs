use std::io::{self, Read};

use crate::formats::{DiskReport, Platform, Variant};

const SECTORS_PER_TRACK: usize = 18;
const SECTOR_SIZE: usize = 256;
pub const COCO_35T_SIZE: u64 = (35 * SECTORS_PER_TRACK * SECTOR_SIZE) as u64; // 161,280 bytes
pub const COCO_40T_SIZE: u64 = (40 * SECTORS_PER_TRACK * SECTOR_SIZE) as u64; // 184,320 bytes

pub fn is_coco_or_dragon_size(size: u64) -> bool {
    const TRACK_10SEC: u64 = 10 * SECTOR_SIZE as u64; // 2,560 bytes (SD FLEX)
    const TRACK_18SEC: u64 = 18 * SECTOR_SIZE as u64; // 4,608 bytes (DD RS-DOS / DragonDOS / FLEX)
    (size >= 21 * TRACK_10SEC && size <= 160 * TRACK_10SEC && size % TRACK_10SEC == 0)
        || (size >= 21 * TRACK_18SEC && size <= 160 * TRACK_18SEC && size % TRACK_18SEC == 0)
}
/// Fast header check for CoCo / Dragon OS-9 disk images (LSN 0 Identification Sector).
pub fn probe_coco_os9(header: &[u8]) -> Option<DiskReport> {
    if header.len() < 0x40 {
        return None;
    }

    let tot_sectors = ((header[0] as u32) << 16) | ((header[1] as u32) << 8) | (header[2] as u32);
    let sectors_per_track = header[3];
    let cluster_size = u16::from_be_bytes([header[6], header[7]]);
    let fmt = header[0x10];
    let spt_check = u16::from_be_bytes([header[0x11], header[0x12]]);

    if sectors_per_track != 18
        || spt_check != 18
        || !matches!(tot_sectors, 630 | 720 | 1260 | 1440 | 2520 | 2880)
        || !cluster_size.is_power_of_two()
        || (fmt & !0x07) != 0
    {
        return None;
    }

    let raw_name = &header[0x1f..0x3f];
    let end_idx = raw_name.iter().position(|&b| (b & 0x80) != 0)?;
    let mut name = String::with_capacity(end_idx + 1);
    for (i, &b) in raw_name[..=end_idx].iter().enumerate() {
        let ch = b & 0x7f;
        if !(0x20..=0x7e).contains(&ch) {
            return None;
        }
        if i == end_idx && (b & 0x80) == 0 {
            return None;
        }
        name.push(ch as char);
    }

    let sides = if (fmt & 0x01) != 0 { 2 } else { 1 };
    let tracks = tot_sectors / (18 * sides);

    Some(DiskReport {
        platform: Platform::Coco,
        variant: Variant::CocoOs9,
        summary: format!(
            "vol=\"{}\", {tracks}T/{sides}S/18sec ({tot_sectors}s)",
            name.trim_end()
        ),
        entries: Vec::new(),
    })
}

/// Stream forward to Track 17 (CoCo RS-DOS) and Track 20 (DragonDOS) on raw track-aligned images.
pub fn probe_coco_rsdos(reader: &mut dyn Read, size: u64) -> io::Result<Option<DiskReport>> {
    if !is_coco_or_dragon_size(size) {
        return Ok(None);
    }

    // 0. Check for TSC FLEX (Dragon Plus / 6809 FLEX) — SIR sits at Track 0, Sector 3, 4, or 5
    let mut track0_head = [0u8; SECTOR_SIZE * 5];
    reader.read_exact(&mut track0_head)?;
    for sec in 2..5 {
        if let Some(report) =
            try_parse_flex_sir(&track0_head[SECTOR_SIZE * sec..SECTOR_SIZE * (sec + 1)])
        {
            return Ok(Some(report));
        }
    }

    // Fallback for FLEX boot disks where SIR date/fields are zeroed
    if track0_head[0] == 0x20
        && track0_head[..256]
            .windows(15)
            .any(|w| w == b"DISK NOT LINKED")
    {
        let (tracks, spt) = if size % 2560 == 0 {
            (size / 2560, 10)
        } else {
            (size / 4608, 18)
        };
        return Ok(Some(DiskReport {
            platform: Platform::Dragon,
            variant: Variant::DragonFlex,
            summary: format!("{tracks}T/{spt}sec FLEX boot disk"),
            entries: Vec::new(),
        }));
    }

    // Skip remaining sectors of Track 0..=16 (306 - 5 = 301 sectors)
    let mut discard = [0u8; SECTOR_SIZE];
    for _ in 0..(17 * SECTORS_PER_TRACK - 5) {
        reader.read_exact(&mut discard)?;
    }

    // Buffer Track 17 Sector 1 (reserved), Sector 2 (GAT), and Sector 3 (Directory start)
    let mut sec1 = [0u8; SECTOR_SIZE];
    let mut gat = [0u8; SECTOR_SIZE];
    let mut dir_sec1 = [0u8; SECTOR_SIZE];
    reader.read_exact(&mut sec1)?;
    reader.read_exact(&mut gat)?;
    reader.read_exact(&mut dir_sec1)?;

    // Skip remaining 15 sectors of Track 17 + Tracks 18..=19 (51 sectors) to reach Track 20
    for _ in 0..(15 + 2 * SECTORS_PER_TRACK) {
        reader.read_exact(&mut discard)?;
    }

    // Read Track 20 Sector 1 (potential DragonDOS bitmap & geometry header)
    let mut t20_sec1 = [0u8; SECTOR_SIZE];
    reader.read_exact(&mut t20_sec1)?;

    // 1. Check DragonDOS FIRST (bitwise complement signature at 0xFC..=0xFF is unambiguous)
    let dd_tracks = t20_sec1[0xfc];
    let dd_spt = t20_sec1[0xfd];
    if matches!(dd_tracks, 35 | 40 | 80)
        && matches!(dd_spt, 18 | 36)
        && t20_sec1[0xfe] == !dd_tracks
        && t20_sec1[0xff] == !dd_spt
    {
        let sides = if dd_spt == 36 { 2 } else { 1 };
        return Ok(Some(DiskReport {
            platform: Platform::Dragon,
            variant: Variant::DragonDos,
            summary: format!("{dd_tracks}T/{sides}S/18sec DragonDOS"),
            entries: Vec::new(),
        }));
    }

    // 2. Otherwise check CoCo RS-DOS using the buffered Track 17 Sector 2 GAT & Sector 3 Directory
    if let Some(tracks) = match size {
        COCO_35T_SIZE => Some(35u8),
        COCO_40T_SIZE => Some(40u8),
        _ => None,
    } {
        let num_granules = ((tracks as usize) - 1) * 2;
        let valid_granules = gat[..num_granules]
            .iter()
            .all(|&g| (g as usize) < num_granules || (0xc0..=0xd2).contains(&g) || g == 0xff);
        let valid_padding = gat[num_granules..].iter().all(|&b| b == 0xff || b == 0x00);

        if valid_granules && valid_padding {
            let free_granules = gat[..num_granules].iter().filter(|&&g| g == 0xff).count();
            let mut active_files = 0usize;
            let mut dir_valid = true;

            for entry in dir_sec1.chunks_exact(32) {
                match entry[0] {
                    0x00 | 0xff => {} // deleted or unused slot
                    _ => {
                        let name_ok = entry[0..11].iter().all(|&b| (0x20..=0x7e).contains(&b));
                        let type_ok = entry[11] <= 0x03;
                        let ascii_ok = entry[12] == 0x00 || entry[12] == 0xff;
                        let gran_ok = (entry[13] as usize) < num_granules;
                        if name_ok && type_ok && ascii_ok && gran_ok {
                            active_files += 1;
                        } else {
                            dir_valid = false;
                            break;
                        }
                    }
                }
            }

            // Require valid directory entries AND either free granules (0xFF) or at least one file
            // (prevents all-zero sectors on non-CoCo disks from matching as "0/78 granules free")
            if dir_valid && (free_granules > 0 || active_files > 0) {
                return Ok(Some(DiskReport {
                    platform: Platform::Coco,
                    variant: Variant::CocoRsDos,
                    summary: format!(
                        "{tracks}T/1S/18sec, {free_granules}/{num_granules} granules free"
                    ),
                    entries: Vec::new(),
                }));
            }
        }
    }

    Ok(None)
}

fn try_parse_flex_sir(sir: &[u8]) -> Option<DiskReport> {
    if sir.len() < 0x28 {
        return None;
    }
    let raw_name = &sir[0x10..0x1b];
    if !raw_name
        .iter()
        .all(|&b| b == 0 || (0x20..=0x7e).contains(&b))
    {
        return None;
    }
    let vol_name = String::from_utf8_lossy(raw_name)
        .trim_end_matches(['\0', ' '])
        .to_string();

    let vol_num = u16::from_be_bytes([sir[0x1b], sir[0x1c]]);
    let free_secs = u16::from_be_bytes([sir[0x21], sir[0x22]]);
    let month = sir[0x23];
    let day = sir[0x24];
    let max_track = sir[0x26];
    let max_sector = sir[0x27];

    if !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || !(34..=85).contains(&max_track)
        || !(10..=36).contains(&max_sector)
    {
        return None;
    }

    Some(DiskReport {
        platform: Platform::Dragon,
        variant: Variant::DragonFlex,
        summary: format!(
            "vol=\"{vol_name}\" #{vol_num}, {}T/{max_sector}sec, {free_secs}s free",
            max_track + 1
        ),
        entries: Vec::new(),
    })
}
