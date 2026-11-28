# `dbq/` — CC-93 disassembly text (not evidence)

Hand-assisted m68k disassembly of the Philips CARIN CC-93 `dbq` modules, kept as a reading aid.

**Do not cite these listings as proof.** Rendering errors are known: the `dbd` jump table shows up as
fake `ori.b` instructions and the `x2` scale on the table-read instruction is missing, which gave wrong
command IDs on a first pass (see `docs/carindb/06-objectives-roadmap.md` §4 item 17).

To claim something about this firmware:

1. extract the real module from `dataset/NAV_SW(v32).iso` with `tools/firmware/os9_modules.py`;
2. read it in Ghidra (processor `68000`/`68040` as appropriate, OS-9 traps fixed with
   `tools/firmware/ghidra_fix_os9_traps.py`);
3. record the module, hash and address in the evidence registry (`evidence/`, `kind = "firmware"`).

The CC-93 reads CDs only. A conclusion that rests on it alone is at most `partial` in the registry.
