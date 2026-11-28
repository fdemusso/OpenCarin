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



/// Block types named in a statement as `0xNN` (exactly two hex digits, not an offset `+0xNN`, not a longer
/// hex number). Heuristic: it is an index into the text, not a claim-to-block link.
fn block_types_in(text: &str) -> Vec<String> {
    let b = text.as_bytes();
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i + 4 <= b.len() {
        if b[i] == b'0' && (b[i + 1] == b'x' || b[i + 1] == b'X') && b[i + 2].is_ascii_hexdigit() && b[i + 3].is_ascii_hexdigit() {
            let before_ok = i == 0 || !(b[i - 1] == b'+' || b[i - 1].is_ascii_alphanumeric());
            let after_ok = i + 4 >= b.len() || !b[i + 4].is_ascii_alphanumeric();
            if before_ok && after_ok {
                let v = u8::from_str_radix(&text[i + 2..i + 4], 16).unwrap_or(255);
                if v <= 0x1E || v == 0x29 || (0x64..=0x66).contains(&v) {
                    let t = format!("0x{:02X}", v);
                    if !out.contains(&t) {
                        out.push(t);
                    }
                }
            }
            i += 4;
        } else {
            i += 1;
        }
    }
    out
}

/// Claim counts per block type per status, from the statements.
pub fn block_index(claims: &[LoadedClaim]) -> BTreeMap<String, BTreeMap<&'static str, usize>> {
    let mut m: BTreeMap<String, BTreeMap<&'static str, usize>> = BTreeMap::new();
    for c in claims {
        for t in block_types_in(&c.claim.statement) {
            let row = m.entry(t).or_default();
            for s in STATUSES {
                row.entry(s).or_insert(0);
            }
            if let Some(s) = STATUSES.iter().find(|s| **s == c.claim.status) {
                *row.get_mut(s).unwrap() += 1;
            }
        }
    }
    m
}

fn esc(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn badge(status: &str) -> (&'static str, &'static str) {
    match status {
        "verified" => ("st-v", "V verified"),
        "partial" => ("st-p", "P partial"),
        "refuted" => ("st-n", "X refuted"),
        "hypothesis" => ("st-u", "? hypothesis"),
        _ => ("st-u", "? unknown"),
    }
}

/// One browsable page for every claim, in the visual style of `docs/site/`.
pub fn claims_html(claims: &[LoadedClaim], sf: Option<&StatusFile>) -> String {
    let m = matrix(claims);
    let mut s = String::from(concat!(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\" />\n",
        "<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\" />\n",
        "<meta name=\"color-scheme\" content=\"light dark\" />\n",
        "<meta name=\"description\" content=\"Every claim in the evidence registry with status, scope and proof. Generated by tools/evidence, do not edit.\" />\n",
        "<title>Evidence registry &#8211; OpenCarin CARiN docs</title>\n<link rel=\"stylesheet\" href=\"style.css\" />\n</head>\n<body>\n",
        "<header class=\"site\"><div class=\"wrap\"><div class=\"brand\">OpenCarin &#8211; CARiN map database, in pictures</div>\n",
        "<nav class=\"main\" aria-label=\"Pages\"><ul><li><a href=\"index.html\">Overview</a></li><li><a href=\"status.html\">Status matrix</a></li>",
        "<li><a href=\"evidence.html\" aria-current=\"page\">Evidence</a></li></ul></nav></div></header>\n<main class=\"wrap\">\n",
        "<h1>Evidence registry</h1>\n",
        "<p class=\"lede\">Generated by <code>tools/evidence</code> from <code>evidence/claims/*.toml</code>. A claim is <em>verified</em> only when a command reproduces it; the scope says on which discs. Do not edit this file.</p>\n",
    ));
    if let Some(sf) = sf {
        s += &format!("<p>Last run: {} on commit <code>{}</code>.</p>\n", esc(&sf.generated_at), esc(sf.git_commit.as_deref().unwrap_or("unknown")));
    }
    s += "<div class=\"tbl-scroll\"><table><caption>Claims per area and status</caption><thead><tr><th scope=\"col\">Area</th>";
    for c in COLS {
        s += &format!("<th scope=\"col\">{c}</th>");
    }
    s += "</tr></thead><tbody>\n";
    for (area, row) in &m {
        s += &format!("<tr><th scope=\"row\"><a href=\"#{a}\">{a}</a></th>", a = esc(area));
        for c in COLS {
            s += &format!("<td>{}</td>", row[c]);
        }
        s += "</tr>\n";
    }
    s += "</tbody></table></div>\n";
    let mut areas: Vec<&String> = m.keys().collect();
    areas.sort();
    for area in areas {
        s += &format!("<h2 id=\"{a}\">{a}</h2>\n<div class=\"tbl-scroll\"><table><thead><tr><th scope=\"col\">ID</th><th scope=\"col\">Status</th><th scope=\"col\">Claim</th><th scope=\"col\">Scope</th><th scope=\"col\">Proof</th></tr></thead><tbody>\n", a = esc(area));
        for c in claims.iter().filter(|c| &model::area_of(&c.claim.id) == area) {
            let (cls, word) = badge(&c.claim.status);
            let sc = &c.claim.scope;
            let scope = format!(
                "discs: {}<br>DB-REL: {}",
                if sc.discs.is_empty() { "-".to_string() } else { esc(&sc.discs.join(", ")) },
                if sc.db_rel.is_empty() { "-".to_string() } else { sc.db_rel.iter().map(|d| d.to_string()).collect::<Vec<_>>().join(", ") }
            );
            let mut proof = Vec::new();
            for e in &c.claim.evidence {
                let ran = sf
                    .and_then(|sf| sf.claims.iter().find(|x| x.id == c.claim.id))
                    .map(|x| x.checks.iter().map(|r| r.status.clone()).collect::<Vec<_>>());
                match e.kind.as_str() {
                    "check" => proof.push(format!("check: <code>{}</code>{}", esc(e.cmd.as_deref().unwrap_or("")), match &ran { Some(r) if !r.is_empty() => format!(" ({})", esc(&r.join("/"))), _ => String::new() })),
                    "firmware" => proof.push(format!("firmware: {} @ {}", esc(e.binary.as_deref().unwrap_or("?")), esc(&format!("{:?}", e.address)))),
                    _ => proof.push(format!("external: {}", esc(e.r#ref.as_deref().unwrap_or("")))),
                }
            }
            if proof.is_empty() {
                proof.push("none".to_string());
            }
            s += &format!(
                "<tr id=\"{id}\"><th scope=\"row\">{id}</th><td><span class=\"st {cls}\">{word}</span></td><td>{st}{notes}</td><td>{scope}</td><td>{proof}</td></tr>\n",
                id = esc(&c.claim.id),
                st = esc(&c.claim.statement),
                notes = c.claim.notes.as_deref().map(|n| format!("<br><small>{}</small>", esc(n))).unwrap_or_default(),
                proof = proof.join("<br>"),
            );
        }
        s += "</tbody></table></div>\n";
    }
    s += "</main>\n</body>\n</html>\n";
    s
}

pub fn cmd_report(root: &Path, out: &Path, html: Option<&Path>, status_html: Option<&Path>) -> u8 {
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
    if let Some(h) = html {
        if let Err(e) = std::fs::write(h, claims_html(&claims, sf.as_ref())) {
            eprintln!("{}: {e}", h.display());
            return 2;
        }
    }
    if let Some(p) = status_html {
        let page = match std::fs::read_to_string(p) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("{}: {e}", p.display());
                return 2;
            }
        };
        match splice_registry(&page, &registry_block_html(&claims)) {
            Some(new) => {
                if let Err(e) = std::fs::write(p, new) {
                    eprintln!("{}: {e}", p.display());
                    return 2;
                }
            }
            None => {
                eprintln!("{}: registry markers not found", p.display());
                return 2;
            }
        }
    }
    println!("wrote 3 files to {}{}", out.display(), if html.is_some() { " and the HTML page" } else { "" });
    0
}

const REG_START: &str = "<!-- registry:start -->";
const REG_END: &str = "<!-- registry:end -->";

/// Replace the text between the registry markers; `None` if a marker is missing.
pub fn splice_registry(page: &str, block: &str) -> Option<String> {
    let a = page.find(REG_START)? + REG_START.len();
    let b = page.find(REG_END)?;
    if b < a {
        return None;
    }
    Some(format!("{}
{}
{}", &page[..a], block, &page[b..]))
}

/// Area x status table plus per-disc counts of verified claims, derived from the claim files.
pub fn registry_block_html(claims: &[LoadedClaim]) -> String {
    let m = matrix(claims);
    let cls = |s: &str| match s {
        "verified" => "st-v",
        "partial" => "st-p",
        "refuted" => "st-n",
        _ => "st-u",
    };
    let mut h = String::from("<div class=\"tbl-scroll\"><table><caption>Claims per area and status (generated by <code>evidence report</code>)</caption><thead><tr><th>Area</th>");
    for c in COLS {
        h += &format!("<th><span class=\"st {}\">{}</span></th>", cls(c), c);
    }
    h += "<th>Total</th></tr></thead><tbody>";
    let mut tot = [0usize; 5];
    for (area, row) in &m {
        h += &format!("<tr><th scope=\"row\">{area}</th>");
        let mut sum = 0;
        for (i, c) in COLS.iter().enumerate() {
            let n = row.get(c).copied().unwrap_or(0);
            tot[i] += n;
            sum += n;
            h += &format!("<td>{n}</td>");
        }
        h += &format!("<td>{sum}</td></tr>");
    }
    h += "<tr><th scope=\"row\">all</th>";
    for n in tot {
        h += &format!("<td><strong>{n}</strong></td>");
    }
    h += &format!("<td><strong>{}</strong></td></tr></tbody></table></div>", tot.iter().sum::<usize>());
    let mut per: BTreeMap<String, usize> = BTreeMap::new();
    for c in claims.iter().filter(|c| c.claim.status == "verified") {
        let key = if c.claim.scope.discs.is_empty() { "no disc scope".to_string() } else { c.claim.scope.discs.join(" + ") };
        *per.entry(key).or_default() += 1;
    }
    h += "<div class=\"tbl-scroll\"><table><caption>Verified claims by disc scope</caption><thead><tr><th>Disc scope</th><th>Verified claims</th></tr></thead><tbody>";
    for (k, n) in &per {
        h += &format!("<tr><td>{k}</td><td>{n}</td></tr>");
    }
    h += "</tbody></table></div>";
    h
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
    fn splice_replaces_only_marked_block() {
        let p = "a<!-- registry:start -->old<!-- registry:end -->z";
        assert_eq!(splice_registry(p, "NEW").unwrap(), "a<!-- registry:start -->
NEW
<!-- registry:end -->z");
        assert!(splice_registry("none", "x").is_none());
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

    #[test]
    fn html_page_escapes_and_lists_claims() {
        let c = claims();
        let h = claims_html(&c, None);
        assert!(h.contains("id=\"GEO-0001\"") && h.contains("b | c"));
        assert!(h.contains("st-v") && h.contains("st-u"));
        assert!(!h.contains("<script"));
    }

    #[test]
    fn block_types_heuristic() {
        assert_eq!(block_types_in("tile 0x00 and 0x0E, S4 +0x0A, 0x15f69c, 0x1F"), vec!["0x00", "0x0E"]);
        assert_eq!(block_types_in("CARINET 0x64 root 0x66"), vec!["0x64", "0x66"]);
    }
}
