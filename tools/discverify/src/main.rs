//! discverify: fast, low-memory ports of the disc-scanning evidence checks.
//! Exit code 0 = every assertion passed, 1 = at least one failed (or the check crashed), 2 = usage / I/O error.
mod cf1;
mod disc;
mod framepoi;
mod iso;
mod layout;
mod oracle00;
mod pyrandom;
mod rst_doc;
mod subrel;
mod sysblocks;
mod tmcgeom;
mod tmcindex;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "discverify", about = "Disc-level checks for the OpenCarin evidence registry")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Virtual sector space, block chain, headers, superblock (evidence/checks/arch_dvd_layout.py)
    Layout {
        iso: String,
        /// inflate only N zlib blocks (deterministic sample, 0 = all)
        #[arg(long, default_value_t = 0)]
        sample_zlib: usize,
        /// skip the DVD 21708 absolute counts
        #[arg(long)]
        no_counts: bool,
    },
    /// System blocks 0x13, 0x07, 0x0B, 0x0A, tries, city records (evidence/checks/arch_system_blocks.py)
    SystemBlocks { iso: String },
    /// Coordinate frame from named 0x16 points and the 0x06 -> 0x10 POI link (evidence/checks/geo_frame_poi.py)
    FramePoi {
        iso: String,
        /// stop after N plain 0x06 blocks (0 = all)
        #[arg(long, default_value_t = 0)]
        max_poi_blocks: usize,
    },
    /// TMC index blocks 0x17..0x1B (tools/verify/check_tmc_index.py)
    TmcIndex {
        #[arg(long, default_value = "dataset/NAV_DB_21708.ISO")]
        iso: String,
        /// also check 0x19 -> 0x00 links and the key projection (decodes CF=1 tiles)
        #[arg(long)]
        geometry: bool,
    },
    /// CF=1 sub-revision of one disc, with the type 0x00 structural oracle (evidence/checks/codec_subrel.py)
    Subrel {
        iso: String,
        /// expected side: subrel value 8 or 9
        #[arg(long)]
        expect: Option<u16>,
        /// CF=1 blocks sampled per candidate (CPython random seed 1; 0 = all of them)
        #[arg(long, default_value_t = 150)]
        sample: usize,
    },
}

fn main() {
    disc::install_panic_hook();
    let cli = Cli::parse();
    let code = std::panic::catch_unwind(|| match cli.cmd {
        Cmd::Layout { iso, sample_zlib, no_counts } => layout::run(&iso, sample_zlib, no_counts),
        Cmd::SystemBlocks { iso } => sysblocks::run(&iso),
        Cmd::FramePoi { iso, max_poi_blocks } => framepoi::run(&iso, max_poi_blocks),
        Cmd::TmcIndex { iso, geometry } => tmcindex::run(&iso, geometry),
        Cmd::Subrel { iso, expect, sample } => subrel::run(&iso, expect, sample),
    })
    .unwrap_or_else(|_| {
        println!("FAIL check crashed (malformed block or out-of-range read, see the panic message above)");
        1
    });
    std::process::exit(code);
}
