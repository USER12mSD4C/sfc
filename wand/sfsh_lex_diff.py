#!/usr/bin/env python3
"""Differential test: Wand sfsh lexer vs Rust sfsh lexer (token dumps).

Usage: python3 sfsh_lex_diff.py [wand_sfshtest_binary]
Builds the Rust reference helper from wand/sfshdump-ref if missing.
"""
import os, subprocess, sys

HERE = os.path.dirname(os.path.abspath(__file__))
REF_DIR = os.path.join(HERE, "sfshdump-ref")
REF_BIN = os.path.join(REF_DIR, "target/release/sfshdump")
WAND = sys.argv[1] if len(sys.argv) > 1 else "/tmp/opencode/sfshtest"

def ensure_ref():
    if not os.path.exists(REF_BIN):
        subprocess.run(["cargo", "build", "--release"], cwd=REF_DIR, check=True,
                       capture_output=True)

CASES = [
    b'echo hi; ls -l\n',
    b'echo a | grep b && true || false\n',
    b"echo 'a b' \"c d\" `pwd` a\\ b\n",
    b'echo hi # ignored\n',
    b"echo 'a#b'\n",
    b'2>out <(echo hi)\n',
    b'((1+2)) ${FOO:-bar} $?\n',
    b'cat <<EOF\nhello\nEOF\n',
    'echo 日本 || true\n'.encode(),
    b'a=1 b=$x c=${y:-d e} cmd arg\n',
    b'if true; then echo yes; else echo no; fi\n',
    b'echo $(echo nested) "$(echo dq)"\n',
    b'x=~/foo ~user/bin ~/ ~/x:y\n',
    b'echo $((1 + (2 * 3))) end\n',
    b'cat <<-EOF\n\tindented\n\tEOF\n',
    b'echo ${arr[@]:1:2} ${#s} ${v^^} ${v/foo/bar} ${v:-def}\n',
    b'[[ -n $x && $y == a* ]] && echo yes\n',
    b'echo a>b >>c <d 2>&1 1>&2 <>rw &>all\n',
    b'echo "a$b ${c} `d` e" f\n',
    b"echo $'a\\tb\\x41\\n'\n",
    b'for i in 1 2; do echo $i; done\n',
    b'echo a\\\ncontinued\n',
    b'echo "unclosed\n',
    b'echo ${v#pre} ${v##pre} ${v%suf} ${v%%suf} ${v,,} ${v,} ${v^} ${v@Q} ${!x} ${!pre*} ${!*} ${x: -1} ${x:1:-2}\n',
    b'echo >(cat) <(cat) 9> >(tee)\n',
    b'cat <<<"here string"\n',
    b'cmd1 |& cmd2 & cmd3;;&\n',
    b'echo "a\\$b \\"q\\" \\\\n"\n',
    b'echo $x$y${z}w\n',
    b'((x=1)) && ((x++))\n',
    b'echo \'a\'"b"c"d\n',
    b'\n\n\necho\n\n',
    b'echo one\ttwo\r\n',
    b'echo ${v/Q/a} ${v/#pre/rep} ${v/%suf/rep} ${v//x/y}\n',
    b'case $x in a) echo 1;; b|cc) echo 2;; *) echo 3;; esac\n',
    b'echo @(a|b) +(x) *(y) ?(z) !(w)\n',
    b'while read -r l; do echo "got: $l"; done < file\n',
    b'select opt in a b; do echo $opt; break; done\n',
    b'coproc MY { sleep 1; }\n',
    b'{ echo grouped; } 2>err\n',
    b'! grep -q x file && echo missing\n',
    b'time ls\n',
]

def main():
    ensure_ref()
    ok = fail = 0
    for i, inp in enumerate(CASES):
        a = subprocess.run([WAND, "tokens"], input=inp, capture_output=True, timeout=10)
        b = subprocess.run([REF_BIN, "tokens"], input=inp, capture_output=True, timeout=10)
        if a.stdout == b.stdout and a.returncode == b.returncode:
            ok += 1
        else:
            fail += 1
            print(f'FAIL case {i}: {inp!r} wandrc={a.returncode} refrc={b.returncode}')
            al = a.stdout.decode(errors='replace').splitlines()
            bl = b.stdout.decode(errors='replace').splitlines()
            for j in range(max(len(al), len(bl))):
                x = al[j] if j < len(al) else '<none>'
                y = bl[j] if j < len(bl) else '<none>'
                if x != y:
                    print(f'  line{j}: wand={x!r}')
                    print(f'  line{j}: ref ={y!r}')
    print(f'SUMMARY ok={ok} fail={fail} total={ok+fail}')
    return 1 if fail else 0

if __name__ == "__main__":
    sys.exit(main())
