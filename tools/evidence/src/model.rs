//! Claim file schema, loading and validation.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub const STATUSES: [&str; 5] = ["verified", "partial", "unknown", "hypothesis", "refuted"];

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Scope {
    #[serde(default)]
    pub discs: Vec<String>,
    #[serde(default)]
    pub db_rel: Vec<i64>,
    #[serde(default)]
    pub units: Vec<String>,
}

/// One string or a list of strings (firmware `address`).
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(untagged)]
pub enum OneOrMany {
    One(String),
    Many(Vec<String>),
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Evidence {
    pub kind: String,
    // check
    pub cmd: Option<String>,
    #[serde(default)]
    pub needs: Vec<String>,
    pub timeout_s: Option<u64>,
    /// CD-ID this check covers (overrides the name-substring rule on `needs`).
    pub disc: Option<String>,
    // firmware
    pub binary: Option<String>,
    pub sha256: Option<String>,
    pub address: Option<OneOrMany>,
    pub what: Option<String>,
    // external
    pub url: Option<String>,
    pub r#ref: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Claim {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub statement: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub scope: Scope,
    #[serde(default)]
    pub docs: Vec<String>,
    pub source: Option<String>,
    pub notes: Option<String>,
    #[serde(default)]
    pub evidence: Vec<Evidence>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ClaimFile {
    #[serde(default)]
    claim: Vec<Claim>,
}

#[derive(Debug, Clone)]
pub struct LoadedClaim {
    pub file: String,
    pub area: String,
    pub claim: Claim,
}

impl LoadedClaim {
    pub fn label(&self) -> String {
        format!("{}:{}", self.file, if self.claim.id.is_empty() { "<no id>" } else { &self.claim.id })
    }
}

/// Area of a claim ID (`GEO-0007` -> `GEO`).
pub fn area_of(id: &str) -> String {
    id.split('-').next().unwrap_or("").to_string()
}

fn id_format_ok(id: &str) -> bool {
    match id.split_once('-') {
        Some((a, n)) => {
            !a.is_empty()
                && a.chars().all(|c| c.is_ascii_uppercase())
                && n.len() == 4
                && n.chars().all(|c| c.is_ascii_digit())
        }
        None => false,
    }
}

/// List claim files (`*.toml`, not starting with `_`), sorted.
pub fn claim_files(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let rd = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut v: Vec<PathBuf> = rd
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.extension().map(|e| e == "toml").unwrap_or(false)
                && !p.file_name().unwrap().to_string_lossy().starts_with('_')
        })
        .collect();
    v.sort();
    Ok(v)
}

/// Load and validate every claim file. Returns claims and all errors found.
pub fn load_all(dir: &Path) -> (Vec<LoadedClaim>, Vec<String>) {
    let mut claims = Vec::new();
    let mut errors = Vec::new();
    let files = match claim_files(dir) {
        Ok(f) => f,
        Err(e) => return (claims, vec![e]),
    };
    let mut seen: HashSet<String> = HashSet::new();
    for path in files {
        let fname = path.file_name().unwrap().to_string_lossy().to_string();
        let stem = path.file_stem().unwrap().to_string_lossy().to_string();
        let text = match std::fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) => {
                errors.push(format!("{fname}: cannot read: {e}"));
                continue;
            }
        };
        let parsed: ClaimFile = match toml::from_str(&text) {
            Ok(p) => p,
            Err(e) => {
                errors.push(format!("{fname}: {}", e.to_string().replace('\n', " | ")));
                continue;
            }
        };
        let area = stem.to_uppercase();
        for (i, c) in parsed.claim.into_iter().enumerate() {
            let lc = LoadedClaim { file: fname.clone(), area: area.clone(), claim: c };
            let label = if lc.claim.id.is_empty() { format!("{fname}:claim#{}", i + 1) } else { lc.label() };
            for m in validate_claim(&lc) {
                errors.push(format!("{label}: {m}"));
            }
            if !lc.claim.id.is_empty() && !seen.insert(lc.claim.id.clone()) {
                errors.push(format!("{label}: duplicate claim id"));
            }
            claims.push(lc);
        }
    }
    (claims, errors)
}

/// Short ID prefix a file area may use besides its own name (`firmware.toml` -> `FW-0001`).
fn id_prefix(area: &str) -> &str {
    match area {
        "ARCHITECTURE" => "ARCH",
        "FIRMWARE" => "FW",
        other => other,
    }
}

/// Schema/rule checks for one claim; returns messages without the claim prefix.
pub fn validate_claim(lc: &LoadedClaim) -> Vec<String> {
    let c = &lc.claim;
    let mut e = Vec::new();
    if c.id.is_empty() {
        e.push("missing id".into());
    } else if !id_format_ok(&c.id) {
        e.push(format!("id `{}` is not <AREA>-<NNNN> (uppercase area, 4 digits)", c.id));
    } else if area_of(&c.id) != lc.area && area_of(&c.id) != id_prefix(&lc.area) {
        e.push(format!("id area `{}` does not match file area `{}`", area_of(&c.id), lc.area));
    }
    if c.statement.trim().is_empty() {
        e.push("missing statement".into());
    }
    if !STATUSES.contains(&c.status.as_str()) {
        e.push(format!("status `{}` not in {:?}", c.status, STATUSES));
    }
    let mut has_check = false;
    for (i, ev) in c.evidence.iter().enumerate() {
        let at = format!("evidence#{}", i + 1);
        match ev.kind.as_str() {
            "check" => {
                has_check = true;
                if ev.cmd.as_deref().unwrap_or("").trim().is_empty() {
                    e.push(format!("{at}: check needs `cmd`"));
                }
                if let Some(d) = ev.disc.as_deref() {
                    if d.is_empty() || !d.chars().all(|c| c.is_ascii_digit()) {
                        e.push(format!("{at}: disc `{d}` must be a numeric CD-ID"));
                    }
                }
            }
            "firmware" => {
                if ev.binary.as_deref().unwrap_or("").is_empty() {
                    e.push(format!("{at}: firmware evidence needs `binary`"));
                }
                match ev.sha256.as_deref() {
                    None | Some("") => e.push(format!("{at}: firmware evidence needs `sha256`")),
                    Some(h) if h.len() != 64 || !h.chars().all(|c| c.is_ascii_hexdigit()) => {
                        e.push(format!("{at}: sha256 is not 64 hex digits"))
                    }
                    _ => {}
                }
                if ev.address.is_none() {
                    e.push(format!("{at}: firmware evidence needs `address`"));
                }
            }
            "external" => {}
            k => e.push(format!("{at}: unknown evidence kind `{k}`")),
        }
        if ev.kind != "check" && (ev.cmd.is_some() || !ev.needs.is_empty() || ev.timeout_s.is_some() || ev.disc.is_some()) {
            e.push(format!("{at}: cmd/needs/timeout_s/disc only allowed on check evidence"));
        }
        if ev.kind != "firmware" && (ev.binary.is_some() || ev.sha256.is_some() || ev.address.is_some()) {
            e.push(format!("{at}: binary/sha256/address only allowed on firmware evidence"));
        }
    }
    if c.status == "verified" && !has_check {
        e.push("status verified requires at least one `check` evidence (firmware/external never count)".into());
    }
    e
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(dir: &Path, name: &str, body: &str) {
        std::fs::write(dir.join(name), body).unwrap();
    }

    fn errs(body: &str) -> Vec<String> {
        let d = tempfile::tempdir().unwrap();
        write(d.path(), "geo.toml", body);
        load_all(d.path()).1
    }

    const OK: &str = r#"
[[claim]]
id = "GEO-0001"
statement = "x"
status = "verified"
[[claim.evidence]]
kind = "check"
cmd = "true"
"#;

    #[test]
    fn valid_file_passes() {
        assert!(errs(OK).is_empty());
    }

    #[test]
    fn underscore_files_skipped() {
        let d = tempfile::tempdir().unwrap();
        write(d.path(), "_example.toml", "this is not toml {{{");
        let (c, e) = load_all(d.path());
        assert!(c.is_empty() && e.is_empty());
    }

    #[test]
    fn bad_id_format_and_area() {
        let e = errs(&OK.replace("GEO-0001", "geo-1"));
        assert!(e.iter().any(|m| m.contains("not <AREA>-<NNNN>")));
        let e = errs(&OK.replace("GEO-0001", "ROAD-0001"));
        assert!(e.iter().any(|m| m.contains("does not match file area")));
    }

    #[test]
    fn duplicate_ids() {
        let e = errs(&format!("{OK}{OK}"));
        assert!(e.iter().any(|m| m.contains("duplicate")));
    }

    #[test]
    fn bad_status() {
        let e = errs(&OK.replace("verified", "proven"));
        assert!(e.iter().any(|m| m.contains("status `proven`")));
    }

    #[test]
    fn verified_needs_check() {
        let body = r#"
[[claim]]
id = "GEO-0002"
statement = "x"
status = "verified"
[[claim.evidence]]
kind = "external"
url = "https://example.invalid/1"
"#;
        let e = errs(body);
        assert!(e.iter().any(|m| m.contains("requires at least one `check`")), "{e:?}");
        assert!(e[0].starts_with("geo.toml:GEO-0002"));
    }

    #[test]
    fn firmware_needs_fields() {
        let body = r#"
[[claim]]
id = "GEO-0003"
statement = "x"
status = "partial"
[[claim.evidence]]
kind = "firmware"
binary = "rpmod"
"#;
        let e = errs(body);
        assert!(e.iter().any(|m| m.contains("`sha256`")));
        assert!(e.iter().any(|m| m.contains("`address`")));
    }

    #[test]
    fn unknown_keys_are_errors() {
        let e = errs(&OK.replace("statement = \"x\"", "statement = \"x\"\nbogus = 1"));
        assert!(e.iter().any(|m| m.contains("bogus")), "{e:?}");
        let e = errs(&format!("{OK}foo = 1\n"));
        assert!(!e.is_empty());
    }

    #[test]
    fn disc_key_rules() {
        let with = |d: &str| OK.replace("cmd = \"true\"", &format!("cmd = \"true\"
disc = \"{d}\""));
        assert!(errs(&with("21734")).is_empty());
        assert!(errs(&with("abc")).iter().any(|m| m.contains("numeric CD-ID")));
        let ext = r#"
[[claim]]
id = "GEO-0002"
statement = "x"
status = "partial"
[[claim.evidence]]
kind = "external"
disc = "21734"
"#;
        assert!(errs(ext).iter().any(|m| m.contains("only allowed on check")));
    }
}
