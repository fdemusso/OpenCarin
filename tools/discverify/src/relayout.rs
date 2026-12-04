//! `discverify tile00-relayout`: port of tools/verify/check_tile00_relayout.py. A decoded CF=1 type
//! 0x00 tile survives `Tile00::parse` -> `build` byte for byte, and tiles whose sections are forced
//! to move (empty room inserted in S4, S5, S7, or all three) have the same `graph()`, re-encode with
//! `encode_type00` and decode back to the same bytes. Tiles are sampled evenly over the size
//! distribution of the disc.
use crate::cf1;
use crate::disc::{be16, be32, inflate, Disc};
use crate::enc00::encode_type00;
use crate::tile00::Tile00;
use crate::tmcgeom::{calibrate, layout_table, tile_data};
use std::collections::{BTreeMap, HashMap};
use std::io::Write;

pub struct Opts {
    pub iso: String,
    pub n: usize,
    pub sectors: Vec<u32>,
}

/// Insertion-ordered counter, printed like a Python dict.
#[derive(Default)]
struct Counter {
    items: Vec<(String, usize)>,
}

impl Counter {
    fn add(&mut self, key: &str) {
        match self.items.iter_mut().find(|i| i.0 == key) {
            Some(i) => i.1 += 1,
            None => self.items.push((key.to_string(), 1)),
        }
    }
    fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
    fn repr(&self) -> String {
        if self.items.is_empty() {
            return "none".to_string();
        }
        format!("{{{}}}", self.items.iter().map(|(k, v)| format!("'{k}': {v}")).collect::<Vec<_>>().join(", "))
    }
}

/// Re-lay the tile with 6 extra zero bytes after section `sec`: everything behind it moves, no
/// record changes.
fn shifted(d: &[u8], table: &HashMap<u16, u16>, sec: usize) -> Vec<u8> {
    let mut t = Tile00::parse(d, table).expect("shifted: tile does not parse");
    t.gaps.entry(sec).or_default().extend_from_slice(&[0u8; 6]);
    t.build()
}

/// `re.match(r"node \((\d+), (\d+)\)", msg)`
fn node_xy(msg: &str) -> Option<(usize, usize)> {
    let rest = msg.strip_prefix("node (")?;
    let (a, rest) = rest.split_once(", ")?;
    let (b, _) = rest.split_once(')')?;
    if a.is_empty() || b.is_empty() || !a.bytes().all(|c| c.is_ascii_digit()) || !b.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    Some((a.parse().ok()?, b.parse().ok()?))
}

fn list_repr(v: &[String]) -> String {
    format!("[{}]", v.iter().map(|s| format!("'{s}'")).collect::<Vec<_>>().join(", "))
}

pub fn run(o: &Opts) -> i32 {
    let disc = match Disc::open(&o.iso) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("{e}");
            return 2;
        }
    };
    let (table, dbrel) = layout_table(&disc);
    let sb_subrel = be16(disc.raw(0, 2), 0x22);
    let subrel = calibrate(&disc, &table, dbrel, sb_subrel);
    let mut heads: Vec<(u32, u32)> = Vec::new();
    disc.walk_strict(|v, h| {
        if h.btype == 0 && h.cf & 1 == 1 {
            heads.push((v as u32, h.bid & 0xFF));
        }
    });
    heads.sort_by_key(|h| h.1); // stable, like sorted(key=h[1])
    let mut pick: Vec<(u32, u32)> = (0..o.n).map(|i| heads[((i * (heads.len() - 1)) as f64 / o.n.saturating_sub(1).max(1) as f64) as usize]).collect();
    pick.extend(o.sectors.iter().map(|&s| (s, 0)));

    let mut errors = Counter::default();
    let mut exceptions = Counter::default();
    let mut tiles_with_exceptions = 0;
    let mut ok = 0;
    for &(sector, _length) in &pick {
        let (_ty, data) = tile_data(&disc, sector, &table, dbrel, subrel);
        let d = data.unwrap_or_else(|| panic!("block {sector}: no decoder for this block"));
        let blk_len = be32(disc.raw(sector as usize, 1), 0) & 0xFF;
        let blk_cf = disc.raw(sector as usize, 1)[6];
        let t = match Tile00::parse(&d, &table) {
            Ok(t) => t,
            Err(e) => {
                errors.add(e.0.split(':').next().unwrap());
                println!("{sector:#x} ({blk_len} sectors): PARSE {}", e.0);
                continue;
            }
        };
        let built = t.build();
        let row = format!("{sector:#x} {:>3} sec {:>4} seg", blk_len, t.segs.len());
        if !t.check().is_empty() {
            tiles_with_exceptions += 1;
        }
        if built != d {
            let diff = built.iter().zip(&d).filter(|(a, b)| a != b).count();
            println!("{row} NULL RELAYOUT DIFFERS {diff} bytes");
            errors.add("null");
            continue;
        }
        let g0 = t.graph();
        let broken = t.check();
        let f = t.frame.expect("tile has no frame");
        let (w, h) = ((f.width >> 6) as usize, (f.height >> 6) as usize);
        for msg in &broken {
            // observations on untouched tiles, not failures
            match node_xy(msg) {
                Some((x, y)) if x == 0 || x == w || y == 0 || y == h => exceptions.add("node cycle at a tile-edge node"),
                Some(_) => exceptions.add("node cycle elsewhere"),
                None if msg.contains("no shared node") => exceptions.add("S10 entry whose target shares no node"),
                None => exceptions.add(&msg.split(':').next().unwrap().chars().take(40).collect::<String>()),
            }
        }
        let mut n = Tile00::parse(&d, &table).expect("second parse");
        n.normalize();
        if n.build() != d && broken.is_empty() {
            errors.add("normalize");
            println!("{row} normalize() does not reproduce a tile that follows the rules");
        }
        for (label, secs) in [("S3", &[3usize][..]), ("S4", &[4]), ("S7", &[7]), ("all", &[3, 4, 7])] {
            let mut grown = d.clone();
            for &sec in secs {
                grown = shifted(&grown, &table, sec);
            }
            let r = Tile00::parse(&grown, &table).expect("grown tile does not parse");
            let mut gr = r.graph();
            gr.gaps = g0.gaps.clone();
            if grown == d {
                errors.add(&format!("{label} no shift"));
            }
            if gr != g0 {
                errors.add(&format!("{label} graph"));
                let diff = g0.diff(&gr);
                println!("{row} {label} GRAPH DIFFERS {}", list_repr(&diff[..diff.len().min(5)]));
            }
            let back = if blk_cf & 1 == 1 {
                let enc = encode_type00(&grown, &table, dbrel, subrel);
                cf1::decode_block(&enc, &table, dbrel, subrel)
            } else {
                // zlib block: header + deflate of the rest
                let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
                z.write_all(&grown[8..]).unwrap();
                let comp = z.finish().unwrap();
                let mut raw = grown[..8].to_vec();
                raw.extend_from_slice(&comp);
                let mut body = Vec::new();
                assert!(inflate(&raw, &mut body), "zlib round trip failed");
                let mut back = grown[..8].to_vec();
                back.extend_from_slice(&body);
                back
            };
            if back != grown {
                errors.add(&format!("{label} re-decode"));
                println!("{row} {label} RE-DECODE DIFFERS");
            }
        }
        ok += 1;
        println!("{row} null relayout identical; {}4 forced shifts re-encode and re-read", if broken.is_empty() { "rules hold; " } else { "" });
    }
    println!("\n{ok} / {} tiles: null relayout identical, forced shifts re-encode; errors: {}", pick.len(), errors.repr());
    println!("rule exceptions on untouched tiles ({tiles_with_exceptions} tiles): {}", exceptions.repr());
    (!errors.is_empty()) as i32
}

#[cfg(test)]
mod tests {
    use super::*;


    fn unhex(s: &str) -> Vec<u8> {
        (0..s.len() / 2).map(|k| u8::from_str_radix(&s[2 * k..2 * k + 2], 16).unwrap()).collect()
    }

    /// Replays `tests/tile00_fixture.py`: parse / build / check / normalize / graph on byte-mutated
    /// tiles must give what the Python gives (same `TileError` text), and the CF=1 encoder must write
    /// the same bytes as `encode_type00`.
    #[test]
    #[ignore = "needs TILE_FIXTURE=<json from tests/tile00_fixture.py>"]
    fn matches_python_on_mutated_tiles() {
        use crate::disc::quietly;
        let path = std::env::var("TILE_FIXTURE").expect("TILE_FIXTURE");
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let table: HashMap<u16, u16> =
            v["table"].as_object().unwrap().iter().map(|(k, x)| (k.parse().unwrap(), x.as_u64().unwrap() as u16)).collect();
        let (dbrel, subrel) = (v["dbrel"].as_u64().unwrap() as u16, v["subrel"].as_u64().unwrap() as u16);
        let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
        for (i, c) in v["cases"].as_array().unwrap().iter().enumerate() {
            let d = unhex(c["d"].as_str().unwrap());
            let want = c["p"].as_str().unwrap();
            let got = quietly(|| Tile00::parse(&d, &table));
            let kind = match &got {
                Err(()) => "exc".to_string(),
                Ok(Err(e)) => format!("err:{}", e.0.split(':').next().unwrap().split(' ').next().unwrap()),
                Ok(Ok(_)) => "ok".to_string(),
            };
            *kinds.entry(kind).or_default() += 1;
            match got {
                Err(()) => assert_eq!(want, "exc", "case {i}: the Rust panicked, the Python did not"),
                Ok(Err(e)) => {
                    assert_eq!(want, "err", "case {i}: TileError {:?} but the Python says {want}", e.0);
                    assert_eq!(e.0, c["msg"].as_str().unwrap(), "case {i}: TileError text");
                }
                Ok(Ok(t)) => {
                    assert!(want == "ok" || want == "ok_then_exc", "case {i}: parsed, the Python says {want}");
                    let rest = quietly(|| {
                        let null = t.build() == d;
                        let check = t.check();
                        let mut n = Tile00::parse(&d, &table).unwrap();
                        n.normalize();
                        let norm_eq = n.build() == d;
                        let g0 = t.graph();
                        let mut s = Tile00::parse(&d, &table).unwrap();
                        s.gaps.entry(4).or_default().extend_from_slice(&[0u8; 6]);
                        let grown = s.build();
                        let mut gr = Tile00::parse(&grown, &table).unwrap().graph();
                        gr.gaps = g0.gaps.clone();
                        (null, check, norm_eq, gr == g0, grown != d)
                    });
                    match rest {
                        Err(()) => assert_eq!(want, "ok_then_exc", "case {i}: later step panicked, the Python's did not"),
                        Ok((null, check, norm_eq, g_eq, changed)) => {
                            assert_eq!(want, "ok", "case {i}: all steps worked, the Python says {want}");
                            assert_eq!(null, c["null"].as_bool().unwrap(), "case {i}: null relayout");
                            let want_check: Vec<String> = c["check"].as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect();
                            assert_eq!(check, want_check, "case {i}: check()");
                            assert_eq!(norm_eq, c["norm_eq"].as_bool().unwrap(), "case {i}: normalize");
                            assert_eq!(g_eq, c["shift4_graph_eq"].as_bool().unwrap(), "case {i}: shifted graph");
                            assert_eq!(changed, c["shift4_changed"].as_bool().unwrap(), "case {i}: shift moved bytes");
                        }
                    }
                }
            }
        }
        for (k, e) in v["encodes"].as_array().unwrap().iter().enumerate() {
            let grown = unhex(e["d"].as_str().unwrap());
            let enc = encode_type00(&grown, &table, dbrel, subrel);
            assert!(enc == unhex(e["enc"].as_str().unwrap()), "encode {k}: the stream differs from the Python encoder's");
            assert_eq!(cf1::decode_block(&enc, &table, dbrel, subrel), grown, "encode {k}: does not decode back");
        }
        eprintln!("outcomes {kinds:?}");
    }

    #[test]
    fn node_messages_are_matched_like_the_python_regex() {
        assert_eq!(node_xy("node (12, 345): first segment is not the smallest bearing"), Some((12, 345)));
        assert_eq!(node_xy("node (0, 7) has no segment but points at one"), Some((0, 7)));
        assert_eq!(node_xy("S5 node (1, 2) has lowest class 3 but sits in level group 4"), None);
        assert_eq!(node_xy("node (x, 1)"), None);
    }

    #[test]
    fn counter_prints_like_a_python_dict() {
        let mut c = Counter::default();
        assert_eq!(c.repr(), "none");
        c.add("b");
        c.add("a");
        c.add("b");
        assert_eq!(c.repr(), "{'b': 2, 'a': 1}");
    }
}
