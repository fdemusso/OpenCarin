//! `--expect-fail NAME=N`: turn a measured failure into a pinned result. Without the option a check passes only when nothing
//! fails; with it, only when exactly the named failures are there, each with exactly that count. A disc whose source data breaks
//! a rule in a known place can then be registered with the measured number, without loosening the rule for any other disc.
use std::collections::BTreeMap;

pub type Counts = BTreeMap<String, i64>;

/// `NAME=N` arguments; the name may hold spaces and `=`.
pub fn parse(args: &[String]) -> Result<Counts, String> {
    args.iter()
        .map(|a| {
            let (name, n) = a.rsplit_once('=').ok_or_else(|| format!("--expect-fail {a:?}: want NAME=N"))?;
            let n = n.trim().parse::<i64>().ok().filter(|n| *n > 0).ok_or_else(|| format!("--expect-fail {a:?}: N must be a positive number"))?;
            Ok((name.trim().to_string(), n))
        })
        .collect()
}

/// Exit code of a check whose non-zero failures are `got`. Prints one verdict line when failures were expected.
pub fn verdict(got: &Counts, want: &Counts) -> i32 {
    if want.is_empty() {
        return !got.is_empty() as i32;
    }
    let same = got == want;
    println!("{} the failures are exactly the expected ones: found {got:?}, expected {want:?}", if same { "PASS" } else { "FAIL" });
    !same as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(v: &[(&str, i64)]) -> Counts {
        v.iter().map(|(k, n)| (k.to_string(), *n)).collect()
    }

    #[test]
    fn names_with_an_equals_sign_split_at_the_last_one() {
        assert_eq!(parse(&["item != a = b=2".into()]).unwrap(), c(&[("item != a = b", 2)]));
        assert!(parse(&["name".into()]).is_err() && parse(&["name=0".into()]).is_err() && parse(&["name=x".into()]).is_err());
    }

    #[test]
    fn without_expectation_any_failure_fails() {
        assert_eq!(verdict(&c(&[]), &c(&[])), 0);
        assert_eq!(verdict(&c(&[("a", 1)]), &c(&[])), 1);
    }

    #[test]
    fn with_expectation_only_the_exact_failures_pass() {
        let want = c(&[("a", 2)]);
        assert_eq!(verdict(&c(&[("a", 2)]), &want), 0);
        for got in [c(&[]), c(&[("a", 1)]), c(&[("a", 3)]), c(&[("a", 2), ("b", 1)])] {
            assert_eq!(verdict(&got, &want), 1);
        }
    }
}
