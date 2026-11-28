//! `evidence check`: gate on status.json.
//!
//! Rule: a claim declared `verified` must have at least one passing check, and
//! every disc in `scope.discs` must be covered. A disc is covered when a passing
//! check lists (in `needs`) a dataset file whose name contains that CD-ID. A claim
//! with no discs needs only one passing check.

use crate::run::{read_status, ClaimStatus, StatusFile};
use std::path::Path;

/// Returns (claim id, reason) for each verified claim that is not backed.
pub fn mismatches(sf: &StatusFile) -> Vec<(String, String)> {
    sf.claims.iter().filter_map(|c| mismatch(c).map(|r| (c.id.clone(), r))).collect()
}

/// A check covers a disc when it declares `disc` equal to it; without `disc`, when a
/// `needs` file name contains the CD-ID.
fn covers(r: &crate::run::CheckResult, d: &str) -> bool {
    match &r.disc {
        Some(x) => x == d,
        None => r.needs.iter().any(|n| n.contains(d)),
    }
}

fn mismatch(c: &ClaimStatus) -> Option<String> {
    if c.declared_status != "verified" {
        return None;
    }
    let passing: Vec<_> = c.checks.iter().filter(|r| r.status == "passed").collect();
    if passing.is_empty() {
        let why = if c.checks.iter().any(|r| r.status == "skipped") && c.checks.iter().all(|r| r.status == "skipped") {
            "no passing check (all skipped)"
        } else {
            "no passing check"
        };
        return Some(why.into());
    }
    let uncovered: Vec<&str> = c
        .scope_discs
        .iter()
        .filter(|d| !passing.iter().any(|r| covers(r, d)))
        .map(|d| d.as_str())
        .collect();
    if uncovered.is_empty() {
        None
    } else {
        Some(format!("discs not covered by a passing check: {}", uncovered.join(", ")))
    }
}

pub fn cmd_check(root: &Path) -> u8 {
    let sf = match read_status(root) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{e}");
            return 2;
        }
    };
    let m = mismatches(&sf);
    if m.is_empty() {
        println!("ok: every verified claim is backed by a passing check");
        return 0;
    }
    let w = m.iter().map(|(i, _)| i.len()).max().unwrap_or(2).max(5);
    println!("{:<w$}  REASON", "CLAIM");
    for (id, why) in &m {
        println!("{id:<w$}  {why}");
    }
    eprintln!("{} verified claim(s) not backed by evidence", m.len());
    1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run::CheckResult;

    fn chk(status: &str, needs: &[&str]) -> CheckResult {
        CheckResult {
            cmd: "x".into(),
            needs: needs.iter().map(|s| s.to_string()).collect(),
            disc: None,
            status: status.into(),
            exit_code: None,
            duration_s: 0.0,
            skipped_reason: None,
            output_tail: vec![],
        }
    }

    fn claim(status: &str, discs: &[&str], checks: Vec<CheckResult>) -> ClaimStatus {
        ClaimStatus {
            id: "GEO-0001".into(),
            declared_status: status.into(),
            scope_discs: discs.iter().map(|s| s.to_string()).collect(),
            checks,
        }
    }

    #[test]
    fn rules() {
        assert!(mismatch(&claim("partial", &["1"], vec![])).is_none());
        assert!(mismatch(&claim("verified", &[], vec![chk("passed", &[])])).is_none());
        assert!(mismatch(&claim("verified", &[], vec![chk("failed", &[])])).is_some());
        assert!(mismatch(&claim("verified", &[], vec![chk("skipped", &["a"])])).unwrap().contains("skipped"));
        let ok = claim("verified", &["21708"], vec![chk("passed", &["NAV_DB_21708.ISO"])]);
        assert!(mismatch(&ok).is_none());
        let two = claim("verified", &["21708", "21734"], vec![chk("passed", &["NAV_DB_21708.ISO"])]);
        assert!(mismatch(&two).unwrap().contains("21734"));
        let skipped_other = claim(
            "verified",
            &["21708", "21734"],
            vec![chk("passed", &["a_21708.iso"]), chk("skipped", &["a_21734.iso"])],
        );
        assert!(mismatch(&skipped_other).is_some());
        // explicit disc: file name need not contain the CD-ID
        let mut d = chk("passed", &["High_2019_WE_SC_SL.bin"]);
        d.disc = Some("21734".into());
        let c = claim("verified", &["21734"], vec![d.clone()]);
        assert!(mismatch(&c).is_none());
        // and an explicit disc replaces the name rule
        let mut wrong = chk("passed", &["NAV_DB_21734.ISO"]);
        wrong.disc = Some("21708".into());
        assert!(mismatch(&claim("verified", &["21734"], vec![wrong])).is_some());
    }
}
