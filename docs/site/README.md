# docs/site: visual documentation

Static site: hand-written HTML, one shared `style.css`, inline SVG. No build step, no JavaScript, no
external requests (no CDN, no web fonts), so it works from a local file and offline. Open `index.html`.

Everything is English and restates `docs/carindb/*.md` and `docs/fw/*.md`; no technical claim is added.
Items the docs mark PARTIAL, UNKNOWN or open are drawn in a distinct style (hatched or dotted, with a
letter and a legend), never as certain. Disagreements between docs are in [`CONFLICTS.md`](CONFLICTS.md).

| Page | Content |
|---|---|
| `index.html` | what CARiN is, decoded vs open, discs, status legend |
| `disc-layout.html` | ISO image, `DB_0`/`DB_1`, 512 vs 2048 B units, block header, superblock, `BLOCK_MAP` |
| `block-types.html` | every block type as a table and a pointer graph |
| `road-graph.html` | tile sections, segment record, nodes, twins, levels, turn restrictions |
| `cf1-codec.html` | CF=1 bit-packing, passes, sub-revision switch |
| `coordinates.html` | lon/lat frame, tile frame, lookup, parcel pointers |
| `firmware.html` | CC-93 and RoadRunner, provenance, "weak evidence" badges |
| `status.html` | block type x status x disc matrix |

## Status encoding

Blue solid = verified, amber hatched = partial, violet dotted/dashed = unknown or open, double struck =
disproved (negative knowledge). Each is also a letter (V, P, ?, X) or a word, so colour is never the
only cue. A "weak evidence" badge marks CC-93-only or hand-read-disassembly statements as defined in
`docs/fw/03-firmware-provenance.md` section 4 and `docs/carindb/06-objectives-roadmap.md`. Light and dark
themes follow `prefers-color-scheme`.

## Regenerating the status matrix from `evidence/` output

The matrix in `status.html` is currently hand-built from the docs. It is between the markers
`<!-- matrix:start -->` and `<!-- matrix:end -->`, and its data is the JSON in
`<script type="application/json" id="matrix-data">`. That script is inert data (nothing executes it).

1. Produce a JSON file of the same shape from the evidence output. The `evidence/` directory did not exist
   in this worktree, so its output format is not assumed here; write a small converter that emits:

   ```json
   {
     "generated_from": "evidence/ run id or date",
     "discs": [{"id": "21708", "label": "DVD 21708"}],
     "rows": [{
       "type": "0x00", "role": "text", "status": "p",
       "blocks_dvd_21708": "91,756",
       "discs": {"21708": "c"},
       "open": "text", "docs": "text"
     }]
   }
   ```

   `status`: `v` verified, `p` partial, `u` unknown/open, `a` absent type. Disc cells: `c` check reported,
   `p` blocks listed without a check, `a` absent, `-` not stated. Rows and discs may be added freely.
2. Validate: `python docs/site/tools/regen_status.py --check MATRIX.json`
3. Rewrite the page: `python docs/site/tools/regen_status.py MATRIX.json`
   (replaces the table between the markers and the JSON block; everything else is untouched).
4. To start from the current data: `python docs/site/tools/regen_status.py --extract > MATRIX.json`.

Text fields are plain text (the script escapes them); avoid `&` and `<` in them.

## Checks

Pages are written as well-formed XML so a plain XML parser validates them; each SVG carries `<title>`
and `<desc>`. A quick check:

```
python -c "import re,sys;from xml.dom import minidom as m;t=open('index.html',encoding='utf-8').read();m.parseString(re.sub(r'^<!doctype html>\s*','',t).encode())"
```

Relative links must resolve (`href` targets exist in this folder), and there must be no `http` references.
