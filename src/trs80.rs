use crate::formats::{DiskReport, Platform, Variant};
use std::io::{self, Read};

pub const JV1_TRACK_SIZE: u64 = 2560; // 10 sectors * 256 bytes
const JV3_HEADER_SIZE: usize = 8704; // 2901 * 3 + 1 write-protect byte

pub fn is_jv1_size(size: u64) -> bool {
    size > 0 && size % JV1_TRACK_SIZE == 0 && (35..=96).contains(&(size / JV1_TRACK_SIZE))
}

fn skip_bytes(reader: &mut dyn Read, mut n: u64) -> io::Result<bool> {
    let mut buf = [0u8; 4096];
    while n > 0 {
        let to_read = (n as usize).min(buf.len());
        match reader.read(&mut buf[..to_read])? {
            0 => return Ok(false),
            read => n -= read as u64,
        }
    }
    Ok(true)
}

fn read_exact_or_eof(reader: &mut dyn Read, mut buf: &mut [u8]) -> io::Result<bool> {
    while !buf.is_empty() {
        match reader.read(buf)? {
            0 => return Ok(false),
            n => buf = &mut buf[n..],
        }
    }
    Ok(true)
}

pub fn probe_jv3(
    header: &[u8],
    reader: &mut dyn Read,
    size: u64,
    _list_files: bool,
) -> io::Result<Option<DiskReport>> {
    if size < JV3_HEADER_SIZE as u64 {
        return Ok(None);
    }
    if header.len() >= 3 && header[0] == 0xFF && header[1] == 0xFF {
        return Ok(None);
    }

    let mut hdr = [0u8; JV3_HEADER_SIZE];
    if !read_exact_or_eof(reader, &mut hdr)? {
        return Ok(None);
    }

    let write_prot = hdr[8703];
    if write_prot != 0xFF && write_prot != 0x00 {
        return Ok(None);
    }

    let mut used = 0usize;
    let mut max_track = 0u8;
    let mut expected_data_bytes = 0u64;
    // Track seen (track, side, sector) to reject 0x00-filled headers
    let mut seen = std::collections::HashSet::with_capacity(256);

    for chunk in hdr[..8703].chunks_exact(3) {
        let (track, sector, flags) = (chunk[0], chunk[1], chunk[2]);
        if track == 0xFF && sector == 0xFF {
            if (flags & 0xFC) != 0xFC {
                return Ok(None);
            }
        } else {
            if track > 96 || sector > 64 {
                return Ok(None);
            }
            let is_dden = (flags & 0x80) != 0;
            let dam = flags & 0x60;
            if is_dden && dam > 0x20 {
                return Ok(None);
            }
            let side = (flags >> 4) & 0x01;
            if !seen.insert((track, side, sector)) {
                return Ok(None);
            }
            let sec_len: u64 = match flags & 0x03 {
                0 => 256,
                1 => 128,
                2 => 1024,
                3 => 512,
                _ => unreachable!(),
            };
            expected_data_bytes += sec_len;
            used += 1;
            max_track = max_track.max(track);
        }
    }

    if used == 0 {
        return Ok(None);
    }

    // Standard single-header JV3 must match exact byte size
    if used < 2901 && size != (JV3_HEADER_SIZE as u64) + expected_data_bytes {
        return Ok(None);
    }

    let ro_tag = if write_prot == 0x00 { ", RO" } else { "" };
    let summary = format!("{} tracks, {used} sectors{ro_tag}", max_track + 1);

    Ok(Some(DiskReport {
        platform: Platform::Trs80,
        variant: Variant::Trs80Jv3,
        summary,
        entries: Vec::new(),
    }))
}

fn check_trsdos_gat(gat: &[u8; 256]) -> Option<(String, String)> {
    let has_date_slashes = gat[0x6A] == b'/' && gat[0x6D] == b'/';
    let name_bytes = &gat[0x60..0x68];
    let has_ascii_name = name_bytes
        .iter()
        .all(|&b| b.is_ascii_graphic() || b == b' ');

    if has_date_slashes && has_ascii_name {
        let disk_name = String::from_utf8_lossy(name_bytes).trim().to_string();
        let date_str = String::from_utf8_lossy(&gat[0x68..0x70]).trim().to_string();
        Some((disk_name, date_str))
    } else {
        None
    }
}

fn has_z80_boot_opcode(b0: u8) -> bool {
    matches!(
        b0,
        0x00 // NOP (TRSDOS / LDOS / NEWDOS boot sector)
        | 0xFE // CP n (TRSDOS Model I boot sector starts with FE ...)
        | 0xF3 // DI
        | 0xC3 // JP nn
        | 0x18 // JR d
        | 0x21 // LD HL, nn
        | 0x31 // LD SP, nn
        | 0xAF // XOR A
    )
}

pub fn probe_jv1(
    header: &[u8],
    reader: &mut dyn Read,
    size: u64,
    _list_files: bool,
) -> io::Result<Option<DiskReport>> {
    // Reject Windows PE ("MZ"), ELF, and Mach-O binaries before touching the stream
    if header.starts_with(b"MZ")
        || header.starts_with(b"\x7FELF")
        || header.starts_with(b"\xCF\xFA\xED\xFE")
    {
        return Ok(None);
    }

    let tracks = size / JV1_TRACK_SIZE;

    let mut track0 = [0u8; 2560];
    if !read_exact_or_eof(reader, &mut track0)? {
        return Ok(None);
    }

    // Check NEWDOS/80 PDRIVE signature at Track 0, Sector 2 (0x200)
    let pdrive = &track0[0x200..0x220];
    let is_newdos_pdrive =
        (pdrive[0] & 0x10) != 0 && pdrive[4] == 0x0A && pdrive[1] == tracks as u8;

    let mut dir_candidates = vec![17u64];
    for &cand in &[pdrive[8] as u64, pdrive[9] as u64, 35, 40] {
        if cand > 0 && cand < tracks && !dir_candidates.contains(&cand) {
            dir_candidates.push(cand);
        }
    }
    dir_candidates.sort_unstable();

    let mut current_track = 1u64;
    for &target_track in &dir_candidates {
        if target_track < current_track {
            continue;
        }
        let tracks_to_skip = target_track - current_track;
        if !skip_bytes(reader, tracks_to_skip * JV1_TRACK_SIZE)? {
            return Ok(None);
        }

        let mut gat = [0u8; 256];
        if !read_exact_or_eof(reader, &mut gat)? {
            return Ok(None);
        }
        if !skip_bytes(reader, 9 * 256)? {
            return Ok(None);
        }
        current_track = target_track + 1;

        if let Some((name, date)) = check_trsdos_gat(&gat) {
            let dos_label = if is_newdos_pdrive || target_track != 17 {
                "NEWDOS/80"
            } else {
                "TRSDOS/LDOS"
            };
            let summary = if name.is_empty() {
                format!("{dos_label}, {tracks} tracks ({date})")
            } else {
                format!("\"{name}\" ({date}), {dos_label}, {tracks} tracks")
            };
            return Ok(Some(DiskReport {
                platform: Platform::Trs80,
                variant: Variant::Trs80Jv1,
                summary,
                entries: Vec::new(),
            }));
        }
    }

    // TODO: Future filesystem probes for other TRS-80 / System 80 OSes on JV1:
    // - CP/M (Montezuma Micro / Omikron / Lifeboat)
    // - TSC FLEX (Track 0 Sector 3 SIR)
    // - Custom booter / game disks without a standard DOS directory

    if is_newdos_pdrive {
        return Ok(Some(DiskReport {
            platform: Platform::Trs80,
            variant: Variant::Trs80Jv1,
            summary: format!("NEWDOS/80, {tracks} tracks"),
            entries: Vec::new(),
        }));
    }

    // Fallback for standard SSSD track counts with a plausible Z80 boot sector
    if matches!(tracks, 35 | 40 | 77 | 80) && has_z80_boot_opcode(track0[0]) {
        return Ok(Some(DiskReport {
            platform: Platform::Trs80,
            variant: Variant::Trs80Jv1,
            summary: format!("SSSD, {tracks} tracks"),
            entries: Vec::new(),
        }));
    }

    Ok(None)
}
