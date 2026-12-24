#!/usr/bin/env python3
"""Collects the licences of every library that ends up inside the game.

Usage: tools/licences.py [OUT]     (default: THIRD-PARTY.txt next to Cargo.toml)

The list covers all systems the game is built for. Identical texts are printed once, with the libraries they belong to.
"""
import json, os, re, subprocess, sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TARGETS = ["x86_64-pc-windows-msvc", "x86_64-unknown-linux-gnu", "aarch64-apple-darwin", "x86_64-apple-darwin"]
# The licence chosen where a library offers several, in order of preference.
LIKED = ["MIT", "Zlib", "Apache-2.0", "BSD-3-Clause", "BSD-2-Clause", "ISC", "BSL-1.0", "0BSD", "CC0-1.0", "Unlicense", "Unicode-3.0", "MPL-2.0"]

MIT = """The MIT License, which holds for those marked MIT:

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation
files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy,
modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the
Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the
Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE
WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR
COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE,
ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE."""


def used(target):
    """Libraries linked into the game for one system, without those that only help to build it."""
    m = json.loads(subprocess.run(["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", target], cwd=ROOT, check=True, capture_output=True, text=True).stdout)
    nodes = {n["id"]: n for n in m["resolve"]["nodes"]}
    packages = {p["id"]: p for p in m["packages"]}
    start = next(p["id"] for p in m["packages"] if p["name"] == "mundarium")
    seen, todo = set(), [start]
    while todo:
        i = todo.pop()
        if i in seen:
            continue
        seen.add(i)
        for d in nodes[i]["deps"]:
            # Procedural macros run while building and leave nothing of themselves behind.
            if any(k["kind"] is None for k in d["dep_kinds"]) and not any("proc-macro" in t["kind"] for t in packages[d["pkg"]]["targets"]):
                todo.append(d["pkg"])
    return {i: packages[i] for i in seen if packages[i]["source"]}


def chosen(expression):
    parts = set(re.split(r"\s+(?:OR|AND)\s+|/|[()]", expression or ""))
    if " AND " in (expression or ""):
        return expression
    for l in LIKED:
        if l in parts:
            return l
    return expression


def text(p, licence):
    d = os.path.dirname(p["manifest_path"])
    names = sorted(n for n in os.listdir(d) if re.match(r"(?i)(licen[cs]e|copying|unlicense|notice|copyright)", n) and os.path.isfile(os.path.join(d, n)))
    key = {"MIT": "mit", "Apache-2.0": "apache", "Zlib": "zlib"}.get(licence, "")
    fit = [n for n in names if key and key in n.lower()] or [n for n in names if not re.search(r"(?i)apache|unlicense", n)] or names
    if p.get("license_file") and not fit:
        fit = [p["license_file"]]
    return "\n\n".join(open(os.path.join(d, n), encoding="utf-8", errors="replace").read().strip().replace("\r\n", "\n") for n in fit)


def main():
    out = sys.argv[1] if len(sys.argv) > 1 else os.path.join(ROOT, "THIRD-PARTY.txt")
    all_ = {}
    for t in TARGETS:
        all_.update(used(t))
    groups, bare = {}, []
    for p in sorted(all_.values(), key=lambda p: (p["name"], p["version"])):
        l = chosen(p["license"])
        body = text(p, l)
        name = f'{p["name"]} {p["version"]}'
        if not body:
            bare.append((name, l, ", ".join(p["authors"]), p["repository"] or ""))
            continue
        groups.setdefault((l, re.sub(r"\s+", " ", body)), (body, []))[1].append((name, p["repository"] or ""))
    with open(out, "w", encoding="utf-8", newline="\n") as f:
        f.write("Mundarium contains the libraries listed below. Each keeps its own licence.\nMade by tools/licences.py from Cargo.lock.\n")
        for (l, _), (body, who) in sorted(groups.items(), key=lambda g: g[1][1][0]):
            f.write("\n" + "=" * 100 + f"\n{l}\n")
            for n, r in who:
                f.write(f"  {n}  {r}\n")
            f.write("\n" + body + "\n")
        if bare:
            f.write("\n" + "=" * 100 + "\nLibraries published without a file with the text of their licence\n")
            for n, l, a, r in bare:
                f.write(f"  {n}  {l}  {a or 'its authors'}  {r}\n")
            f.write("\n" + MIT + "\n")
    kinds = {}
    for p in all_.values():
        kinds[chosen(p["license"])] = kinds.get(chosen(p["license"]), 0) + 1
    print(len(all_), "libraries:", ", ".join(f"{n}x {k}" for k, n in sorted(kinds.items(), key=lambda k: -k[1])))
    print("without a text:", ", ".join(b[0] + " (" + str(b[1]) + ")" for b in bare) or "none")


main()
