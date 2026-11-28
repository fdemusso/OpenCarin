//! `evidence report`: Markdown matrices and machine-readable matrix.json.

use crate::model::{self, LoadedClaim, STATUSES};
use crate::run::{read_status, StatusFile};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::path::Path;

/// Counts per area per status (areas sorted, statuses in README order).
pub fn matrix(claims: &[LoadedClaim]) -> BTreeMap<String, BTreeMap<&'static str, usize>> {
    let mut m: BTreeMap<String, BTreeMap<&'static str, usize>> = BTreeMap::new();
    for c in claims {
        let row = m.entry(model::area_of(&c.claim.id)).or_default();
        for s in STATUSES {
            row.entry(s).or_insert(0);
        }
        if let Some(s) = STATUSES.iter().find(|s| **s == c.claim.status) {
            *row.get_mut(s).unwrap() += 1;
        }
    }
    m
}

const COLS: [&str; 5] = ["verified", "partial", "hypothesis", "unknown", "refuted"];

pub fn status_matrix_md(claims: &[LoadedClaim]) -> String {
    let m = matrix(claims);
    let mut s = String::from("# Evidence status matrix\n\n| area |");
    for c in COLS {
        s += &format!(" {c} |");
    }
    s += " total |\n|---|";
    for _ in 0..=COLS.len() {
        s += "---:|";
    }
    s += "\n";
    let mut tot = [0usize; 5];
    for (area, row) in &m {
        s += &format!("| {area} |");
        let mut t = 0;
        for (i, c) in COLS.iter().enumerate() {
            s += &format!(" {} |", row[c]);
            tot[i] += row[c];
            t += row[c];
        }
        s += &format!(" {t} |\n");
    }
    s += "| **all** |";
    for t in tot {
        s += &format!(" {t} |");
    }
    s += &format!(" {} |\n", tot.iter().sum::<usize>());
    s
}

fn has_proof(c: &LoadedClaim, sf: Option<&StatusFile>) -> bool {
    match sf {
        Some(sf) => sf
            .claims
            .iter()
            .find(|x| x.id == c.claim.id)
            .map(|x| x.checks.iter().any(|r| r.status == "passed"))
            .unwrap_or(false),
        None => c.claim.evidence.iter().any(|e| e.kind == "check"),
    }
}

pub fn without_proof_md(claims: &[LoadedClaim], sf: Option<&StatusFile>) -> String {
    let mut s = String::from("# Claims without proof\n\n");
    match sf {
        Some(_) => s += "A claim has proof when a `check` evidence passed in `evidence/status.json`.\n\n",
        None => s += "`evidence/status.json` not found: proof is judged by declared `check` evidence only.\n\n",
    }
    s += "| id | status | statement |\n|---|---|---|\n";
    let mut n = 0;
    for c in claims.iter().filter(|c| !has_proof(c, sf)) {
        n += 1;
        s += &format!("| {} | {} | {} |\n", c.claim.id, c.claim.status, c.claim.statement.replace('|', "\\|").replace('\n', " "));
    }
    if n == 0 {
        s += "| - | - | every claim has proof |\n";
    }
    s
}

pub fn matrix_json(claims: &[LoadedClaim], sf: Option<&StatusFile>) -> Value {
    let m = matrix(claims);
    let mut areas = Map::new();
    for (a, row) in &m {
        let mut o = Map::new();
        for s in COLS {
            o.insert(s.into(), json!(row[s]));
        }
        areas.insert(a.clone(), Value::Object(o));
    }
    let list: Vec<Value> = claims
        .iter()
        .map(|c| {
            json!({
                "id": c.claim.id,
                "area": model::area_of(&c.claim.id),
                "status": c.claim.status,
                "discs": c.claim.scope.discs,
                "has_proof": has_proof(c, sf),
            })
        })
        .collect();
    json!({
        "statuses": COLS,
        "areas": Value::Object(areas),
        "claims": list,
    })
}

pub fn cmd_report(root: &Path, out: &Path) -> u8 {
    let (claims, errors) = model::load_all(&root.join("evidence").join("claims"));
    if !errors.is_empty() {
        for e in &errors {
            eprintln!("{e}");
        }
        return 1;
    }
    let sf = read_status(root).ok();
    if let Err(e) = std::fs::create_dir_all(out) {
        eprintln!("{}: {e}", out.display());
        return 2;
    }
    let files = [
        ("status-matrix.md", status_matrix_md(&claims)),
        ("claims-without-proof.md", without_proof_md(&claims, sf.as_ref())),
        ("matrix.json", serde_json::to_string_pretty(&matrix_json(&claims, sf.as_ref())).unwrap() + "\n"),
    ];
    for (n, body) in files {
        if let Err(e) = std::fs::write(out.join(n), body) {
            eprintln!("{n}: {e}");
            return 2;
        }
    }
    println!("wrote 3 files to {}", out.display());
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn claims() -> Vec<LoadedClaim> {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(
            d.path().join("geo.toml"),
            r#"
[[claim]]
id = "GEO-0001"
statement = "a"
status = "verified"
[[claim.evidence]]
kind = "check"
cmd = "true"
[[claim]]
id = "GEO-0002"
statement = "b | c"
status = "hypothesis"
"#,
        )
        .unwrap();
        let (c, e) = model::load_all(d.path());
        assert!(e.is_empty(), "{e:?}");
        c
    }

    #[test]
    fn counts_and_outputs() {
        let c = claims();
        let md = status_matrix_md(&c);
        assert!(md.contains("| GEO | 1 | 0 | 1 | 0 | 0 | 2 |"), "{md}");
        let p = without_proof_md(&c, None);
        assert!(p.contains("GEO-0002") && !p.contains("GEO-0001"));
        assert!(p.contains("b \\| c"));
        let j = matrix_json(&c, None);
        assert_eq!(j["areas"]["GEO"]["verified"], 1);
        assert_eq!(j["claims"][1]["has_proof"], false);
        // deterministic
        assert_eq!(j.to_string(), matrix_json(&c, None).to_string());
    }
}
