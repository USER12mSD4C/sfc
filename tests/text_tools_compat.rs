use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn bin(name: &str) -> String {
    env!("CARGO_BIN_EXE_grep")
        .rsplit_once('/')
        .map(|(dir, _)| format!("{dir}/{name}"))
        .unwrap()
}

fn run(name: &str, args: &[&str], input: &[u8], cwd: Option<&Path>) -> Output {
    let mut cmd = Command::new(bin(name));
    cmd.args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    let mut child = cmd.spawn().unwrap();
    use std::io::Write;
    child.stdin.take().unwrap().write_all(input).unwrap();
    child.wait_with_output().unwrap()
}

fn out(o: &Output) -> String {
    assert!(
        o.status.success(),
        "command failed: {}",
        String::from_utf8_lossy(&o.stderr)
    );
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn sorted(s: &str) -> Vec<String> {
    let mut v: Vec<String> = s.lines().map(str::to_string).collect();
    v.sort();
    v
}

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sfc-text-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn setup_tree(dir: &Path) {
    fs::create_dir_all(dir.join("sub/deep")).unwrap();
    fs::write(dir.join("a.txt"), "hello world\nfoo bar\nHELLO there\ncat dog\n").unwrap();
    fs::write(dir.join("b.log"), "foo one\nfoo two\nbar three\n").unwrap();
    fs::write(dir.join("sub/c.txt"), "nested foo\n").unwrap();
    fs::write(dir.join("sub/deep/d.log"), "deep foo\n").unwrap();
}

#[test]
fn grep_matches_gnu_core_flags() {
    let dir = tmp("grep");
    setup_tree(&dir);
    assert_eq!(out(&run("grep", &["hello", "a.txt"], b"", Some(&dir))), "hello world\n");
    assert_eq!(
        out(&run("grep", &["-i", "hello", "a.txt"], b"", Some(&dir))),
        "hello world\nHELLO there\n"
    );
    assert_eq!(
        out(&run("grep", &["-E", "foo|cat", "a.txt"], b"", Some(&dir))),
        "foo bar\ncat dog\n"
    );
    assert_eq!(
        out(&run("grep", &["-E", "-i", "HELLO|cat", "a.txt"], b"", Some(&dir))),
        "hello world\nHELLO there\ncat dog\n"
    );
    assert_eq!(out(&run("grep", &["-F", "foo bar", "a.txt"], b"", Some(&dir))), "foo bar\n");
    assert_eq!(out(&run("grep", &["-c", "foo", "b.log"], b"", Some(&dir))), "2\n");
    assert_eq!(out(&run("grep", &["-n", "foo", "b.log"], b"", Some(&dir))), "1:foo one\n2:foo two\n");
    assert_eq!(out(&run("grep", &["-o", "o.", "a.txt"], b"", Some(&dir))), "o \nor\noo\nog\n");
    let a = run("grep", &["-r", "--include=*.txt", "foo", "."], b"", Some(&dir));
    assert_eq!(
        sorted(&out(&a)),
        vec!["./a.txt:foo bar", "./sub/c.txt:nested foo"]
    );
    let b = run("grep", &["-r", "--exclude-dir=deep", "foo", "."], b"", Some(&dir));
    assert_eq!(
        sorted(&out(&b)),
        vec![
            "./a.txt:foo bar",
            "./b.log:foo one",
            "./b.log:foo two",
            "./sub/c.txt:nested foo"
        ]
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn grep_context_and_null_data() {
    let dir = tmp("grep-ctx");
    fs::write(dir.join("ctx"), "a\nfoo\nb\nc\ntail\n").unwrap();
    fs::write(dir.join("nul"), b"a\0foo\0b\0").unwrap();
    assert_eq!(
        out(&run("grep", &["-B1", "-A2", "foo", "ctx"], b"", Some(&dir))),
        "a\nfoo\nb\nc\n"
    );
    let o = run("grep", &["-z", "foo", "nul"], b"", Some(&dir));
    assert_eq!(String::from_utf8_lossy(&o.stdout), "foo\0");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn sed_substitution_addresses_and_hold() {
    let o = run("sed", &["s/one/X/"], b"one two\nthree one\n", None);
    assert_eq!(out(&o), "X two\nthree X\n");
    let o = run("sed", &["-n", "s/o/O/gp"], b"foo boo\n", None);
    assert_eq!(out(&o), "fOO bOO\n");
    let o = run("sed", &["2d"], b"one\ntwo\nthree\n", None);
    assert_eq!(out(&o), "one\nthree\n");
    let o = run("sed", &["1h;2G"], b"apple\nbanana\ncherry\n", None);
    assert_eq!(out(&o), "apple\nbanana\napple\ncherry\n");
    let o = run("sed", &["-E", "s/(one|two)/X/g"], b"one two\n", None);
    assert_eq!(out(&o), "X X\n");
    let o = run("sed", &["y/abc/XYZ/"], b"abc\n", None);
    assert_eq!(out(&o), "XYZ\n");
}

#[test]
fn sed_in_place_edits_file() {
    let dir = tmp("sed-inplace");
    let f = dir.join("f");
    fs::write(&f, "one two\n").unwrap();
    let file = f.to_string_lossy().into_owned();
    let o = run("sed", &["-i", "s/one/X/", &file], b"", None);
    assert!(o.status.success());
    assert_eq!(fs::read_to_string(&f).unwrap(), "X two\n");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn awk_fields_builtins_and_control_flow() {
    let dir = tmp("awk");
    fs::write(dir.join("d"), "a 1 10\nb 2 20\nc 3 30\n").unwrap();
    let o = run("awk", &["{print $1, $3}", "d"], b"", Some(&dir));
    assert_eq!(out(&o), "a 10\nb 20\nc 30\n");
    let o = run("awk", &["NR==2 {print FNR, NR, $2}", "d"], b"", Some(&dir));
    assert_eq!(out(&o), "2 2 2\n");
    let o = run("awk", &["BEGIN{print 9/3, 3<=4, 4>=5, 2!=3}"], b"", None);
    assert_eq!(out(&o), "3 1 0 1\n");
    let o = run("awk", &["BEGIN{print \"ab\" \"cd\", 1 2}"], b"", None);
    assert_eq!(out(&o), "abcd 12\n");
    let o = run("awk", &["BEGIN{n=split(\"a,b,c\",arr,\",\"); print n, arr[2]}"], b"", None);
    assert_eq!(out(&o), "3 b\n");
    let o = run("awk", &["BEGIN{a[\"x\"]=1; print (\"x\" in a); delete a[\"x\"]; print (\"x\" in a)}"], b"", None);
    assert_eq!(out(&o), "1\n0\n");
    let o = run("awk", &["function sq(x){return x*x} {print sq($2)}", "d"], b"", Some(&dir));
    assert_eq!(out(&o), "1\n4\n9\n");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn awk_regex_printf_and_substitutions() {
    let dir = tmp("awk-text");
    fs::write(dir.join("f"), "apple 5\nbanana 6\napple 7\n").unwrap();
    let o = run("awk", &["/^a/ {print toupper($1)}", "f"], b"", Some(&dir));
    assert_eq!(out(&o), "APPLE\nAPPLE\n");
    let o = run("awk", &["{gsub(/a/,\"X\"); print}", "f"], b"", Some(&dir));
    assert_eq!(out(&o), "Xpple 5\nbXnXnX 6\nXpple 7\n");
    let o = run("awk", &["BEGIN{printf \"%s|%d|%.2f\\n\", \"x\", 4, 3.14159}"], b"", None);
    assert_eq!(out(&o), "x|4|3.14\n");
    let o = run("awk", &["BEGIN{printf \"%5s|%-5d|%g\\n\", \"x\", 4, 2.500}"], b"", None);
    assert_eq!(out(&o), "    x|4    |2.5\n");
    let o = run("awk", &["BEGIN{print match(\"abc123\", /[0-9]+/), RSTART, RLENGTH}"], b"", None);
    assert_eq!(out(&o), "4 4 3\n");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn find_predicates_and_actions() {
    let dir = tmp("find");
    setup_tree(&dir);
    let get = |args: &[&str]| {
        let o = run("find", args, b"", Some(&dir));
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        sorted(&String::from_utf8_lossy(&o.stdout))
    };
    assert_eq!(get(&[".", "-name", "*.txt"]), vec!["./a.txt", "./sub/c.txt"]);
    assert_eq!(get(&[".", "-type", "d"]), vec![".", "./sub", "./sub/deep"]);
    assert_eq!(get(&[".", "-maxdepth", "1", "-type", "f"]), vec!["./a.txt", "./b.log"]);
    assert_eq!(
        get(&[".", "!", "-name", "*.txt", "-type", "f"]),
        vec!["./b.log", "./sub/deep/d.log"]
    );
    assert_eq!(
        get(&[".", "-name", "sub", "-prune", "-o", "-name", "*.txt", "-print"]),
        vec!["./a.txt"]
    );
    assert_eq!(get(&[".", "-printf", "%p %s\\n"]).len(), 7);
    assert_eq!(get(&[".", "-printf", "%f|%h|%y\\n"])[0], ".|.|d");
    let o = run("find", &[".", "-name", "*.txt", "-exec", "echo", "{}", ";"], b"", Some(&dir));
    assert_eq!(sorted(&String::from_utf8_lossy(&o.stdout)), vec!["./a.txt", "./sub/c.txt"]);
    let o = run("find", &[".", "-name", "*.log", "-delete"], b"", Some(&dir));
    assert!(o.status.success());
    assert!(!dir.join("b.log").exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn grep_advanced_options_and_binary_handling() {
    let dir = tmp("grep-advanced");
    fs::write(dir.join("lines"), "a 1\na 2\nb 3\na 4\n").unwrap();
    fs::write(dir.join("bin"), b"foo\0bar\nfoo\n").unwrap();

    assert_eq!(
        out(&run("grep", &["-m", "1", "a", "lines"], b"", Some(&dir))),
        "a 1\n"
    );
    let ignored = run("grep", &["-I", "foo", "bin"], b"", Some(&dir));
    assert_eq!(ignored.status.code(), Some(1));
    assert!(ignored.stdout.is_empty());

    let text = run("grep", &["-a", "foo", "bin"], b"", Some(&dir));
    assert_eq!(String::from_utf8_lossy(&text.stdout), "foo\0bar\nfoo\n");

    let binary = run("grep", &["foo", "bin"], b"", Some(&dir));
    assert!(binary.status.success());
    assert!(binary.stdout.is_empty());
    assert_eq!(
        String::from_utf8_lossy(&binary.stderr),
        "grep: bin: binary file matches\n"
    );

    let null_names = run("grep", &["-lZ", "a", "lines"], b"", Some(&dir));
    assert_eq!(null_names.stdout, b"lines\0");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn sed_advanced_addresses_and_commands() {
    let dir = tmp("sed-advanced");
    fs::write(dir.join("b"), "foo\nbar\nbaz\n").unwrap();
    let data = b"foo\nbar\nbaz\n";
    assert_eq!(out(&run("sed", &["-n", "N;P;D"], data, None)), "foo\nbar\n");
    assert_eq!(out(&run("sed", &["1~2d"], data, None)), "bar\n");
    assert_eq!(out(&run("sed", &["1,+2d"], data, None)), "");
    assert_eq!(
        out(&run("sed", &["-n", "F;p", "b"], b"", Some(&dir))),
        "b\nfoo\nb\nbar\nb\nbaz\n"
    );
    assert_eq!(
        out(&run("sed", &["-n", "F;p"], b"foo\n", None)),
        "-\nfoo\n"
    );
    assert_eq!(out(&run("sed", &["-n", "l"], b"x y\n", None)), "x y$\n");
    assert_eq!(
        out(&run("sed", &[":a;N;$!ba;s/\\n/-/g"], data, None)),
        "foo-bar-baz\n"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn awk_advanced_runtime_behavior() {
    let dir = tmp("awk-advanced");
    let a = dir.join("a");
    let b = dir.join("b");
    fs::write(&a, "alpha 1\nalpha 2\nbeta 3\nalpha 4\n").unwrap();
    fs::write(&b, "foo\nbar\n").unwrap();
    let a_name = a.to_string_lossy().into_owned();
    let b_name = b.to_string_lossy().into_owned();

    assert_eq!(
        out(&run("awk", &["{getline; print NR, $0}", &a_name], b"", None)),
        "2 alpha 2\n4 alpha 4\n"
    );
    assert_eq!(
        out(&run(
            "awk",
            &["FNR==1{nextfile} {print}", &a_name, &b_name],
            b"",
            None
        )),
        ""
    );
    assert_eq!(
        out(&run("awk", &["BEGIN{print ARGC, ARGV[1]}", &a_name], b"", None)),
        format!("2 {a_name}\n")
    );
    assert_eq!(
        out(&run(
            "awk",
            &["BEGIN{match(\"abc123\", /[0-9]+/, m); print m[0]}"],
            b"",
            None
        )),
        "123\n"
    );
    assert_eq!(
        out(&run("awk", &["BEGIN{RS=\"\"} {print NR, $1}", &a_name], b"", None)),
        "1 alpha\n"
    );
    assert_eq!(
        out(&run("awk", &["{print (/alpha/ ? 1 : 0)}", &a_name], b"", None)),
        "1\n1\n0\n1\n"
    );
    assert_eq!(
        out(&run("awk", &["BEGIN{printf \"%*d\\n\", 5, 7}"], b"", None)),
        "    7\n"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn find_inode_and_recent_time_predicates() {
    use std::os::unix::fs::MetadataExt;

    let dir = tmp("find-advanced");
    fs::write(dir.join("a"), "alpha\n").unwrap();
    fs::write(dir.join("b"), "beta\n").unwrap();
    let ino = fs::metadata(dir.join("a")).unwrap().ino().to_string();

    let by_ino = run("find", &[".", "-inum", &ino], b"", Some(&dir));
    assert_eq!(sorted(&String::from_utf8_lossy(&by_ino.stdout)), vec!["./a"]);

    let recent = run("find", &[".", "-newermt", "1 hour ago"], b"", Some(&dir));
    let listed = sorted(&String::from_utf8_lossy(&recent.stdout));
    assert!(listed.contains(&"./a".to_string()));
    assert!(listed.contains(&"./b".to_string()));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn sed_multi_file_stream_and_compound_scripts() {
    use std::path::Path;

    let dir = tmp("sed-stream");
    fs::write(
        dir.join("a"),
        "alpha 1\nalpha 2\nbeta 3\nalpha 4\n",
    )
    .unwrap();
    fs::write(dir.join("b"), "one\ntwo\nthree\n").unwrap();
    let a = Path::new("a");
    let b = Path::new("b");
    let in_dir: Option<&Path> = Some(dir.as_path());

    assert_eq!(
        out(&run("sed", &["-n", "=", a.to_str().unwrap(), b.to_str().unwrap()], b"", in_dir)),
        "1\n2\n3\n4\n5\n6\n7\n"
    );
    assert_eq!(
        out(&run(
            "sed",
            &["-n", "1,2p", a.to_str().unwrap(), b.to_str().unwrap()],
            b"",
            in_dir
        )),
        "alpha 1\nalpha 2\n"
    );
    assert_eq!(
        out(&run(
            "sed",
            &["-n", "$=", a.to_str().unwrap(), b.to_str().unwrap()],
            b"",
            in_dir
        )),
        "7\n"
    );
    assert_eq!(
        out(&run(
            "sed",
            &["-s", "-n", "=", a.to_str().unwrap(), b.to_str().unwrap()],
            b"",
            in_dir
        )),
        "1\n2\n3\n4\n1\n2\n3\n"
    );
    assert_eq!(
        out(&run("sed", &["s/a/X/;s/1/Y/", "a"], b"", in_dir)),
        "Xlpha Y\nXlpha 2\nbetX 3\nXlpha 4\n"
    );
    assert_eq!(
        out(&run("sed", &["-n", "/alpha/{=;p}", "a"], b"", in_dir)),
        "1\nalpha 1\n2\nalpha 2\n4\nalpha 4\n"
    );
    assert_eq!(
        out(&run("sed", &["y/abc/xyz/;s/x/Q/", "a"], b"", in_dir)),
        "Qlphx 1\nQlphx 2\nyetQ 3\nQlphx 4\n"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn awk_printf_zero_padding_and_match_operators() {
    assert_eq!(
        out(&run("awk", &["BEGIN{print sprintf(\"%05.2f\", 3.1)}"], b"", None)),
        "03.10\n"
    );
    assert_eq!(
        out(&run(
            "awk",
            &["BEGIN{print (\"a\" ~ /a/), (\"b\" !~ /a/)}"],
            b"",
            None
        )),
        "1 1\n"
    );
    assert_eq!(
        out(&run("awk", &["BEGIN{print sprintf(\"%08.3e\", 3.1)}"], b"", None)),
        "3.100e+00\n"
    );
}

#[test]
fn awk_ofmt_system_exit_and_array_operations() {
    assert_eq!(
        out(&run(
            "awk",
            &["BEGIN{print sqrt(9), exp(0), log(1), atan2(0,-1)}"],
            b"",
            None
        )),
        "3 1 0 3.14159\n"
    );
    assert_eq!(
        out(&run("awk", &["BEGIN{print system(\"exit 3\")}"], b"", None)),
        "3\n"
    );
    assert_eq!(
        out(&run(
            "awk",
            &["BEGIN{a[1]=1;a[2]=2; print length(a)}"],
            b"",
            None
        )),
        "2\n"
    );
    assert_eq!(
        out(&run(
            "awk",
            &["BEGIN{a[1]=1; delete a; print (1 in a)}"],
            b"",
            None
        )),
        "0\n"
    );
}

#[test]
fn sed_quit_status_and_null_data_delimiter() {
    let dir = tmp("sed-q");
    fs::write(dir.join("a"), "alpha 1\nalpha 2\nbeta 3\n").unwrap();
    let quit = run("sed", &["2q5", "a"], b"", Some(&dir));
    assert_eq!(quit.status.code(), Some(5));
    assert_eq!(String::from_utf8_lossy(&quit.stdout), "alpha 1\nalpha 2\n");

    let null = run("sed", &["-z", "s/\\n/-/g"], b"alpha 1\nalpha 2\n", None);
    assert_eq!(String::from_utf8_lossy(&null.stdout), "alpha 1-alpha 2-");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn grep_binary_files_modes() {
    let dir = tmp("grep-binary-mode");
    fs::write(dir.join("bin"), b"foo\0bar\nfoo\n").unwrap();

    let without = run(
        "grep",
        &["--binary-files=without-match", "foo", "bin"],
        b"",
        Some(&dir),
    );
    assert_eq!(without.status.code(), Some(1));
    assert!(without.stdout.is_empty());

    let text = run("grep", &["-T", "foo", "bin"], b"", Some(&dir));
    assert_eq!(String::from_utf8_lossy(&text.stdout), "foo\0bar\nfoo\n");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn find_printf_directives_and_samefile() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tmp("find-printf");
    fs::write(dir.join("a"), "abc\n").unwrap();
    let mode = format!("{:o}", fs::metadata(dir.join("a")).unwrap().permissions().mode() & 0o777);

    let formatted = run(
        "find",
        &[".", "-maxdepth", "1", "-printf", "%P|%p|%f|%h|%y|%s|%m\n"],
        b"",
        Some(&dir),
    );
    let lines = sorted(&String::from_utf8_lossy(&formatted.stdout));
    assert!(lines.contains(&format!("a|./a|a|.|f|4|{mode}")));

    let same = run("find", &[".", "-samefile", "a", "-print"], b"", Some(&dir));
    assert_eq!(sorted(&String::from_utf8_lossy(&same.stdout)), vec!["./a"]);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn find_round4_printf_and_time_predicates() {
    use std::os::unix::fs::MetadataExt;

    let dir = tmp("find-round4");
    fs::write(dir.join("a"), "abc\n").unwrap();
    std::os::unix::fs::symlink("a", dir.join("link")).unwrap();
    let meta = fs::metadata(dir.join("a")).unwrap();

    let formatted = run(
        "find",
        &[".", "-maxdepth", "1", "-printf", "%D|%i|%n|%u|%g|%k|%b|%l\n"],
        b"",
        Some(&dir),
    );
    let lines = sorted(&String::from_utf8_lossy(&formatted.stdout));
    let a_line = lines
        .iter()
        .find(|l| l.split('|').nth(1) == Some(meta.ino().to_string().as_str()))
        .unwrap();
    let fields: Vec<&str> = a_line.split('|').collect();
    assert_eq!(fields[0], meta.dev().to_string());
    assert_eq!(fields[2], meta.nlink().to_string());
    assert_eq!(fields[5], (meta.blocks() / 2).to_string());
    assert_eq!(fields[6], meta.blocks().to_string());
    assert_eq!(fields[7], "");
    assert!(lines.iter().any(|l| l.ends_with("|a")));

    let times = run("find", &[".", "-name", "a", "-printf", "%T@ %A@ %C@\n"], b"", Some(&dir));
    let tline = String::from_utf8_lossy(&times.stdout).trim().to_string();
    let stamp = tline.split_whitespace().next().unwrap();
    let secs: f64 = stamp.parse().unwrap();
    let expected = meta
        .modified()
        .unwrap()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs_f64();
    assert!((secs - expected).abs() < 1.0);
    assert_eq!(stamp.split('.').nth(1).unwrap().len(), 10);

    let target_types = run(
        "find",
        &[".", "-maxdepth", "1", "-printf", "%y %Y %f\n"],
        b"",
        Some(&dir),
    );
    assert!(String::from_utf8_lossy(&target_types.stdout).contains("l f link"));

    let ctime = run("find", &[".", "-newerct", "1 hour ago", "-print"], b"", Some(&dir));
    assert!(sorted(&String::from_utf8_lossy(&ctime.stdout)).contains(&"./a".to_string()));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn grep_group_separators_and_case_insensitive_alias() {
    let dir = tmp("grep-groups");
    fs::write(dir.join("gap"), "alpha 1\nzzz\nzzz\nalpha 4\n").unwrap();
    fs::write(dir.join("a"), "alpha 1\nalpha 2\nbeta 3\n").unwrap();

    let default_sep = run("grep", &["-A1", "alpha", "gap"], b"", Some(&dir));
    assert_eq!(
        String::from_utf8_lossy(&default_sep.stdout),
        "alpha 1\nzzz\n--\nalpha 4\n"
    );
    let custom_sep = run(
        "grep",
        &["--group-separator=SEP", "-A1", "alpha", "gap"],
        b"",
        Some(&dir),
    );
    assert_eq!(
        String::from_utf8_lossy(&custom_sep.stdout),
        "alpha 1\nzzz\nSEP\nalpha 4\n"
    );
    let no_sep = run(
        "grep",
        &["--no-group-separator", "-A1", "alpha", "gap"],
        b"",
        Some(&dir),
    );
    assert_eq!(
        String::from_utf8_lossy(&no_sep.stdout),
        "alpha 1\nzzz\nalpha 4\n"
    );

    let insensitive = run("grep", &["-y", "ALPHA", "a"], b"", Some(&dir));
    assert_eq!(
        String::from_utf8_lossy(&insensitive.stdout),
        "alpha 1\nalpha 2\n"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn sed_file_commands_backup_suffix_and_empty_regex() {
    let dir = tmp("sed-file-cmds");
    let original = "alpha 1\nalpha 2\nbeta 3\nalpha 4\n";
    fs::write(dir.join("a"), original).unwrap();
    fs::write(dir.join("b"), "one\ntwo\nthree\n").unwrap();

    let read = run("sed", &["1r b", "a"], b"", Some(&dir));
    assert_eq!(
        String::from_utf8_lossy(&read.stdout),
        "alpha 1\none\ntwo\nthree\nalpha 2\nbeta 3\nalpha 4\n"
    );

    let write = run("sed", &["-n", "1w out", "a"], b"", Some(&dir));
    assert!(write.stdout.is_empty());
    assert_eq!(fs::read_to_string(dir.join("out")).unwrap(), "alpha 1\n");

    let backup = run("sed", &["-i.bak", "s/a/X/", "a"], b"", Some(&dir));
    assert!(backup.status.success());
    assert_eq!(fs::read_to_string(dir.join("a.bak")).unwrap(), original);
    assert!(fs::read_to_string(dir.join("a"))
        .unwrap()
        .starts_with("Xlpha 1"));

    let empty = run("sed", &["-n", "//p", "a"], b"", Some(&dir));
    assert!(!empty.status.success());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn awk_variable_options_time_builtins_and_division_check() {
    assert_eq!(
        out(&run("awk", &["-v", "x=5", "BEGIN{print x}"], b"", None)),
        "5\n"
    );
    assert_eq!(
        out(&run(
            "awk",
            &["BEGIN{print (systime() > 0)}"],
            b"",
            None
        )),
        "1\n"
    );
    assert_eq!(
        out(&run(
            "awk",
            &["BEGIN{print strftime(\"%Y\", 0)}"],
            b"",
            None
        )),
        "1970\n"
    );
    let div = run("awk", &["BEGIN{print 1/0}"], b"", None);
    assert!(!div.status.success());
    assert!(div.stdout.is_empty());
}

#[test]
fn find_uid_predicate_and_ls_action() {
    use std::os::unix::fs::MetadataExt;

    let dir = tmp("find-ls");
    fs::write(dir.join("a"), "abc\n").unwrap();
    let uid = fs::metadata(dir.join("a")).unwrap().uid();

    let by_uid = run("find", &[".", "-uid", &uid.to_string(), "-print"], b"", Some(&dir));
    assert_eq!(
        sorted(&String::from_utf8_lossy(&by_uid.stdout)),
        vec![".", "./a"]
    );

    let listing = run("find", &[".", "-maxdepth", "1", "-ls"], b"", Some(&dir));
    let lines = sorted(&String::from_utf8_lossy(&listing.stdout));
    let a_line = lines.iter().find(|l| l.ends_with("./a")).unwrap();
    assert!(a_line.contains("-rw-r--r--"));
    assert!(a_line.contains("user12ms") || a_line.contains(&uid.to_string()));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn sed_z_t_commands_and_range_change() {
    let dir = tmp("sed-round6");
    fs::write(dir.join("a"), "alpha 1\nalpha 2\nbeta 3\nalpha 4\n").unwrap();

    let zero = run("sed", &["-n", "z;p", "a"], b"", Some(&dir));
    assert_eq!(String::from_utf8_lossy(&zero.stdout), "\n\n\n\n");

    let branch = run("sed", &["-n", "1T end; p; :end", "a"], b"", Some(&dir));
    assert_eq!(
        String::from_utf8_lossy(&branch.stdout),
        "alpha 2\nbeta 3\nalpha 4\n"
    );

    let change = run("sed", &["1,3c changed", "a"], b"", Some(&dir));
    assert_eq!(String::from_utf8_lossy(&change.stdout), "changed\nalpha 4\n");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn awk_negative_zero_and_output_redirection() {
    let zero = run("awk", &["BEGIN{print -0.0}"], b"", None);
    assert_eq!(String::from_utf8_lossy(&zero.stdout), "0\n");

    let dir = tmp("awk-redirect");
    let redirected = run(
        "awk",
        &["{print > \"out\"} END{close(\"out\")}"],
        b"alpha 1\nalpha 2\n",
        Some(&dir),
    );
    assert!(redirected.status.success());
    assert!(redirected.stdout.is_empty());
    assert_eq!(
        fs::read_to_string(dir.join("out")).unwrap(),
        "alpha 1\nalpha 2\n"
    );

    let piped = run(
        "awk",
        &["BEGIN{print \"hello\" | \"cat > piped\"; print close(\"cat > piped\")}"],
        b"",
        Some(&dir),
    );
    assert_eq!(String::from_utf8_lossy(&piped.stdout), "0\n");
    assert_eq!(fs::read_to_string(dir.join("piped")).unwrap(), "hello\n");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn find_minutes_comparison_and_fprintf() {
    let dir = tmp("find-round6");
    fs::write(dir.join("a"), "abc\n").unwrap();

    let newer = run("find", &[".", "-name", "a", "-mmin", "+0", "-print"], b"", Some(&dir));
    assert_eq!(
        sorted(&String::from_utf8_lossy(&newer.stdout)),
        vec!["./a"]
    );

    let formatted = run(
        "find",
        &[".", "-maxdepth", "1", "-name", "a", "-fprintf", "out", "%p\\n"],
        b"",
        Some(&dir),
    );
    assert!(formatted.status.success());
    assert_eq!(fs::read_to_string(dir.join("out")).unwrap(), "./a\n");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn od_character_output_uses_gnu_escapes() {
    let rendered = run("od", &["-An", "-c"], b"a\0\n\t", None);
    assert_eq!(
        String::from_utf8_lossy(&rendered.stdout),
        "   a  \\0  \\n  \\t\n"
    );
}
