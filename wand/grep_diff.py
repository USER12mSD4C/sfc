#!/usr/bin/env python3
"""Differential test: Wand grep vs GNU grep.

Usage: grep_diff.py [path-to-wand-grep]
Compares stdout, stderr and exit code under LC_ALL=C (GNU invoked with
argv0='grep' so diagnostics match). Covers fixed-string fast path,
-E/-G regex basics (shared regex.w engine semantics), -i/-v/-n/-c/-l/-q,
binary-file handling (-a/--text), long lines, block-boundary patterns,
missing files (exit 2), directories, and randomized corpora.
Known intentional deviations of the shared regex engine (see summary):
BRE interval `\\{m,n}` needs bare `}`, `\\d` is a digit class - not
exercised here.
"""
import os
import random
import subprocess
import sys
import tempfile

WAND = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(__file__), "build", "grep"))
GNU = "/usr/bin/grep"
ENV = dict(os.environ)
ENV["LC_ALL"] = "C"

fails = []
passes = 0


def run_gnu(args, data=None, files=None):
    return subprocess.run(["grep"] + args + (files or []), executable=GNU,
                          input=data, capture_output=True, env=ENV)


def run_wand(args, data=None, files=None):
    return subprocess.run([WAND] + args + (files or []),
                          input=data, capture_output=True, env=ENV)


def check(name, args, data=None, files=None, sort_lines=False):
    global passes
    g = run_gnu(args, data, files)
    w = run_wand(args, data, files)
    go, wo = g.stdout, w.stdout
    if sort_lines:
        go = b"\n".join(sorted(go.split(b"\n")))
        wo = b"\n".join(sorted(wo.split(b"\n")))
    if g.returncode == w.returncode and go == wo and g.stderr == w.stderr:
        passes += 1
    else:
        fails.append(name)
        print(f"FAIL {name}: gnu rc={g.returncode} out={g.stdout[:100]!r} err={g.stderr[:100]!r}")
        print(f"     wand rc={w.returncode} out={w.stdout[:100]!r} err={w.stderr[:100]!r}")


def main():
    tmp = tempfile.mkdtemp(prefix="grep-diff-")
    rng = random.Random(99)

    text = b"The quick brown fox\njumps over\nthe lazy dog\nquick quick\nno\n"
    cases = [
        ("plain", ["quick"], text),
        ("count", ["-c", "quick"], text),
        ("count-nomatch", ["-c", "zzz"], text),
        ("numbered", ["-n", "quick"], text),
        ("invert", ["-v", "quick"], text),
        ("icase", ["-i", "QUICK"], text),
        ("icase-count", ["-ic", "QuIcK"], text),
        ("fixed-dot", ["-F", "q.i"], text),
        ("fixed-count", ["-Fc", "quick"], text),
        ("ere-plus", ["-E", "quic+k"], text),
        ("ere-alt", ["-E", "fox|dog"], text),
        ("ere-class", ["-E", "[0-9]+"], b"abc123\nno digits\nx7y\n"),
        ("bre-dot", ["quic."], text),
        ("bre-star", ["quic*k"], text),
        ("anchor-start", ["^the"], text),
        ("anchor-end", ["dog$"], text),
        ("empty-pattern", [""], text),
        ("empty-pattern-F", ["-F", ""], text),
        ("longer-than-line", ["x" * 5000], text),
        ("at-end", ["dog"], text),
        ("overlap-ish", ["aa"], b"aaaa\naa\na\n"),
        ("no-trailing-nl", ["needle"], b"first\nneedle-no-nl"),
        ("empty-input", ["needle"], b""),
        ("only-nl", ["needle"], b"\n"),
        ("pattern-space", ["lazy dog"], text),
        ("quiet-hit", ["-q", "quick"], text),
        ("quiet-miss", ["-q", "zzz"], text),
        ("list-only", ["-l", "quick"], text),
        ("dash-pattern-e", ["-e", "-n"], b"-n\nfoo\n"),
        ("dashdash", ["--", "-n"], b"-n\nfoo\n"),
        ("binary-plain", ["needle"], b"a\x00b\nneedle here\n"),
        ("binary-before", ["needle"], b"needle first\n" + b"x" * 5000 + b"\n\x00late\n"),
        ("binary-after-200k", ["needle"], b"needle first\n" + b"x" * 200000 + b"\n\x00late\n"),
        ("binary-count", ["-c", "needle"], b"a\x00b\nneedle\n"),
        ("binary-invert", ["-v", "needle"], b"a\x00b\nother\nneedle\n"),
        ("binary-text-a", ["-a", "needle"], b"a\x00b\nneedle here\n"),
        ("binary-text-long", ["--text", "needle"], b"a\x00b\nneedle here\n"),
        ("binary-list", ["-l", "needle"], b"a\x00b\nneedle\n"),
        ("nul-in-match-line", ["-a", "needle"], b"nee\x00dle\nneedle\n"),
        ("long-line", ["needle"], b"x" * 200000 + b" needle\nshort\n"),
        ("block-boundary-pat", ["quick"], b"y" * 65534 + b"quick\n" + b"z" * 70000 + b"\n"),
        ("block-boundary-line", ["needle"], b"a" * 65530 + b"\nneedle\n" + b"b" * 65530 + b"\n"),
        ("many-lines", ["hit"], (b"miss\n" * 100000) + b"hit\n" + (b"miss\n" * 100000)),
        ("tabs", ["a\tb"], b"a\tb\na b\n"),
    ]
    for name, args, data in cases:
        check(name, args, data)

    # files: single, multiple (filenames shown), missing, directory
    f1 = os.path.join(tmp, "one.txt")
    f2 = os.path.join(tmp, "two.txt")
    with open(f1, "wb") as f:
        f.write(b"alpha\nneedle one\n")
    with open(f2, "wb") as f:
        f.write(b"beta\nneedle two\n")
    check("file", ["needle"], files=[f1])
    check("two-files", ["needle"], files=[f1, f2])
    check("two-files-count", ["-c", "needle"], files=[f1, f2])
    check("two-files-numbered", ["-n", "needle"], files=[f1, f2])
    check("missing-file", ["needle"], files=[os.path.join(tmp, "nope.txt")])
    check("missing-and-good", ["needle"], files=[os.path.join(tmp, "nope.txt"), f1])
    check("good-and-missing", ["needle"], files=[f1, os.path.join(tmp, "nope.txt")])
    check("quiet-missing-good", ["-q", "needle"], files=[os.path.join(tmp, "nope.txt"), f1])
    check("directory-no-r", ["needle"], files=[tmp])
    check("stdin-dash-file", ["needle"], b"", files=["-"])

    # recursive (order-insensitive compare)
    sub = os.path.join(tmp, "tree")
    os.makedirs(os.path.join(sub, "sub2"))
    with open(os.path.join(sub, "a.txt"), "wb") as f:
        f.write(b"needle a\n")
    with open(os.path.join(sub, "sub2", "b.txt"), "wb") as f:
        f.write(b"needle b\n")
    with open(os.path.join(sub, "c.txt"), "wb") as f:
        f.write(b"nothing\n")
    check("recursive", ["-r", "needle"], files=[sub], sort_lines=True)

    # randomized corpora (stdin)
    alphabet = b"abcdefg quickbrown\x00\xff\t"
    for trial in range(3):
        nlines = [2000, 30000, 120000][trial]
        lines = []
        for _ in range(nlines):
            ln = rng.randrange(0, 60)
            lines.append(bytes(rng.choice(alphabet) for _ in range(ln)).replace(b"\n", b" "))
        data = b"\n".join(lines)
        if rng.randrange(2):
            data += b"\n"
        for args in (["quick"], ["-c", "quick"], ["-i", "QUICK"], ["-v", "quick"],
                     ["-n", "a"], ["-E", "q[a-z]+k"], ["-c", "zzz"]):
            check(f"rand{trial}-{' '.join(args)}", args, data)

    print(f"\nSUMMARY ok={passes} fail={len(fails)} total={passes + len(fails)}")
    if fails:
        print("FAILED:", ", ".join(fails))
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
