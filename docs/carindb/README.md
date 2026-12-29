# CarinDB Blueprint — Agent Knowledge Base

Reverse-engineering knowledge base for the **CarinDB** binary map format
(BMW MK4 / CARiN navigation), in task-scoped parts so a reader (or an AI agent) can load
only the part relevant to the task. This is the only copy of the documentation: the old
monolithic blueprint was removed on 2026-11-23.

> **Analyzed media**: `dataset/NAV_DB_21708.ISO` — BMW MK4 / CARiN, CD-ID 21708,
> compile date 2015-08-04. All multi-byte values are **Big-Endian**.
> Dataset disc images and firmware dumps are on
> [Google Drive](https://drive.google.com/drive/folders/1KZH93y9ltZBkkjlIm-hBnoqKcCdnsqJa?usp=sharing).

## How to read these docs (agent guide)

The prose here explains; the **evidence registry** ([`../../evidence/`](../../evidence/README.md)) decides.
Every claim there has one status:

- **verified** — a command in the registry reproduces it on every disc listed in its scope. Trust and build on it, inside that scope.
- **partial** — structure known, field *semantics* not; or verified on fewer discs than the sentence implies. Do **not** assume meaning.
- **hypothesis** — plausible, unproven. Never build on it.
- **unknown** — explicitly not determined. Do not guess silently.
- **refuted** — proven false. Do not re-attempt (see part 5).

Older markers in these files (`VERIFIED`, `RESOLVED`, `PARTIAL`, ✅ 🟡 ❓) predate the registry and are being replaced claim by claim.
A statement without a registry ID is background, not established fact.

Load order for a cold agent: start here, then jump to the part matching your task.

## Parts

| # | File | Scope | Status |
|---|---|---|---|
| 0 | this README | Index, dataset, forum-note corrections | — |
| 1 | [`01-architecture.md`](01-architecture.md) | Filesystem, generic block layout, superblock/schema, system blocks, text encoding | mostly verified on DVD 21708 (`architecture.toml`: 34 verified, 13 partial, 1 hypothesis, 3 unknown, 2 refuted) |
| 2 | [`02-geo.md`](02-geo.md) | Coordinate system, bounding boxes, POI/feature georeferenced records | frame, quadtree and `0x06` records verified on 21708; layer parameters, category codes partial / hypothesis (`geo.toml`: 14 verified, 11 partial, 3 hypothesis, 2 unknown, 1 refuted) |
| 3 | [`03-road-network.md`](03-road-network.md) | Road graph `0x00`–`0x03` (§6.7), street-name directory `0x0E`, address indexes, house numbers | `0x0E` directory and `0x04` verified on 21708; most `0x00` field meanings partial (`road.toml`: 13 verified, 29 partial; open items in part 6) |
| 4 | [`04-cf1-codec.md`](04-cf1-codec.md) | `COMPRESSION_FLAG=1` decoder, found in original firmware | `0x00` and the six scale layers verified on 21708, `0x0E` sampled (partial), DB-REL < 34 untested (`codec.toml`) |
| 5 | [`05-failed-attempts.md`](05-failed-attempts.md) | Every codec hypothesis that was falsified | ⛔ NEGATIVE KNOWLEDGE |
| 6 | [`06-objectives-roadmap.md`](06-objectives-roadmap.md) | Status per block type, corrected conclusions, prioritized roadmap | 🎯 OPEN (rewritten 2026-09-28) |
| 7 | [`07-toolchain.md`](07-toolchain.md) | Parser library + scripts reference | 🔧 REFERENCE |
| 8 | [`08-qgis-vdo-handoff.md`](08-qgis-vdo-handoff.md) | Notes for QGIS_VDO (Italian) | 🔧 REFERENCE |
| 9 | [`09-known-discs.md`](09-known-discs.md) | Every disc the findings rest on: CD-ID, DB-REL, unit, contributor, superblock dumps | 🔧 REFERENCE |

## One-paragraph orientation

CarinDB is an ISO 9660 image whose real payload is a single virtual sector space
(`DB_0` + `DB_1`, 512-byte sectors) covered 100% by a chain of typed **blocks**.
The root/superblock holds the *schema* (a `RECORD_SIZE_TABLE`), not table pointers.
The road network is not global tables but **parcels** with block-local 16-bit
pointers. Coordinates are a linear (non-Mercator) lon/lat grid (verified on DVD 21708, GEO-0001).
30% of blocks use `COMPRESSION_FLAG=1`, which is **not compression** but
structure-driven bit-packing; its decoder was recovered from the navigation-unit
firmware and passes its oracles on DVD 21708 for `0x00` and `0x14`–`0x16`, `0x1C`–`0x1E` (`0x0E`: sampled) (parts 4 & 5).
The CF=1 sub-revision is read from superblock `+0x22` (FW-0009 verified, FW-0011 partial); `calibrate()` gives a derived value (9 where `+0x22` is 0x60). Discs span DB-REL 22, 26 and 34, on DVD and CD,
with different unit sizes and record sizes; they are listed in [`09-known-discs.md`](09-known-discs.md).
Firmware evidence comes from two BMW platforms — the CC-93 (m68k, CD) and the
RoadRunner (MIPS, DVD) that reads these discs; see [`../fw/03-firmware-provenance.md`](../fw/03-firmware-provenance.md).

## §0 — Corrections to forum notes (`dataset/context.md`)

Prior community notes contained errors; corrected against the dump:

| Forum claim | Dump verification | Outcome |
|---|---|---|
| "1 sector = 2048 bytes" | `BLOCK_ID.sector * 512 == offset` for 315,095/315,095 blocks | ❌ on the DVD the CARINdb sector is **512 B** (2048 is the *ISO* sector). ⚠️ CD discs with a single `/carindb` usually use 2048 (`carinet16s2048` in `ABSTRACT`), but a 2007 Master CD with DB-REL 34 uses 512 (`carinet16s512`), so the unit is probed, see `01-architecture.md` §1 |
| "block from 1 to 8 sectors" | observed lengths 1..96 | ❌ length field = 1 byte, max observed 96 sectors (48 KiB) on DVD 21708 (ARCH-0007). ⚠️ It does hold on the 2013/14 CDs: at most 8 sectors of 2048 bytes (`09-known-discs.md`) |
| "BLOCK_ID = 0x01030000 → block #3" | `0x00000304` = sector 3, 4 sectors | ⚠️ forum example was little-endian; rule `sector<<8 \| len` is correct |
| "UNCOMPRESSED_SIZE (1 byte)" | `us*512 == len(payload)+8` on all compressed blocks | ✅ expressed **in 512-B sectors**, not bytes |
| "Sector 0 = character set" | sector 0 = block type `0x12` (root) | ❌ it is the **root/superblock** |
| "Sector 1 = CD info" | CD-info block is at **sector 2**, type `0x13`, zlib | ⚠️ off-by-one on the DVDs; true on the 2013/14 CDs and CD-ID 5944, sector 1, not compressed (ARCH-0079, ARCH-0016) |
