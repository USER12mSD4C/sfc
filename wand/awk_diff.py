#!/usr/bin/env python3
"""Differential test: Wand awk vs preserved Rust awk reference.

Usage: python3 awk_diff.py [wand_binary] [rust_binary]
Env: systems tests need sfsh on PATH (harness adds target/release).
"""
import os, subprocess, sys, tempfile, shutil

WAND = sys.argv[1] if len(sys.argv) > 1 else "/tmp/opencode/awk-wand"
RUST = sys.argv[2] if len(sys.argv) > 2 else "/tmp/opencode/awk-rust-ref"
SFC = "/home/user12ms/Projects/sfc"

def run(binpath, args, inp, cwd, extra_files=None):
    env = dict(os.environ)
    env["PATH"] = os.path.join(SFC, "target/release") + ":" + env.get("PATH", "")
    env["TZ"] = "UTC0"
    env.pop("AWKLIBPATH", None)
    try:
        p = subprocess.run([binpath] + args, input=inp, capture_output=True,
                           cwd=cwd, env=env, timeout=4)
        return p.returncode, p.stdout, p.stderr
    except subprocess.TimeoutExpired:
        return ("TIMEOUT", b"", b"")

# (name, args, stdin, files{relpath:bytes})
CASES = []
def C(name, prog, inp=b"", files=None, pre=None):
    args = []
    if pre: args += pre
    args.append(prog)
    CASES.append((name, args, inp, files or {}))

C("print-field", "{print $2}", b"a b c\nx y\n")
C("print-nf-nr", "{print NR, NF, $0}", b"one two\nthree\n")
C("begin-end", "BEGIN{print \"B\"} {print} END{print \"E\", NR}", b"mid\n")
C("concat", "{print NR\": \"$0}", b"l1\nl2\n")
C("arith", "BEGIN{x=3+4*2; print x, x/2, x%4, 2^10, -x, !x, -(-5)}")
C("divzero", "BEGIN{print 1/0}")
C("divzero-assign", "BEGIN{x=1; x/=0; print x}")
C("modzero", "BEGIN{print 5%0}")
C("assign-ops", "BEGIN{x=10; x+=5; x-=3; x*=2; x/=4; x%=4; print x}")
C("prepost", "BEGIN{x=5; print x++, x, ++x, x--, --x}")
C("ternary", "BEGIN{print (3>2 ? \"yes\" : \"no\"), (1==2 ? 1 : 2)}")
C("logic", "BEGIN{print (1&&0), (1||0), !0, !\"\"}")
C("cmp-num", "BEGIN{print (2<10), (\"2\"<\"10\"), (2==\"2\"), (\"a\"==\"a\"), (\"10\"<9)}")
C("cmp-strnum", "{if ($1<10) print \"lt\", $1}", b"2\n20\nabc\n")
C("field-assign", "{$2=\"Z\"; print; print NF}", b"a b c d\n")
C("field0-assign-opts", "{$0=\"p q r\"; print NF, $3}", b"z\n")
C("field-neg", "{$(-1)=\"X\"; print}", b"a b\n")
C("fs-comma", "{print $2}", b"a,b,c\n", pre=["-F", ","])
C("fs-regex", "{print $2}", b"a1b22c\n", pre=["-F", "[0-9]+"])
C("fs-charclass", "{print NF, $1}", b"::a::b::\n", pre=["-F", ":"])
C("fs-single-char-literal", "{print NF, $2}", b"a.b.c\n", pre=["-F", "."])
C("fieldwidths", "BEGIN{FIELDWIDTHS=\"2 3 2\"} {print $1,$2,$3,NF}", b"abcdefg\n")
C("fs-empty-split", "BEGIN{FS=\"\"} {print NF, $2}", b"abc\n")
C("v-var", "BEGIN{print v}", pre=["-v", "v=42"])
C("v-unescape", "BEGIN{print v}", pre=["-v", r"v=a\tb\nc"])
C("v-bad", "BEGIN{print 1}", pre=["-v", "novalue"])
C("pattern-regex", "/b.z/ {print}", b"abc\naxz\ndef\n")
C("pattern-expr", "NR>1 {print}", b"a\nb\nc\n")
C("range-pattern", "/start/,/end/", b"x\nstart\nmid\nend\ny\nstart\nend\nz\n")
C("range-numeric", "NR==2,NR==4", b"1\n2\n3\n4\n5\n")
C("block-if", "{if (NF>1) print \"multi\"; else print \"single\"}", b"a\nb c\n")
C("loops", "BEGIN{for(i=1;i<=3;i++) print i; j=0; while(j<2){print \"w\",j; j++} do print \"d\"; while(0)}")
C("break-cont", "BEGIN{for(i=1;i<=5;i++){if(i==2) continue; if(i==4) break; print i}}")
C("next-stmt", "NR==2{next} {print}", b"a\nb\nc\n")
C("nextfile", "FNR==1 && NR>1{nextfile} {print}", b"a\nb\n", )
C("exit-code", "BEGIN{exit 3} {print}", b"x\n")
C("exit-end", "{print} END{exit 7}", b"x\n")
C("funcs", "function sq(x){return x*x} function fact(n){return n<=1?1:n*fact(n-1)} BEGIN{print sq(9), fact(6)}")
C("func-local", "function f(a,    t){t=a+1; return t} BEGIN{x=100; print f(1), x}")
C("func-array-param", "function sumarr(a,    s,k){s=0; for(k in a) s+=a[k]; return s} BEGIN{b[1]=1;b[2]=2;n=sumarr(b); print n}")
C("arrays", "BEGIN{a[\"x\"]=1; a[\"y\"]=2; print a[\"x\"]+a[\"y\"], (\"x\" in a), (\"z\" in a)}")
C("array-subsep", "BEGIN{a[1,2]=9; print a[1 SUBSEP 2], a[1,2]}")
C("for-in-count", "BEGIN{a[1]=1;a[2]=2;a[3]=3; n=0; for(k in a) n++; print n}")
C("delete-elem", "BEGIN{a[1]=1;a[2]=2; delete a[1]; print (1 in a), length(a)}")
C("delete-array", "BEGIN{a[1]=1; delete a; print length(a)}")
C("length-str", "BEGIN{print length(\"hello\"), length(\"\")}")
C("length-rec", "{print length}", b"abcd\nxy\n")
C("length-array", "BEGIN{a[1]=1;a[2]=2; print length(a)}")
C("length-expr", "BEGIN{s=\"héllo\"; print length(s)}")
C("substr", "BEGIN{print substr(\"abcdef\",2,3), substr(\"abcdef\",4), substr(\"abc\",9), substr(\"abcdef\",0,3), substr(\"abcdef\",-2,3)}")
C("index", "BEGIN{print index(\"hello\",\"ll\"), index(\"hello\",\"z\"), index(\"hello\",\"\")}")
C("split-basic", "BEGIN{n=split(\"a:b:c\",p,\":\"); print n,p[1],p[2],p[3]}")
C("split-default", "BEGIN{n=split(\"  a  b c \",p); print n,p[1],p[3]}")
C("split-regex", "BEGIN{n=split(\"a1b22c\",p,\"[0-9]+\"); print n,p[2]}")
C("split-empty-sep", "BEGIN{n=split(\"abc\",p,\"\"); print n,p[1],p[3]}")
C("toupper-lower", "BEGIN{print toupper(\"aBc\"), tolower(\"AbC\")}")
C("sub-basic", "{n=sub(/b/,\"X\"); print n, $0}", b"abcbd\n")
C("gsub-basic", "{n=gsub(/b/,\"X\"); print n, $0}", b"abcbd\n")
C("sub-target-var", "BEGIN{s=\"aaa\"; n=sub(/a/,\"b\",s); print n,s}")
C("gsub-amp", "BEGIN{s=\"a1b2\"; gsub(/[0-9]/,\"[&]\",s); print s}")
C("gsub-groups", "BEGIN{s=\"john smith\"; gsub(/(\\w+) (\\w+)/,\"\\\\2 \\\\1\",s); print s}")
C("gensub-g", "BEGIN{print gensub(/a/,\"X\",\"g\",\"banana\")}")
C("gensub-2", "BEGIN{print gensub(/a/,\"X\",2,\"banana\")}")
C("gensub-groups", "BEGIN{print gensub(/(a)(n)/,\"\\\\2\\\\1\",\"g\",\"banana\")}")
C("match-basic", "BEGIN{if(match(\"hello123\",/[0-9]+/)) print RSTART, RLENGTH; else print \"no\"}")
C("match-array", "BEGIN{match(\"a1b2\",/([0-9])([a-z])/,m); print m[0], m[1], m[2]}")
C("match-nomatch", "BEGIN{print match(\"xyz\",/[0-9]/), RSTART, RLENGTH}")
C("printf-basic", "BEGIN{printf \"%d %s %f %.2f %c %x %%\\n\", 42, \"hi\", 3.5, 3.14159, 65, 255}")
C("printf-width", "BEGIN{printf \"|%5d|%-5d|%05d|%+d|% d|\\n\", 42, 42, 42, 42, 42}")
C("printf-prec", "BEGIN{printf \"%.3s|%.0f|%e|%g|%G|\\n\", \"abcdef\", 2.5, 12345.678, 0.0000123, 1000000}")
C("printf-star", "BEGIN{printf \"%*d|%-*s|%.*f\\n\", 5, 42, 5, \"hi\", 2, 3.14159}")
C("printf-oct-hex", "BEGIN{printf \"%o %x %X\\n\", 8, 255, 255}")
C("printf-char-str", "BEGIN{printf \"%c %c\\n\", \"hi\", 66}")
C("printf-negzero", "BEGIN{printf \"%f %g %e\\n\", -0.0, -0.0, -0.0}")
C("printf-return", "BEGIN{n=printf \"abc\"; print \"|\" n}")
C("sprintf", "BEGIN{s=sprintf(\"%03d-%s\", 7, \"x\"); print s}")
C("print-args", "BEGIN{print 1,2,\"x\"; print; x=5; print x}")
C("print-parens", "BEGIN{print (1+2); print -5}")
C("ofmt", "BEGIN{OFMT=\"%.2f\"; x=1/3; print x; y=\"a\" 1.5; print y}", )
C("convfmt", "BEGIN{CONVFMT=\"%.1f\"; print 1.25 \"\"; print 2.5 \"\"}")
C("num-format", "BEGIN{print 1e20, 1e-5, 0.1+0.2, 100000, 1000000, 1/3}")
C("int-trunc", "BEGIN{print int(3.99), int(-3.99), int(0.5)}")
C("math-funcs", "BEGIN{srand(42); print sqrt(16), exp(0), log(1); printf \"%.6f %.6f\\n\", sin(0), cos(0)}")
C("rand-seed", "BEGIN{srand(1); print rand(); print rand()}")
C("srand-ret", "BEGIN{srand(5); print srand(9)}")
C("strtonum", "BEGIN{print strtonum(\"0x1f\"), strtonum(\"010\"), strtonum(\"3.5\"), strtonum(\" 42 \")}")
C("typeof", "BEGIN{a[1]=1; x=5; s=\"hi\"; print typeof(a), typeof(x), typeof(s), typeof(uninit)}")
C("isarray", "BEGIN{a[1]=1; print isarray(a), isarray(5)}")
C("asort", "BEGIN{a[1]=\"banana\";a[2]=\"apple\";a[3]=\"cherry\"; n=asort(a,b); print n,b[1],b[2],b[3]}")
C("asorti", "BEGIN{a[\"z\"]=1;a[\"a\"]=2; n=asorti(a,b); print n,b[1],b[2]}")
C("patsplit", "BEGIN{n=patsplit(\"a1b22c\",f,\"[0-9]+\"); print n,f[1],f[2]}")
C("patsplit-seps", "BEGIN{n=patsplit(\"a1b22c\",f,\"[0-9]+\",s); print n,s[1],s[2],s[3]}")
C("systime-mktime", "BEGIN{t=mktime(\"2024 01 15 12 30 45\"); print strftime(\"%Y-%m-%d %H:%M:%S\", t); print strftime(\"%Y\", 0)}")
C("strftime-fmt", "BEGIN{print strftime(\"%Y %m %d %j %a %b %p\", 1705312245)}")
C("switch-stmt", "BEGIN{x=2; switch(x){case 1: print \"one\"; break; case 2: print \"two\"; break; default: print \"other\"}}")
C("switch-fall", "BEGIN{x=1; switch(x){case 1: print \"a\"; case 2: print \"b\"; break; case 3: print \"c\"}}")
C("in-operator", "BEGIN{a[\"k\"]=1; print (\"k\" in a); k=\"k\"; print (k in a)}")
C("string-escapes", "BEGIN{print \"a\\tb\\nc\\x41\\101\\\"q\\\"\"}")
C("regex-escapes", "{if ($0 ~ /a\\.b/) print \"dot\"}", b"a.b\naxb\n")
C("regex-anchor", "{if ($0 ~ /^a.*z$/) print \"az\"}", b"abz\nba\n")
C("regex-dynamic", "BEGIN{p=\"a+\"; print (\"aaa\" ~ p), (\"b\" ~ p)}")
C("regex-notmatch", "{if ($0 !~ /z/) print \"noz\"}", b"az\nab\n")
C("regex-bare-pattern", "/^#/ {print \"comment\"}", b"# hi\ntext\n")
C("gsub-field-target", "{gsub(/a/,\"A\",$2); print}", b"x a a\n")
C("getline-stdin-var", "BEGIN{while((getline line < \"-\") > 0) print \"G:\" line}", b"one\ntwo\n")
C("getline-pipe", "BEGIN{cmd=\"printf 'p1\\\\np2\\\\n'\"; while((getline line < cmd) > 0) print line; print close(cmd)}")
C("getline-pipe-rec", "BEGIN{cmd=\"printf 'q1 q2\\\\n'\"; if((getline < cmd) > 0) print $2}")
C("system-ret", "BEGIN{r=system(\"exit 4\"); print r}")
C("close-file", "BEGIN{cmd=\"printf 'hi\\\\n'\"; getline x < cmd; print x; print close(cmd)}")
C("redirect-out", "BEGIN{print \"tofile\" > \"out.txt\"; print \"app\" >> \"out.txt\"}", files={})
C("redirect-pipe", "{print | \"tr a-z A-Z\"}", b"ab\ncd\n")
C("rs-custom", "BEGIN{RS=\";\"} {print NR\": \"$0}", b"a;b;c;")
C("rs-regex", "BEGIN{RS=\"[0-9]+\"} {print NR\": \"$0}", b"a1b22c")
C("rs-paragraph", "BEGIN{RS=\"\"} {print NR\"[\"$0\"] NF=\"NF}", b"p1 l1\np1 l2\n\np2\n")
C("fs-newline-rec", "{print $1}", b"a b\nc d\n")
C("argind-argv", "BEGIN{print ARGC, ARGV[1]} END{print ARGV[0]}", b"x\n")
C("filename", "{print FILENAME}", b"x\n")
C("empty-input", "{print}", b"")
C("no-trailing-nl", "{print NR, $0}", b"last")
C("crlf", "{print NF, $2}", b"a b\r\nc d\r\n")
C("unicode-field", "{print NF, length($0), $2}", "héllo wörld\n".encode())
C("syntax-err", "BEGIN{print (}")
C("syntax-err2", "{print $}")
C("invalid-regex", "BEGIN{print match(\"x\", /[/)}")
C("missing-file", "{print}", files={})
C("var-assign-record", "BEGIN{while((getline x) > 0) print x}", b"z1\nz2\n")
C("getline-eof-ret", "BEGIN{n=getline x; print n; n=getline x; print n}", b"only\n")
C("concat-prec", "BEGIN{print 1 2 + 3, \"a\" 1+2}")
C("unary-in-cond", "BEGIN{if (!x) print \"empty\"}")
C("nested-func-calls", "function d(x){return x*2} BEGIN{print d(d(3))}")
C("array-in-func-assign", "function s(a){a[\"new\"]=1} BEGIN{s(b); print b[\"new\"]}")
C("return-noerr", "function f(){return} BEGIN{print \"[\" f() \"]\"}")
C("printf-to-file", "BEGIN{printf \"%s\\n\", \"x\" > \"p.txt\"}")
C("print-pipe-close", "BEGIN{print \"hi\" | \"cat\"; print close(\"cat\")}")
C("assign-in-cond", "BEGIN{while((x=getline) > 0) print x}", b"m1\nm2\n")
C("fieldwidths-assign", "BEGIN{FIELDWIDTHS=\"1 2\"; $0=\"abcd\"; print $1,$2,NF}")
C("ofs-change", "BEGIN{OFS=\"-\"} {print $1,$2}", b"a b\n")
C("ors-change", "BEGIN{ORS=\"|\"} {print}", b"a\nb\n")
C("subsep-change", "BEGIN{SUBSEP=\":\"; a[1,2]=5; for(k in a) print k}")


C("pow-assoc", 'BEGIN{print 2^3^2, 2**3, -2^2, (-2)^2, 2^-2}')
C("unary-prec", 'BEGIN{x=5; print -x^2, !x, +x}')
C("mod-signs", 'BEGIN{print -5%3, 5%-3, -5%-3, 5.5%2}')
C("str-to-num", 'BEGIN{print "3.5abc"+0, "  42  "+0, "1e3"+0, ""+0, "abc"+0, "0x10"+0}')
C("num-to-str-convfmt", 'BEGIN{x=1/3; s=x; print s; print x+0; CONVFMT="%.2f"; print x ""; print x+0}')
C("field-extend", '{$5="e"; print NF, $0}', b"a b\n")
C("nf-assign-trunc", '{NF=2; print $0, NF}', b"a b c d\n")
C("nf-assign-extend", '{NF=5; print $0, NF, $5}', b"a b\n")
C("nf-assign-zero", '{NF=0; print "[" $0 "]", NF}', b"a b\n")
C("ofs-multichar", 'BEGIN{OFS="::"} {print $1,$2}', b"a b\n")
C("printf-zeroprec0", 'BEGIN{printf "%.0d|%5.0d|%.3d|\n", 0, 0, 5}')
C("printf-leftzero", 'BEGIN{printf "%-05d|%+05d|%05.1f|\n", 42, 42, 1.25}')
C("printf-neghex", 'BEGIN{printf "%x %o %d %i\n", -1, -8, "42abc", 3.99}')
C("printf-empty-c", 'BEGIN{printf "[%c][%c]\n", "", "hi"}')
C("printf-s-widthprec", 'BEGIN{printf "|%8.3s|%-8.3s|\n", "abcdef", "abcdef"}')
C("printf-big-width", 'BEGIN{printf "%d\n", 123456789012345}')
C("printf-inf-nan", 'BEGIN{printf "%f %g\n", 1e999, 0-1e999}')
C("getline-file-var", 'BEGIN{while((getline line < "data.txt") > 0) print line}', files={"data.txt": b"f1\nf2\n"})
C("getline-file-rec", 'BEGIN{getline < "data.txt"; print $2, NR}', files={"data.txt": b"a b\nc d\n"})
C("getline-missing", 'BEGIN{n=getline x < "no-such.txt"; print n}')
C("getline-pipe-close-reread", 'BEGIN{c="printf \'z\\n\'"; getline a < c; print a; close(c); getline b < c; print b}')
C("getline-bare-pipe", 'BEGIN{c="printf \'w\\n\'"; c | getline v; print v}')
C("two-files", '{print FILENAME, FNR, NR, $0}', files={"f1.txt": b"a1\na2\n", "f2.txt": b"b1\n"})
C("argv-skip", 'BEGIN{delete ARGV[1]} {print FILENAME, $0}', files={"f1.txt": b"skip\n", "f2.txt": b"keep\n"})
C("argv-append", 'BEGIN{ARGV[ARGC++]="extra.txt"} {print FILENAME, $0}', files={"extra.txt": b"added\n"})
C("env-blank", 'BEGIN{print "[" ENVIRON["HOME"] "]"}')
C("beginfile-attempt", 'BEGINFILE{print "BF"} {print}', b"x\n")
C("exit-in-begin-end-runs", 'BEGIN{exit 5} END{print "end"} {print}', b"in\n")
C("exit-in-end", '{print} END{exit 9}', b"x\n")
C("next-in-begin", 'BEGIN{next} {print}', b"x\n")
C("func-missing-arg", 'function f(a,b){print "[" a "," b "]"} BEGIN{f(1)}')
C("func-extra-arg", 'function f(a){print a} BEGIN{f(1,2,3)}')
C("substr-unicode", 'BEGIN{s="héllo"; print substr(s,2,1), substr(s,6), length(s)}')
C("index-unicode", 'BEGIN{print index("héllo", "ll")}')
C("split-var-regex", 'BEGIN{sep="[,;]"; n=split("a,b;c",p,sep); print n,p[3]}')
C("gensub-badhow", 'BEGIN{print gensub(/a/,"X","z","banana")}')
C("gensub-numeric-str", 'BEGIN{h="2"; print gensub(/a/,"X",h,"banana")}')
C("match-empty-group", 'BEGIN{match("b",/(a*)(b)/,m); print RSTART, RLENGTH, "[" m[1] "]", m[2]}')
C("asort-same-array", 'BEGIN{a[1]=3;a[2]=1;a[3]=2; asort(a); print a[1],a[2],a[3]}')
C("asorti-numkeys", 'BEGIN{a["10"]=1;a["2"]=2;a["1"]=3; asorti(a,b); print b[1],b[2],b[3]}')
C("subsep-change2", 'BEGIN{SUBSEP="-"; a[1,2]=7; print a["1-2"]}')
C("delete-in-for", 'BEGIN{a[1]=1;a[2]=2; for(k in a) delete a[k]; print length(a)}')
C("rs-crlf", 'BEGIN{RS="\r\n"} {print NR":" $0}', b"a\r\nb\r\n")
C("rs-empty-leading-blanks", 'BEGIN{RS=""} {print NR":" $0}', b"\n\nfirst\n\nsecond\n")
C("print-redirect-close", 'BEGIN{print "hi" | "cat"; print close("cat")}')
C("system-shell", 'BEGIN{r=system("echo $((1+2))"); print "rc=" r}')
C("concat-call", 'function f(x){return x "!"} BEGIN{print f("a") "b"}')
C("in-collection-subscript-expr", 'BEGIN{a["k1"]=1; k="k"; print ((k "1") in a)}')
C("multiline-pattern-range-num", 'NR>=2 && NR<=3', b"1\n2\n3\n4\n")
C("getline-in-cond-assign", 'BEGIN{while((getline < "data.txt") > 0) print NR, $0}', files={"data.txt": b"l1\nl2\n"})
C("syntax-missing-brace", '{print ')
C("syntax-bad-func", 'function (){print 1}')
C("syntax-printf-paren-comma", 'BEGIN{printf("%d", 42)}')
C("assign-field-in-expr", '{$1=$1 "x"; print}', b"a b\n")
C("postinc-applicative", 'BEGIN{a[1]=5; print a[1]++, a[1]}')
C("field-postinc", '{$1++; print}', b"5 b\n")
C("ternary-nested", 'BEGIN{x=2; print x==1?"a":x==2?"b":"c"}')
C("string-cmp-numeric-fields", '{print ($1 < $2)}', b"10 9\n9 10\na b\n")
C("empty-begin-end-only", 'BEGIN{print "b"} END{print "e", NR}')
C("big-array", 'BEGIN{for(i=1;i<=200;i++) a[i]=i; s=0; for(k in a) s+=a[k]; print s, length(a)}')
C("split-many", 'BEGIN{s=""; for(i=1;i<=100;i++) s=s (i<100? i "," : i); n=split(s,p,","); print n, p[100]}')

def main():
    ok = fail = 0
    fails = []
    with tempfile.TemporaryDirectory() as td:
        for name, args, inp, files in CASES:
            # per-binary clean dirs to compare side-effect files too
            results = []
            for tag, binpath in (("wand", WAND), ("rust", RUST)):
                work = os.path.join(td, tag)
                shutil.rmtree(work, ignore_errors=True)
                os.makedirs(work)
                for rel, content in files.items():
                    p = os.path.join(work, rel)
                    os.makedirs(os.path.dirname(p), exist_ok=True)
                    open(p, "wb").write(content)
                # special: missing-file case gets a nonexistent input arg
                use_args = list(args)
                if name == "missing-file":
                    use_args = use_args + ["nope-missing.txt"]
                elif name == "two-files":
                    use_args = use_args + ["f1.txt", "f2.txt"]
                elif name in ("argv-skip", "argv-append"):
                    use_args = use_args + (["f1.txt", "f2.txt"] if name == "argv-skip" else ["f1.txt"])
                elif name == "two-files":
                    use_args = use_args + ["f1.txt", "f2.txt"]
                elif name in ("argv-skip", "argv-append"):
                    use_args = use_args + (["f1.txt", "f2.txt"] if name == "argv-skip" else ["f1.txt"])
                rc, out, err = run(binpath, use_args, inp, work)
                side = {}
                for rel in ("out.txt", "p.txt"):
                    fp = os.path.join(work, rel)
                    if os.path.exists(fp):
                        side[rel] = open(fp, "rb").read()
                results.append((rc, out, err, side))
            if results[0] == results[1]:
                ok += 1
            else:
                fail += 1
                fails.append(name)
                print(f"FAIL {name}")
                print(f"  wand: rc={results[0][0]} out={results[0][1]!r} err={results[0][2]!r} side={results[0][3]!r}")
                print(f"  ref : rc={results[1][0]} out={results[1][1]!r} err={results[1][2]!r} side={results[1][3]!r}")
    print(f"SUMMARY ok={ok} fail={fail} total={ok+fail}")
    if fails:
        print("FAILED:", ", ".join(fails))
    return 1 if fail else 0

if __name__ == "__main__":
    sys.exit(main())
