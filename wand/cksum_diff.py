#!/usr/bin/env python3
"""Differential test: Wand cksum vs GNU cksum.

Usage: cksum_diff.py [path-to-wand-cksum]
Compares stdout/stderr/exit code over empty/binary/boundary corpora,
stdin, multiple files, missing files, and '-' operands.
"""
import os
import random
import subprocess
import sys
import tempfile

WAND = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(__file__), "build", "cksum"))
GNU = "/usr/bin/cksum"
ENV = dict(os.environ)
ENV["LC_ALL"] = "C"

fails = []
passes = 0


def check(name, args, data=None, files=None):
    global passes
    g = subprocess.run(["cksum"] + args + (files or []), executable=GNU, input=data, capture_output=True, env=ENV)
    w = subprocess.run([WAND] + args + (files or []), input=data, capture_output=True, env=ENV)
    if g.returncode == w.returncode and g.stdout == w.stdout and g.stderr == w.stderr:
        passes += 1
    else:
        fails.append(name)
        print(f"FAIL {name}: gnu rc={g.returncode} out={g.stdout[:90]!r} err={g.stderr[:120]!r}")
        print(f"     wand rc={w.returncode} out={w.stdout[:90]!r} err={w.stderr[:120]!r}")


def main():
    tmp = tempfile.mkdtemp(prefix="ckdiff-")
    rng = random.Random(7)
    sizes = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 15, 16, 17, 100, 1000, 65535, 65536, 262143, 262144, 262145, 300000]
    for n in sizes:
        data = bytes(rng.randrange(256) for _ in range(n))
        check(f"stdin-{n}", [], data)
        f = os.path.join(tmp, f"f{n}.bin")
        with open(f, "wb") as fh:
            fh.write(data)
        check(f"file-{n}", [f])
    check("all-bytes", [], bytes(range(256)) * 5000)

    f1 = os.path.join(tmp, "one.bin")
    f2 = os.path.join(tmp, "two.bin")
    with open(f1, "wb") as fh:
        fh.write(b"hello")
    with open(f2, "wb") as fh:
        fh.write(bytes(rng.randrange(256) for _ in range(99999)))
    check("two-files", [f1, f2])
    check("missing", [os.path.join(tmp, "nope.bin")])
    check("good-and-missing", [f1, os.path.join(tmp, "nope.bin")])
    check("missing-and-good", [os.path.join(tmp, "nope.bin"), f1])
    check("dash-stdin", ["-"], b"abc")
    check("dashdash", ["--", f1])

    print(f"\nSUMMARY ok={passes} fail={len(fails)} total={passes + len(fails)}")
    if fails:
        print("FAILED:", ", ".join(fails))
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
