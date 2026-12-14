#!/usr/bin/env python3
"""Differential test: Wand base64 vs GNU base64.

Usage: base64_diff.py [path-to-wand-base64]
Compares stdout, stderr, exit code under LC_ALL=C (GNU invoked with
argv0='base64'). --help/--version checked loosely (rc=0, expected
prefix) since help text is project-branded by design.
"""
import base64 as pyb64
import os
import random
import subprocess
import sys
import tempfile

WAND = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(__file__), "build", "base64"))
GNU = "/usr/bin/base64"
ENV = dict(os.environ)
ENV["LC_ALL"] = "C"

fails = []
passes = 0


def check(name, args, data=None, cwd=None):
    global passes
    g = subprocess.run(["base64"] + args, executable=GNU, input=data,
                       capture_output=True, env=ENV, cwd=cwd)
    w = subprocess.run([WAND] + args, input=data,
                       capture_output=True, env=ENV, cwd=cwd)
    if g.returncode == w.returncode and g.stdout == w.stdout and g.stderr == w.stderr:
        passes += 1
    else:
        fails.append(name)
        print(f"FAIL {name}: gnu rc={g.returncode} out={g.stdout[:90]!r} err={g.stderr[:120]!r}")
        print(f"     wand rc={w.returncode} out={w.stdout[:90]!r} err={w.stderr[:120]!r}")
        if data is not None and len(data) <= 200:
            print(f"     input={data!r}")


def main():
    tmp = tempfile.mkdtemp(prefix="b64diff-")
    rng = random.Random(2024)

    # --- encode ---
    for n in (0, 1, 2, 3, 4, 5, 10, 57, 58, 114, 1000):
        data = bytes(rng.randrange(256) for _ in range(n))
        check(f"enc-len{n}", [], data)
    big = bytes(rng.randrange(256) for _ in range(300000))
    check("enc-big", [], big)
    check("enc-big-w0", ["-w", "0"], big)
    check("enc-big-w4", ["-w", "4"], big)
    check("enc-big-w76", ["-w", "76"], big)
    check("enc-w1", ["-w", "1"], b"abcdefg")
    check("enc-w2", ["-w", "2"], b"abcdefg")
    check("enc-w3", ["-w", "3"], b"abcdefg")
    check("enc-w7", ["-w", "7"], b"hello world hello world")
    check("enc-w8-attached", ["-w8"], b"hello world hello")
    check("enc-wrap-eq", ["--wrap=8"], b"hello world hello")
    check("enc-wrap-long", ["--wrap", "8"], b"hello world hello")
    check("enc-w-huge", ["-w", "999999999999"], b"hi")
    check("enc-w-invalid", ["-w", "abc"], b"hi")
    check("enc-w-negative", ["-w", "-1"], b"hi")
    check("enc-w-eq4", ["-w=4"], b"hi")
    check("enc-w-empty", ["-w", ""], b"hi")
    check("enc-w-missing", ["-w"], b"hi")
    check("enc-wrap-missing", ["--wrap"], b"hi")
    check("enc-bogus-long", ["--bogus"], b"hi")
    check("enc-bogus-short", ["-z"], b"hi")
    check("enc-bundled-di-decode", ["-di"], b"aGVsbG8=")
    check("enc-file-after-opt", ["-w", "4", os.path.join(tmp, "f.txt")], None)

    good = os.path.join(tmp, "good.bin")
    with open(good, "wb") as f:
        f.write(b"hello world")
    check("enc-file", [good])
    check("enc-file-then-opt", [good, "-w", "4"])
    check("enc-extra-operand", [good, good])
    check("enc-missing-file", [os.path.join(tmp, "nope.bin")])
    check("enc-dash-stdin", ["-"], b"hello")
    dashf = os.path.join(tmp, "-w")
    with open(dashf, "wb") as f:
        f.write(b"dashfile")
    check("enc-dashdash-dashfile", ["--", "-w"], None, cwd=tmp)

    # --- decode ---
    dec_cases = [
        b"QQ==\n", b"QQ==\nQQ==\n", b"QQ==QQ==", b"QQ==QQ", b"QQ=\n=\n",
        b"QQ=\nA\n", b"QQ=A", b"QQ=", b"QQ", b"QQQ=", b"QQQ=A", b"QQQ==",
        b"Q===", b"====", b"QQ== ", b"QQ==Q", b"QQ==\x00", b"QUJD",
        b"QUJDRA==", b"QUJDRA", b"QUJDREY=", b"Q", b"QQ", b"QQQ",
        b"QQ===", b"QQ====", b"QQ==\n\n", b"QQ==\nA", b"Q Q==\n",
        b"Q\tQ==\n", b"QQ==\r\n", b"Q\x0bQ==\n", b"Q!==\n", b"",
        b"\n\n", b"====", b"UTk=", b"UTk=\n", b"QQ\x00==\n",
    ]
    for i, data in enumerate(dec_cases):
        check(f"dec{i}", ["-d"], data)
        check(f"dec{i}-i", ["-d", "-i"], data)
    check("dec-longopt", ["--decode"], b"aGVsbG8=\n")
    check("dec-ignore-long", ["-di", "--ignore-garbage"], b"aGVs!bG8=")

    # valid encodings round-trip at various wraps
    raw = bytes(rng.randrange(256) for _ in range(100000))
    for wcol in (0, 76, 4, 8):
        enc = pyb64.encodebytes(raw) if wcol == 76 else None
        if wcol == 0:
            enc = pyb64.b64encode(raw)
        elif wcol == 4:
            enc = b"\n".join(pyb64.b64encode(raw)[i:i + 4] for i in range(0, len(pyb64.b64encode(raw)), 4)) + b"\n"
        elif wcol == 8:
            b = pyb64.b64encode(raw)
            enc = b"\n".join(b[i:i + 8] for i in range(0, len(b), 8)) + b"\n"
        check(f"dec-valid-w{wcol}", ["-d"], enc)

    # decode fuzz: random short strings over alphabet/garbage/padding
    alphabet = b"ABab01+/= \t\n\r!x"
    for t in range(400):
        n = rng.randrange(0, 30)
        data = bytes(rng.choice(alphabet) for _ in range(n))
        check(f"fuzz{t}", ["-d"], data)
        if t % 2 == 0:
            check(f"fuzz{t}-i", ["-d", "-i"], data)

    # --- help/version loosely ---
    for args, prefix in [(["--help"], b"Usage: base64"), (["--version"], b"base64 (")]:
        global passes
        p = subprocess.run([WAND] + args, capture_output=True, env=ENV)
        if p.returncode == 0 and p.stdout.startswith(prefix):
            passes += 1
        else:
            fails.append(f"help{args}")
            print(f"FAIL help{args}: rc={p.returncode} out={p.stdout[:80]!r}")

    print(f"\nSUMMARY ok={passes} fail={len(fails)} total={passes + len(fails)}")
    if fails:
        print("FAILED:", ", ".join(fails[:30]))
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
