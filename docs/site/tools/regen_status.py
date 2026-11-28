#!/usr/bin/env python3
"""Regenerate the block type x status x disc matrix in docs/site/status.html.

Usage:
    python docs/site/tools/regen_status.py MATRIX.json        # rewrite status.html in place
    python docs/site/tools/regen_status.py --extract           # print the JSON now embedded in status.html
    python docs/site/tools/regen_status.py --check MATRIX.json # validate only

MATRIX.json has the same shape as the <script id="matrix-data"> block in status.html
(see docs/site/README.md). Standard library only; the site itself needs no build step.
"""
import html
import json
import re
import sys
from pathlib import Path

PAGE = Path(__file__).resolve().parent.parent / "status.html"
STATUSES = {"v": "Verified", "p": "Partial", "u": "Unknown / open", "a": "n/a"}
CELLS = {"c": ("st-v", "chk"), "p": ("st-a", "listed"), "a": ("st-n", "absent"), "-": (None, "-")}
START, END = "<!-- matrix:start -->", "<!-- matrix:end -->"
JSTART, JEND = '<script type="application/json" id="matrix-data">', "</script>"


def validate(data):
    ids = [d["id"] for d in data["discs"]]
    for r in data["rows"]:
        if r["status"] not in STATUSES:
            raise ValueError("bad status %r for %s" % (r["status"], r["type"]))
        for d in ids:
            if r["discs"].get(d, "-") not in CELLS:
                raise ValueError("bad disc cell %r for %s/%s" % (r["discs"].get(d), r["type"], d))


def render_table(data):
    e = html.escape
    ids = [d["id"] for d in data["discs"]]
    head = "".join("<th>%s</th>" % e(h) for h in ["Type", "Role", "Status"] + [d["label"] for d in data["discs"]] + ["Open items", "Docs"])
    out = []
    for r in data["rows"]:
        cells = ['<td><code>%s</code></td>' % e(r["type"]), "<td>%s</td>" % e(r["role"]),
                 '<td><span class="st st-%s">%s</span></td>' % (r["status"], STATUSES[r["status"]])]
        for d in ids:
            cls, txt = CELLS[r["discs"].get(d, "-")]
            cells.append('<td>%s</td>' % ('<span class="st %s">%s</span>' % (cls, txt) if cls else txt))
        cells.append("<td>%s</td><td>%s</td>" % (e(r["open"]), e(r["docs"])))
        out.append("<tr>%s</tr>" % "".join(cells))
    return ('<div class="tbl-scroll"><table><caption>Block type by status by disc (generated from the JSON block below)</caption>'
            "<thead><tr>%s</tr></thead><tbody>%s</tbody></table></div>" % (head, "".join(out)))


def render_json(data):
    return json.dumps(data, indent=1, ensure_ascii=False).replace("</", "<\\/")


def splice(page, data):
    validate(data)
    a, b = page.index(START) + len(START), page.index(END)
    page = page[:a] + "\n" + render_table(data) + "\n" + page[b:]
    a = page.index(JSTART) + len(JSTART)
    b = page.index(JEND, a)
    return page[:a] + "\n" + render_json(data) + "\n" + page[b:]


def extract(page):
    a = page.index(JSTART) + len(JSTART)
    b = page.index(JEND, a)
    return json.loads(page[a:b].replace("<\\/", "</"))


def main(argv):
    page = PAGE.read_text(encoding="utf-8")
    if argv[:1] == ["--extract"]:
        print(json.dumps(extract(page), indent=1, ensure_ascii=False))
        return 0
    check = argv[:1] == ["--check"]
    path = argv[1] if check else (argv[0] if argv else None)
    if not path:
        print(__doc__)
        return 2
    data = json.loads(Path(path).read_text(encoding="utf-8-sig"))
    validate(data)
    if not check:
        PAGE.write_text(splice(page, data), encoding="utf-8", newline="\n")
        print("rewrote", PAGE)
    else:
        print("ok:", len(data["rows"]), "rows")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
