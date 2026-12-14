#!/usr/bin/env python3
"""Differential test: Wand env vs GNU env.

Usage: env_diff.py [path-to-wand-env]
Compares stdout, stderr, exit code under LC_ALL=C (GNU invoked with
argv0='env'). Print-mode comparisons use a controlled minimal env.
"""
import os
import subprocess
import sys
import tempfile

WAND = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(__file__), "build", "env"))
GNU = "/usr/bin/env"

fails = []
passes = 0

BASE_ENV = {"PATH": "/usr/bin:/bin", "HOME": "/home/tester", "FOO": "orig", "KEEP": "yes"}


def run(cmd, args, env):
    return subprocess.run(cmd + args, capture_output=True, env=env)


def check(name, args, env=None, cwd=None):
    global passes
    e = dict(BASE_ENV if env is None else env)
    g = subprocess.run(["env"] + args, executable=GNU, capture_output=True, env=e, cwd=cwd)
    w = subprocess.run([WAND] + args, capture_output=True, env=e, cwd=cwd)
    if g.returncode == w.returncode and g.stdout == w.stdout and g.stderr == w.stderr:
        passes += 1
    else:
        fails.append(name)
        print(f"FAIL {name}: gnu rc={g.returncode} out={g.stdout[:120]!r} err={g.stderr[:160]!r}")
        print(f"     wand rc={w.returncode} out={w.stdout[:120]!r} err={w.stderr[:160]!r}")


def main():
    tmp = tempfile.mkdtemp(prefix="envdiff-")
    noexec = os.path.join(tmp, "noexec.sh")
    with open(noexec, "w") as f:
        f.write("echo hi\n")
    os.chmod(noexec, 0o644)
    exe = os.path.join(tmp, "prog.sh")
    with open(exe, "w") as f:
        f.write("#!/bin/sh\necho ran:$FOO\n")
    os.chmod(exe, 0o755)

    cases = [
        ("print-plain", []),
        ("print-assign-new", ["NEWVAR=hello"]),
        ("print-assign-replace", ["FOO=changed"]),
        ("print-assign-multi", ["A=1", "B=2", "FOO=x"]),
        ("print-ignore-env", ["-i"]),
        ("print-ignore-assign", ["-i", "FOO=bar", "X=1"]),
        ("print-null", ["-0"]),
        ("print-null-assign", ["-0", "-i", "A=1", "B=2"]),
        ("print-unset", ["-u", "FOO"]),
        ("print-unset-attached", ["-uFOO"]),
        ("print-unset-long", ["--unset=HOME"]),
        ("print-unset-missing-var", ["-u", "NOSUCHVAR"]),
        ("print-dash-i", ["-"]),
        ("print-dash-i-assign", ["-", "FOO=bar"]),
        ("print-empty-name", ["=emptyname"]),
        ("cmd-printenv-assign", ["FOO=bar", "printenv", "FOO"]),
        ("cmd-printenv-replace", ["FOO=new", "printenv", "FOO"]),
        ("cmd-ignore", ["-i", "FOO=bar", "printenv", "FOO"]),
        ("cmd-ignore-nopath", ["-i", "printenv", "PATH"]),
        ("cmd-unset-path", ["-u", "PATH", "printenv", "FOO"]),
        ("cmd-bare-sh", ["-i", "FOO=zz", "sh", "-c", "echo inner:$FOO"]),
        ("cmd-absent", ["nosuchcmd-xyz"]),
        ("cmd-absent-slash", ["/nosuch/cmd-xyz"]),
        ("cmd-noexec", [noexec]),
        ("cmd-exe-script", ["FOO=bar", exe]),
        ("cmd-dashdash", ["--", "printenv", "FOO"]),
        ("cmd-dashdash-assign", ["--", "FOO=bar", "printenv", "FOO"]),
        ("opt-after-assign", ["FOO=1", "-i", "printenv", "FOO"]),
        ("bundled-i0", ["-i0", "A=1"]),
        ("null-with-cmd", ["-0", "printenv"]),
        ("bad-opt-short", ["-z", "true"]),
        ("bad-opt-long", ["--bogus", "true"]),
        ("unset-missing-arg", ["-u"]),
        ("unset-long-missing", ["--unset"]),
        ("chdir-missing-arg", ["-C"]),
        ("chdir-ok", ["-C", tmp, "pwd"]),
        ("chdir-long-eq", [f"--chdir={tmp}", "pwd"]),
        ("chdir-bad", ["-C", "/nonexistent-xyz-123", "true"]),
        ("split-basic", ["-S", "FOO=bar printenv FOO"]),
        ("split-quotes", ["-S", "echo 'a b' \"c d\""]),
        ("split-escapes", ["-S", r"echo a\tb\nc"]),
        ("split-assign-cmd", ["-S", "FOO=zz sh -c 'echo $FOO'"]),
        ("split-attached", ["-SFOO=bar printenv FOO"]),
        ("split-long-eq", ["--split-string=FOO=bar printenv FOO"]),
        ("split-unterminated", ["-S", "echo 'abc"]),
        ("split-bad-escape", ["-S", r"echo \q"]),
        ("split-backslash-space", ["-S", r"echo a\ b"]),
        ("debug-basic", ["--debug", "FOO=bar", "printenv", "FOO"]),
        ("help-loose", ["--help"]),
        ("version-loose", ["--version"]),
    ]
    for name, args in cases:
        if name in ("help-loose", "version-loose"):
            p = subprocess.run([WAND] + args, capture_output=True, env=dict(BASE_ENV))
            ok = p.returncode == 0 and p.stdout
            if ok:
                globals().__setitem__("passes", passes + 1)
                print(f"ok   {name}")
            else:
                fails.append(name)
                print(f"FAIL {name}: rc={p.returncode} out={p.stdout[:80]!r}")
            continue
        check(name, args, cwd=tmp)

    print(f"\nSUMMARY ok={passes} fail={len(fails)} total={passes + len(fails)}")
    if fails:
        print("FAILED:", ", ".join(fails))
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
