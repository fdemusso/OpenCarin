//! discverify: fast, low-memory ports of the disc-scanning evidence checks.
//! Exit code 0 = every assertion passed, 1 = at least one failed (or the check crashed), 2 = usage / I/O error.
mod blockrefs;
mod cf1;
mod closure;
mod country_s2;
mod countryspace;
mod disc;
mod editions;
mod enc00;
mod expect;
mod framepoi;
mod house;
mod iso;
mod layout;
mod lint;
mod spatial;
mod xref;
mod ptrlint;
mod oracle00;
mod osmdata;
mod osmdelta;
mod oracle_scale;
mod oracle_type00;
mod poipatch;
mod profile;
mod road0e;
mod pyrandom;
mod refs;
mod relayout;
mod repack;
mod rst_doc;
mod subrel;
mod tile00;
mod tmcloc;
mod sysblocks;
mod tmcgeom;
mod tmcindex;
mod writer;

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
    /// Structural oracle on the scale-layer blocks 0x14-0x16, 0x1C-0x1E (tools/verify/oracle_scale_layers.py)
    #[command(name = "oracle-scale-layers")]
    OracleScaleLayers {
        /// image to check (repeatable; default: the DVD 21708 and 21734 images)
        #[arg(long)]
        iso: Vec<String>,
        /// compression flags to check
        #[arg(long, default_value = "0,1,2")]
        cf: String,
        /// block types to check
        #[arg(long, default_value = "0x14,0x15,0x16,0x1c,0x1d,0x1e")]
        types: String,
        /// CF=1 sub-revision (default: calibrated from the data)
        #[arg(long)]
        subrel: Option<u16>,
        /// accepted for compatibility: every scale-layer type has a CF=1 decoder here
        #[arg(long)]
        candidate: bool,
        /// also report the old fixed-range S1 X/Y check, for comparison (not part of PASS)
        #[arg(long)]
        legacy_eu: bool,
        #[arg(long, default_value_t = 1)]
        examples: usize,
        /// accepted for compatibility with the Python (worker count); this port is single threaded
        #[arg(short = 'j', long)]
        jobs: Option<usize>,
        /// pass only if exactly these checks fail, on exactly N blocks each: `s3_geo=2` (repeatable)
        #[arg(long, value_name = "NAME=N")]
        expect_fail: Vec<String>,
    },
    /// TMC location records 0x17 and their section 12 references (tools/verify/check_tmc_locations.py)
    #[command(name = "tmc-locations")]
    TmcLocations {
        path: String,
        /// accepted for compatibility: this port reads DVD images (512-byte sectors) only
        #[arg(long)]
        sector_size: Option<usize>,
        /// also test the section 12 references of the 0x00 tiles
        #[arg(long)]
        s12: bool,
        /// with --s12: every N-th 0x00 tile
        #[arg(long, default_value_t = 10)]
        stride: usize,
        /// pass only if exactly these failures are found: `code not in table=1726` (repeatable)
        #[arg(long, value_name = "NAME=N")]
        expect_fail: Vec<String>,
    },
    /// Tile model round trip: parse -> build, forced section shifts, CF=1 re-encode (tools/verify/check_tile00_relayout.py)
    #[command(name = "tile00-relayout")]
    Tile00Relayout {
        iso: String,
        /// tiles sampled evenly over the size distribution
        #[arg(long, default_value_t = 40)]
        n: usize,
        /// not ported (coarse zlib tiles 0x01-0x03)
        #[arg(long, default_value_t = 0)]
        coarse: usize,
        /// extra block sector (hex) to include (repeatable)
        #[arg(long)]
        sector: Vec<String>,
        /// not ported (a JSON block index)
        #[arg(long)]
        index: Option<String>,
    },
    /// 0x0E section 2 links to 0x00 tiles (evidence/checks/road_0e_links.py)
    #[command(name = "road-0e-links")]
    Road0eLinks {
        iso: String,
        /// check every N-th 0x0E block
        #[arg(long, default_value_t = 400)]
        stride: usize,
    },
    /// 0x07 SECTION_2 against the 0x0A country records, optionally against a second disc (no Python reference)
    #[command(name = "country-s2")]
    CountryS2 {
        iso: String,
        /// second image: same COUNTRY_IDs and field values, different record order
        #[arg(long)]
        vs: Option<String>,
    },
    /// superblock, 0x07 block and block types of two editions: what is common, what differs (no Python reference)
    Editions {
        /// older disc (A)
        a: String,
        /// newer disc (B)
        b: String,
    },
    /// Write the whole image again from the block model (identity writer); must reproduce the input byte for byte
    #[command(name = "write-image")]
    WriteImage {
        iso: String,
        /// output file (never inside dataset/); `-` discards the bytes and only reports the hashes
        out: String,
        /// `copy` emits every block as it is, `recode` deflates the CF=2 blocks again
        #[arg(long, default_value = "recode")]
        mode: String,
        /// worker threads
        #[arg(long, default_value_t = 2)]
        jobs: usize,
    },
    /// Do the decoded blocks of a type hold BLOCK_IDs? Big-endian hits against a little-endian null model
    #[command(name = "block-refs")]
    BlockRefs {
        iso: String,
        /// block types, hex, comma separated
        #[arg(long, default_value = "e,14,15,16,1c,1d,1e")]
        types: String,
        /// compression flags, comma separated
        #[arg(long, default_value = "1")]
        cf: String,
        /// blocks per (type, flag), evenly spread; 0 = all
        #[arg(long, default_value_t = 0)]
        sample: usize,
        #[arg(long, default_value_t = 2)]
        jobs: usize,
        /// assertions on the CF=1 blocks, `type:yes` or `type:no` (hex type), comma separated
        #[arg(long, default_value = "")]
        expect: String,
    },
    /// What removing every country but the kept ones would cut: removable blocks and what still points into them (read only)
    Closure {
        iso: String,
        /// ISO codes of the countries to keep, comma separated
        #[arg(long)]
        keep: String,
        /// write the removable blocks (sector, length, type, estimated) to this CSV
        #[arg(long)]
        list: Option<String>,
        /// pairs `source:target` (hex types, comma separated) that must hold references, else exit 1
        #[arg(long, default_value = "")]
        require: String,
        #[arg(long, default_value_t = 2)]
        jobs: usize,
    },
    /// every block of the big types written again from its decoded content: fit, bit-identity, round trip (no Python reference)
    Repack {
        iso: String,
        /// block types, hex, comma separated
        #[arg(long, default_value = "0,4,e")]
        types: String,
        /// worker threads
        #[arg(long, default_value_t = 8)]
        jobs: usize,
    },
    /// spatial index 0x07 -> 0x08 -> 0x09 -> tiles against every block (tools/verify/check_spatial_index.py, 02-geo.md 7.3)
    #[command(name = "spatial-index")]
    SpatialIndex {
        iso: String,
        /// pass only if exactly these failures are found, each N times (repeatable)
        #[arg(long, value_name = "NAME=N")]
        expect_fail: Vec<String>,
    },
    /// was the 0x06 POI layer changed after mastering? the layer 0x07 names against the one BLOCK_MAP names (no Python reference)
    #[command(name = "poi-patch")]
    PoiPatch {
        iso: String,
        /// `patched`: fail unless all three signs are there; `original`: fail if one is
        #[arg(long, value_parser = ["patched", "original"])]
        expect: Option<String>,
    },
    /// every place that holds a BLOCK_ID (or `--dump`: the decoded bytes of a block), read only
    Xref {
        iso: String,
        ids: Vec<String>,
        #[arg(long)]
        dump: bool,
    },
    /// one pass over a disc: chain, zlib sizes, BLOCK_ID references and the existing layout, system-block and spatial-index oracles
    Lint {
        iso: String,
        /// skip the Python spatial-index oracle (the result is then "not run", not a pass)
        #[arg(long)]
        no_spatial: bool,
        /// corrupt one pointer of every class in memory and require the lint to report each
        #[arg(long)]
        selftest: bool,
        /// the disc this image was made from: unreachable blocks it already had are not errors
        #[arg(long)]
        baseline: Option<String>,
        /// judge the block chain, the pointers and the reachability only: the census is printed but not judged, the other
        /// subcommands are not run
        #[arg(long)]
        pointers: bool,
    },
    /// what an OpenStreetMap extract holds: highway ways, addresses, places, POIs, restrictions, years of the last edit (read only)
    #[command(name = "osm-stats")]
    OsmStats {
        pbf: String,
        /// cache of the way polylines (written when missing, read when there)
        #[arg(long)]
        cache: Option<String>,
        #[arg(long, default_value_t = 12)]
        jobs: usize,
    },
    /// how far the road network of one country on a disc is from an OpenStreetMap extract, and what a regenerated country would weigh (read only)
    #[command(name = "osm-delta")]
    OsmDelta {
        iso: String,
        pbf: String,
        #[arg(long)]
        cache: Option<String>,
        /// ISO code of the country whose tiles are compared
        #[arg(long, default_value = "it")]
        keep: String,
        /// raster cell in metres
        #[arg(long, default_value_t = 20.0)]
        cell: f64,
        /// write one CSV row per tile of the country
        #[arg(long)]
        csv: Option<String>,
        #[arg(long, default_value_t = 12)]
        jobs: usize,
    },
    /// sectors per COUNTRY_ID and block type group, reached from the 0x0A country records (no Python reference)
    #[command(name = "country-space")]
    CountrySpace {
        iso: String,
        /// also write one CSV row per country and group to this path
        #[arg(long)]
        csv: Option<String>,
        #[arg(long, default_value_t = 8)]
        jobs: usize,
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

/// Run a check with its `--expect-fail` arguments parsed; a malformed one is a usage error.
fn with_expected(args: &[String], f: impl FnOnce(expect::Counts) -> i32) -> i32 {
    match expect::parse(args) {
        Ok(v) => f(v),
        Err(e) => {
            eprintln!("{e}");
            2
        }
    }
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
        Cmd::OracleScaleLayers { iso, cf, types, subrel, candidate: _, legacy_eu, examples, jobs: _, expect_fail } => {
            let parsed = oracle_type00::parse_cfs(&cf).and_then(|c| oracle_scale::parse_types(&types).map(|t| (c, t)));
            let (cfs, types) = match parsed {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("{e}");
                    return 2;
                }
            };
            let isos = if iso.is_empty() { oracle_scale::DISCS.iter().map(|s| s.to_string()).collect() } else { iso };
            with_expected(&expect_fail, |expect| oracle_scale::run(&oracle_scale::Opts { isos, cfs, types, subrel, legacy: legacy_eu, examples, expect }))
        }
        Cmd::TmcLocations { path, sector_size, s12, stride, expect_fail } => {
            if sector_size.is_some_and(|s| s != 512) || stride == 0 {
                eprintln!("tmc-locations reads 512-byte-sector DVD images and needs --stride >= 1");
                return 2;
            }
            with_expected(&expect_fail, |expect| tmcloc::run(&tmcloc::Opts { path, s12, stride, expect }))
        }
        Cmd::Tile00Relayout { iso, n, coarse, sector, index } => {
            if coarse > 0 || index.is_some() {
                eprintln!("--coarse and --index are not ported; use tools/verify/check_tile00_relayout.py for them");
                return 2;
            }
            let sectors: Result<Vec<u32>, _> = sector.iter().map(|s| u32::from_str_radix(s.trim_start_matches("0x"), 16)).collect();
            match sectors {
                Ok(sectors) => relayout::run(&relayout::Opts { iso, n, sectors }),
                Err(_) => {
                    eprintln!("bad --sector value");
                    2
                }
            }
        }
        Cmd::Road0eLinks { iso, stride } => road0e::run(&iso, stride),
        Cmd::CountryS2 { iso, vs } => country_s2::run(&iso, vs.as_deref()),
        Cmd::Editions { a, b } => editions::run(&a, &b),
        Cmd::WriteImage { iso, out, mode, jobs } => writer::run(&iso, &out, if mode == "copy" { writer::Mode::Copy } else { writer::Mode::Recode }, jobs),
        Cmd::BlockRefs { iso, types, cf, sample, jobs, expect } => blockrefs::run(
            &iso,
            &types.split(',').map(|t| u16::from_str_radix(t, 16).expect("hex block type")).collect::<Vec<_>>(),
            &cf.split(',').map(|t| t.parse().expect("compression flag")).collect::<Vec<_>>(),
            sample,
            jobs,
            &expect
                .split(',')
                .filter(|e| !e.is_empty())
                .map(|e| {
                    let (t, v) = e.split_once(':').expect("type:yes|no");
                    (u16::from_str_radix(t, 16).expect("hex block type"), v == "yes")
                })
                .collect::<Vec<_>>(),
        ),
        Cmd::Closure { iso, keep, list, require, jobs } => closure::run(
            &iso,
            &keep.split(',').map(|k| k.trim().to_string()).collect::<Vec<_>>(),
            jobs,
            list.as_deref(),
            &require
                .split(',')
                .filter(|e| !e.is_empty())
                .map(|e| {
                    let (a, b) = e.split_once(':').expect("source:target");
                    (u16::from_str_radix(a, 16).expect("hex type"), u16::from_str_radix(b, 16).expect("hex type"))
                })
                .collect::<Vec<_>>(),
        ),
        Cmd::Repack { iso, types, jobs } => repack::run(&iso, &types.split(',').map(|t| u16::from_str_radix(t, 16).expect("hex block type")).collect::<Vec<_>>(), jobs),
        Cmd::SpatialIndex { iso, expect_fail } => with_expected(&expect_fail, |expect| spatial::run(&iso, &expect)),
        Cmd::PoiPatch { iso, expect } => poipatch::run(&iso, expect.map(|e| e == "patched")),
        Cmd::Xref { iso, ids, dump } => xref::run(&iso, &ids, dump),
        Cmd::Lint { iso, no_spatial, selftest, baseline, pointers } => lint::run(&iso, !no_spatial, selftest, baseline.as_deref(), pointers),
        Cmd::OsmStats { pbf, cache, jobs } => osmdelta::run_stats(&pbf, cache.as_deref(), jobs),
        Cmd::OsmDelta { iso, pbf, cache, keep, cell, csv, jobs } => osmdelta::run_delta(&iso, &pbf, cache.as_deref(), &keep, cell, csv.as_deref(), jobs),
        Cmd::CountrySpace { iso, csv, jobs } => countryspace::run(&iso, csv.as_deref(), jobs),
        Cmd::HouseNumbers { iso, links, seed } => house::run(&iso, links, seed),
    })
    .unwrap_or_else(|_| {
        println!("FAIL check crashed (malformed block or out-of-range read, see the panic message above)");
        1
    });
    std::process::exit(code);
}
