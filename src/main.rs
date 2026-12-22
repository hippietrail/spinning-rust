mod apple2;
mod coco;
mod cpc_speccy;
mod formats;
mod oric;
mod summary;
mod ti99;
mod trs80;

use std::io;
use std::path::{Path, PathBuf};
use std::time::Instant;

use apple2::{APPLE2_140K_SIZE, probe_apple2_140k};
use clap::Parser;
use cpc_speccy::probe_cpc_or_plus3;
use formats::{Candidate, Confidence, DiskReport};
use nakla::{Action, Entry, ScanOptions, StepKind, scan_path};
use owo_colors::OwoColorize;
use summary::{ProbeTimings, ScanStats};

#[derive(Parser, Debug)]
#[command(
    name = "sr",
    about = "Spinning Rust — retro floppy disk image hunter & cataloger"
)]
struct Args {
    /// Directory or archive path to scan
    #[arg(default_value = ".")]
    path: PathBuf,

    /// List files and directories inside detected disk images
    #[arg(short, long)]
    list: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct TreeNode {
    is_container: bool,
    label: String,
}

fn trail_to_nodes(entry: &Entry<'_>) -> Vec<TreeNode> {
    let mut nodes = Vec::new();
    for (idx, step) in entry.trail.iter().enumerate() {
        let is_last = idx + 1 == entry.trail.len();
        let clean = step.name.trim_matches('/');
        let p = Path::new(clean);

        if idx == 0 {
            if let Some(parent) = p.parent().filter(|par| !par.as_os_str().is_empty()) {
                nodes.push(TreeNode {
                    is_container: false,
                    label: parent.display().to_string(),
                });
            }
        } else if !is_last {
            if let Some(parent) = p.parent().filter(|par| !par.as_os_str().is_empty()) {
                nodes.push(TreeNode {
                    is_container: false,
                    label: parent.display().to_string(),
                });
            }
        }

        let base = p
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| clean.to_string());

        nodes.push(TreeNode {
            is_container: matches!(step.kind, StepKind::Container(_)),
            label: base,
        });
    }
    nodes
}

fn print_tree_report(prev_ancestors: &mut Vec<TreeNode>, entry: &Entry<'_>, report: &DiskReport) {
    let nodes = trail_to_nodes(entry);
    let (ancestors, leaf) = if nodes.is_empty() {
        (&[][..], None)
    } else {
        (&nodes[..nodes.len() - 1], Some(&nodes[nodes.len() - 1]))
    };

    let common = prev_ancestors
        .iter()
        .zip(ancestors.iter())
        .take_while(|(a, b)| a == b)
        .count();

    for (depth, node) in ancestors.iter().enumerate().skip(common) {
        let indent = "  ".repeat(depth);
        if node.is_container {
            println!("{indent}📦 {}", node.label.cyan().bold());
        } else {
            println!("{indent}📁 {}", node.label.dimmed());
        }
    }

    let disk_indent = "  ".repeat(ancestors.len());
    let disk_name = leaf.map(|l| l.label.as_str()).unwrap_or(entry.name);
    println!(
        "{disk_indent}{} {} {} {}",
        report.platform.emoji(),
        report.variant.badge(),
        disk_name.bold(),
        format!("({})", report.summary).dimmed(),
    );

    let file_indent = "  ".repeat(ancestors.len() + 1);
    for item in &report.entries {
        let icon = if item.is_dir { "📂" } else { "📄" };
        match &item.detail {
            Some(detail) => println!(
                "{file_indent}{icon} {} {}",
                item.name,
                format!("[{detail}]").dimmed()
            ),
            None => println!("{file_indent}{icon} {}", item.name),
        }
    }

    *prev_ancestors = ancestors.to_vec();
}

fn inspect_entry(
    entry: &mut Entry<'_>,
    list_files: bool,
    timings: &mut ProbeTimings,
) -> io::Result<Option<DiskReport>> {
    // 1. Certain magic/header-based formats (fast path, no ambiguity)
    let t_hdr = Instant::now();
    if let Some(report) = probe_cpc_or_plus3(entry.header, entry.reader, list_files)? {
        timings.header_probes += t_hdr.elapsed();
        return Ok(Some(report));
    }

    if let Some(report) = coco::probe_coco_os9(entry.header) {
        timings.header_probes += t_hdr.elapsed();
        return Ok(Some(report));
    }

    if let Some(report) = oric::probe_oric(entry.header) {
        timings.header_probes += t_hdr.elapsed();
        return Ok(Some(report));
    }
    timings.header_probes += t_hdr.elapsed();

    // 2. Check if any raw/headerless or full-header format could match by size
    let size = entry.size_hint;
    let maybe_jv3 = size.is_some_and(|s| (8_704..=2_000_000).contains(&s));
    let maybe_apple2 = size == Some(APPLE2_140K_SIZE);
    let maybe_jv1 = size.is_some_and(trs80::is_jv1_size);
    let maybe_coco = size.is_some_and(coco::is_coco_or_dragon_size);
    // TI-99 supports V9T9 (92,160 / 184,320 / 368,640) and PC99 (~130 KB - 550 KB)
    let maybe_ti99 = size.is_some_and(|s| (90_000..=600_000).contains(&s));

    if !(maybe_jv3 || maybe_apple2 || maybe_jv1 || maybe_coco || maybe_ti99) {
        return Ok(None);
    }

    // Buffer once so each probe can read cleanly from offset 0
    let t_read = Instant::now();
    let mut raw = Vec::new();
    std::io::Read::read_to_end(entry.reader, &mut raw)?;
    timings.read_bytes += t_read.elapsed();
    timings.candidates_read += 1;
    timings.bytes_read += raw.len() as u64;

    let t_deep = Instant::now();
    if maybe_jv3 {
        if let Some(report) = trs80::probe_jv3(
            entry.header,
            &mut io::Cursor::new(&raw),
            raw.len() as u64,
            list_files,
        )? {
            timings.deep_probes += t_deep.elapsed();
            return Ok(Some(report));
        }
    }

    let mut candidates: Vec<Candidate> = Vec::new();

    if maybe_ti99 {
        if let Some(report) = ti99::probe_ti99(entry.header, &mut io::Cursor::new(&raw))? {
            candidates.push(Candidate {
                confidence: Confidence::Strong,
                report,
            });
        }
    }

    if maybe_apple2 {
        if let Some(report) = probe_apple2_140k(&mut io::Cursor::new(&raw), list_files)? {
            candidates.push(Candidate {
                confidence: Confidence::Strong,
                report,
            });
        }
    }

    if maybe_jv1 {
        if let Some(report) = trs80::probe_jv1(
            entry.header,
            &mut io::Cursor::new(&raw),
            raw.len() as u64,
            list_files,
        )? {
            let confidence = if report.summary.starts_with("SSSD,") {
                Confidence::Plausible
            } else {
                Confidence::Strong
            };
            candidates.push(Candidate { confidence, report });
        }
    }

    if maybe_coco {
        if let Some(report) = coco::probe_coco_rsdos(&mut io::Cursor::new(&raw), raw.len() as u64)?
        {
            candidates.push(Candidate {
                confidence: Confidence::Strong,
                report,
            });
        }
    }

    let winner = candidates
        .into_iter()
        .max_by_key(|c| c.confidence)
        .map(|c| c.report);
    timings.deep_probes += t_deep.elapsed();
    Ok(winner)
}

fn main() -> io::Result<()> {
    let args = Args::parse();
    let opts = ScanOptions {
        emit_containers: false,
        ..ScanOptions::default()
    };

    let started = Instant::now();
    let mut prev_ancestors: Vec<TreeNode> = Vec::new();
    let mut stats = ScanStats::default();
    let mut timings = ProbeTimings::default();

    scan_path(&args.path, &opts, |mut entry| {
        if let Some(report) = inspect_entry(&mut entry, args.list, &mut timings)? {
            print_tree_report(&mut prev_ancestors, &entry, &report);
            stats.record(&entry, &report, args.list);
        }
        Ok(Action::Continue)
    })?;

    stats.print(args.list, started.elapsed(), &timings);
    Ok(())
}
