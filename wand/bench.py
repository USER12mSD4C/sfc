#!/usr/bin/env python3
"""Min-of-N benchmark: Wand (target/release) vs GNU for shipped tools."""
import os, subprocess, sys, time

SFC = "/home/user12ms/Projects/sfc"
WAND = os.path.join(SFC, "target/release")
GNU = "/usr/bin"

def bench(binpath, args, inp=None, n=7):
    best = 1e18
    out = None
    for _ in range(n):
        t = time.perf_counter()
        p = subprocess.run([binpath] + args, input=inp, capture_output=True)
        dt = time.perf_counter() - t
        if dt < best:
            best = dt
            out = p.stdout
    return best, out

def compare(name, wargs, gargs, inp=None, n=7, unit=""):
    wb = os.path.join(WAND, name)
    gb = os.path.join(GNU, name)
    if not os.path.exists(wb):
        print(f"{name:12s} NO WAND BINARY")
        return
    tw, ow = bench(wb, wargs, inp, n)
    tg, og = bench(gb, gargs, inp, n)
    match = "OK " if ow == og else "DIFF"
    print(f"{name:12s} {match} wand {tw*1000:9.1f}ms  gnu {tg*1000:9.1f}ms  wand/gnu {tw/tg:6.2f}x  {unit}")

def main():
    big = "/tmp/opencode/bench512.bin"
    if not os.path.exists(big) or os.path.getsize(big) != 512 * 1024 * 1024:
        chunk = os.urandom(1024 * 1024)
        with open(big, "wb") as f:
            for _ in range(512):
                f.write(chunk)
    text64 = "/tmp/opencode/bench-text64.txt"
    if not os.path.exists(text64):
        line = b"The quick brown fox jumps over the lazy dog 0123456789\n"
        with open(text64, "wb") as f:
            for _ in range(64 * 1024 * 1024 // len(line)):
                f.write(line)
    sortin = "/tmp/opencode/bench-sort.txt"
    if not os.path.exists(sortin):
        import random
        rng = random.Random(42)
        with open(sortin, "w") as f:
            for i in range(2000000):
                f.write(f"key{rng.randrange(10**9):09d} value{i}\n")
    dir5000 = "/tmp/opencode/benchdir"
    os.makedirs(dir5000, exist_ok=True)
    if not os.path.exists(os.path.join(dir5000, "f00000")):
        for i in range(5000):
            open(os.path.join(dir5000, f"f{i:05d}"), "w").close()

    for tool in ["md5sum", "sha1sum", "sha224sum", "sha256sum", "sha384sum", "sha512sum", "b2sum", "cksum"]:
        if os.path.exists(os.path.join(WAND, tool)) and os.path.exists(os.path.join(GNU, tool)):
            compare(tool, [big], [big], n=5, unit="512MiB file")
    compare("wc", ["-l", text64], ["-l", text64], n=7, unit="64MiB text")
    compare("grep", ["-c", "quick", text64], ["-c", "quick", text64], n=7, unit="64MiB text")
    compare("sort", [sortin], [sortin], n=3, unit="2M lines")
    compare("base64", [big], [big], n=3, unit="512MiB encode")
    compare("cat", [big], [big], n=5, unit="512MiB to pipe")
    lw, _ = bench(os.path.join(WAND, "ls"), [dir5000], n=7)
    lg, _ = bench(os.path.join(GNU, "ls"), [dir5000], n=7)
    print(f"{'ls':12s}      wand {lw*1000:9.1f}ms  gnu {lg*1000:9.1f}ms  wand/gnu {lw/lg:6.2f}x  5000 files (output differs by design: colors when tty)")

if __name__ == "__main__":
    main()
