use std::collections::{BTreeMap, HashSet};

use nakla::{Entry, StepKind};
use owo_colors::OwoColorize;

use crate::formats::{DiskReport, Platform, Variant};

#[derive(Default)]
pub struct ScanStats {
    pub total_disks: usize,
    pub listed_disks: usize,
    pub loose_disks: usize,
    pub archived_disks: usize,
    by_platform: BTreeMap<Platform, (usize, BTreeMap<&'static str, usize>)>,
    containers_with_disks: HashSet<Vec<String>>,
}

impl ScanStats {
    pub fn record(&mut self, entry: &Entry<'_>, report: &DiskReport, list_mode: bool) {
        self.total_disks += 1;
        if list_mode && supports_listing(report.variant) {
            self.listed_disks += 1;
        }

        let has_container = entry
            .trail
            .iter()
            .any(|s| matches!(s.kind, StepKind::Container(_)));
        if has_container {
            self.archived_disks += 1;
        } else {
            self.loose_disks += 1;
        }

        // Record each unique archive container along the trail that yielded a disk
        let mut prefix = Vec::with_capacity(entry.trail.len());
        for step in entry.trail {
            prefix.push(step.name.clone());
            if matches!(step.kind, StepKind::Container(_)) {
                self.containers_with_disks.insert(prefix.clone());
            }
        }

        let (plat_total, variants) = self.by_platform.entry(report.platform).or_default();
        *plat_total += 1;
        *variants.entry(report.variant.code()).or_insert(0) += 1;
    }

    pub fn print(
        &self,
        list_mode: bool,
        total_elapsed: std::time::Duration,
        timings: &ProbeTimings,
    ) {
        if self.total_disks == 0 {
            return;
        }

        println!();
        println!("{}", "─".repeat(48).dimmed());

        let list_part = if list_mode {
            let detected_only = self.total_disks - self.listed_disks;
            format!(
                " ({} listed, {} detected only)",
                self.listed_disks, detected_only
            )
        } else {
            String::new()
        };

        let archive_part = if self.archived_disks == 0 {
            format!("{} loose", self.loose_disks)
        } else {
            let mut ext_counts: BTreeMap<String, usize> = BTreeMap::new();
            for trail in &self.containers_with_disks {
                if let Some(name) = trail.last() {
                    let ext = archive_ext(name);
                    *ext_counts.entry(ext).or_insert(0) += 1;
                }
            }
            let mut exts: Vec<_> = ext_counts.into_iter().collect();
            exts.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            let ext_breakdown = exts
                .into_iter()
                .map(|(ext, n)| format!("{n} {ext}"))
                .collect::<Vec<_>>()
                .join(", ");

            format!(
                "{} loose, {} inside {} archives ({})",
                self.loose_disks,
                self.archived_disks,
                self.containers_with_disks.len(),
                ext_breakdown
            )
        };

        println!(
            "Found {} disk {}{} — {}",
            self.total_disks.to_string().bold(),
            if self.total_disks == 1 {
                "image"
            } else {
                "images"
            },
            list_part,
            archive_part,
        );

        let mut platforms: Vec<_> = self.by_platform.iter().collect();
        platforms.sort_by(|a, b| b.1.0.cmp(&a.1.0));

        for (platform, (count, variants)) in platforms {
            let mut vars: Vec<_> = variants.iter().collect();
            vars.sort_by(|a, b| b.1.cmp(a.1).then_with(|| a.0.cmp(b.0)));
            let var_str = vars
                .into_iter()
                .map(|(code, n)| format!("{code}: {n}"))
                .collect::<Vec<_>>()
                .join(", ");
            println!(
                "  {} {}: {} ({})",
                platform.emoji(),
                platform.name(),
                count,
                var_str.dimmed()
            );
        }

        let probe_total = timings.header_probes + timings.read_bytes + timings.deep_probes;
        let walk_and_archives = total_elapsed.saturating_sub(probe_total);

        println!(
            "Time: {} total (walk & archives: {}, read {} candidates / {:.1} MB: {}, probes: {})",
            fmt_dur(total_elapsed).bold(),
            fmt_dur(walk_and_archives),
            timings.candidates_read,
            timings.bytes_read as f64 / 1_048_576.0,
            fmt_dur(timings.read_bytes),
            fmt_dur(timings.header_probes + timings.deep_probes),
        );
    }
}

fn supports_listing(v: Variant) -> bool {
    matches!(
        v,
        Variant::Dos3
            | Variant::ProDos
            | Variant::Apple2Cpm
            | Variant::CpcStandard
            | Variant::CpcExtended
            | Variant::Plus3Standard
            | Variant::Plus3Extended
    )
}

fn archive_ext(name: &str) -> String {
    let lower = name.to_ascii_lowercase();
    for compound in [".tar.gz", ".tar.bz2", ".tar.xz", ".tar.zst"] {
        if lower.ends_with(compound) {
            return compound.to_string();
        }
    }
    std::path::Path::new(&lower)
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_else(|| "archive".to_string())
}

#[derive(Default)]
pub struct ProbeTimings {
    pub header_probes: std::time::Duration,
    pub read_bytes: std::time::Duration,
    pub deep_probes: std::time::Duration,
    pub candidates_read: usize,
    pub bytes_read: u64,
}

fn fmt_dur(d: std::time::Duration) -> String {
    let secs = d.as_secs_f64();
    if secs >= 60.0 {
        let mins = (secs / 60.0).floor() as u64;
        format!("{mins}m {:.1}s", secs - (mins as f64) * 60.0)
    } else if secs >= 1.0 {
        format!("{secs:.2}s")
    } else {
        format!("{:.1}ms", secs * 1000.0)
    }
}
