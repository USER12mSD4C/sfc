#!/usr/bin/env python3
"""Differential test: Wand wc vs GNU wc.

Usage: wc_diff.py [path-to-wand-wc]
Compares -l/-w/-c/default counts (numbers only, filenames stripped)
over binary/boundary/unicode corpora under default (UTF-8), C and
POSIX locales, via both file operands and stdin.
"""
import os
import random
import subprocess
import sys
import tempfile

WAND = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(__file__), "build", "wc"))

fails = []
passes = 0


def nums(out):
    return out.decode(errors="replace").strip().split()[:-1]


def check(name, args, data, env, via_file=True):
    global passes
    tmp = tempfile.mkdtemp(prefix="wcdiff-")
    f = os.path.join(tmp, "in.bin")
    with open(f, "wb") as fh:
        fh.write(data)
    if via_file:
        g = subprocess.run(["wc"] + args + [f], capture_output=True, env=env)
        w = subprocess.run([WAND] + args + [f], capture_output=True, env=env)
    else:
        g = subprocess.run(["wc"] + args, input=data, capture_output=True, env=env)
        w = subprocess.run([WAND] + args, input=data, capture_output=True, env=env)
    if nums(g.stdout) == nums(w.stdout):
        passes += 1
    else:
        fails.append(name)
        print(f"FAIL {name}: gnu={nums(g.stdout)} wand={nums(w.stdout)}")


def main():
    rng = random.Random(42)
    cases = {
        "empty": b"",
        "nl_only": b"\n\n\n",
        "no_trailing": b"hello world",
        "all_bytes": bytes(range(256)) * 40,
        "ws_types": b"a\tb\nc\vd\fe\rf g\r\nh\x0bi\x0cj\x85k\xa0l",
        "rand_bin": bytes(rng.randrange(256) for _ in range(200000)),
        "rand_text": b"".join(rng.choice([b"word", b" ", b"\n", b"\t", b"longerword", b"\r"]) for _ in range(50000)),
        "boundary8": b"a" * 7 + b" " + b"b" * 7 + b" " + b"c" * 16 + b"\n" + b"d" * 65535 + b" " + b"e" * 100 + b"\n" + b"f" * 65536 + b" g",
        "boundary_word": b"x" * 65536 + b"y" * 10 + b" " + b"z" * 65535,
        "ctrl_bytes": bytes([0, 1, 2, 8, 14, 27, 31, 127, 128, 255]) * 1000 + b" end ",
        "zero_highbit": b"\x00\x80\x00\x80a\x80 b\x00\n\x80\x00\xff",
        "unicode_ws": "a\u00a0b c\u2003d e\u0085f g\u3000h i\u2028j k\u205fl".encode(),
        "utf8_boundary": b"a" * 65535 + "\u2003".encode() + b"b " * 100,
        "utf8_boundary2": b"a" * 65534 + "\u00a0".encode() + b"b",
        "invalid_seqs": b"a\xc0\xaf b\xe0\x80\xaf c\xed\xa0\x80 d\xf4\x90\x80\x80 e\xc2 f\x80\x80 g",
        "lines_57": (b"The quick brown fox jumps over the lazy dog 0123456789\n" * 200000),
    }
    for loc in (None, "C", "POSIX", "en_US.UTF-8"):
        env = dict(os.environ)
        if loc:
            env["LC_ALL"] = loc
        else:
            env.pop("LC_ALL", None)
        for name, data in cases.items():
            for args in (["-l", "-w", "-c"], ["-l"], ["-w"], ["-c"], ["-lw"], []):
                check(f"{loc}/{name}/{' '.join(args) or 'def'}", args, data, env, via_file=True)
            for args in (["-l", "-w", "-c"], ["-w"]):
                check(f"stdin/{loc}/{name}/{' '.join(args)}", args, data, env, via_file=False)

    print(f"\nSUMMARY ok={passes} fail={len(fails)} total={passes + len(fails)}")
    if fails:
        print("FAILED:", ", ".join(fails[:20]))
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
