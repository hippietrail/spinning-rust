mod cpm;
mod dos3;
mod prodos;

use std::io::{self, Read};

use crate::formats::{DiskReport, Platform, Variant};

pub const TRACKS: usize = 35;
pub const SECTORS_PER_TRACK: usize = 16;
pub const SECTOR_SIZE: usize = 256;
pub const APPLE2_140K_SIZE: u64 = (TRACKS * SECTORS_PER_TRACK * SECTOR_SIZE) as u64;

pub fn probe_apple2_140k(
    reader: &mut dyn Read,
    list_files: bool,
) -> io::Result<Option<DiskReport>> {
    let mut discard = [0u8; SECTOR_SIZE];

    // Skip Track 0 Sectors 0..=3
    for _ in 0..4 {
        reader.read_exact(&mut discard)?;
    }

    // Read Track 0 Sectors 4..=11 (ProDOS Volume Directory blocks 2..5)
    let mut track0_mid = [0u8; SECTOR_SIZE * 8];
    reader.read_exact(&mut track0_mid)?;

    if let Some(report) = prodos::try_parse(&track0_mid, list_files) {
        return Ok(Some(report));
    }

    // Skip remaining 4 sectors of Track 0 + Tracks 1..=2 (36 sectors) to reach Track 3
    for _ in 0..(4 + 2 * SECTORS_PER_TRACK) {
        reader.read_exact(&mut discard)?;
    }

    // Read Track 3 (4,096 bytes) — holds the CP/M directory on Apple II CP/M disks
    let mut track3 = [0u8; SECTOR_SIZE * SECTORS_PER_TRACK];
    reader.read_exact(&mut track3)?;

    // Skip Tracks 4..=16 (208 sectors) to reach Track 17
    for _ in 0..(13 * SECTORS_PER_TRACK) {
        reader.read_exact(&mut discard)?;
    }

    // Read all 16 sectors of Track 17 (4,096 bytes) for DOS 3.3 VTOC + catalog
    let mut track17 = [0u8; SECTOR_SIZE * SECTORS_PER_TRACK];
    reader.read_exact(&mut track17)?;

    if let Some(report) = dos3::try_parse(&track17, list_files) {
        return Ok(Some(report));
    }

    if let Some(entries) = cpm::try_parse(&track3) {
        return Ok(Some(DiskReport {
            platform: Platform::Apple2,
            variant: Variant::Apple2Cpm,
            summary: "Apple II CP/M 2.2, Track 3 dir".to_string(),
            entries: if list_files { entries } else { Vec::new() },
        }));
    }

    Ok(None)
}
