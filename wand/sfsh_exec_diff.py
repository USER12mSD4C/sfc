#!/usr/bin/env python3
"""Differential test: Wand sfsh exec (-c mode) vs Rust sfsh (-c mode).

Usage: python3 sfsh_exec_diff.py [wand_binary] [rust_binary]
Runs identical scripts in twin temp dirs (same fixtures), compares
exit code, stdout, stderr, and resulting file tree.
"""
import os, shutil, subprocess, sys, tempfile

WAND = sys.argv[1] if len(sys.argv) > 1 else "/tmp/opencode/sfshtest"
HERE = os.path.dirname(os.path.abspath(__file__))
RUST = sys.argv[2] if len(sys.argv) > 2 else os.path.join(HERE, "..", "target/release/sfsh")

FIXTURES = {
    "input.txt": b"hello\nworld\n",
    "script.sh": b"echo from-script $1\nsourced_var=42\n",
    "sub/inner.txt": b"inner\n",
}

CASES = [
    "echo hello",
    "echo a b c",
    "echo -n hi; echo there",
    r"echo -e 'a\tb'",
    "echo -E 'a\\tb'",
    "true; echo $?",
    "false; echo $?",
    ":; echo ok $?",
    "exit 3",
    "echo hi; exit 2; echo no",
    "x=5; echo $x",
    "x=5 y=6; echo $x $y",
    "a=1; a+=2; echo $a",
    "s=hi; s+='!'; echo $s",
    "FOO=bar; /bin/echo $FOO",
    "FOO=bar env | grep '^FOO='",
    "arr=(10 20 30); echo ${arr[1]} ${arr[@]} ${#arr[@]}",
    "arr=(10 20 30); arr+=(40); echo ${arr[@]} ${arr[3]}",
    "arr=(10 20 30); echo $((arr[1] + arr[2]))",
    "x=1; readonly x; echo $x",
    "readonly x=1; x=2; echo after",
    "readonly x=1; readonly",
    "x=1; export x; /bin/echo $x",
    "export NEWV=zz; /usr/bin/env | grep '^NEWV='",
    "x=1; unset x; echo \"[${x}]\"",
    "f() { echo in-func; }; f",
    "f() { echo arg=$1; return 7; }; f hello; echo rc=$?",
    "f() { local v=inner; echo $v; }; v=outer; f; echo $v",
    "g() { echo nested; }; f() { g; }; f",
    "f() { return; }; false; f; echo $?",
    "if true; then echo T; else echo F; fi",
    "if false; then echo T; else echo F; fi",
    "if false; then echo T; fi; echo done",
    "x=2; if [ $x -eq 2 ]; then echo two; fi",
    "i=0; while [ $i -lt 3 ]; do echo $i; i=$((i+1)); done",
    "i=0; until [ $i -ge 3 ]; do echo $i; i=$((i+1)); done",
    "for i in a b c; do echo item-$i; done",
    "for i in; do echo $i; done; echo end",
    "for ((i=0; i<3; i++)); do echo $i; done",
    "for ((i=0; i<3; i++)); do if [ $i -eq 1 ]; then continue; fi; echo $i; done",
    "for i in 1 2 3 4; do if [ $i -eq 3 ]; then break; fi; echo $i; done; echo after",
    "x=b; case $x in a) echo A;; b) echo B;; *) echo other;; esac",
    "x=z; case $x in a) echo A;; b|z) echo BZ;; *) echo other;; esac",
    "x=abc; case $x in a*) echo starts-a;; *) echo no;; esac",
    "echo abc | tr a-z A-Z",
    "echo abc | tr a-z A-Z | tr A-Z a-z",
    "false | true; echo ${PIPESTATUS[0]} ${PIPESTATUS[1]} $?",
    "set -o pipefail; false | true; echo rc=$?",
    "cat /dev/null | wc -c",
    "echo hi | grep -c h",
    "true && echo yes && echo still",
    "false && echo no; echo done",
    "true || echo no; echo done",
    "false || echo fb1; echo done",
    "echo one; echo two; echo three",
    "! true; echo $?",
    "! false; echo $?",
    "{ echo a; echo b; }",
    "(echo subshell)",
    "x=outer; (x=inner; echo $x); echo $x",
    "echo $(echo inner)",
    "echo $(echo $(echo deep))",
    "x=$(echo captured); echo $x",
    "echo pre-$(echo mid)-post",
    "echo $(printf 'x\\ny\\n')",
    "echo $(( $(echo 2) + 3 ))",
    "y=$(< input.txt); echo \"[$y]\"",
    "cat <(echo procsub)",
    "diff <(echo same) <(echo same) && echo identical",
    "echo hello > out.txt; cat out.txt",
    "echo first > out.txt; echo second >> out.txt; cat out.txt",
    "cat < input.txt",
    "cat input.txt | tr a-z A-Z > shout.txt; cat shout.txt",
    "nosuchcmd_xyz_123; echo rc=$?",
    "nosuchcmd_xyz_123 2> err.txt; echo rc=$?; cat err.txt",
    "echo out > both.txt 2>&1; cat both.txt",
    "cat <<EOF\nline1 $HOME-x\nline2\nEOF",
    "cat <<'EOF'\nno $expansion\nEOF",
    "cat <<-EOF\n\tindented\n\tEOF",
    "cat <<<\"here string\"",
    "echo tostderr 2> err.txt; echo rc=$?; cat err.txt",
    "exec 3> fd3.txt; echo via-fd3 >&3; exec 3>&-; cat fd3.txt",
    "echo hi 3> fd3.txt >&3; cat fd3.txt",
    "[[ -n abc ]]; echo $?",
    "[[ -z '' ]]; echo $?",
    "[[ abc == a* ]]; echo $?",
    "[[ abc != b* ]]; echo $?",
    "[[ 1 -lt 2 ]]; echo $?",
    "[[ 2 -eq 2 && 3 -gt 1 ]]; echo $?",
    "[[ -f input.txt ]]; echo $?",
    "[[ ! -e missing_xyz ]]; echo $?",
    "[[ -d sub ]]; echo $?",
    "[[ abc < abd ]]; echo $?",
    "test 1 -eq 1; echo $?",
    "test -f input.txt; echo $?",
    "[ -n x ]; echo $?",
    "[ x = x ]; echo $?",
    "[ x = y ]; echo $?",
    "test ! -e missing_xyz; echo $?",
    "((x=5)); echo $x $?",
    "((x=5)); ((x++)); echo $x",
    "((0)); echo $?",
    "let x=1+2; echo $x $?",
    "let 'x=5' 'x+=1'; echo $x",
    "alias greet='echo hi-from-alias'; greet",
    "x=evaled; eval 'echo $x'",
    "eval 'echo one'; eval 'echo two'",
    ". ./script.sh arg1; echo var=$sourced_var",
    "source script.sh; echo var=$sourced_var",
    "cd sub; cat inner.txt",
    "cd sub; pwd",
    "cd missing_dir_xyz; echo rc=$?",
    "cd /; cd -; pwd",
    "set -- a b c; echo $1 $2 $#; shift; echo $1 $#",
    "set -- a b; shift 2; echo count=$#",
    "set -e; false; echo unreachable",
    "set -e; true; echo reachable",
    "set -u; echo ${UNSET_VAR_XYZ:-fallback}",
    "set -u; echo $UNSET_VAR_XYZ; echo unreachable",
    "x=5; set -x; echo traced",
    "set -o | head -5",
    "shopt -s nullglob; shopt nullglob; echo $?",
    "shopt -q nullglob; echo $?",
    "shopt -s extglob; shopt | grep extglob",
    "echo $((2 + 3 * 4))",
    "echo $((16#ff)) $((2#101)) $((017))",
    "echo $((1/0))",
    "false | nosuchcmd_xyz_123 | cat; echo rc=$?",
    "nosuchcmd_xyz_123 | cat; echo rc=$?",
    "echo one two | wc -w",
    "while false; do echo never; done; echo after-loop",
    "until true; do echo never; done; echo after-loop",
    "f() { for i in 1 2 3; do if [ $i -eq 2 ]; then return 9; fi; echo $i; done; }; f; echo rc=$?",
    "echo ${x:-def} ${y:=setval}; echo $y",
    "v=hello; echo ${#v} ${v^^} ${v,,} ${v:1:3} ${v/l/L}",
    "v=a/b/c; echo ${v##*/} ${v%/*} ${v%%/*}",
    "echo \"quoted  spaces\" 'single $x' end",
    "echo *.txt",
    "echo missing_glob_xyz_*",
    "printf 'should-not-check\\n'",
    "time echo timed",
    "read x <<< 'hello'; echo $x",
    "read a b <<< 'one two three'; echo $a/$b",
    "read <<< 'replytext'; echo $REPLY",
    "printf 'x\\ny\\n' | while read l; do echo \"got:$l\"; done",
    "read -n 3 x <<< 'abcdef'; echo $x",
    "read -N 3 x <<< 'abcdef'; echo $x",
    "read -d '' x < input.txt; echo \"[$x]\"",
    "read x < /dev/null; echo rc=$?",
    "IFS=: read a b <<< 'x:y:z'; echo $a/$b",
    "read -r line <<< 'has\\back'; echo $line",
    "echo 'a b c' | { read x y z; echo \"[$x][$y][$z]\"; }",
    "sleep 0.05 & wait; echo waited",
    "sleep 0.3 & jobs; wait; echo done",
    "false & wait; echo rc=$?",
    "sleep 0.05 & wait %1; echo rc=$?",
    "sleep 0.2 & disown; echo ok",
    "fg; echo rc=$?",
    "bg; echo rc=$?",
    "trap 'echo trapped-exit' EXIT; echo body",
    "trap 'echo should-not-print' EXIT; trap - EXIT; echo done",
    "trap 'echo err-trapped' ERR; false; echo after",
    "trap 'echo dbg' DEBUG; echo hi",
    "f() { trap 'echo ret-trap' RETURN; return 3; }; f; echo rc=$?",
    "trap 'echo x' EXIT; trap",
    "trap 'bad' BADSIG; echo rc=$?",
    "umask",
    "umask -S",
    "umask 077; umask; umask -S",
    "umask abc; echo rc=$?",
    "type echo",
    "type -t echo",
    "type ls",
    "type nosuch_xyz_cmd; echo rc=$?",
    "f() { :; }; type f",
    "alias ll='echo x'; type ll",
    "command -v ls",
    "command -v echo",
    "command -V echo",
    "command echo hi",
    "command -v nosuch_xyz_cmd; echo rc=$?",
    "hash ls; hash -t ls",
    "hash nosuch_xyz_cmd; echo rc=$?",
    "caller; echo rc=$?",
    "f() { caller; echo rc=$?; }; f",
    "ulimit -n",
    "ulimit -a",
    "set -- -a val -b; while getopts 'a:b' o; do echo \"opt=$o arg=$OPTARG\"; done; echo end",
    "set -- -x -y; while getopts 'xy' o; do echo $o; done; echo done",
    "mapfile -t arr < input.txt; echo ${arr[0]} ${arr[1]} ${#arr[@]}",
    "mapfile arr2 < input.txt; echo ${arr2[0]}",
    "pushd sub; pwd; popd; pwd",
    "pushd sub; dirs; popd; echo back",
    "pushd missing_xyz; echo rc=$?",
    "dirs -c; dirs",
    "pushd; echo rc=$?",
    "popd; echo rc=$?",
    "kill -l INT",
    "kill -l 9",
    "kill -l BADSIG; echo rc=$?",
    "kill; echo rc=$?",
    "kill 999999999; echo rc=$?",
    "sleep 0.3 & kill %1; wait; echo done",
    "coproc sleep 0.05; echo started",
    "[[ abc =~ ^a ]]; echo $?",
    "[[ abc =~ bc$ ]]; echo $?",
    "[[ abc =~ ^abd$ ]]; echo $?",
    "[[ abc123 =~ ^[a-z]+[0-9]+$ ]]; echo $?",
    "[[ abc =~ (a)(b)c ]]; echo ${BASH_REMATCH[0]} ${BASH_REMATCH[1]} ${BASH_REMATCH[2]}",
    "[[ a1b2 =~ ([0-9]) ]]; echo ${BASH_REMATCH[1]}",
    "[[ hello =~ l+ ]]; echo ${BASH_REMATCH[0]}",
    "[[ x =~ y? ]]; echo \"<${BASH_REMATCH[0]}>\"",
    "[[ 'a.c' =~ a\\.c ]]; echo $?",
    "[[ abc =~ [^b] ]]; echo $?",
    "[[ bbb =~ [^b] ]]; echo $?",
    "[[ abc =~ [a-c]+ ]]; echo ${BASH_REMATCH[0]}",
    "getopt -o ab: -- -a foo -b bar rest",
    "getopt -o a --long alpha,beta: -- --alpha --beta x -a",
    "getopt -o ab -- -z; echo rc=$?",
    "getopt -o ab -- --nosuch; echo rc=$?",
    "getopt -o ab -- foo -a",
    "export LEM_HOME=lemstore; lem list",
    "export LEM_HOME=lemstore; lem create dev; lem list; lem status dev",
    "export LEM_HOME=lemstore; lem create ../evil; echo rc=$?",
    "export LEM_HOME=lemstore; lem create dev; lem config dev backend=generic; lem set dev ROOT=/opt/dev; lem set dev BIN='${ROOT}/bin'; lem export dev",
    "export LEM_HOME=lemstore; lem create dev; lem config dev backend=nope; echo rc=$?",
    "export LEM_HOME=lemstore; lem create base sys-devel/gcc; lem config base backend=generic; lem add base app-editors/vim; lem status base",
    "export LEM_HOME=lemstore; lem create dev; LEM_ENV=dev lem list",
    "export LEM_HOME=lemstore; lem create dev; lem set dev X=1; lem unset dev X; lem export dev",
    "lem nosuchcmd; echo rc=$?",
    "lem create; echo rc=$?",
    "echo done",
]

def setup_tree(base):
    os.makedirs(base)
    for name, content in FIXTURES.items():
        p = os.path.join(base, name)
        os.makedirs(os.path.dirname(p), exist_ok=True)
        with open(p, "wb") as fh:
            fh.write(content)

def tree(base):
    out = {}
    for root, dirs, files in os.walk(base):
        dirs.sort()
        for fn in sorted(files):
            p = os.path.join(root, fn)
            rel = os.path.relpath(p, base)
            with open(p, "rb") as fh:
                out[rel] = fh.read()
    return out

def run_one(binary, script, workdir):
    try:
        r = subprocess.run([binary, "-c", script], cwd=workdir,
                           capture_output=True, timeout=15, input=b"")
        return r.returncode, r.stdout, r.stderr
    except subprocess.TimeoutExpired:
        return ("TIMEOUT", b"", b"")

def normalize(data, base):
    data = data.replace(base.encode(), b"<DIR>")
    # timing values are inherently variable; compare structure only
    import re as _re
    data = _re.sub(rb"real\t[^\n]*", b"real\t<T>", data)
    return data

def main():
    ok = fail = 0
    failed = []
    for i, script in enumerate(CASES):
        results = []
        trees = []
        for binary in (WAND, RUST):
            base = tempfile.mkdtemp(prefix="sfshx_")
            workdir = os.path.join(base, "w")
            setup_tree(workdir)
            rc, out, err = run_one(binary, script, workdir)
            out = normalize(out, workdir)
            err = normalize(err, workdir)
            results.append((rc, out, err))
            trees.append(tree(workdir))
            shutil.rmtree(base, ignore_errors=True)
        if results[0] == results[1] and trees[0] == trees[1]:
            ok += 1
        else:
            fail += 1
            failed.append(i)
            print(f"FAIL case {i}: {script!r}")
            if results[0] != results[1]:
                print("  wand:", results[0])
                print("  rust:", results[1])
            if trees[0] != trees[1]:
                print("  wand tree:", trees[0])
                print("  rust tree:", trees[1])
    print(f"SUMMARY ok={ok} fail={fail} total={ok+fail}")
    if failed:
        print("failed cases:", failed)

if __name__ == "__main__":
    main()
