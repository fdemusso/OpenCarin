//! discverify: fast, low-memory ports of the disc-scanning evidence checks.
//! Exit code 0 = every assertion passed, 1 = at least one failed (or the check crashed), 2 = usage / I/O error.
mod cf1;
mod disc;
mod framepoi;
mod house;
mod iso;
mod layout;
mod oracle00;
mod oracle_type00;
mod profile;
mod road0e;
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
    /// Structural oracle on every type 0x00 tile of CF=0/2 (qualification) and CF=1 (tools/verify/oracle_type00.py)
    #[command(name = "oracle-type00")]
    OracleType00 {
        /// image to check (repeatable; default: the DVD 21708 and 21734 images)
        #[arg(long)]
        iso: Vec<String>,
        /// compression flags to check
        #[arg(long, default_value = "0,1,2")]
        cf: String,
        /// CF=1 sub-revision (default: calibrated from the data)
        #[arg(long)]
        subrel: Option<u16>,
        /// random blocks per disc and CF (CPython random, 0 = all)
        #[arg(long, default_value_t = 0)]
        sample: usize,
        #[arg(long, default_value_t = 1)]
        seed: u64,
        /// CF=1: expect only zeros after the last bit read
        #[arg(long)]
        pad_zero: bool,
        #[arg(long, default_value_t = 1)]
        examples: usize,
        /// accepted for compatibility with the Python (worker count); this port is single threaded
        #[arg(short = 'j', long)]
        jobs: Option<usize>,
        /// not ported: the Python pickles the S4 +0x18 flags for tools/probe/s4_flag18_stats.py
        #[arg(long)]
        dump18: Option<String>,
    },
    /// 0x0E section 2 links to 0x00 tiles (evidence/checks/road_0e_links.py)
    #[command(name = "road-0e-links")]
    Road0eLinks {
        iso: String,
        /// check every N-th 0x0E block
        #[arg(long, default_value_t = 400)]
        stride: usize,
    },
    /// 0x04 house-number blocks and their agreement with 0x0E S2 (evidence/checks/assert_house_numbers.py)
    HouseNumbers {
        iso: String,
        /// 0x0E blocks to sample
        #[arg(long, default_value_t = 60)]
        links: usize,
        #[arg(long, default_value_t = 5)]
        seed: u64,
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
        Cmd::OracleType00 { iso, cf, subrel, sample, seed, pad_zero, examples, jobs: _, dump18 } => {
            let cfs = match oracle_type00::parse_cfs(&cf) {
                Ok(c) if dump18.is_none() => c,
                Ok(_) => {
                    eprintln!("--dump18 is not ported; use tools/verify/oracle_type00.py for it");
                    return 2;
                }
                Err(e) => {
                    eprintln!("{e}");
                    return 2;
                }
            };
            let isos = if iso.is_empty() { oracle_type00::DISCS.iter().map(|s| s.to_string()).collect() } else { iso };
            oracle_type00::run(&oracle_type00::Opts { isos, cfs, subrel, sample, seed, pad_zero, examples })
        }
        Cmd::Road0eLinks { iso, stride } => road0e::run(&iso, stride),
        Cmd::HouseNumbers { iso, links, seed } => house::run(&iso, links, seed),
    })
    .unwrap_or_else(|_| {
        println!("FAIL check crashed (malformed block or out-of-range read, see the panic message above)");
        1
    });
    std::process::exit(code);
}
