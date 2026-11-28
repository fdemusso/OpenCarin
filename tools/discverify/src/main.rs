//! discverify: fast, low-memory ports of the disc-scanning evidence checks.
//! Exit code 0 = every assertion passed, 1 = at least one failed (or the check crashed), 2 = usage / I/O error.
mod disc;
mod iso;
mod layout;
mod rst_doc;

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
}

fn main() {
    let cli = Cli::parse();
    let code = std::panic::catch_unwind(|| match cli.cmd {
        Cmd::Layout { iso, sample_zlib, no_counts } => layout::run(&iso, sample_zlib, no_counts),
    })
    .unwrap_or_else(|_| {
        println!("FAIL check crashed (malformed block or out-of-range read, see the panic message above)");
        1
    });
    std::process::exit(code);
}
