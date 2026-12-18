//! `discverify xref <iso> <BLOCK_ID>...`: every place of the disc that holds a BLOCK_ID as a big-endian u32
//! (decoded blocks, any alignment), and `--dump <BLOCK_ID>` for the decoded bytes of one block. Read only.
use crate::disc::{be32, quietly, Disc};
use crate::layout::walk_chain;
use crate::tmcgeom::{calibrate, layout_table, tile_data};
use std::collections::HashMap;

pub fn run(path: &str, ids: &[String], dump: bool) -> i32 {
    let disc = match Disc::open(path) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{e}");
            return 2;
        }
    };
    let want: Vec<u32> = ids.iter().map(|s| u32::from_str_radix(s.trim_start_matches("0x"), 16).expect("hex BLOCK_ID")).collect();
    let mut blocks = HashMap::new();
    for idx in 0..2 {
        let f = &disc.files[idx];
        walk_chain(disc.img.read(f, 0, f.size as usize), idx, &mut blocks);
    }
    let (table, dbrel) = layout_table(&disc);
    let subrel = calibrate(&disc, &table, dbrel, crate::disc::be16(disc.raw(0, 2), 0x22));
    if dump {
        for &b in &want {
            let raw_type = blocks[&(b >> 8)].1;
            let d = if raw_type == 0x12 || raw_type == 0x13 {
                Ok(Some(disc.raw((b >> 8) as usize, 2).to_vec()))
            } else {
                quietly(|| tile_data(&disc, b >> 8, &table, dbrel, subrel).1)
            };
            match d {
                Ok(Some(d)) => {
                    println!("block {b:#x} type {:#04x}: {} decoded bytes", blocks[&(b >> 8)].1, d.len());
                    for (i, ch) in d.chunks(16).enumerate().take(64) {
                        println!("{:05x}  {}", i * 16, ch.iter().map(|x| format!("{x:02x}")).collect::<Vec<_>>().join(" "));
                    }
                }
                _ => println!("block {b:#x}: not decodable"),
            }
        }
        return 0;
    }
    let mut secs: Vec<u32> = blocks.keys().copied().collect();
    secs.sort_unstable();
    let mut hits = vec![0usize; want.len()];
    for s in secs {
        let t = blocks[&s].1;
        if matches!(t, 0x14 | 0x15 | 0x16 | 0x1C | 0x1D | 0x1E) {
            continue;
        }
        let dec = if t == 0x12 || t == 0x13 { Ok(Some(disc.raw(s as usize, 2).to_vec())) } else { quietly(|| tile_data(&disc, s, &table, dbrel, subrel).1) };
        if let Ok(Some(d)) = dec {
            for o in 0..d.len().saturating_sub(3) {
                let v = be32(&d, o);
                if let Some(k) = want.iter().position(|&w| w == v) {
                    hits[k] += 1;
                    if hits[k] <= 12 {
                        println!("{:#x} found in block {:#x} type {t:#04x} at +{o:#x}", want[k], (s << 8) | blocks[&s].0 as u32);
                    }
                }
            }
        }
    }
    for (k, w) in want.iter().enumerate() {
        println!("{w:#x}: {} place(s)", hits[k]);
    }
    0
}
