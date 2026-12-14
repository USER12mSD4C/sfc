#!/usr/bin/env python3
"""Differential test: Wand sort vs GNU sort.

Usage: sort_diff.py [path-to-wand-sort] [path-to-gnu-sort]
Covers: basic ordering, -r/-n/-u (incl. bundles), duplicates, empty
lines, no trailing newline, empty input, long lines, common prefixes,
embedded NULs and high bytes, numeric ties (GNU last-resort lexical),
multi-file inputs, and a 200k-line randomized corpus.
"""
import os
import random
import subprocess
import sys
import tempfile

WAND = sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(__file__), "build", "sort")
GNU = sys.argv[2] if len(sys.argv) > 2 else "/usr/bin/sort"
WAND = os.path.abspath(WAND)

fails = []
passes = 0


def check(name, args, data, files=None):
    global passes
    kw = {}
    if files is not None:
        kw["files"] = files
        inp = None
    else:
        inp = data
    # LC_ALL=C: bytewise collation on both sides. (GNU in a UTF-8 locale
    # uses glibc locale collation; Wand, like the Rust twin, compares
    # bytewise - documented deviation, see sort.w. --sort collation for
    # arbitrary locales would require glibc collate tables.)
    env = dict(os.environ)
    env["LC_ALL"] = "C"
    g = subprocess.run([GNU] + args + (files or []), input=inp, capture_output=True, env=env)
    w = subprocess.run([WAND] + args + (files or []), input=inp, capture_output=True, env=env)
    if g.stdout == w.stdout and g.returncode == w.returncode:
        passes += 1
        print(f"ok   {name}")
    else:
        fails.append(name)
        print(f"FAIL {name}: gnu rc={g.returncode} out={g.stdout[:120]!r} "
              f"wand rc={w.returncode} out={w.stdout[:120]!r}")


def main():
    tmp = tempfile.mkdtemp(prefix="sortdiff-")
    rng = random.Random(1234)

    cases = [
        ("basic", [], b"banana\napple\ncherry\n"),
        ("already", [], b"a\nb\nc\n"),
        ("reverse-alpha", [], b"c\nb\na\n"),
        ("empty-input", [], b""),
        ("single-nl", [], b"\n"),
        ("blank-lines", [], b"b\n\na\n\n"),
        ("no-trailing-nl", [], b"b\na"),
        ("no-trailing-nl-rev", ["-r"], b"a\nb\nc"),
        ("dups", [], b"x\nx\ny\nx\n"),
        ("dups-u", ["-u"], b"x\nx\ny\nx\n"),
        ("rev", ["-r"], b"a\nc\nb\n"),
        ("numeric", ["-n"], b"10\n2\n1\n-5\n3.5\n"),
        ("numeric-ties", ["-n"], b"2b\n2a\n10\n2\n"),
        ("numeric-rev", ["-n", "-r"], b"1\n10\n2\n"),
        ("numeric-u", ["-n", "-u"], b"2\n2\n10\n1\n"),
        ("bundled-nr", ["-nr"], b"1\n10\n2\n"),
        ("bundled-ru", ["-ru"], b"b\na\nb\n"),
        ("longopt-reverse", ["--reverse"], b"a\nc\nb\n"),
        ("prefixes", [], b"app\napple\napplication\nappliance\napp\n"),
        ("prefixes-u", ["-u"], b"app\napple\napplication\nappliance\napp\n"),
        ("same-prefix-long", [], (b"x" * 5000 + b"b\n" + b"x" * 5000 + b"a\n" + b"x" * 5000 + b"\n")),
        ("embedded-nul", [], b"a\x00z\nb\x00a\na\x00a\n"),
        ("high-bytes", [], b"\xff\xfe\na\n\x80\x80\n\x00\x01\n"),
        ("tabs-spaces", [], b" b\na \n a\nb\n"),
        ("crlf", [], b"b\r\na\r\n"),
        ("stdin-dash", ["-"], b"b\na\n"),
    ]
    for name, args, data in cases:
        check(name, args, data)

    # multi-file (incl. file without trailing newline then another file)
    f1 = os.path.join(tmp, "f1.txt")
    f2 = os.path.join(tmp, "f2.txt")
    with open(f1, "wb") as f:
        f.write(b"banana\napple")
    with open(f2, "wb") as f:
        f.write(b"cherry\navocado\n")
    check("multi-file", [], None, files=[f1, f2])
    check("multi-file-rev", ["-r"], None, files=[f1, f2])
    with open(f1, "wb") as f:
        f.write(b"")
    check("multi-file-empty-first", [], None, files=[f1, f2])

    # randomized corpora
    for trial, nlines in enumerate([1000, 50000, 200000]):
        lines = []
        for _ in range(nlines):
            kind = rng.randrange(6)
            if kind == 0:
                lines.append(f"key{rng.randrange(10**9):09d} value{rng.randrange(nlines)}".encode())
            elif kind == 1:
                lines.append(f"".join(rng.choice("abcdef") for _ in range(rng.randrange(30))).encode())
            elif kind == 2:
                lines.append(str(rng.randrange(-1000, 100000)).encode())
            elif kind == 3:
                lines.append(b"commonprefix-" + str(rng.randrange(100)).encode() + b"-" + str(rng.randrange(10**6)).encode())
            elif kind == 4:
                lines.append(bytes(rng.randrange(256) for _ in range(rng.randrange(20))).replace(b"\n", b" "))
            else:
                lines.append(b"dup" + str(rng.randrange(50)).encode())
        data = b"\n".join(lines)
        if rng.randrange(2):
            data += b"\n"
        for args in ([], ["-r"], ["-u"], ["-n"]):
            check(f"rand{trial}-n{nlines}-{''.join(args) or 'plain'}", args, data)

    print(f"\nSUMMARY ok={passes} fail={len(fails)} total={passes + len(fails)}")
    if fails:
        print("FAILED:", ", ".join(fails))
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
