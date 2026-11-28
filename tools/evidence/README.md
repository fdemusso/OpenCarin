# evidence

Runner for the evidence registry in `evidence/` (format: `evidence/README.md`).
Standalone Rust crate; the binary is called `evidence`.

```
cd tools/evidence && cargo build --release
./target/release/evidence <command>        # or: cargo run -- <command>
```

The repository root is found by walking up from the current directory to the first one that
contains `evidence/claims/`; override with the global `--root DIR`.

| command | what it does |
|---|---|
| `validate` | Parses `evidence/claims/*.toml` (files starting with `_` are skipped). Checks unique IDs, `<AREA>-<NNNN>` with area equal to the file name, status enum, `verified` needs a `check` evidence, `firmware` needs `binary`/`sha256`/`address`, unknown keys. Prints `file:ID: message`, exit 1 on errors. |
| `run [--only PREFIX] [--jobs N] [--dataset DIR]` | Runs every `check` from the repo root via `cmd /C` (Windows) or `sh -c`, in parallel. Per-check `timeout_s` (default 600). A check is `skipped` if any `needs` file is missing under the dataset dir (`--dataset`, else `$CARIN_DATASET`, else `./dataset`; exported to children as `CARIN_DATASET`). Writes only `evidence/status.json`. |
| `check` | Reads `status.json`; exit 1 if a `verified` claim has no passing check, or a disc in `scope.discs` is not covered. A disc is covered when a passing check declares `disc = "<CD-ID>"` equal to it; a check without `disc` covers a disc when a `needs` file name contains the CD-ID. Claims without discs only need one passing check. |
| `report --out DIR` | Writes `status-matrix.md`, `claims-without-proof.md`, `matrix.json` (stable key order, no timestamp). Uses `status.json` for proof if present, else declared `check` evidence. |
| `firmware-verify [--fw-dir DIR] [--strict]` | Recomputes sha256 of `firmware_extracted/<binary>`; exit 1 on mismatch (and on missing with `--strict`). |

Typical flow: `evidence validate && evidence run && evidence check && evidence report --out docs/evidence`.

`status.json` records, per claim: id, declared status, scope discs, and per check the command,
`needs`, result (`passed`, `failed`, `timeout`, `skipped`, `error`), exit code, duration, skip
reason and the last 20 lines of combined stdout/stderr; plus timestamp and git commit.

## Tests

`cargo test` (unit tests for schema and status rules, plus `tests/e2e.rs`, an end-to-end run in a
temp repo with a passing, a failing and a skipped check; no dataset needed).

## Limitations

- On timeout only the shell process is killed; grandchildren may keep running.
- stdout and stderr are merged in arrival order, not strictly interleaved.
- Disc coverage is an explicit `disc` key, else a name-substring heuristic on `needs`.
