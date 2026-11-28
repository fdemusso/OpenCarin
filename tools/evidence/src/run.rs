//! `evidence run`: execute check evidence in parallel and write status.json.

use crate::model::{self, Evidence, LoadedClaim};
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const DEFAULT_TIMEOUT_S: u64 = 600;
pub const TAIL_LINES: usize = 20;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CheckResult {
    pub cmd: String,
    pub needs: Vec<String>,
    /// passed | failed | timeout | skipped | error
    pub status: String,
    pub exit_code: Option<i32>,
    pub duration_s: f64,
    pub skipped_reason: Option<String>,
    pub output_tail: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClaimStatus {
    pub id: String,
    pub declared_status: String,
    pub scope_discs: Vec<String>,
    pub checks: Vec<CheckResult>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatusFile {
    pub generated_at: String,
    pub git_commit: Option<String>,
    pub dataset: String,
    pub claims: Vec<ClaimStatus>,
}

pub fn status_path(root: &Path) -> PathBuf {
    root.join("evidence").join("status.json")
}

pub fn read_status(root: &Path) -> Result<StatusFile, String> {
    let p = status_path(root);
    let t = std::fs::read_to_string(&p).map_err(|e| format!("{}: {e} (run `evidence run` first)", p.display()))?;
    serde_json::from_str(&t).map_err(|e| format!("{}: {e}", p.display()))
}

pub fn now_rfc3339() -> String {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64;
    let days = secs.div_euclid(86400);
    let rem = secs.rem_euclid(86400);
    // civil from days (Howard Hinnant)
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", rem / 3600, rem % 3600 / 60, rem % 60)
}

fn git_commit(root: &Path) -> Option<String> {
    let o = Command::new("git").arg("-C").arg(root).args(["rev-parse", "HEAD"]).output().ok()?;
    if !o.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&o.stdout).trim().to_string())
}

fn shell(cmd: &str) -> Command {
    if cfg!(windows) {
        let mut c = Command::new("cmd");
        c.arg("/C").arg(cmd);
        c
    } else {
        let mut c = Command::new("sh");
        c.arg("-c").arg(cmd);
        c
    }
}

fn tail(buf: &[u8]) -> Vec<String> {
    let s = String::from_utf8_lossy(buf);
    let lines: Vec<&str> = s.lines().collect();
    let start = lines.len().saturating_sub(TAIL_LINES);
    lines[start..].iter().map(|l| l.to_string()).collect()
}

fn pump<R: Read + Send + 'static>(mut r: R, buf: Arc<Mutex<Vec<u8>>>) {
    std::thread::spawn(move || {
        let mut chunk = [0u8; 4096];
        while let Ok(n) = r.read(&mut chunk) {
            if n == 0 {
                break;
            }
            buf.lock().unwrap().extend_from_slice(&chunk[..n]);
        }
    });
}

/// Run one check evidence entry.
pub fn run_check(ev: &Evidence, root: &Path, dataset: &Path) -> CheckResult {
    let cmd = ev.cmd.clone().unwrap_or_default();
    let mut res = CheckResult {
        cmd: cmd.clone(),
        needs: ev.needs.clone(),
        status: "error".into(),
        exit_code: None,
        duration_s: 0.0,
        skipped_reason: None,
        output_tail: vec![],
    };
    let missing: Vec<&String> = ev.needs.iter().filter(|n| !dataset.join(n).exists()).collect();
    if !missing.is_empty() {
        res.status = "skipped".into();
        res.skipped_reason = Some(format!(
            "missing in {}: {}",
            dataset.display(),
            missing.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")
        ));
        return res;
    }
    let timeout = Duration::from_secs(ev.timeout_s.unwrap_or(DEFAULT_TIMEOUT_S));
    let start = Instant::now();
    let child = shell(&cmd)
        .current_dir(root)
        .env("CARIN_DATASET", dataset)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();
    let mut child = match child {
        Ok(c) => c,
        Err(e) => {
            res.output_tail = vec![format!("spawn failed: {e}")];
            return res;
        }
    };
    let buf = Arc::new(Mutex::new(Vec::new()));
    pump(child.stdout.take().unwrap(), buf.clone());
    pump(child.stderr.take().unwrap(), buf.clone());
    loop {
        match child.try_wait() {
            Ok(Some(st)) => {
                res.exit_code = st.code();
                res.status = if st.success() { "passed" } else { "failed" }.into();
                // let the readers drain
                std::thread::sleep(Duration::from_millis(50));
                break;
            }
            Ok(None) => {
                if start.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    res.status = "timeout".into();
                    break;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(e) => {
                res.output_tail = vec![format!("wait failed: {e}")];
                return res;
            }
        }
    }
    res.duration_s = (start.elapsed().as_secs_f64() * 1000.0).round() / 1000.0;
    res.output_tail = tail(&buf.lock().unwrap());
    res
}

/// Run all checks of the given claims (already filtered) in parallel.
pub fn run_claims(claims: &[LoadedClaim], root: &Path, dataset: &Path, jobs: usize) -> Vec<ClaimStatus> {
    let mut tasks: Vec<(usize, usize)> = Vec::new();
    for (ci, c) in claims.iter().enumerate() {
        for (ei, ev) in c.claim.evidence.iter().enumerate() {
            if ev.kind == "check" {
                tasks.push((ci, ei));
            }
        }
    }
    let next = AtomicUsize::new(0);
    let results: Mutex<Vec<(usize, usize, CheckResult)>> = Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..jobs.max(1).min(tasks.len().max(1)) {
            s.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::SeqCst);
                if i >= tasks.len() {
                    break;
                }
                let (ci, ei) = tasks[i];
                let r = run_check(&claims[ci].claim.evidence[ei], root, dataset);
                eprintln!("[{}] {} {}", r.status, claims[ci].claim.id, r.cmd);
                results.lock().unwrap().push((ci, ei, r));
            });
        }
    });
    let mut all = results.into_inner().unwrap();
    all.sort_by_key(|(c, e, _)| (*c, *e));
    claims
        .iter()
        .enumerate()
        .map(|(ci, c)| ClaimStatus {
            id: c.claim.id.clone(),
            declared_status: c.claim.status.clone(),
            scope_discs: c.claim.scope.discs.clone(),
            checks: all.iter().filter(|(c2, _, _)| *c2 == ci).map(|(_, _, r)| r.clone()).collect(),
        })
        .collect()
}

pub fn cmd_run(root: &Path, only: Option<String>, jobs: Option<usize>, dataset: Option<PathBuf>) -> u8 {
    let (claims, errors) = model::load_all(&root.join("evidence").join("claims"));
    if !errors.is_empty() {
        for e in &errors {
            eprintln!("{e}");
        }
        eprintln!("claim files are invalid; run `evidence validate`");
        return 1;
    }
    let dataset = dataset
        .or_else(|| std::env::var_os("CARIN_DATASET").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("dataset"));
    let dataset = if dataset.is_absolute() { dataset } else { root.join(dataset) };
    let jobs = jobs.unwrap_or_else(|| std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4));
    let selected: Vec<LoadedClaim> = claims
        .into_iter()
        .filter(|c| only.as_deref().map(|p| c.claim.id.starts_with(p)).unwrap_or(true))
        .collect();
    let statuses = run_claims(&selected, root, &dataset, jobs);
    let sf = StatusFile {
        generated_at: now_rfc3339(),
        git_commit: git_commit(root),
        dataset: dataset.display().to_string(),
        claims: statuses,
    };
    let json = serde_json::to_string_pretty(&sf).unwrap();
    if let Err(e) = std::fs::write(status_path(root), json + "\n") {
        eprintln!("cannot write status.json: {e}");
        return 2;
    }
    let (mut p, mut f, mut s) = (0, 0, 0);
    for c in &sf.claims {
        for r in &c.checks {
            match r.status.as_str() {
                "passed" => p += 1,
                "skipped" => s += 1,
                _ => f += 1,
            }
        }
    }
    println!("checks: {p} passed, {f} failed/timeout/error, {s} skipped -> {}", status_path(root).display());
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(cmd: &str, needs: &[&str], t: Option<u64>) -> Evidence {
        Evidence {
            kind: "check".into(),
            cmd: Some(cmd.into()),
            needs: needs.iter().map(|s| s.to_string()).collect(),
            timeout_s: t,
            ..Default::default()
        }
    }

    #[test]
    fn pass_fail_skip_timeout() {
        let d = tempfile::tempdir().unwrap();
        let ds = d.path().join("ds");
        std::fs::create_dir(&ds).unwrap();
        let ok = run_check(&ev("echo hello", &[], None), d.path(), &ds);
        assert_eq!(ok.status, "passed");
        assert!(ok.output_tail.iter().any(|l| l.contains("hello")));
        let bad = run_check(&ev("exit 3", &[], None), d.path(), &ds);
        assert_eq!((bad.status.as_str(), bad.exit_code), ("failed", Some(3)));
        let sk = run_check(&ev("echo x", &["NOPE.ISO"], None), d.path(), &ds);
        assert_eq!(sk.status, "skipped");
        assert!(sk.skipped_reason.unwrap().contains("NOPE.ISO"));
        let to_cmd = if cfg!(windows) { "ping -n 6 127.0.0.1 >NUL" } else { "sleep 5" };
        let t0 = Instant::now();
        let to = run_check(&ev(to_cmd, &[], Some(1)), d.path(), &ds);
        assert_eq!(to.status, "timeout");
        assert!(t0.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn dataset_env_exported() {
        let d = tempfile::tempdir().unwrap();
        let cmd = if cfg!(windows) { "echo %CARIN_DATASET%" } else { "echo $CARIN_DATASET" };
        let r = run_check(&ev(cmd, &[], None), d.path(), d.path());
        assert!(r.output_tail.join("").contains(d.path().to_string_lossy().as_ref()));
    }

    #[test]
    fn tail_keeps_last_20() {
        let s: String = (0..50).map(|i| format!("l{i}\n")).collect();
        let t = tail(s.as_bytes());
        assert_eq!(t.len(), 20);
        assert_eq!(t[19], "l49");
    }

    #[test]
    fn rfc3339_shape() {
        let s = now_rfc3339();
        assert_eq!(s.len(), 20);
        assert!(s.ends_with('Z'));
    }
}
