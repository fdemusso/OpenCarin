# Evidence registry

The single source of truth for what this project knows about CARiN databases and the
navigation firmware. Prose in `docs/` explains; this registry **decides**. A statement is only
`verified` when a command in the registry reproduces it.

## Claim file format

One TOML file per area in `claims/` (`architecture`, `geo`, `road`, `codec`, `tmc`, `firmware`).
Each `[[claim]]` table:

| key | type | meaning |
|---|---|---|
| `id` | string | stable ID: `<AREA>-<NNNN>`, never reused (e.g. `GEO-0007`); the area is the file name in capitals or its short form (`architecture` → `ARCH`, `firmware` → `FW`) |
| `statement` | string | one falsifiable sentence, in English |
| `status` | enum | `verified`, `partial`, `unknown`, `hypothesis`, `refuted` (see below) |
| `scope.discs` | list of strings | CD-IDs the claim was checked on (see `docs/carindb/09-known-discs.md`) |
| `scope.db_rel` | list of ints | DB-REL values covered |
| `scope.units` | list of strings | `cc93`, `roadrunner`, `mk3`, or empty for pure disc data |
| `docs` | list of strings | `path#anchor` of the prose that explains the claim |
| `source` | string | where the claim first came from (`own`, `issue #N`, `PR #N`, `QGIS_VDO`, ...) |
| `notes` | string | optional caveats |
| `[[claim.evidence]]` | table list | proof, see below |

### Evidence entries

`kind = "check"`: a command that must exit 0 on a clean checkout with the dataset present.

| key | meaning |
|---|---|
| `cmd` | shell command, run from the repo root |
| `needs` | list of dataset files it reads (relative to `dataset/`), so the runner can skip if absent |
| `timeout_s` | optional |
| `disc` | optional CD-ID (digits) the check covers, e.g. `"21734"`. Needed when the image file name does not contain the CD-ID (`High_2019_WE_SC_SL.bin` is CD-ID 21734). Without it the runner falls back to matching the CD-ID as a substring of the `needs` file names |

`kind = "firmware"`: a pointer into a real binary, never into hand-disassembled text.

| key | meaning |
|---|---|
| `binary` | file name in `firmware_extracted/` or the module extracted from `NAV_SW(v32).iso` |
| `sha256` | hash of that binary |
| `address` | address(es) in Ghidra's listing |
| `what` | what the instruction sequence shows |

`kind = "external"`: a contributor observation nobody here re-ran. Cannot carry `verified`. Keys: `ref` (free text: issue/PR, contributor, disc, doc section) and optional `url`.

### Status rules

- `verified`: at least one `check` evidence that passed on the last run, on every disc in `scope.discs` (a disc is covered by a passing check whose `disc` equals it, or, when `disc` is absent, whose `needs` file name contains it).
- `partial`: structure known, meaning not; or verified on fewer discs than the claim is stated for.
- `hypothesis`: plausible, no proof. Never build on it.
- `unknown`: explicitly not determined.
- `refuted`: proven false. Keep the claim with the evidence that killed it.
- A claim resting only on firmware text read by hand, on CC-93 alone, or on a contributor's word
  is at most `partial`.
- Scope is part of the claim: a statement verified on DB-REL 34 DVDs says nothing about DB-REL 22/26
  until a check passes there.

## Runner

`tools/evidence` (Rust) runs the checks, writes `evidence/status.json` and fails if a `verified` claim has no
passing check. Identical commands run once and their result is shared by every claim that lists them (the
disc scans are the expensive ones). Default is `--jobs 1`: the disc scans are memory and I/O heavy.

The heavy disc checks are the Rust subcommands of `tools/discverify` (`layout`, `system-blocks`, `frame-poi`, `subrel`,
`tmc-index`, `tmc-locations`, `oracle-type00`, `oracle-scale-layers`, `tile00-relayout`, `road-0e-links`,
`house-numbers`; see `tools/discverify/README.md`); no check in the registry runs longer than about 20 s. Build both tools once:

```
cargo build --release --manifest-path tools/evidence/Cargo.toml
cargo build --release --manifest-path tools/discverify/Cargo.toml
CARIN_DATASET=$PWD/dataset tools/evidence/target/release/evidence run
tools/evidence/target/release/evidence check
tools/evidence/target/release/evidence report --out docs/evidence --html docs/site/evidence.html --status-html docs/site/status.html
```
