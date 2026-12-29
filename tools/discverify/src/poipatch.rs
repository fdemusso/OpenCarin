//! `discverify poi-patch <iso>`: was the 0x06 POI layer of an image changed after the disc was mastered? (read only, no Python reference)
//!
//! A disc as mastered names one 0x06 grid twice: BLOCK_MAP in the superblock (index field of the 0x06 entry) and layer record 1 of
//! the 0x07 directory. On the image `HIGH_2019_13092018_POI_20210715.iso` (CD-ID 21735) the two differ: a second set of 0x08, 0x09
//! and 0x06 blocks follows the last block of the original (a 0x19 block), the 0x07 record points at it, and it holds the records of
//! the first set plus new ones. This command prints those signs for any DVD and compares the two layers record by record.
use crate::disc::{be16, be32, bei32, Disc, Report};
use crate::profile;
use std::collections::{BTreeMap, BTreeSet, HashMap};

const LAYER_1: usize = 0x14 + 28;
const REC: usize = 28;

/// One 0x06 record without its position fields: absolute X, Y and the 28 bytes with LOCAL_X, LOCAL_Y and the u32 at +0x0C cleared.
/// The u32 at +0x0C is left out because the added layer rewrites it on part of the records; it is counted apart.
type Key = (i64, i64, [u8; REC]);

/// The 0x06 blocks a grid reaches: the run of 0x08 blocks from `first`, its 0x09 nodes, their tiles. None if `first` is no 0x08 block.
fn layer(disc: &Disc, types: &HashMap<u32, u16>, first: u32, root: i64) -> Option<(usize, usize, BTreeSet<u32>)> {
    if types.get(&first) != Some(&0x08) {
        return None;
    }
    let (mut cur, mut entries, mut run) = (first, Vec::new(), 0usize);
    let side = be32(&disc.decode(first).2?, 0x0C) as i64;
    let n = (root / side) as usize;
    while entries.len() < n * n && types.get(&cur) == Some(&0x08) {
        let d = disc.decode(cur).2?;
        let (off, cnt) = (be16(&d, 8) as usize, be16(&d, 10) as usize);
        entries.extend((0..cnt).map(|i| be32(&d, off + 4 * i)));
        run += 1;
        let next = (cur >> 8) + (cur & 0xFF);
        cur = be32(disc.raw(next as usize, 1), 0);
    }
    let nodes: BTreeSet<u32> = entries.into_iter().filter(|e| *e != 0).collect();
    let mut tiles = BTreeSet::new();
    for e in &nodes {
        let d = disc.decode(*e).2?;
        let (off, cnt) = (be16(&d, 12) as usize, be16(&d, 14) as usize);
        tiles.extend((0..cnt).map(|i| be32(&d, off + 4 * i)));
    }
    Some((run, nodes.len(), tiles))
}

/// Records of one 0x06 block as (key, u32 at +0x0C).
pub fn records(d: &[u8]) -> Vec<(Key, u32)> {
    let (off, cnt) = (be16(d, 8) as usize, be16(d, 10) as usize);
    let (x0, y0) = (bei32(d, 0x10) as i64, bei32(d, 0x14) as i64);
    (0..cnt)
        .map(|i| {
            let o = off + REC * i;
            let mut r: [u8; REC] = d[o..o + REC].try_into().unwrap();
            let (x, y) = (x0 + be16(d, o + 6) as i64 * 64, y0 + be16(d, o + 8) as i64 * 64);
            r[6..10].fill(0);
            r[12..16].fill(0);
            ((x, y, r), be32(d, o + 12))
        })
        .collect()
}

fn all_records(disc: &Disc, tiles: &BTreeSet<u32>) -> Vec<(Key, u32)> {
    let mut v: Vec<(Key, u32)> = tiles.iter().flat_map(|t| records(&disc.decode(*t).2.expect("0x06 block is CF 0 or 2"))).collect();
    v.sort_unstable();
    v
}

/// Multiset difference of two sorted record lists on the key: (only in a, only in b, in both with another u32 at +0x0C).
pub fn compare(a: &[(Key, u32)], b: &[(Key, u32)]) -> (Vec<Key>, Vec<Key>, usize) {
    let (mut only_a, mut only_b, mut changed) = (Vec::new(), Vec::new(), 0);
    let (mut i, mut j) = (0, 0);
    while i < a.len() || j < b.len() {
        if j == b.len() || (i < a.len() && a[i].0 < b[j].0) {
            only_a.push(a[i].0);
            i += 1;
        } else if i == a.len() || b[j].0 < a[i].0 {
            only_b.push(b[j].0);
            j += 1;
        } else {
            changed += (a[i].1 != b[j].1) as usize;
            i += 1;
            j += 1;
        }
    }
    (only_a, only_b, changed)
}

fn text(b: &[u8]) -> String {
    b.iter().take_while(|c| **c != 0).map(|&c| if (0x20..0x7F).contains(&c) { c as char } else { '.' }).collect::<String>().trim_end().to_string()
}

fn by_type(m: &BTreeMap<u16, u32>) -> String {
    m.iter().map(|(t, n)| format!("{t:#04x}: {n}")).collect::<Vec<_>>().join(", ")
}

/// `expect`: Some(true) = the image must be patched, Some(false) = it must not be.
pub fn run(path: &str, expect: Option<bool>) -> i32 {
    let disc = match Disc::open(path) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{e}");
            return 2;
        }
    };
    let mut r = Report::default();
    let cd = profile::cd_id(&disc);
    println!("INFO CD-ID from /ABSTRACT: {}", cd.as_deref().unwrap_or("?"));

    // ---- the volume descriptor
    let pvd = &disc.img.bytes()[16 * 2048..17 * 2048];
    let ultraiso = pvd.windows(8).any(|w| w == b"ULTRAISO");
    println!("INFO volume descriptor: system id {:?}, publisher {:?}, preparer {:?}, created {:?}", text(&pvd[8..40]), text(&pvd[318..446]), text(&pvd[446..574]), text(&pvd[813..829]));
    println!("INFO volume descriptor application area starts with {:?}; it {} \"ULTRAISO\"", text(&pvd[883..915]), if ultraiso { "holds" } else { "does not hold" });

    // ---- what follows the last 0x19 block
    let mut types: HashMap<u32, u16> = HashMap::new();
    let mut order: Vec<(u32, u16)> = Vec::new();
    let mut packed: BTreeSet<u32> = BTreeSet::new();
    disc.walk_loose(|_, h| {
        types.insert(h.bid, h.btype);
        order.push((h.bid, h.btype));
        if h.cf != 0 {
            packed.insert(h.bid);
        }
    });
    let last19 = order.iter().rposition(|b| b.1 == 0x19).map_or(order.len(), |i| i + 1);
    let mut tail: BTreeMap<u16, u32> = BTreeMap::new();
    let mut tail_sectors = 0;
    for (bid, t) in &order[last19..] {
        *tail.entry(*t).or_default() += 1;
        tail_sectors += bid & 0xFF;
    }
    println!(
        "INFO last 0x19 block: {:#x} (sector {}); after it {} blocks, {tail_sectors} sectors {{{}}}, {} of them compressed",
        order.get(last19.wrapping_sub(1)).map_or(0, |b| b.0),
        order.get(last19.wrapping_sub(1)).map_or(0, |b| b.0 >> 8),
        order.len() - last19,
        by_type(&tail),
        order[last19..].iter().filter(|b| packed.contains(&b.0)).count()
    );

    // ---- the two pointers to the 0x06 layer
    let sb = disc.raw(0, 2);
    let (mo, mc) = (be16(sb, 0x4C) as usize, be16(sb, 0x4E) as usize);
    let Some(o6) = (0..mc).map(|i| mo + 16 * i).find(|o| be16(sb, *o) == 0x06) else {
        r.ok("", false, "BLOCK_MAP has an entry for type 0x06");
        return r.summary();
    };
    let mapped = be32(sb, o6 + 4);
    let d07 = disc.decode(be32(sb, be16(sb, 8) as usize)).2.expect("0x07 block is CF 0 or 2");
    let named = be32(&d07, LAYER_1);
    let root = bei32(&d07, LAYER_1 + 12) as i64 - bei32(&d07, LAYER_1 + 4) as i64;
    println!("INFO 0x06 grid: BLOCK_MAP index {mapped:#010x}, 0x07 layer record 1 {named:#010x}");
    println!("INFO BLOCK_MAP 0x06 first {:#010x} last {:#010x}; last 0x06 block on the disc {:#010x}", be32(sb, o6 + 8), be32(sb, o6 + 12), order.iter().rev().find(|b| b.1 == 0x06).map_or(0, |b| b.0));
    let (Some(old), Some(new)) = (layer(&disc, &types, mapped, root), layer(&disc, &types, named, root)) else {
        r.ok("", false, "both pointers to the 0x06 layer name a 0x08 block");
        return r.summary();
    };
    for (what, l) in [("BLOCK_MAP", &old), ("0x07", &new)] {
        println!("INFO layer named by {what}: {} 0x08 blocks, {} 0x09 blocks, {} 0x06 blocks", l.0, l.1, l.2.len());
    }

    // ---- the records of the two layers
    let (ra, rb) = (all_records(&disc, &old.2), all_records(&disc, &new.2));
    let (lost, added, changed) = compare(&ra, &rb);
    println!("INFO records: {} in the layer named by BLOCK_MAP, {} in the layer named by 0x07", ra.len(), rb.len());
    println!("INFO records only in the BLOCK_MAP layer {}, only in the 0x07 layer {}; in both with another u32 at +0x0C {changed}", lost.len(), added.len());
    let mut cats: BTreeMap<u16, u32> = BTreeMap::new();
    for k in &added {
        *cats.entry(be16(&k.2, 10)).or_default() += 1;
    }
    let bare = added.iter().filter(|k| be32(&k.2, 0) == 0 && be32(&k.2, 16) == 0).count();
    println!("INFO added records by category {cats:?}; {bare} of {} have link 0 and POI_ID 0", added.len());
    if !added.is_empty() {
        let deg = |v: i64| v as f64 * 360.0 / 2e9;
        let (xs, ys) = (added.iter().map(|k| k.0), added.iter().map(|k| k.1));
        println!(
            "INFO added records lie in {:.2}..{:.2} E, {:.2}..{:.2} N",
            deg(xs.clone().min().unwrap()) - 30.0,
            deg(xs.max().unwrap()) - 30.0,
            deg(ys.clone().min().unwrap()),
            deg(ys.max().unwrap())
        );
    }

    // ---- verdict: three signs that do not depend on the authoring program
    let signs = [
        ("0x06 blocks follow the last 0x19 block", tail.contains_key(&0x06)),
        ("the 0x07 directory names another 0x06 grid than BLOCK_MAP", mapped != named),
        ("the 0x07 layer holds every record of the BLOCK_MAP layer and more", lost.is_empty() && !added.is_empty()),
    ];
    for (s, yes) in signs {
        println!("SIGN {} {s}", if yes { "yes" } else { "no " });
    }
    println!("SIGN {} the volume descriptor names UltraISO (not needed for the verdict)", if ultraiso { "yes" } else { "no " });
    let n = signs.iter().filter(|s| s.1).count();
    println!("INFO verdict: {}", match n { 3 => "the POI layer was added after mastering", 0 => "no sign of an added POI layer", _ => "mixed, look at the lines above" });
    if let Some(want) = expect {
        r.ok("", n == if want { 3 } else { 0 }, format!("expected {}: {n} of 3 signs", if want { "all three signs of an added POI layer" } else { "none of the three signs" }));
    }
    if let Some(p) = cd.as_deref().and_then(profile::patch_for) {
        r.ok("P", ultraiso == p.ultraiso, format!("the volume descriptor {} UltraISO", if p.ultraiso { "names" } else { "does not name" }));
        let want: BTreeMap<u16, u32> = p.tail.iter().copied().collect();
        r.ok("P", tail == want && tail_sectors == p.tail_sectors, format!("blocks after the last 0x19 block: {{{}}}, {} sectors", by_type(&want), p.tail_sectors));
        r.ok("P", ra.len() == p.mapped_records && lost.is_empty(), format!("{} records in the layer BLOCK_MAP names, all of them also in the layer 0x07 names", p.mapped_records));
        r.ok("P", added.len() == p.added_records && bare == added.len(), format!("{} added records, all with link 0 and POI_ID 0", p.added_records));
    } else {
        println!("INFO no expected values in src/profile.rs for this CD-ID: nothing above is asserted{}", if expect.is_some() { " except the signs" } else { "" });
    }
    r.summary()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(recs: &[(u32, u16, u16, u16, u32)]) -> Vec<u8> {
        let mut d = vec![0u8; 0x20];
        d[8..10].copy_from_slice(&0x20u16.to_be_bytes());
        d[10..12].copy_from_slice(&(recs.len() as u16).to_be_bytes());
        d[0x10..0x14].copy_from_slice(&1000i32.to_be_bytes());
        d[0x14..0x18].copy_from_slice(&2000i32.to_be_bytes());
        for (link, x, y, cat, c) in recs {
            let mut r = [0u8; REC];
            r[0..4].copy_from_slice(&link.to_be_bytes());
            r[6..8].copy_from_slice(&x.to_be_bytes());
            r[8..10].copy_from_slice(&y.to_be_bytes());
            r[10..12].copy_from_slice(&cat.to_be_bytes());
            r[12..16].copy_from_slice(&c.to_be_bytes());
            d.extend(r);
        }
        d
    }

    #[test]
    fn position_is_absolute_and_0x0c_is_kept_apart() {
        let v = records(&block(&[(7, 2, 3, 48, 9)]));
        assert_eq!((v[0].0 .0, v[0].0 .1, v[0].1), (1128, 2192, 9));
        assert_eq!(be32(&v[0].0 .2, 12), 0);
        assert_eq!(be16(&v[0].0 .2, 10), 48);
    }

    #[test]
    fn compare_counts_copies_changes_and_additions() {
        let mut a = records(&block(&[(7, 1, 1, 48, 9), (7, 1, 1, 48, 9), (8, 2, 2, 48, 1)]));
        let mut b = records(&block(&[(7, 1, 1, 48, 9), (8, 2, 2, 48, 5), (0, 3, 3, 28, 0)]));
        a.sort_unstable();
        b.sort_unstable();
        let (lost, added, changed) = compare(&a, &b);
        assert_eq!((lost.len(), added.len(), changed), (1, 1, 1)); // one of the two equal records is missing in b
        assert_eq!(be16(&added[0].2, 10), 28);
    }
}
