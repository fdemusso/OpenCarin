mod check;
mod firmware;
mod model;
mod report;
mod run;

use clap::{Parser, Subcommand};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(name = "evidence", about = "Runner for the OpenCarin evidence registry")]
struct Cli {
    /// Repository root (default: nearest parent containing evidence/claims)
    #[arg(long, global = true)]
    root: Option<PathBuf>,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Parse all claim files and check schema and rules
    Validate,
    /// Run the `check` evidence and write evidence/status.json
    Run {
        /// Only claims whose ID starts with this prefix
        #[arg(long)]
        only: Option<String>,
        /// Parallel jobs (default: 1; the disc scans are memory and I/O heavy)
        #[arg(long)]
        jobs: Option<usize>,
        /// Dataset directory (default: $CARIN_DATASET or ./dataset)
        #[arg(long)]
        dataset: Option<PathBuf>,
    },
    /// Fail if a `verified` claim is not backed by passing checks in status.json
    Check,
    /// Write status-matrix.md, claims-without-proof.md and matrix.json
    Report {
        #[arg(long)]
        out: PathBuf,
        /// Also write the browsable claims page (e.g. docs/site/evidence.html)
        #[arg(long)]
        html: Option<PathBuf>,
        /// Rewrite the registry block between `<!-- registry:start -->` and `<!-- registry:end -->` in this page (e.g. docs/site/status.html)
        #[arg(long)]
        status_html: Option<PathBuf>,
    },
    /// Recompute sha256 of firmware evidence binaries
    FirmwareVerify {
        /// Directory with the binaries (default: <root>/firmware_extracted)
        #[arg(long)]
        fw_dir: Option<PathBuf>,
        /// Treat missing binaries as failures
        #[arg(long)]
        strict: bool,
    },
}

fn find_root(explicit: Option<PathBuf>) -> Result<PathBuf, String> {
    if let Some(r) = explicit {
        return Ok(r);
    }
    let mut d = std::env::current_dir().map_err(|e| e.to_string())?;
    loop {
        if d.join("evidence").join("claims").is_dir() {
            return Ok(d);
        }
        if !d.pop() {
            return Err("cannot find evidence/claims in any parent directory; use --root".into());
        }
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let root = match find_root(cli.root) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    let code = match cli.cmd {
        Cmd::Validate => cmd_validate(&root),
        Cmd::Run { only, jobs, dataset } => run::cmd_run(&root, only, jobs, dataset),
        Cmd::Check => check::cmd_check(&root),
        Cmd::Report { out, html, status_html } => report::cmd_report(&root, &out, html.as_deref(), status_html.as_deref()),
        Cmd::FirmwareVerify { fw_dir, strict } => firmware::cmd_firmware(&root, fw_dir, strict),
    };
    ExitCode::from(code)
}

fn cmd_validate(root: &std::path::Path) -> u8 {
    let (claims, errors) = model::load_all(&root.join("evidence").join("claims"));
    if errors.is_empty() {
        println!("ok: {} claims valid", claims.len());
        0
    } else {
        for e in &errors {
            eprintln!("{e}");
        }
        eprintln!("{} error(s)", errors.len());
        1
    }
}
