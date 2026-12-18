# Firmware Provenance — which unit reads which disc

> **Status (registry): the platform strings are verified (FW-0022); "RR reads the DVDs, CC-93 cannot" is partial (FW-0023, inference from the DVD stack modules); "routing never reads `0x00`–`0x03`" is refuted (FW-0024).** Read this before citing firmware as evidence.
> Every firmware in this repo comes from one BMW update CD, `dataset/NAV_SW(v32).iso`
> (`/abstract`: `BMW Release_08.01`). That CD carries the software for **several hardware
> generations**, and they do not all read the same discs.

## 1. Platforms on `NAV_SW(v32).iso`

| Folder | Platform | CPU / OS | Medium it reads | Identifying strings |
|---|---|---|---|---|
| `/CC93_/0560/nav_sw_load` | **Philips CARIN CC-93** | m68k / OS-9 | CD, one `/carindb` file (`/NVCC93/nv_db` = `carindb 8`) | `(c) PHILIPS,Eindhoven CARIN CC-93 system`, `Copyright: 1993 Philips Electronics N.V.` |
| `/Mk2C/*`, `/Mk2M/*` | Mk2 | m68k / OS-9 | CD | — |
| `/Mk3/*` (`bsw_load`, `usw_load`) | Mk3 (`Carin Mk3 TSW`, 2003) | MIPS32 / OS-9000 | CD | `release: 1.27 (SPIL3A)` |
| `/V_2/RR/*` (`navboot`, `bsw2`) | **VDO Dayton RoadRunner (RR)** | MIPS32 / OS-9000 | **DVD-9** (`dvd`, `dr_atapi`, `ssp_dvd`, `fm_xcd` modules in `navboot`) | `VDO Dayton RoadRunner TSW … (RRASIC)`, `Siemens VDO Automotive RoadRunner DVD-9 is used` |
| `/PSH4/*`, `/V_2/PSH4/*` | SH-4 / Windows CE image (`Nk.fli`) | SH-4 / WinCE | not established | `SWLInstallSh4.dll` |

`sw_rel.tbl` release fields: RR `0101/BMWC01S` = `1000`, RR `0103/BMWOCN` = `2340`, Mk3 `0127` = `0630`.

## 2. Which firmware matches our discs

`dataset/NAV_DB_21708.ISO` (`/ABSTRACT`: `Medium: Master DVD9`, 2015; `/BIBLIOGR`:
`CD-ID 21708 DB-REL 34 BSW-REL 10 11`) and `High_2019_WE_SC_SL.bin` (CD-ID 21734) are
DVD-9 discs with the `/DB/DB_0` + `/DB/DB_1` split layout.

- **RR is the platform that reads them.** It is the only one with a DVD stack, and its
  `bsw2` carries the whole database/route-planner set (§3). Its release `1000` probably
  matches `BSW-REL 10` (inferred from the number, not verified).
- **CC-93 cannot read them**: CD-only hardware, a single `/carindb` file, and it predates
  block types `0x1C`–`0x1E` and the DB-REL ≥ 23 passes.
- The README line "MK4 (DVD, Hitachi SH-4)" is **not supported** by this CD: the DVD
  database reader here is MIPS (RR). The role of the SH-4/WinCE image is not established.

## 3. Database / routing modules per platform

| Module | CC-93 (m68k) — listings in `dbq/`, `rpmod/` | RR `bsw2` (MIPS) — offset in `bsw2` |
|---|---|---|
| `rpmod` (route planner) | `dbq/rpmod.asm` (~134 KB module) | `0x110cf0`, 0x8e040 B (~581 KB) |
| `dbq` (query engine) | `dbq/dbq.asm` | `0x0b7ee0` |
| `dbd` / `dbc` | `dbq/dbd.asm`, `dbq/dbc.asm` | `0x0ae168` / `0x065578` |
| `db_pub` / `pbp` (block decoders) | `dbq/pbp.asm`, excerpt `docs/fw/m68k_pbp_decoders.asm` | `db_pub` `0x0917c8` |
| `dbpa`, `db_bh_read`, `db_con` | — / partial | `0x028a78`, `0x09f938`, `0x076700` |
| `hdlbsi`, `update_carloc`, `gd_man`, `gd_bjl`, `mm`, `hdltmc`, `tpd` | partial | present |

Enumerate with `python tools/firmware/os9_modules.py firmware_extracted/V_2_RR_0101_BMWC01S_app_sw_bsw2` (the extracted modules are in `firmware_extracted/`; older notes and the default path of `tools/firmware/mips_dis.py` say `build/fw/`).

RR `db_pub`'s CF=1 BLOCK_TYPE dispatch (which decoder handles which type) is printed by
`python tools/firmware/rr_cf1_dispatch.py`; the scale-layer decoder read from it is in
[`../carindb/04-cf1-codec.md`](../carindb/04-cf1-codec.md) §9.11.11. The Mk3 `db_pub` has a
different dispatcher that this script does not find.

The MIPS `db_pub` listings in `docs/fw/mips_*.asm` were traced on **Mk3** `bsw_load`
(`tools/firmware/mips_dis.py`, `CARIN_FW2`); the CF=1 codec they describe decodes the
DVDs, so Mk3 and RR share it.

## 4. Consequences for the docs

- Everything marked **FW** from `rpmod.asm` / `dbq.asm` / `dbd.asm` / `dbc.asm` / `pbp` is
  **CC-93** evidence: a BMW firmware of an older generation, same CARiN family. Treat it as
  a hint for DB-REL 34, not as proof. Data checks (cross-disc, OSM) decide.
- Firmware conclusions that were overturned by data came from CC-93 only: "`0x0E` is the
  routing graph", "`can_traverse` always returns 1", "`rpmod` never reads `0x00` records"
  (the last is registry FW-0024, refuted; ROAD-0052 refuted).
- The route planner of the unit that reads our DVDs is RR `rpmod`. First results:
  [`04-rr-rpmod-edge-record.md`](04-rr-rpmod-edge-record.md).

## 5. What the RR unit checks on a disc (2026-12-18, `/V_2_RR_0101_BMWC01S_app_sw_bsw2`, partial)

Read in Ghidra on the real module (addresses are file offsets, claims FW-0068, FW-0070, FW-0071, FW-0072; sha256
`98afaf12...6fd2`). Callee bodies (seek, read, `strncmp`, `sscanf`, `atoi`) were identified by their arguments only and the
string addresses assume `s8 = 0xa7928`, inferred from the offsets.

1. The wrapper `0xa008c` answers message code 8 of a dispatcher (`0x9ff3c`, jump table `0x9ff6c`) and returns the result of `0xa1104`.
2. `0xa1104` reads the ISO volume descriptor (seek `0x8000`, 2048 bytes; fewer bytes gives error 5), requires the volume identifier
   (+0x28) to begin with `NAV_DB` (otherwise error 6), takes the bibliographic file name from +0x308 (`BIBLIOGR` on both DVDs),
   opens it under `/c0/_129_/cd` (failure gives error 5) and calls `0xa3f0c`.
3. `0xa3f0c` accepts when the number read after `DB-REL` is at least 14 and below 33, or when a value in the `BSW-REL` list (cut
   at the first `.`) equals the text of the constant 11. A DB-REL 34 disc such as 21734 gets in through the second rule; its
   `/BIBLIOGR` reads `BSW-REL 10 11`. A zero result gives error 5.
4. `0xa4614` reads `CD-ID` as `CD-ID%d` and keeps the low 16 bits; `0xa1104` stores it in the volume structure without comparing it.
5. Nothing in this path writes to the disc, a file or non-volatile memory.

Not found: a comparison of the CD-ID or the edition with an earlier disc, and what the sender of message 8 (another module) does with
error 5 or 6. FW-0069 stays `unknown`. The second module copy (strings at `0xafd97`) was not read.

Consequence for writing a disc: keep the volume name `NAV_DB...`, the `BIBLIOGR` file, a `BSW-REL` list that contains `11`
(or a DB-REL between 14 and 32) and an unchanged block layout; everything else about acceptance has to be learnt from a unit
(see [`../STEP0-burn-unmodified.md`](../STEP0-burn-unmodified.md)).
