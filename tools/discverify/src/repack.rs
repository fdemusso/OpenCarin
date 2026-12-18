//! `discverify repack`: can the blocks of the big types be written again from their decoded content?
//! For every block of the chosen types: CF=0 is copied, CF=2 is deflated again (zlib level 9, header byte +7 = size in
//! sectors) and compared with the disc, CF=1 type 0x00 goes through `encode_type00`. A block must fit the sectors its
//! BLOCK_ID names (the DVD has no free room) and, for CF=1, decode back to the same payload. Mirrors `pack` of
//! `carin/parser/volume_edit.py`, over the whole disc instead of a sample.
use crate::cf1;
use crate::disc::{be16, be32, inflate, quietly, Disc};
use crate::enc00::encode_type00;
use crate::tmcgeom::{calibrate, layout_table};
use flate2::write::ZlibEncoder;
use flate2::Compression;
use std::collections::BTreeMap;
use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

const SECTOR: usize = 512;

#[derive(Default, Clone)]
struct Tally {
    n: usize,
    identical: usize,
    equivalent: usize,
    no_fit: usize,
    differs: usize,
    error: usize,
    /// CF=1 blocks of a type without an encoder here: they would be copied as they are
    copied: usize,
    /// highest encoded size / extent seen (CF=1 only)
    worst: f64,
    examples: Vec<String>,
}

enum Outcome {
    Identical,
    Equivalent(f64),
    NoFit(String),
    Differs(String),
    Error(String),
    Copied,
}

/// Raw bytes of a CF=2 block for `payload` (header included), padded by the caller.
pub fn pack_zlib(payload: &[u8]) -> Vec<u8> {
    let mut e = ZlibEncoder::new(Vec::new(), Compression::new(9));
    e.write_all(&payload[8..]).expect("deflate");
    let mut out = payload[..7].to_vec();
    out.push((payload.len() / SECTOR) as u8);
    out.extend(e.finish().expect("deflate"));
    out
}

fn one(disc: &Disc, v: usize, len: usize, btype: u16, cf: u8, table: &std::collections::HashMap<u16, u16>, dbrel: u16, subrel: u16) -> Outcome {
    let raw = disc.raw(v, len);
    let room = len * SECTOR;
    match cf {
        0 => Outcome::Identical,
        2 => {
            let mut body = Vec::new();
            if !inflate(raw, &mut body) {
                return Outcome::Error("zlib error".into());
            }
            let mut payload = raw[..8].to_vec();
            payload.extend(body);
            if payload.len() % SECTOR != 0 {
                return Outcome::Error(format!("decoded length {} is not whole sectors", payload.len()));
            }
            let mut again = pack_zlib(&payload);
            if again.len() > room {
                return Outcome::NoFit(format!("{} bytes in {room}", again.len()));
            }
            again.resize(room, 0);
            if again == raw {
                Outcome::Identical
            } else {
                Outcome::Differs(format!("{} bytes differ", again.iter().zip(raw).filter(|(a, b)| a != b).count()))
            }
        }
        c if c & 1 == 1 && btype == 0x00 => {
            let decoded = match quietly(|| cf1::decode_block(raw, table, dbrel, subrel)) {
                Ok(d) => d,
                Err(()) => return Outcome::Error("decoder error".into()),
            };
            let enc = match quietly(|| encode_type00(&decoded, table, dbrel, subrel)) {
                Ok(e) => e,
                Err(()) => return Outcome::Error("encoder error".into()),
            };
            if enc.len() > room {
                return Outcome::NoFit(format!("{} bytes in {room}", enc.len()));
            }
            let back = quietly(|| cf1::decode_block(&enc, table, dbrel, subrel));
            match back {
                Ok(b) if b.get(4..) == decoded.get(4..) => {
                    let mut padded = enc.clone();
                    padded.resize(room, 0);
                    if padded == raw {
                        Outcome::Identical
                    } else {
                        Outcome::Equivalent(enc.len() as f64 / room as f64)
                    }
                }
                Ok(_) => Outcome::Differs("decodes to another payload".into()),
                Err(()) => Outcome::Error("re-encoded block does not decode".into()),
            }
        }
        c if c & 1 == 1 => Outcome::Copied,
        _ => Outcome::Error(format!("unknown CF={cf} on type {btype:#04x}")),
    }
}

pub fn run(path: &str, types: &[u16], jobs: usize) -> i32 {
    let disc = match Disc::open(path) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{e}");
            return 2;
        }
    };
    let (table, dbrel) = layout_table(&disc);
    let subrel = calibrate(&disc, &table, dbrel, be16(disc.raw(0, 2), 0x22));
    let mut todo: Vec<(usize, usize, u16, u8)> = Vec::new();
    disc.walk_strict(|v, h| {
        if types.contains(&h.btype) {
            todo.push((v, (h.bid & 0xFF) as usize, h.btype, h.cf));
        }
    });
    println!("INFO {} blocks of types {:x?}, subrel {subrel}, DB-REL {dbrel}, {jobs} threads", todo.len(), types);
    let next = AtomicUsize::new(0);
    let tallies: Mutex<BTreeMap<(u16, u8), Tally>> = Mutex::new(BTreeMap::new());
    std::thread::scope(|s| {
        for _ in 0..jobs {
            s.spawn(|| {
                let mut local: BTreeMap<(u16, u8), Tally> = BTreeMap::new();
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(&(v, len, t, cf)) = todo.get(i) else { break };
                    let tl = local.entry((t, cf)).or_default();
                    tl.n += 1;
                    let note = |tl: &mut Tally, m: String| {
                        if tl.examples.len() < 5 {
                            tl.examples.push(format!("sector {v:#x} ({len} sectors): {m}"));
                        }
                    };
                    match one(&disc, v, len, t, cf, &table, dbrel, subrel) {
                        Outcome::Identical => tl.identical += 1,
                        Outcome::Copied => tl.copied += 1,
                        Outcome::Equivalent(r) => {
                            tl.equivalent += 1;
                            tl.worst = tl.worst.max(r);
                        }
                        Outcome::NoFit(m) => {
                            tl.no_fit += 1;
                            note(tl, m);
                        }
                        Outcome::Differs(m) => {
                            tl.differs += 1;
                            note(tl, m);
                        }
                        Outcome::Error(m) => {
                            tl.error += 1;
                            note(tl, m);
                        }
                    }
                }
                let mut g = tallies.lock().unwrap();
                for (k, l) in local {
                    let t = g.entry(k).or_default();
                    t.n += l.n;
                    t.identical += l.identical;
                    t.equivalent += l.equivalent;
                    t.no_fit += l.no_fit;
                    t.differs += l.differs;
                    t.error += l.error;
                    t.copied += l.copied;
                    t.worst = t.worst.max(l.worst);
                    t.examples.extend(l.examples);
                }
            });
        }
    });
    let mut bad = 0;
    for ((t, cf), l) in tallies.lock().unwrap().iter() {
        println!(
            "INFO type {t:#04x} CF={cf}: {} blocks, {} bit-identical, {} equivalent (worst fill {:.4}), {} copied as they are, {} do not fit, {} differ, {} errors",
            l.n, l.identical, l.equivalent, l.worst, l.copied, l.no_fit, l.differs, l.error
        );
        for e in l.examples.iter().take(5) {
            println!("INFO   {e}");
        }
        bad += l.no_fit + l.differs + l.error;
    }
    println!("{} {bad} blocks not reproduced (blocks of a CF=1 type without encoder are not counted: they are copied)", if bad == 0 { "PASS" } else { "FAIL" });
    if bad == 0 {
        0
    } else {
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zlib_pack_keeps_the_header_and_round_trips() {
        let mut payload = vec![0u8; 1024];
        payload[..8].copy_from_slice(&[1, 2, 3, 4, 0, 4, 2, 9]);
        let raw = pack_zlib(&payload);
        assert_eq!(&raw[..7], &payload[..7]);
        assert_eq!(raw[7], 2);
        let mut body = Vec::new();
        assert!(inflate(&raw, &mut body));
        assert_eq!(body, &payload[8..]);
        assert_eq!(be32(&raw, 0), 0x01020304);
    }
}
