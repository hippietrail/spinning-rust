use owo_colors::OwoColorize;

#[derive(Debug, Clone, Copy, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum Platform {
    AmstradCpc,
    Apple2,
    Coco,
    Dragon,
    Oric,
    Ti99,
    Trs80,
    ZxSpectrumPlus3,
}

impl Platform {
    pub fn emoji(self) -> &'static str {
        match self {
            Platform::AmstradCpc => "🐊",
            Platform::Apple2 => "🍎",
            Platform::Coco => "🐎",
            Platform::Dragon => "🐉",
            Platform::Oric => "🐤",
            Platform::Ti99 => "📟",
            Platform::Trs80 => "🖥️",
            Platform::ZxSpectrumPlus3 => "🌈",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Platform::AmstradCpc => "Amstrad CPC",
            Platform::Apple2 => "Apple II",
            Platform::Coco => "Tandy CoCo",
            Platform::Dragon => "Dragon 32/64",
            Platform::Oric => "Oric",
            Platform::Ti99 => "TI-99/4A",
            Platform::Trs80 => "TRS-80",
            Platform::ZxSpectrumPlus3 => "ZX Spectrum +3",
        }
    }
}

#[derive(Debug, Clone, Copy, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum Variant {
    Apple2Cpm,
    CocoOs9,
    CocoRsDos,
    CpcExtended,
    CpcStandard,
    Dos3,
    DragonDos,
    DragonFlex,
    OricMfm,
    OricOld,
    Plus3Extended,
    Plus3Standard,
    ProDos,
    Ti99Pc99,
    Ti99V9t9,
    Trs80Jv1,
    Trs80Jv3,
}

impl Variant {
    pub fn code(self) -> &'static str {
        match self {
            Variant::Apple2Cpm => "CPM",
            Variant::CocoOs9 => "OS9",
            Variant::CocoRsDos => "RSD",
            Variant::CpcExtended | Variant::Plus3Extended => "EDSK",
            Variant::CpcStandard => "CPC",
            Variant::DragonDos => "DDOS",
            Variant::DragonFlex => "FLEX",
            Variant::Dos3 => "DOS3",
            Variant::OricMfm => "MFM",
            Variant::OricOld => "ORIC",
            Variant::Plus3Standard => "+3",
            Variant::ProDos => "PRO",
            Variant::Ti99Pc99 => "PC99",
            Variant::Ti99V9t9 => "V9T9",
            Variant::Trs80Jv1 => "JV1",
            Variant::Trs80Jv3 => "JV3",
        }
    }

    pub fn badge(self) -> String {
        match self {
            Variant::Apple2Cpm => format!("[{}]", "CPM ".truecolor(255, 200, 60).bold()), // gold
            Variant::CocoOs9 => format!("[{}]", "OS9 ".truecolor(80, 230, 140).bold()),   // emerald
            Variant::CocoRsDos => format!("[{}]", "RSD ".truecolor(70, 190, 255).bold()), // sky blue
            Variant::CpcExtended => format!("[{}]", "EDSK".truecolor(110, 140, 255).bold()), // periwinkle
            Variant::CpcStandard => format!("[{}]", "CPC ".truecolor(60, 210, 190).bold()),  // teal
            Variant::DragonDos => format!("[{}]", "DDOS".truecolor(255, 95, 95).bold()),     // red
            Variant::DragonFlex => format!("[{}]", "FLEX".truecolor(255, 145, 70).bold()), // orange
            Variant::Dos3 => format!("[{}]", "DOS3".truecolor(120, 235, 90).bold()), // lime green
            Variant::OricMfm => format!("[{}]", "MFM ".truecolor(245, 175, 50).bold()), // amber
            Variant::OricOld => format!("[{}]", "ORIC".truecolor(255, 110, 180).bold()), // pink
            Variant::Plus3Extended => format!("[{}]", "EDSK".truecolor(200, 115, 255).bold()), // violet
            Variant::Plus3Standard => format!("[{}]", "+3  ".truecolor(255, 95, 215).bold()), // magenta
            Variant::ProDos => format!("[{}]", "PRO ".truecolor(50, 225, 250).bold()), // cyan
            Variant::Ti99Pc99 => format!("[{}]", "PC99".truecolor(235, 165, 75).bold()), // bronze
            Variant::Ti99V9t9 => format!("[{}]", "V9T9".truecolor(240, 80, 120).bold()), // crimson
            Variant::Trs80Jv1 => format!("[{}]", "JV1 ".truecolor(140, 240, 180).bold()), // mint
            Variant::Trs80Jv3 => format!("[{}]", "JV3 ".truecolor(185, 150, 255).bold()), // lavender
        }
    }
}

#[derive(Debug, Clone)]
pub struct CatalogEntry {
    pub name: String,
    pub is_dir: bool,
    pub detail: Option<String>,
}

#[derive(Debug, Clone)]
pub struct DiskReport {
    pub platform: Platform,
    pub variant: Variant,
    pub summary: String,
    pub entries: Vec<CatalogEntry>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Confidence {
    Plausible = 1, // Size/geometry matches, basic sanity checks pass (e.g. Z80 boot opcode)
    Strong = 2,    // Filesystem signature found (GAT, VIB, VTOC, FAT, PDRIVE)
    Certain = 3,   // Unambiguous file header / magic bytes (MV - CPC, MFM_DISK, JV3 table)
}

#[derive(Debug, Clone)]
pub struct Candidate {
    pub confidence: Confidence,
    pub report: DiskReport,
}
