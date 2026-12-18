//! `discverify write-image`: write a whole disc image again, block by block, from the model "ISO bytes outside the
//! database + the blocks of DB_0 + the blocks of DB_1". This is the base of the writer (design: `docs/carindb/11-writer-design.md`).
//!
//! Two modes, both must give the input back byte for byte:
//! - `copy`: every block is emitted as it is (tests the framing: ISO prefix, gaps between the files, tail, chain order);
//! - `recode`: CF=2 blocks are inflated and deflated again with `repack::pack_zlib` (zlib level 9), CF=0 and CF=1 are
//!   copied. This is the path a changed block will take, so it must reproduce the disc (CODEC-0026).
//! Every output byte is compared with the input as it is written; a block that differs is listed with its type and flag.
//! Output `-` writes nothing (hashes and comparison only, for the registry). The output is never written inside `dataset/` and never over the input.
use crate::disc::{inflate, Disc, Hdr, SECTOR};
use crate::layout::{walk_chain, Info};
use crate::repack::pack_zlib;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Copy,
    Recode,
}

/// Bytes of one block as the writer emits it (`None`: exactly the input bytes).
fn emit(raw: &[u8], len: usize, mode: Mode) -> Result<Option<Vec<u8>>, String> {
    if mode == Mode::Copy || Hdr::parse(raw).cf != 2 {
        return Ok(None);
    }
    let mut body = Vec::new();
    if !inflate(raw, &mut body) {
        return Err("zlib error".into());
    }
    let mut payload = raw[..8].to_vec();
    payload.extend(body);
    if payload.len() % SECTOR != 0 {
        return Err(format!("decoded length {} is not whole sectors", payload.len()));
    }
    let mut again = pack_zlib(&payload);
    let room = len * SECTOR;
    if again.len() > room {
        return Err(format!("{} bytes do not fit {room}", again.len()));
    }
    again.resize(room, 0);
    Ok(Some(again))
}

#[derive(Default)]
struct Tally {
    blocks: u64,
    differing: BTreeMap<(u16, u8), u64>,
    examples: Vec<String>,
    bytes_differ: u64,
    errors: u64,
}

struct Out<W: Write> {
    w: W,
    sha: Sha256,
    written: u64,
}

impl<W: Write> Out<W> {
    fn put(&mut self, b: &[u8]) -> std::io::Result<()> {
        self.sha.update(b);
        self.written += b.len() as u64;
        self.w.write_all(b)
    }
}

fn dataset_guard(input: &str, out: &str) -> Result<(), String> {
    let o = Path::new(out);
    if o.exists() {
        let (a, b) = (std::fs::canonicalize(input).map_err(|e| e.to_string())?, std::fs::canonicalize(o).map_err(|e| e.to_string())?);
        if a == b {
            return Err("the output is the input".into());
        }
    }
    let parent = o.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let parent = std::fs::canonicalize(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    if parent.components().any(|c| c.as_os_str().eq_ignore_ascii_case("dataset")) {
        return Err("refusing to write inside a dataset folder".into());
    }
    Ok(())
}

pub fn run(input: &str, out: &str, mode: Mode, jobs: usize) -> i32 {
    let discard = out == "-";
    if let Err(e) = if discard { Ok(()) } else { dataset_guard(input, out) } {
        eprintln!("{e}");
        return 2;
    }
    let disc = match Disc::open(input) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{e}");
            return 2;
        }
    };
    // block lists, in chain order, per file
    let mut lists: Vec<Vec<(u32, u8)>> = Vec::new();
    for idx in 0..2 {
        let f = &disc.files[idx];
        let data = disc.img.read(f, 0, f.size as usize);
        let mut blocks: HashMap<u32, Info> = HashMap::new();
        let ch = walk_chain(data, idx, &mut blocks);
        if ch.error.is_some() || ch.end != f.size as usize / SECTOR || f.size as usize % SECTOR != 0 {
            eprintln!("{}: the block chain does not cover the file; run `lint` first", f.path);
            return 2;
        }
        let mut l: Vec<(u32, u8)> = blocks.iter().map(|(v, b)| (*v, b.0)).collect();
        l.sort_unstable();
        lists.push(l);
    }
    let mut extents = [(disc.files[0].lba as usize * 2048, disc.files[0].size as usize, 0usize), (disc.files[1].lba as usize * 2048, disc.files[1].size as usize, 1)];
    extents.sort();
    let img = disc.img.bytes();
    let sink: Box<dyn Write> = if discard {
        Box::new(std::io::sink())
    } else {
        match File::create(out) {
            Ok(f) => Box::new(BufWriter::with_capacity(8 << 20, f)),
            Err(e) => {
                eprintln!("{out}: {e}");
                return 2;
            }
        }
    };
    let mut o = Out { w: sink, sha: Sha256::new(), written: 0 };
    let mut tally = Tally::default();
    let mut pos = 0usize;
    let gap = |o: &mut Out<Box<dyn Write>>, from: usize, to: usize| o.put(&img[from..to]).expect("write");
    for &(start, size, idx) in &extents {
        if start < pos {
            eprintln!("the database files overlap in the ISO");
            return 2;
        }
        gap(&mut o, pos, start);
        let list = &lists[idx];
        for batch in list.chunks(4096) {
            let jobs = jobs.max(1);
            let part = batch.len().div_ceil(jobs);
            let results: Vec<Vec<Result<Option<Vec<u8>>, String>>> = std::thread::scope(|s| {
                let hs: Vec<_> = batch
                    .chunks(part)
                    .map(|c| {
                        let disc = &disc;
                        s.spawn(move || c.iter().map(|&(v, len)| emit(disc.raw(v as usize, len as usize), len as usize, mode)).collect::<Vec<_>>())
                    })
                    .collect();
                hs.into_iter().map(|h| h.join().expect("worker")).collect()
            });
            for (&(v, len), r) in batch.iter().zip(results.into_iter().flatten()) {
                let raw = disc.raw(v as usize, len as usize);
                tally.blocks += 1;
                match r {
                    Ok(None) => o.put(raw).expect("write"),
                    Ok(Some(b)) => {
                        if b != raw {
                            let h = Hdr::parse(raw);
                            *tally.differing.entry((h.btype, h.cf)).or_default() += 1;
                            tally.bytes_differ += b.iter().zip(raw).filter(|(x, y)| x != y).count() as u64;
                            if tally.examples.len() < 5 {
                                tally.examples.push(format!("sector {v:#x} ({len} sectors, type {:#04x}, CF={})", h.btype, h.cf));
                            }
                        }
                        o.put(&b).expect("write");
                    }
                    Err(e) => {
                        tally.errors += 1;
                        if tally.examples.len() < 5 {
                            tally.examples.push(format!("sector {v:#x}: {e}"));
                        }
                        o.put(raw).expect("write");
                    }
                }
            }
        }
        pos = start + size;
    }
    gap(&mut o, pos, img.len());
    o.w.flush().expect("flush");
    let out_hash = format!("{:x}", o.sha.clone().finalize());
    let mut h = Sha256::new();
    h.update(img);
    let in_hash = format!("{:x}", h.finalize());
    println!("INFO mode {mode:?}: {} blocks, {} bytes written, input {} bytes", tally.blocks, o.written, img.len());
    println!("INFO input  sha256 {in_hash}");
    println!("INFO output sha256 {out_hash}");
    for ((t, cf), n) in &tally.differing {
        println!("INFO type {t:#04x} CF={cf}: {n} blocks differ from the input");
    }
    for e in &tally.examples {
        println!("INFO   {e}");
    }
    let same = in_hash == out_hash && o.written == img.len() as u64;
    println!(
        "{} {}",
        if same { "PASS" } else { "FAIL" },
        if same { "the written image is identical to the input".to_string() } else { format!("{} blocks differ ({} bytes), {} could not be emitted", tally.differing.values().sum::<u64>(), tally.bytes_differ, tally.errors) }
    );
    (!same) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(sector: u32, len: u8, cf: u8, body: &[u8]) -> Vec<u8> {
        let mut b = vec![0u8; len as usize * SECTOR];
        b[0..4].copy_from_slice(&((sector << 8) | len as u32).to_be_bytes());
        b[4..6].copy_from_slice(&0x0Eu16.to_be_bytes());
        b[6] = cf;
        b[7] = len;
        b[8..8 + body.len()].copy_from_slice(body);
        b
    }

    #[test]
    fn cf2_block_is_rebuilt_to_the_same_bytes() {
        let payload = block(9, 2, 2, &[7u8; 700]);
        let packed = pack_zlib(&payload);
        let mut raw = packed.clone();
        raw.resize(4 * SECTOR, 0);
        raw[0..4].copy_from_slice(&((9u32 << 8) | 4).to_be_bytes());
        // a stream written by pack_zlib comes back identical
        let again = emit(&raw, 4, Mode::Recode).unwrap().expect("CF=2 is re-encoded");
        assert_eq!(again, raw);
        // copy mode and the other flags are never touched
        assert!(emit(&raw, 4, Mode::Copy).unwrap().is_none());
        assert!(emit(&block(9, 1, 1, &[1, 2, 3]), 1, Mode::Recode).unwrap().is_none());
        assert!(emit(&block(9, 1, 0, &[1, 2, 3]), 1, Mode::Recode).unwrap().is_none());
    }

    #[test]
    fn a_broken_stream_is_an_error_not_a_silent_copy() {
        let mut raw = block(9, 1, 2, &[0x78, 0x9C, 1, 2, 3]);
        raw[8] = 0x78;
        assert!(emit(&raw, 1, Mode::Recode).is_err());
    }
}
