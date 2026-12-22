#!/usr/bin/env python3
"""Writes assets/licenses.txt: every library built into BIMCraft on Windows, macOS or Linux,
its license, and the license texts its package carries (each different text once).

Run from the project folder after a change to Cargo.lock:  python3 make-licenses.py
The test `the_license_list_names_every_library` says when it is out of date."""
import hashlib, json, os, re, subprocess, sys

TARGETS = ["x86_64-unknown-linux-gnu", "x86_64-pc-windows-msvc", "aarch64-apple-darwin", "x86_64-apple-darwin"]
EXTRA = {"epaint_default_fonts": ["fonts/OFL.txt", "fonts/UFL.txt", "fonts/Hack-Regular.txt", "fonts/emoji-icon-font-mit-license.txt"]}
FILES = re.compile(r"^(LICEN[CS]E|COPYING|COPYRIGHT|NOTICE|UNLICENSE)", re.I)


def shipped(target):
    """Packages reached from BIMCraft through normal dependencies (what goes into the program)."""
    out = subprocess.run(["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", target],
                         check=True, capture_output=True, text=True).stdout
    m = json.loads(out)
    nodes = {n["id"]: n for n in m["resolve"]["nodes"]}
    pk = {p["id"]: p for p in m["packages"]}
    root = m["resolve"]["root"]
    seen, todo = set(), [root]
    while todo:
        i = todo.pop()
        if i in seen:
            continue
        seen.add(i)
        for d in nodes[i]["deps"]:
            if any(k["kind"] is None for k in d["dep_kinds"]):
                todo.append(d["pkg"])
    seen.discard(root)
    return {pk[i]["name"] + " " + pk[i]["version"]: pk[i] for i in seen}


# where a package carries no license text: the usual text of each license it offers, as other
# packages carry it (found by its first words)
STARTS = {"MIT": "Permission is hereby granted, free of charge", "Apache-2.0": "Apache License", "Unlicense": "This is free and unencumbered",
          "BSL-1.0": "Boost Software License", "Zlib": "This software is provided 'as-is'",
          "CC0-1.0": "CC0 1.0 Universal"}


def usual(lic, texts, order, pkgs):
    got = []
    for name, start in STARTS.items():
        if re.search(r"\b" + re.escape(name) + r"\b", lic):
            n = None
            if True:
                import glob
                # (other packages on this computer carry it when none of BIMCraft's does)
                for folder in [os.path.dirname(p["manifest_path"]) for p in pkgs.values()] + sorted(glob.glob(os.path.expanduser("~/.cargo/registry/src/*/*"))):
                    for f in sorted(os.listdir(folder)):
                        if FILES.match(f) and os.path.isfile(os.path.join(folder, f)):
                            body = open(os.path.join(folder, f), encoding="utf-8", errors="replace").read().strip()
                            if start in body[:400]:
                                body = body[body.index(start):]
                                if name == "MIT":
                                    body = "MIT License\n\n" + body
                                h = hashlib.sha256(body.encode()).hexdigest()
                                if h not in texts:
                                    texts[h] = (len(order) + 1, body)
                                    order.append(h)
                                n = texts[h][0]
                                break
                    if n is not None:
                        break
            if n is not None:
                got.append(str(n))
    if not got:
        sys.exit("no usual text found for " + lic)
    return got


def main():
    pkgs = {}
    on = {}
    for t in TARGETS:
        for k, p in shipped(t).items():
            pkgs[k] = p
            on.setdefault(k, set()).add(t)
    texts, order = {}, []
    lines = []
    for k in sorted(pkgs, key=lambda s: (s.split()[0].lower(), s)):
        p = pkgs[k]
        folder = os.path.dirname(p["manifest_path"])
        refs = []
        for f in sorted(os.listdir(folder)) + EXTRA.get(p["name"], []):
            path = os.path.join(folder, f)
            if (FILES.match(f) or "/" in f) and os.path.isfile(path):
                body = open(path, encoding="utf-8", errors="replace").read().strip()
                h = hashlib.sha256(body.encode()).hexdigest()
                if h not in texts:
                    texts[h] = (len(order) + 1, body)
                    order.append(h)
                refs.append(str(texts[h][0]))
        has_own = bool(refs)
        if not refs:
            refs = usual(p.get("license") or "", texts, order, pkgs)
        lic = p.get("license") or ("see its license file" if refs else "not stated")
        where = "" if len(on[k]) == len(TARGETS) else "  (only on " + ", ".join(sorted({"macOS" if "apple" in t else "Windows" if "windows" in t else "Linux" for t in on[k]})) + ")"
        texts_of = "texts " + ", ".join(refs)
        if not has_own:
            texts_of = "its package carries no text; the usual one is " + texts_of + ("; by " + ", ".join(p["authors"]) if p["authors"] else "")
        lines.append(f"{p['name']} {p['version']}: {lic}; {texts_of}{where}")
    # the letters BIMCraft brings itself
    for name, file in [("Instrument Sans (letters of the window)", "InstrumentSans-OFL.txt"), ("Inter (letters the first lacks)", "Inter-LICENSE.txt")]:
        body = open("assets/fonts/" + file, encoding="utf-8").read().strip()
        h = hashlib.sha256(body.encode()).hexdigest()
        if h not in texts:
            texts[h] = (len(order) + 1, body)
            order.append(h)
        lines.append(f"{name}: OFL-1.1; texts {texts[h][0]}")
    # BIMCraft's own license first
    own = ["BIMCraft is licensed under the MIT License or the Apache License, version 2.0, at your",
           "choice. It comes with no warranty. Both texts follow; the libraries BIMCraft is built",
           "from, with their own licenses, come after them.", "",
           open("LICENSE-MIT", encoding="utf-8").read().strip(), "", "", "-" * 78, "",
           open("LICENSE-APACHE", encoding="utf-8").read().strip(), "", "", "=" * 78, ""]
    out = own + ["BIMCraft is built from these libraries. Each is used under the license named after it",
           "(where several are offered, under any of them). The texts their packages carry follow the list.",
           "", f"{len(lines)} libraries:", ""] + lines + ["", "", "License texts", "============="]
    for h in order:
        n, body = texts[h]
        out += ["", f"---- text {n} ----", "", body]
    with open("assets/licenses.txt", "w", encoding="utf-8") as f:
        f.write("\n".join(out) + "\n")
    print(len(lines), "libraries,", len(order), "texts,", sum(1 for l in lines if "carries no text" in l) , "without a file")


if __name__ == "__main__":
    sys.exit(main())
