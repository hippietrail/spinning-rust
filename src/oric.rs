use crate::formats::{DiskReport, Platform, Variant};

pub fn probe_oric(header: &[u8]) -> Option<DiskReport> {
    if header.len() < 20 {
        return None;
    }

    let variant = if header.starts_with(b"MFM_DISK") {
        Variant::OricMfm
    } else if header.starts_with(b"ORICDISK") {
        Variant::OricOld
    } else {
        return None;
    };

    let sides = u32::from_le_bytes(header[8..12].try_into().ok()?);
    let tracks = u32::from_le_bytes(header[12..16].try_into().ok()?);
    let geometry = u32::from_le_bytes(header[16..20].try_into().ok()?);

    // Sanity-check header fields so random text files starting with "ORICDISK" don't false-positive
    if !(1..=2).contains(&sides) || !(1..=90).contains(&tracks) {
        return None;
    }

    Some(DiskReport {
        platform: Platform::Oric,
        variant,
        summary: format!("{tracks}T/{sides}S, geom={geometry}"),
        entries: Vec::new(),
    })
}
