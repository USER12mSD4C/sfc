#!/usr/bin/env python3
"""Differential test: Wand sfsh expansion vs Rust sfsh expansion.

Protocol (both sides): setup script, line %%%, then one raw word per
line; output per word is Rust-Debug Vec<String> of expanded fields.
Usage: python3 sfsh_expand_diff.py [wand_binary]
"""
import os, subprocess, sys, tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
REF_DIR = os.path.join(HERE, "sfshdump-ref")
REF_BIN = os.path.join(REF_DIR, "target/release/sfshdump")
WAND = sys.argv[1] if len(sys.argv) > 1 else "/tmp/opencode/sfshtest"

def ensure_ref():
    if not os.path.exists(REF_BIN):
        subprocess.run(["cargo", "build", "--release"], cwd=REF_DIR, check=True,
                       capture_output=True)

# (setup, [words])
CASES = [
    ("", ["$x", "hello", "'a b'", '"c d"', "a'b'\"c\"d"]),
    ("x=hello\n", ["$x", "${x}", "$x-suffix", "pre${x}post", '"$x"', "'$x'", "$x$x"]),
    ("x=\n", ["${x:-dflt}", "${x-dflt}", "${x:+alt}", "${x+alt}", "${x:=set}", "$x", "${x}end"]),
    ("", ["${unset:-dflt}", "${unset-dflt}", "${unset:+alt}", "${unset+alt}", "${unset:=set}", "$unset", "${unset}end"]),
    ("x='hello world'\n", ["${#x}", "${x:6}", "${x:0:5}", "${x: -5}", "${x:1:-1}", "${x:2:3}"]),
    ("x=abcabcabc\n", ["${x#a*c}", "${x##a*c}", "${x%abc}", "${x%%abc*}", "${x/b/X}", "${x//b/X}", "${x/#abc/X}", "${x/%abc/X}"]),
    ("x=Hello\n", ["${x^^}", "${x^}", "${x,,}", "${x,}", "${x@U}", "${x@L}", "${x@Q}", "${x@E}"]),
    ("x=\n", ["${x^^}", "${#x}"]),
    ("arr=(one two three)\n", ["${arr[@]}", "${arr[*]}", '"${arr[@]}"', '"${arr[*]}"', "${arr[0]}", "${arr[1]}", "${arr[-1]}", "${#arr[@]}", "${#arr[*]}", "${!arr[@]}", "${arr[@]:1}", "${arr[@]:0:2}", "${#arr[1]}"]),
    ("arr=()\n", ["${arr[@]}", "${#arr[@]}", "x${arr[@]}y"]),
    ("declare -A m=([a]=1 [b]=2)\n", ["${m[a]}", "${m[b]}", "${m[nope]}", "${!m[@]}", "${#m[@]}"]),
    ("x=one\n", ["${!x}", "${x@A}", "${x@a}", "${x@k}"]),
    ("y=x\nx=hello\n", ["${!y}"]),
    ("a=(x y)\n", ["${a[@]@A}", "${a[@]}"]),
    ("IFS=:\nx=a:b:c\n", ["$x", '"$x"', "$*", "${arr[*]}"]),
    ("IFS=,\narr=(p q r)\n", ['"${arr[*]}"', '"$*"']),
    ("set -- one two three\n", ["$@", "$*", '"$@"', '"$*"', "$#", "$1", "$2", "${@:2}", "${@: -2}", "${@:1:2}"]),
    ("x='a  b   c'\n", ["$x", '"$x"']),
    ("", ["~/foo", "~", "~root", "~nosuchuser999", "a~b"]),
    ("HOME=/custom/home\n", ["~", "~/x"]),
    ("export E1=exported\n", ["$E1"]),
    ("x=abc\n", ["${x/ac}", "${x/a}", "${x//}", "${x/a/}"]),
    ("v=hello\n", ["${v@Q}", "${v@a}", "${v@k}"]),
    ("s='it'\\''s'\n", ["$s"]),
    ("e=\n", ["${e:-$HOME}", "${e:-${x:-deep}}"]),
    ("x=outer\ny=$x-inner\n", ["$y"]),
    ("p=/usr/local/bin/tool\n", ["${p##*/}", "${p%/*}", "${p#/usr/}", "${p##*/tool}"]),
    ("", ["{a,b,c}", "{1..5}", "{a..e}", "{a..e..2}", "{5..1}", "x{1..9..4}y", "{foo,bar}baz", "{a,{b,c},d}"]),
    ("x=hi\n", ["${x/a/A}xyz", "a${x}b${x}c"]),
    ("arr=(aa bb cc)\n", ["${arr[@]/b/B}", "${arr[@]/#/X}", "${arr[@]/%c/C}"]),
    ("s=aaa\n", ["${s/a/b}", "${s//a/b}", "${s/#a/b}", "${s/%a/b}"]),
    ("readonly RO=final\n", ["$RO"]),
    ("x=1\nx=2\n", ["$x"]),
    ("unset_var_test=1\n", ["${unset_var_test}"]),
    ("digits=0123456789\n", ["${digits:3:4}", "${digits: -3}", "${digits:7}", "${#digits}"]),
    ("", ["$?", "$-", "${#}"]),
    ("set -u\n", ["$missing_var", "${missing_var:-fallback}"]),
    ("", ["${missing:?custom error}"]),
    ("x=setme\n", ["${y:=assigned}", "$y"]),
    ("IFS=:\nx=a:b::c:\n", ["$x", '"$x"']),
    ("x=' a  b '\n", ["$x"]),
    ("arr=(aa bb cc)\n", ["${arr[@]: -1}", "${arr[@]:2}", "${arr[@]:9}", "${arr[9]}", "${arr[-2]}"]),
    ("declare -A m=([z]=last [a]=first [m]=mid)\n", ["${m[@]}", "${!m[@]}", "${m[a]}"]),
    ("ref=x\nx=target\n", ["${!ref}"]),
    ("e='a\\nb'\n", ["${e@E}"]),
    ("declare -i n=42\ns=hi\n", ["${n@a}", "${s@a}", "${n}"]),
    ("aprefix1=1\naprefix2=2\nother=3\n", ["${!aprefix*}", "${!aprefix@}"]),
    ("", ["${SECONDS}", "${LINENO}", "$BASH_VERSION", "$OSTYPE", "$HOSTTYPE", "${UID}", "${EUID}" ] ),
    ("x=one\n", ["${x/a/A/_}", "${x//o/0}"]),
    ("shopt -s nocaseglob\n", ["*.TXT", "*.tXt"]),
    ("shopt -s dotglob\n", ["*"]),
    ("x=5\ny=3\n", ["$((x+y))", "$((x*y))", "$((x/y))", "$((x%y))", "$((x>y))", "$((x==5))", "$((!x))", "$((~x))", "$((-x))", "$((x&y))", "$((x|y))", "$((x^y))", "$((x<<2))", "$((x>>1))", "$((x**2))", "$((2**3**2))"]),
    ("x=10\n", ["$((x+=5))", "$x", "$((x-=3))", "$((x*=2))", "$((x/=4))", "$((x%=4))", "$((x++))", "$x", "$((++x))", "$((x--))", "$((--x))"]),
    ("", ["$((1+2*3))", "$(((1+2)*3))", "$((10/3))", "$((-10/3))", "$((10%3))", "$((-10%3))", "$((0x1f))", "$((017))", "$((0b101))", "$((2#101))", "$((16#ff))", "$((8#17))", "$((1>2))", "$((5<=5))", "$((1&&0))", "$((1||0))", "$((1?10:20))", "$((0?10:20))", "$((1,2,3))"]),
    ("arr=(10 20 30)\n", ["$((arr[1]+arr[2]))", "$((arr[-1]))", "$((arr[5]))"]),
    ("n=5\n", ["$((n>3?n*2:n))", "$((n+=2))", "$n"]),
    ("x=8\n", ["$((x>>2))", "$((x<<2))", "$((x&12))", "$((x|3))", "$((x^15))"]),
    ("", ["$((1/0))", "$((5%0))", "$((08))", "$((9999999999999999999))", "$((2**-1))", "$((9223372036854775807+1))"]),
    ("s=hello\n", ["$((s))", "$((s+1))"]),
    ("a=5\nb=a\n", ["$((b))", "$((b+1))"]),
    ("x=3\n", ["$((x+=x+=1))", "$x", "$((x<<=2))", "$x"]),
]

def run_one(binpath, setup, words, cwd, is_ref):
    inp = (setup + "%%%\n" + "\n".join(words) + "\n").encode()
    args = [binpath, "expand"]
    p = subprocess.run(args, input=inp, capture_output=True, timeout=15, cwd=cwd)
    return p.returncode, p.stdout, p.stderr

def main():
    ensure_ref()
    ok = fail = 0
    with tempfile.TemporaryDirectory() as td:
        # glob fixtures
        for name in ["one.txt", "two.txt", "three.md", "abc", "abd", "xyz"]:
            open(os.path.join(td, name), "w").close()
        os.makedirs(os.path.join(td, "subdir"), exist_ok=True)
        open(os.path.join(td, "subdir", "deep.txt"), "w").close()
        glob_cases = [
            ("", ["*.txt", "*.md", "a*", "?.txt", "o?e.txt", "[a-c]*", "[!a]*", "*.nomatch", "subdir/*.txt", "subdir/*", "nonexistent*"]),
            ("shopt -s nullglob\n", ["*.nomatch", "a*"]),
            ("shopt -s failglob\n", ["*.nomatch"]),
        ]
        all_cases = CASES + glob_cases
        for idx, (setup, words) in enumerate(all_cases):
            a = run_one(WAND, setup, words, td, False)
            b = run_one(REF_BIN, setup, words, td, True)
            # compare stdout only (stderr may contain prog-path diffs on errors)
            if a[1] == b[1] and a[0] == b[0]:
                ok += 1
            else:
                fail += 1
                print(f'FAIL case {idx}: setup={setup!r} words={words}')
                print(' wand:', a)
                print(' ref :', b)
    print(f'SUMMARY ok={ok} fail={fail} total={ok+fail}')
    return 1 if fail else 0

if __name__ == "__main__":
    sys.exit(main())
