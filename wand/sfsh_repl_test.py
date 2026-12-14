#!/usr/bin/env python3
"""Behavioral PTY test for the Wand sfsh interactive REPL.

Spawns the sfsh binary on a fresh pty, drives keystrokes, and asserts on
the output stream (substring checks; exact rustyline-style rendering is
not required). Usage: sfsh_repl_test.py [path-to-sfsh]
"""
import os
import pty
import select
import struct
import subprocess
import sys
import tempfile
import time
import fcntl
import termios

BIN = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else "wand/build/sfsh")
TIMEOUT = 8.0


class Session:
    def __init__(self, cwd, home, extra_env=None):
        self.master, slave = pty.openpty()
        # 24x80 window
        fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 24, 80, 0, 0))
        env = {
            "HOME": home,
            "USER": "tester",
            "TERM": "xterm-256color",
            "PATH": "/usr/bin:/bin",
            "SHELL": BIN,
        }
        if extra_env:
            env.update(extra_env)
        def _preexec():
            os.setsid()
            fcntl.ioctl(slave, termios.TIOCSCTTY, 0)

        self.proc = subprocess.Popen(
            [BIN], stdin=slave, stdout=slave, stderr=slave,
            cwd=cwd, env=env, close_fds=True, preexec_fn=_preexec,
        )
        os.close(slave)
        self.buf = b""
        self.pos = 0

    def pump(self, timeout=0.3):
        end = time.time() + timeout
        while time.time() < end:
            r, _, _ = select.select([self.master], [], [], 0.05)
            if not r:
                continue
            try:
                data = os.read(self.master, 65536)
            except OSError:
                break
            if not data:
                break
            self.buf += data

    def expect(self, needle, timeout=TIMEOUT):
        if isinstance(needle, str):
            needle = needle.encode()
        end = time.time() + timeout
        while time.time() < end:
            idx = self.buf.find(needle, self.pos)
            if idx >= 0:
                self.pos = idx + len(needle)
                return True
            self.pump(0.3)
        return False

    def expect_bg(self, timeout=TIMEOUT):
        """Expect a '[id] pid' job-launch line; return (jobid, pid) or (0, 0)."""
        import re
        end = time.time() + timeout
        while time.time() < end:
            m = re.search(rb"\[(\d+)\] (\d+)", self.buf[self.pos:])
            if m:
                self.pos = self.pos + m.end()
                return int(m.group(1)), int(m.group(2))
            self.pump(0.3)
        return 0, 0

    def send(self, data):
        if isinstance(data, str):
            data = data.encode()
        os.write(self.master, data)
        time.sleep(0.05)

    def alive(self):
        return self.proc.poll() is None

    def close(self):
        try:
            if self.alive():
                self.proc.kill()
            self.proc.wait(timeout=5)
        except Exception:
            pass
        try:
            os.close(self.master)
        except OSError:
            pass


fails = []
passes = 0


def check(name, cond):
    global passes
    if cond:
        passes += 1
        print(f"ok   {name}")
    else:
        fails.append(name)
        print(f"FAIL {name}")


def main():
    work = tempfile.mkdtemp(prefix="sfsh-repl-")
    home = os.path.join(work, "home")
    os.mkdir(home)
    for name in ("foobar.txt", "zz1", "zz2"):
        with open(os.path.join(work, name), "w") as f:
            f.write("x\n")

    s = Session(work, home)
    try:
        check("default prompt", s.expect("tester@"))
        check("default prompt $", s.expect("$"))

        s.send("echo hello-repl\r")
        check("basic echo", s.expect("hello-repl"))

        # cursor movement: insert in middle
        s.send("echo hXello")
        s.pump(0.5)
        s.send("\x1b[D\x1b[D")
        s.send("Y\r")
        check("left-arrow insert", s.expect("hXelYlo"))

        # backspace
        s.send("echo abc\x7f\x7f\r")
        check("backspace", s.expect("\na\r") or s.expect("a\r"))

        # Ctrl-A / Ctrl-E
        s.send("XX")
        s.pump(0.3)
        s.send("\x01echo ae-test\x05\r")
        check("ctrl-a/ctrl-e", s.expect("ae-testXX"))

        # Ctrl-U clears line
        s.send("echo junkjunk")
        s.pump(0.3)
        s.send("\x15echo cleared-line\r")
        check("ctrl-u", s.expect("cleared-line"))

        # Ctrl-W deletes word
        s.send("echo one two\x17\r")
        check("ctrl-w", s.expect("\none\r"))

        # Ctrl-K kills to end
        s.send("echo keepZZZ")
        s.pump(0.3)
        s.send("\x1b[D\x1b[D\x1b[D\x0b\r")
        check("ctrl-k", s.expect("\nkeep\r"))

        # Ctrl-L clears screen
        s.send("partial")
        s.pump(0.3)
        s.send("\x0c")
        check("ctrl-l", s.expect("\x1b[H"))
        s.send("\x15echo after-clear\r")
        check("after ctrl-l usable", s.expect("after-clear"))

        # Ctrl-D on non-empty line does not exit
        s.send("echo ctrl-d-noexit")
        s.pump(0.3)
        s.send("\x04")
        check("ctrl-d mid-line alive", s.alive())
        s.send("\r")
        check("ctrl-d mid-line then exec", s.expect("ctrl-d-noexit"))

        # history: up arrow recalls last command, enter re-executes
        s.send("\x1b[A")
        check("history up recalls", s.expect("ctrl-d-noexit"))
        s.send("\r")
        check("history re-executes", s.expect("ctrl-d-noexit"))

        # down arrow after up
        s.send("\x1b[A\x1b[A\x1b[B\r")
        s.pump(0.5)
        check("history down alive", s.alive())

        # !! expansion
        s.send("echo histmark\r")
        check("histmark first", s.expect("histmark"))
        s.send("!!\r")
        check("!! expansion", s.expect("histmark"))

        # tab completion: unique prefix
        s.send("echo foob\t\r")
        check("tab unique complete", s.expect("foobar.txt"))

        # tab completion: multiple matches listed
        s.send("echo zz\t")
        check("tab list zz1", s.expect("zz1"))
        check("tab list zz2", s.expect("zz2"))
        s.send("\x15")  # ctrl-u discard

        # backslash continuation
        s.send("echo one \\\r")
        check("continuation prompt", s.expect(">>"))
        s.send("two\r")
        check("continuation exec", s.expect("one two"))

        # heredoc via prompt lines
        s.send("cat <<EOF\r")
        check("heredoc prompt", s.expect("EOF> "))
        s.send("body-line-1\r")
        s.send("EOF\r")
        check("heredoc body", s.expect("body-line-1"))

        # Ctrl-C cancels current line, shell survives
        s.send("echo should-not-run")
        s.pump(0.3)
        s.send("\x03")
        check("ctrl-c marker", s.expect("^C"))
        s.send("echo survived\r")
        check("ctrl-c shell alive", s.expect("survived"))

        # Ctrl-D on empty line exits printing "exit"
        s.send("\x04")
        check("ctrl-d prints exit", s.expect("exit"))
        s.pump(0.8)
        check("ctrl-d exits process", not s.alive() or s.proc.poll() is not None)
    finally:
        s.close()

    # history persisted to ~/.sf_history
    histfile = os.path.join(home, ".sf_history")
    content = ""
    if os.path.exists(histfile):
        with open(histfile) as f:
            content = f.read()
    check("history file saved", "echo hello-repl" in content)
    check("history file has heredoc/cmds", "echo histmark" in content)

    # custom PS1 via env
    s2 = Session(work, home, {"PS1": "PROMPTX> "})
    try:
        check("custom PS1", s2.expect("PROMPTX> "))
        s2.send("echo ps1-test\r")
        check("custom PS1 exec", s2.expect("ps1-test"))
        s2.send("\x04")
        s2.expect("exit")
    finally:
        s2.close()

    # PS1 escapes (\w cwd, \u user) via custom PS1 env
    s4 = Session(work, home, {"PS1": r"\w|\u> "})
    try:
        check("PS1 escape cwd", s4.expect(work))
        check("PS1 escape user", s4.expect("|tester> "))
        s4.send("\x04")
        s4.expect("exit", timeout=3)
    finally:
        s4.close()

    # history loaded in a fresh session: up-arrow recalls previous session cmd
    s3 = Session(work, home)
    try:
        check("second session prompt", s3.expect("tester@"))
        s3.send("\x1b[A")
        s3.pump(0.6)
        check("history loaded from file", b"ps1-test" in s3.buf or b"histmark" in s3.buf)
        s3.send("\x04")  # at end of non-empty recalled line: no-op
        s3.send("\x15\x04")
        s3.expect("exit", timeout=3)
    finally:
        s3.close()

    # ---- interactive job control (tcsetpgrp terminal handoff) ----
    s5 = Session(work, home)
    try:
        check("jobctl prompt", s5.expect("tester@"))
        s5.send("sleep 30 &\r")
        bgid1, bgpid1 = s5.expect_bg()
        check("bg job launch", bgpid1 > 0)
        s5.send("jobs\r")
        check("jobs shows Running", s5.expect("Running"))
        check("jobs shows sleep", s5.expect("sleep 30"))
        s5.send("fg\r")
        check("fg echoes cmd", s5.expect("sleep 30"))
        s5.pump(0.6)
        s5.send("\x1a")  # Ctrl-Z: SIGTSTP to foreground pgrp (the job)
        check("ctrl-z stops fg job", s5.expect("Stopped"))
        check("prompt after ctrl-z", s5.expect("tester@"))
        s5.send("jobs\r")
        check("jobs shows Stopped", s5.expect("Stopped"))
        s5.send("fg\r")
        check("fg resumes stopped job", s5.expect("sleep 30"))
        s5.pump(0.6)
        s5.send("\x03")  # Ctrl-C: SIGINT to fg pgrp (job only, not shell)
        check("prompt after ctrl-c on fg", s5.expect("tester@"))
        s5.send("echo int-rc=$?\r")
        check("ctrl-c status 130", s5.expect("int-rc=130"))
        # bg / fg / ctrl-z / bg cycle
        s5.send("sleep 30 &\r")
        bgid2, bgpid2 = s5.expect_bg()
        check("second bg launch", bgpid2 > 0)
        s5.send("fg\r")
        check("second fg echoes", s5.expect("sleep 30"))
        s5.pump(0.6)
        s5.send("\x1a")
        check("ctrl-z second job", s5.expect("Stopped"))
        s5.expect("tester@")
        s5.send("bg\r")
        s5.pump(0.5)
        s5.send("jobs\r")
        check("bg resumes running", s5.expect("Running"))
        s5.send(f"kill {bgpid2}\r")
        s5.pump(0.8)
        s5.send("echo cleanup-ok\r")
        check("shell alive after bg kill", s5.expect("cleanup-ok"))
        # foreground external process must own the tty to read input
        s5.send("python3 -c 'import sys; print(\"pygot:\"+sys.stdin.readline().strip())'\r")
        s5.pump(1.0)
        s5.send("hello-tty\r")
        check("fg reader gets tty input", s5.expect("pygot:hello-tty"))
        s5.expect("tester@")
        s5.send("\x04")
        check("jobctl ctrl-d exit", s5.expect("exit", timeout=3))
    finally:
        s5.close()

    print(f"\nSUMMARY ok={passes} fail={len(fails)} total={passes + len(fails)}")
    if fails:
        print("FAILED:", ", ".join(fails))
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
