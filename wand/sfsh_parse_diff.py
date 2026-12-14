#!/usr/bin/env python3
"""Differential test: Wand sfsh parser vs Rust sfsh parser (AST dumps).

Usage: python3 sfsh_parse_diff.py [wand_sfshtest_binary]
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
    b'if true; then echo yes; else echo no; fi\n',
    b'if a; then b; elif c; then d; else e; fi\n',
    b'while read -r l; do echo "got: $l"; done < file\n',
    b'until false; do sleep 1; done\n',
    b'for i in 1 2 3; do echo $i; done\n',
    b'for i; do echo $i; done\n',
    b'for ((i=0;i<3;i++)); do echo $i; done\n',
    b'for ((;;)); do break; done\n',
    b'select opt in a b; do echo $opt; break; done\n',
    b'case $x in a) echo 1;; b|cc) echo 2;; *) echo 3;; esac\n',
    b'case $x in (a) echo 1 ;;& (b) echo 2 ;& esac\n',
    b'foo() { echo hi; }\n',
    b'foo() ( echo sub )\n',
    b'foo () { echo hi; }\n',
    b'function foo { echo hi; }\n',
    b'function foo() { echo hi; }\n',
    b'(echo sub; echo shell)\n',
    b'{ echo grouped; }\n',
    b'{ echo grouped; } 2>err\n',
    b'! grep -q x file && echo missing\n',
    b'[[ -n $x && $y == a* ]] && echo yes\n',
    b'[[ ! -e file || -s file ]]\n',
    b'[[ ( a == b || c =~ ^x.*z$ ) && -n $v ]]\n',
    b'coproc MY { sleep 1; }\n',
    b'coproc sleep 1\n',
    b'a=1 b=$x cmd arg >out 2>&1\n',
    b'arr=(1 2 3) cmd\n',
    b'arr+=(4 5)\n',
    b'local -a a=(x y)\n',
    b'export PATH=$PATH:/bin\n',
    b'cat <<EOF\nhello $USER\nEOF\n',
    b'cat <<-"EOF"\n\traw $x\n\tEOF\n',
    b'cmd <in >out 2>err >>log <>rw 3>&1 4<&0 <<<"str" &>all &>>both\n',
    b'while true; do x; done < f > g\n',
    b'(cd /tmp; ls) | wc -l\n',
    b'echo hi &\n',
    b'cmd1 |& cmd2\n',
    b'echo >(cat) <(cat)\n',
    b'[[ $x =~ ^(a|b)+$ ]]\n',
    b'[[ $a -eq 1 && $b -ne 2 || $c -lt 3 ]]\n',
    b'[[ -z $s ]]\n',
    b'[[ $single ]]\n',
    b'if true; then echo; fi extra\n',
    b'echo "unclosed\n',
    b'foo(\n',
    b'cp a b |& tee log\n',
    b'time -p ls\n',
    b'echo ${x} ${y:-d} $((1+2)) `cmd` $(sub)\n',
    b'for i in $(seq 3); do echo "n=$i"; done > out.txt 2>&1\n',
    b'if ! grep -q pat f; then echo missing; fi\n',
    b'x=1 y=2\n',
    b'cmd arg1 \\\n arg2\n',
]

def main():
    ensure_ref()
    ok = fail = 0
    for i, inp in enumerate(CASES):
        a = subprocess.run([WAND, 'ast'], input=inp, capture_output=True, timeout=10)
        b = subprocess.run([REF_BIN, 'ast'], input=inp, capture_output=True, timeout=10)
        if a.stdout == b.stdout and a.stderr == b.stderr and a.returncode == b.returncode:
            ok += 1
        else:
            fail += 1
            print(f'FAIL case {i}: {inp!r} wandrc={a.returncode} refrc={b.returncode}')
            if a.stdout != b.stdout:
                print('  wand:', a.stdout[:340])
                print('  ref :', b.stdout[:340])
            if a.stderr != b.stderr:
                print('  wand_err:', a.stderr[:200])
                print('  ref_err :', b.stderr[:200])
    print(f'SUMMARY ok={ok} fail={fail} total={ok+fail}')
    return 1 if fail else 0

if __name__ == "__main__":
    sys.exit(main())
