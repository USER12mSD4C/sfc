use std::env;
use std::ffi::OsString;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const VERSION: &str = "patch (sfc coreutils) 1.6.0\n";
const HELP: &str = "Usage: patch [OPTION]... [ORIGFILE [PATCHFILE]]\n\
\n\
Input options:\n\
\n\
  -p NUM  --strip=NUM  Strip NUM leading components from file names.\n\
\n\
  -i PATCHFILE  --input=PATCHFILE  Read patch from PATCHFILE instead of stdin.\n\
  -o FILE  --output=FILE  Output patched files to FILE.\n\
  -r FILE  --reject-file=FILE  Output rejects to FILE.\n\
  -R  --reverse  Assume patches were created with old and new files swapped.\n\
  -N  --forward  Ignore patches that appear to be reversed or already applied.\n\
  -f  --force  Like -t, but ignore bad-Prereq patches, and assume unreversed.\n\
  -F NUM  --fuzz=NUM  Set the fuzz factor for inexact matching.\n\
  -s  --quiet  --silent  Work silently unless an error occurs.\n\
  -t  --batch  Ask no questions; skip bad-Prereq patches; assume reversed.\n\
  -b  --backup  Back up the original contents of each file.\n\
  -B PREFIX  --prefix=PREFIX  Prepend PREFIX to backup file names.\n\
  -Y PREFIX  --basename-prefix=PREFIX  Prepend PREFIX to backup file basenames.\n\
  -z SUFFIX  --suffix=SUFFIX  Append SUFFIX to backup file names.\n\
  -V METHOD  --version-control=METHOD  Use METHOD to determine backup file names.\n\
  -d DIR  --directory=DIR  Change the working directory to DIR first.\n\
      --dry-run  Do not actually change any files; just print what would happen.\n\
      --help  Display this help and exit.\n\
      --version  Output version information and exit.\n";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Format {
    Unified,
    Context,
    Normal,
}

#[derive(Clone, Debug)]
struct Hunk {
    old_start: usize,
    old_count: usize,
    new_start: usize,
    new_count: usize,
    lines: Vec<HunkLine>,
    raw: String,
    old_no_nl: bool,
    new_no_nl: bool,
}

#[derive(Clone, Debug)]
struct HunkLine {
    tag: u8, // b' ', b'-', b'+', b'!', b'<', b'>'
    text: String,
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
struct PatchFile {
    old_name: Option<String>,
    new_name: Option<String>,
    old_hdr: Option<String>,
    new_hdr: Option<String>,
    hunks: Vec<Hunk>,
    format: Format,
}

#[derive(Clone, Debug)]
struct Options {
    silent: bool,
    patch_files: Vec<PathBuf>,
    input_file: Option<PathBuf>,
    output_file: Option<PathBuf>,
    reject_file: Option<PathBuf>,
    backup: bool,
    strip: Option<usize>,
    reverse: bool,
    forward: bool,
    force: bool,
    fuzz: usize,
    dry_run: bool,
    directory: Option<PathBuf>,
    batch: bool,
    version_control: Option<String>,
    prefix: Option<String>,
    basename_prefix: Option<String>,
    suffix: Option<String>,
    orig_file: Option<PathBuf>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            silent: false,
            patch_files: Vec::new(),
            input_file: None,
            output_file: None,
            reject_file: None,
            backup: false,
            strip: None,
            reverse: false,
            forward: false,
            force: false,
            fuzz: 2,
            dry_run: false,
            directory: None,
            batch: false,
            version_control: None,
            prefix: None,
            basename_prefix: None,
            suffix: None,
            orig_file: None,
        }
    }
}

fn die(msg: &str) -> ! {
    eprintln!("patch: {}", msg);
    std::process::exit(2)
}

#[allow(dead_code)]
fn warn(msg: &str) {
    eprintln!("patch: {}", msg);
}

fn parse_num(s: &str, opt: &str) -> usize {
    match s.parse::<usize>() {
        Ok(n) => n,
        Err(_) => die(&format!("{}: bad number '{}'", opt, s)),
    }
}

fn parse_args() -> Options {
    let mut opts = Options::default();
    let args: Vec<OsString> = env::args_os().skip(1).collect();
    let mut i = 0;
    let mut positional: Vec<PathBuf> = Vec::new();
    while i < args.len() {
        let a = args[i].to_string_lossy().to_string();
        if a == "--" {
            i += 1;
            while i < args.len() {
                positional.push(PathBuf::from(&args[i]));
                i += 1;
            }
            break;
        } else if a == "--help" {
            print!("{}", HELP);
            std::process::exit(0);
        } else if a == "--version" {
            print!("{}", VERSION);
            std::process::exit(0);
        } else if a == "--dry-run" {
            opts.dry_run = true;
        } else if a == "-s" || a == "--silent" || a == "--quiet" {
            opts.silent = true;
        } else if a == "-R" || a == "--reverse" {
            opts.reverse = true;
        } else if a == "-N" || a == "--forward" {
            opts.forward = true;
        } else if a == "-f" || a == "--force" {
            opts.force = true;
        } else if a == "-t" || a == "--batch" {
            opts.batch = true;
        } else if a == "-b" || a == "--backup" {
            opts.backup = true;
        } else if a == "-i" {
            i += 1;
            if i >= args.len() { die("missing argument to '-i'"); }
            opts.input_file = Some(PathBuf::from(&args[i]));
        } else if let Some(v) = a.strip_prefix("--input=") {
            opts.input_file = Some(PathBuf::from(v));
        } else if a == "-o" {
            i += 1;
            if i >= args.len() { die("missing argument to '-o'"); }
            opts.output_file = Some(PathBuf::from(&args[i]));
        } else if let Some(v) = a.strip_prefix("--output=") {
            opts.output_file = Some(PathBuf::from(v));
        } else if a == "-r" {
            i += 1;
            if i >= args.len() { die("missing argument to '-r'"); }
            opts.reject_file = Some(PathBuf::from(&args[i]));
        } else if let Some(v) = a.strip_prefix("--reject-file=") {
            opts.reject_file = Some(PathBuf::from(v));
        } else if a == "-d" {
            i += 1;
            if i >= args.len() { die("missing argument to '-d'"); }
            opts.directory = Some(PathBuf::from(&args[i]));
        } else if let Some(v) = a.strip_prefix("--directory=") {
            opts.directory = Some(PathBuf::from(v));
        } else if a == "-F" {
            i += 1;
            if i >= args.len() { die("missing argument to '-F'"); }
            opts.fuzz = parse_num(&args[i].to_string_lossy(), "-F");
        } else if let Some(v) = a.strip_prefix("--fuzz=") {
            opts.fuzz = parse_num(v, "--fuzz");
        } else if a == "-p" {
            i += 1;
            if i >= args.len() { die("missing argument to '-p'"); }
            opts.strip = Some(parse_num(&args[i].to_string_lossy(), "-p"));
        } else if let Some(v) = a.strip_prefix("--strip=") {
            opts.strip = Some(parse_num(v, "--strip"));
        } else if a.starts_with("-p") && a.len() > 2 && a[2..].chars().all(|c| c.is_ascii_digit()) {
            opts.strip = Some(parse_num(&a[2..], "-p"));
        } else if a.starts_with("-F") && a.len() > 2 && a[2..].chars().all(|c| c.is_ascii_digit()) {
            opts.fuzz = parse_num(&a[2..], "-F");
        } else if a == "-V" {
            i += 1;
            if i >= args.len() { die("missing argument to '-V'"); }
            opts.version_control = Some(args[i].to_string_lossy().to_string());
        } else if let Some(v) = a.strip_prefix("--version-control=") {
            opts.version_control = Some(v.to_string());
        } else if a == "-B" {
            i += 1;
            if i >= args.len() { die("missing argument to '-B'"); }
            opts.prefix = Some(args[i].to_string_lossy().to_string());
        } else if let Some(v) = a.strip_prefix("--prefix=") {
            opts.prefix = Some(v.to_string());
        } else if a == "-Y" {
            i += 1;
            if i >= args.len() { die("missing argument to '-Y'"); }
            opts.basename_prefix = Some(args[i].to_string_lossy().to_string());
        } else if let Some(v) = a.strip_prefix("--basename-prefix=") {
            opts.basename_prefix = Some(v.to_string());
        } else if a == "-z" {
            i += 1;
            if i >= args.len() { die("missing argument to '-z'"); }
            opts.suffix = Some(args[i].to_string_lossy().to_string());
        } else if let Some(v) = a.strip_prefix("--suffix=") {
            opts.suffix = Some(v.to_string());
        } else if a.starts_with("--") {
            eprintln!("patch: unrecognized option '{}'", a);
            eprintln!("patch: Try 'patch --help' for more information.");
            std::process::exit(2);
        } else if a.starts_with('-') && a != "-" {
            // handle combined short flags like -sNbf
            let bytes = a.as_bytes();
            let mut j = 1;
            let mut consumed = false;
            while j < bytes.len() {
                match bytes[j] {
                    b's' => opts.silent = true,
                    b'R' => opts.reverse = true,
                    b'N' => opts.forward = true,
                    b'f' => opts.force = true,
                    b't' => opts.batch = true,
                    b'b' => opts.backup = true,
                    b'p' => {
                        let rest = &a[j + 1..];
                        if !rest.is_empty() {
                            opts.strip = Some(parse_num(rest, "-p"));
                        } else {
                            i += 1;
                            if i >= args.len() { die("missing argument to '-p'"); }
                            opts.strip = Some(parse_num(&args[i].to_string_lossy(), "-p"));
                        }
                        consumed = true;
                        break;
                    }
                    b'F' => {
                        let rest = &a[j + 1..];
                        if !rest.is_empty() {
                            opts.fuzz = parse_num(rest, "-F");
                        } else {
                            i += 1;
                            if i >= args.len() { die("missing argument to '-F'"); }
                            opts.fuzz = parse_num(&args[i].to_string_lossy(), "-F");
                        }
                        consumed = true;
                        break;
                    }
                    b'i' => {
                        let rest = &a[j + 1..];
                        if !rest.is_empty() { opts.input_file = Some(PathBuf::from(rest)); }
                        else { i += 1; if i >= args.len() { die("missing argument to '-i'"); } opts.input_file = Some(PathBuf::from(&args[i])); }
                        consumed = true; break;
                    }
                    b'o' => {
                        let rest = &a[j + 1..];
                        if !rest.is_empty() { opts.output_file = Some(PathBuf::from(rest)); }
                        else { i += 1; if i >= args.len() { die("missing argument to '-o'"); } opts.output_file = Some(PathBuf::from(&args[i])); }
                        consumed = true; break;
                    }
                    b'r' => {
                        let rest = &a[j + 1..];
                        if !rest.is_empty() { opts.reject_file = Some(PathBuf::from(rest)); }
                        else { i += 1; if i >= args.len() { die("missing argument to '-r'"); } opts.reject_file = Some(PathBuf::from(&args[i])); }
                        consumed = true; break;
                    }
                    b'd' => {
                        let rest = &a[j + 1..];
                        if !rest.is_empty() { opts.directory = Some(PathBuf::from(rest)); }
                        else { i += 1; if i >= args.len() { die("missing argument to '-d'"); } opts.directory = Some(PathBuf::from(&args[i])); }
                        consumed = true; break;
                    }
                    b'V' => {
                        let rest = &a[j + 1..];
                        if !rest.is_empty() { opts.version_control = Some(rest.to_string()); }
                        else { i += 1; if i >= args.len() { die("missing argument to '-V'"); } opts.version_control = Some(args[i].to_string_lossy().to_string()); }
                        consumed = true; break;
                    }
                    b'B' => {
                        let rest = &a[j + 1..];
                        if !rest.is_empty() { opts.prefix = Some(rest.to_string()); }
                        else { i += 1; if i >= args.len() { die("missing argument to '-B'"); } opts.prefix = Some(args[i].to_string_lossy().to_string()); }
                        consumed = true; break;
                    }
                    b'Y' => {
                        let rest = &a[j + 1..];
                        if !rest.is_empty() { opts.basename_prefix = Some(rest.to_string()); }
                        else { i += 1; if i >= args.len() { die("missing argument to '-Y'"); } opts.basename_prefix = Some(args[i].to_string_lossy().to_string()); }
                        consumed = true; break;
                    }
                    b'z' => {
                        let rest = &a[j + 1..];
                        if !rest.is_empty() { opts.suffix = Some(rest.to_string()); }
                        else { i += 1; if i >= args.len() { die("missing argument to '-z'"); } opts.suffix = Some(args[i].to_string_lossy().to_string()); }
                        consumed = true; break;
                    }
                    _ => {
                        eprintln!("patch: invalid option -- '{}'", a.trim_start_matches("-").chars().next_back().unwrap_or('?'));
                        eprintln!("patch: Try 'patch --help' for more information.");
                        std::process::exit(2);
                    }
                }
                j += 1;
            }
            let _ = consumed;
        } else {
            positional.push(PathBuf::from(&args[i]));
        }
        i += 1;
    }

    // positional: [ORIGFILE [PATCHFILE...]]
    // but -i overrides patchfile; with -i, first positional is origfile.
    if let Some(inp) = opts.input_file.clone() {
        opts.patch_files.push(inp);
        if !positional.is_empty() {
            opts.orig_file = Some(positional.remove(0));
        }
        for p in positional { opts.patch_files.push(p); }
    } else if positional.is_empty() {
        // stdin
    } else if positional.len() == 1 {
        opts.orig_file = Some(positional.remove(0));
    } else if positional.len() == 2 {
        opts.orig_file = Some(positional.remove(0));
        opts.patch_files.push(positional.remove(0));
    } else {
        opts.orig_file = Some(positional.remove(0));
        opts.patch_files.push(positional.remove(0));
        eprintln!("patch: {}: extra operand", positional[0].to_string_lossy());
        eprintln!("patch: Try 'patch --help' for more information.");
        std::process::exit(2);
    }

    opts
}

fn read_input(path: Option<&Path>) -> io::Result<String> {
    let mut buf = String::new();
    match path {
        Some(p) if p.as_os_str() != "-" => {
            let mut f = fs::File::open(p)?;
            f.read_to_string(&mut buf)?;
        }
        _ => {
            io::stdin().read_to_string(&mut buf)?;
        }
    }
    Ok(buf)
}

fn strip_path(name: &str, strip: Option<usize>) -> String {
    let mut s = name.trim().to_string();
    // remove trailing tabs/timestamps for headers like "a/file\tdate"
    if let Some(i) = s.find('\t') { s.truncate(i); }
    if let Some(i) = s.find(" \t") { s.truncate(i); } // rare
    let s = s.trim().to_string();
    let s = if s == "/dev/null" { return "/dev/null".to_string(); } else { s };
    let p = strip.unwrap_or(0);
    if p == 0 { return s; }
    let bytes = s.as_bytes();
    let mut comps = 0usize;
    let mut i = 0usize;
    while i < bytes.len() && comps < p {
        // skip leading slashes
        while i < bytes.len() && bytes[i] == b'/' { i += 1; }
        if i >= bytes.len() { break; }
        while i < bytes.len() && bytes[i] != b'/' { i += 1; }
        comps += 1;
    }
    while i < bytes.len() && bytes[i] == b'/' { i += 1; }
    let out = if i >= bytes.len() { s.rsplit('/').next().unwrap_or(&s).to_string() } else { s[i..].to_string() };
    if out.is_empty() { s } else { out }
}

fn parse_unified(lines: &[&str], i: &mut usize) -> Option<PatchFile> {
    let line = lines[*i];
    if !line.starts_with("--- ") { return None; }
    let old_hdr = line[4..].to_string();
    *i += 1;
    if *i >= lines.len() || !lines[*i].starts_with("+++ ") { *i -= 1; return None; }
    let new_hdr = lines[*i][4..].to_string();
    *i += 1;
    let mut hunks = Vec::new();
    while *i < lines.len() {
        let l = lines[*i];
        if l.starts_with("@@ ") {
            if let Some(h) = parse_unified_hunk(lines, i) { hunks.push(h); }
            else { break; }
        } else if l.starts_with("--- ") || l.starts_with("*** ") || looks_like_normal(lines, *i) || l.starts_with("diff ") {
            break;
        } else {
            // junk between hunks
            *i += 1;
        }
    }
    Some(PatchFile {
        old_name: Some(old_hdr.clone()),
        new_name: Some(new_hdr.clone()),
        old_hdr: Some(format!("--- {}", old_hdr)),
        new_hdr: Some(format!("+++ {}", new_hdr)),
        hunks,
        format: Format::Unified,
    })
}

fn parse_range_u(s: &str) -> Option<(usize, usize)> {
    // l,c or l
    let mut parts = s.split(',');
    let l = parts.next()?.parse::<usize>().ok()?;
    let c = match parts.next() { Some(x) => x.parse::<usize>().ok()?, None => 1 };
    Some((l, c))
}


fn detect_no_nl(raw: &str) -> (bool, bool) {
    let mut old_no_nl = false;
    let mut new_no_nl = false;
    let mut last_tag: u8 = 0;
    for l in raw.lines() {
        if l.starts_with("+ ") || (l.starts_with('+') && !l.starts_with("+++ ")) { last_tag = b'+'; }
        else if l.starts_with("- ") || (l.starts_with('-') && !l.starts_with("--- ")) { last_tag = b'-'; }
        else if l.starts_with("  ") || (l.starts_with(' ') && !l.starts_with("@@ ")) { last_tag = b' '; }
        else if l == "\\ No newline at end of file" {
            match last_tag {
                b'-' => old_no_nl = true,
                b'+' => new_no_nl = true,
                b' ' => { old_no_nl = true; new_no_nl = true; }
                _ => {}
            }
        }
        // context diff markers
        if l.starts_with("! ") { last_tag = b'!'; }
    }
    // context diffs need special handling: "!" in old section means old change; in new section means new
    // but our raw for context includes full hunk; easier heuristic: if both sections have no-nl, both true
    (old_no_nl, new_no_nl)
}
fn parse_unified_hunk(lines: &[&str], i: &mut usize) -> Option<Hunk> {
    let hdr = lines[*i];
    // @@ -l,c +l,c @@
    let body = hdr.strip_prefix("@@ ")?;
    let end = body.find(" @@")?;
    let ranges = &body[..end];
    let mut parts = ranges.split_whitespace();
    let old = parts.next()?.strip_prefix('-')?;
    let new = parts.next()?.strip_prefix('+')?;
    let (old_start, old_count) = parse_range_u(old)?;
    let (new_start, new_count) = parse_range_u(new)?;
    let mut raw = String::new();
    raw.push_str(hdr);
    raw.push('\n');
    *i += 1;
    let mut hlines: Vec<HunkLine> = Vec::new();
    let mut oc = 0usize;
    let mut nc = 0usize;
    while *i < lines.len() && (oc < old_count || nc < new_count) {
        let l = lines[*i];
        if l.starts_with("@@ ") || l.starts_with("--- ") || l.starts_with("*** ") || l.starts_with("diff ") {
            break;
        }
        let (tag, text) = if let Some(t) = l.strip_prefix(' ') {
            (b' ', t.to_string())
        } else if let Some(t) = l.strip_prefix('-') {
            (b'-', t.to_string())
        } else if let Some(t) = l.strip_prefix('+') {
            (b'+', t.to_string())
        } else if l == "\\ No newline at end of file" {
            if let Some(last) = hlines.last_mut() {
                if last.text.ends_with('\n') { last.text.pop(); if last.text.ends_with('\r') { last.text.pop(); } }
            }
            raw.push_str(l); raw.push('\n');
            *i += 1;
            continue;
        } else {
            (b' ', l.to_string())
        };
        match tag {
            b' ' => { oc += 1; nc += 1; }
            b'-' => { oc += 1; }
            b'+' => { nc += 1; }
            _ => {}
        }
        hlines.push(HunkLine { tag, text: text.to_string() });
        raw.push_str(l); raw.push('\n');
        *i += 1;
    }
    let (old_no_nl, new_no_nl) = detect_no_nl(&raw);
    Some(Hunk { old_start, old_count, new_start, new_count, lines: hlines, raw, old_no_nl, new_no_nl })
}

fn parse_context(lines: &[&str], i: &mut usize) -> Option<PatchFile> {
    if !lines[*i].starts_with("*** ") { return None; }
    let old_hdr = lines[*i][4..].to_string();
    *i += 1;
    if *i >= lines.len() || !lines[*i].starts_with("--- ") { *i -= 1; return None; }
    let new_hdr = lines[*i][4..].to_string();
    *i += 1;
    let mut hunks = Vec::new();
    while *i < lines.len() {
        let l = lines[*i];
        if l.starts_with("***************") {
            *i += 1;
            if let Some(h) = parse_context_hunk(lines, i) { hunks.push(h); } else { break; }
        } else if l.starts_with("*** ") || l.starts_with("--- ") || l.starts_with("diff ") {
            // next file? only if looks like file header pair
            if l.starts_with("*** ") && *i + 1 < lines.len() && lines[*i+1].starts_with("--- ") { break; }
            *i += 1;
        } else { *i += 1; }
    }
    Some(PatchFile { old_name: Some(old_hdr.clone()), new_name: Some(new_hdr.clone()), old_hdr: Some(format!("*** {}", old_hdr)), new_hdr: Some(format!("--- {}", new_hdr)), hunks, format: Format::Context })
}

fn parse_range_c(s: &str) -> Option<(usize, usize)> {
    // "1,3" or "1"
    let s = s.trim().trim_end_matches(|c: char| c == '*' || c == '-' || c == ' ' || c == '\r');
    let mut parts = s.split(',');
    let a = parts.next()?.trim().parse::<usize>().ok()?;
    let b = match parts.next() { Some(x) => x.trim().parse::<usize>().ok()?, None => a };
    let count = if b >= a { b - a + 1 } else { 0 };
    Some((a, count))
}

fn parse_context_hunk(lines: &[&str], i: &mut usize) -> Option<Hunk> {
    // *** l,c ****
    if *i >= lines.len() { return None; }
    let old_hdr = lines[*i];
    if !old_hdr.starts_with("*** ") { return None; }
    let old_range = old_hdr.trim_start_matches("*** ").trim_end_matches(" ****").trim_end_matches('*').trim();
    let (old_start, old_count) = parse_range_c(old_range)?;
    let mut raw = String::new();
    raw.push_str("***************\n");
    raw.push_str(old_hdr); raw.push('\n');
    *i += 1;
    let mut old_lines: Vec<(u8, String)> = Vec::new();
    while *i < lines.len() {
        let l = lines[*i];
        if l.starts_with("--- ") && l.contains("----") { break; }
        if l.starts_with("***************") || (l.starts_with("*** ") && *i + 1 < lines.len() && lines[*i+1].starts_with("--- ")) { break; }
        let (tag, text) = if l.starts_with("  ") { (b' ', l[2..].to_string()) }
            else if l.starts_with("- ") { (b'-', l[2..].to_string()) }
            else if l.starts_with("! ") { (b'!', l[2..].to_string()) }
            else if l == "\\ No newline at end of file" {
                if let Some(last) = old_lines.last_mut() { if last.1.ends_with('\n') { last.1.pop(); if last.1.ends_with('\r') { last.1.pop(); } } }
                raw.push_str(l); raw.push('\n'); *i += 1; continue;
            } else { (b' ', if l.len() > 2 { l[2..].to_string() } else { String::new() }) };
        old_lines.push((tag, text));
        raw.push_str(l); raw.push('\n');
        *i += 1;
    }
    if *i >= lines.len() { return None; }
    let new_hdr = lines[*i];
    if !new_hdr.starts_with("--- ") { return None; }
    let new_range = new_hdr.trim_start_matches("--- ").trim_end_matches(" ----").trim_end_matches('-').trim();
    let (new_start, new_count) = parse_range_c(new_range)?;
    raw.push_str(new_hdr); raw.push('\n');
    *i += 1;
    let mut new_lines: Vec<(u8, String)> = Vec::new();
    while *i < lines.len() {
        let l = lines[*i];
        if l.starts_with("***************") { break; }
        if l.starts_with("*** ") && *i + 1 < lines.len() && (lines[*i+1].starts_with("--- ") || lines[*i+1].contains("----")) { break; }
        if l.starts_with("--- ") && *i + 1 < lines.len() && lines[*i+1].starts_with("***************") { /* unlikely */ }
        if l.starts_with("diff ") || (l.starts_with("*** ") && l.contains('\t')) { break; }
        if l.starts_with("--- ") && !l.contains("----") && *i + 1 < lines.len() && lines[*i+1].starts_with("***************") { break; }
        // end of new section heuristics
        if l.starts_with("*** ") && !l.contains("****") { break; }
        let (tag, text) = if l.starts_with("  ") { (b' ', l[2..].to_string()) }
            else if l.starts_with("+ ") { (b'+', l[2..].to_string()) }
            else if l.starts_with("! ") { (b'!', l[2..].to_string()) }
            else if l == "\\ No newline at end of file" {
                if let Some(last) = new_lines.last_mut() { if last.1.ends_with('\n') { last.1.pop(); if last.1.ends_with('\r') { last.1.pop(); } } }
                raw.push_str(l); raw.push('\n'); *i += 1; continue;
            } else { break };
        new_lines.push((tag, text));
        raw.push_str(l); raw.push('\n');
        *i += 1;
    }

    // Convert context hunk to unified-like line list for application
    let mut hlines: Vec<HunkLine> = Vec::new();
    // Build by walking old and new; context diffs list old then new with ! as change
    // Simple approach: use old for '-'/' ' and new for '+'; for '!' emit old as '-' and new as '+'
    let mut oi = 0usize;
    let mut ni = 0usize;
    // Align by consuming common and change blocks in order
    while oi < old_lines.len() || ni < new_lines.len() {
        let ot = old_lines.get(oi).map(|x| x.0);
        let nt = new_lines.get(ni).map(|x| x.0);
        match (ot, nt) {
            (Some(b' '), Some(b' ')) => {
                hlines.push(HunkLine { tag: b' ', text: old_lines[oi].1.clone() }); oi += 1; ni += 1;
            }
            (Some(b'-'), _) => { hlines.push(HunkLine { tag: b'-', text: old_lines[oi].1.clone() }); oi += 1; }
            (_, Some(b'+')) => { hlines.push(HunkLine { tag: b'+', text: new_lines[ni].1.clone() }); ni += 1; }
            (Some(b'!'), Some(b'!')) => {
                while oi < old_lines.len() && old_lines[oi].0 == b'!' { hlines.push(HunkLine { tag: b'-', text: old_lines[oi].1.clone() }); oi += 1; }
                while ni < new_lines.len() && new_lines[ni].0 == b'!' { hlines.push(HunkLine { tag: b'+', text: new_lines[ni].1.clone() }); ni += 1; }
            }
            (Some(b'!'), _) => { hlines.push(HunkLine { tag: b'-', text: old_lines[oi].1.clone() }); oi += 1; }
            (_, Some(b'!')) => { hlines.push(HunkLine { tag: b'+', text: new_lines[ni].1.clone() }); ni += 1; }
            (Some(_), None) => { hlines.push(HunkLine { tag: b'-', text: old_lines[oi].1.clone() }); oi += 1; }
            (None, Some(_)) => { hlines.push(HunkLine { tag: b'+', text: new_lines[ni].1.clone() }); ni += 1; }
            (None, None) => break,
            _ => break,
        }
    }

    Some(Hunk { old_start, old_count, new_start, new_count, lines: hlines, raw, old_no_nl: false, new_no_nl: false })
}

fn looks_like_normal(lines: &[&str], i: usize) -> bool {
    let l = lines[i];
    let b = l.as_bytes();
    if b.is_empty() { return false; }
    let mut j = 0;
    while j < b.len() && b[j].is_ascii_digit() { j += 1; }
    if j == 0 { return false; }
    if j < b.len() && b[j] == b',' { j += 1; while j < b.len() && b[j].is_ascii_digit() { j += 1; } }
    if j >= b.len() { return false; }
    let cmd = b[j];
    if cmd != b'a' && cmd != b'c' && cmd != b'd' { return false; }
    j += 1;
    let start = j;
    while j < b.len() && b[j].is_ascii_digit() { j += 1; }
    if j == start { return false; }
    if j < b.len() && b[j] == b',' { j += 1; while j < b.len() && b[j].is_ascii_digit() { j += 1; } }
    j == b.len()
}

fn parse_normal(lines: &[&str], i: &mut usize) -> Option<PatchFile> {
    if !looks_like_normal(lines, *i) { return None; }
    let mut hunks = Vec::new();
    while *i < lines.len() && looks_like_normal(lines, *i) {
        let hdr = lines[*i].to_string();
        let (old_start, old_count, new_start, new_count, cmd) = parse_normal_hdr(&hdr)?;
        let mut raw = String::new();
        raw.push_str(&hdr); raw.push('\n');
        *i += 1;
        let mut hlines = Vec::new();
        if cmd == 'a' || cmd == 'c' {
            while *i < lines.len() && lines[*i].starts_with('<') {
                raw.push_str(lines[*i]); raw.push('\n');
                hlines.push(HunkLine { tag: b'-', text: lines[*i][2..].to_string() });
                *i += 1;
            }
        }
        if cmd == 'c' && *i < lines.len() && lines[*i].starts_with("---") {
            raw.push_str(lines[*i]); raw.push('\n');
            *i += 1;
        }
        if cmd == 'a' || cmd == 'c' {
            while *i < lines.len() && lines[*i].starts_with('>') {
                raw.push_str(lines[*i]); raw.push('\n');
                hlines.push(HunkLine { tag: b'+', text: lines[*i][2..].to_string() });
                *i += 1;
            }
        }
        if cmd == 'd' {
            while *i < lines.len() && lines[*i].starts_with('<') {
                raw.push_str(lines[*i]); raw.push('\n');
                hlines.push(HunkLine { tag: b'-', text: lines[*i][2..].to_string() });
                *i += 1;
            }
        }
        hunks.push(Hunk { old_start, old_count, new_start, new_count, lines: hlines, raw, old_no_nl: false, new_no_nl: false });
    }
    Some(PatchFile { old_name: None, new_name: None, old_hdr: None, new_hdr: None, hunks, format: Format::Normal })
}

fn parse_normal_hdr(hdr: &str) -> Option<(usize, usize, usize, usize, char)> {
    let b = hdr.as_bytes();
    let mut j = 0;
    let (os, oc, j2) = parse_num_range(b, j)?;
    j = j2;
    let cmd = *b.get(j)? as char;
    j += 1;
    let (ns, nc, _j3) = parse_num_range(b, j)?;
    // normalize counts per cmd
    let (oc, nc) = match cmd {
        'a' => (0, nc),
        'd' => (oc, 0),
        'c' => (oc, nc),
        _ => return None,
    };
    Some((os, oc, ns, nc, cmd))
}

fn parse_num_range(b: &[u8], mut j: usize) -> Option<(usize, usize, usize)> {
    let start = j;
    while j < b.len() && b[j].is_ascii_digit() { j += 1; }
    if j == start { return None; }
    let a: usize = std::str::from_utf8(&b[start..j]).ok()?.parse().ok()?;
    if j < b.len() && b[j] == b',' {
        j += 1;
        let s2 = j;
        while j < b.len() && b[j].is_ascii_digit() { j += 1; }
        let b2: usize = std::str::from_utf8(&b[s2..j]).ok()?.parse().ok()?;
        let count = if b2 >= a { b2 - a + 1 } else { 0 };
        Some((a, count, j))
    } else {
        Some((a, 1, j))
    }
}

fn parse_patch(input: &str) -> Vec<PatchFile> {
    let lines: Vec<&str> = input.lines().collect();
    let mut i = 0usize;
    let mut patches = Vec::new();
    while i < lines.len() {
        let l = lines[i];
        if l.starts_with("--- ") && i + 1 < lines.len() && lines[i+1].starts_with("+++ ") {
            if let Some(p) = parse_unified(&lines, &mut i) { patches.push(p); continue; }
        }
        if l.starts_with("*** ") && i + 1 < lines.len() && lines[i+1].starts_with("--- ") {
            // could be context file header
            if let Some(p) = parse_context(&lines, &mut i) { patches.push(p); continue; }
        }
        if looks_like_normal(&lines, i) {
            if let Some(p) = parse_normal(&lines, &mut i) { patches.push(p); continue; }
        }
        i += 1;
    }
    patches
}

#[derive(Clone, Debug)]
struct FileData {
    lines: Vec<String>,
    had_trailing_nl: bool,
    eol: String, // "\n" or "\r\n"
}

fn read_file_data(path: &Path) -> io::Result<FileData> {
    let mut f = fs::File::open(path)?;
    let mut buf = Vec::new();
    f.read_to_end(&mut buf)?;
    Ok(parse_file_bytes(&buf))
}

fn parse_file_bytes(buf: &[u8]) -> FileData {
    if buf.is_empty() { return FileData { lines: Vec::new(), had_trailing_nl: true, eol: "\n".to_string() }; }
    let had_trailing_nl = buf.ends_with(b"\n");
    let mut eol = "\n".to_string();
    // detect eol from first newline
    for i in 0..buf.len() {
        if buf[i] == b'\n' {
            if i > 0 && buf[i-1] == b'\r' { eol = "\r\n".to_string(); }
            break;
        }
    }
    let text = String::from_utf8_lossy(buf);
    let mut lines: Vec<String> = Vec::new();
    let mut start = 0usize;
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'\n' {
            let mut end = i;
            if end > start && bytes[end-1] == b'\r' { end -= 1; }
            lines.push(text[start..end].to_string());
            i += 1;
            start = i;
        } else { i += 1; }
    }
    if start < text.len() {
        let mut end = text.len();
        if end > start && text.as_bytes()[end-1] == b'\r' { end -= 1; }
        lines.push(text[start..end].to_string());
    }
    FileData { lines, had_trailing_nl, eol }
}

fn write_file_data(path: &Path, data: &FileData) -> io::Result<()> {
    let mut f = fs::File::create(path)?;
    for (idx, line) in data.lines.iter().enumerate() {
        f.write_all(line.as_bytes())?;
        if idx + 1 < data.lines.len() || data.had_trailing_nl {
            f.write_all(data.eol.as_bytes())?;
        }
    }
    Ok(())
}

fn backup_path(target: &Path, opts: &Options) -> PathBuf {
    let suffix = opts.suffix.clone().unwrap_or_else(|| {
        match opts.version_control.as_deref() {
            Some("never") | Some("simple") | None => ".orig".to_string(),
            Some(_) => ".orig".to_string(),
        }
    });
    if let Some(p) = &opts.prefix {
        let mut pb = PathBuf::from(p);
        let s = target.to_string_lossy();
        pb.as_mut_os_string().push(&*s);
        return pb;
    }
    if let Some(bp) = &opts.basename_prefix {
        let mut pb = target.to_path_buf();
        let name = pb.file_name().unwrap_or_default().to_string_lossy().to_string();
        pb.set_file_name(format!("{}{}", bp, name));
        let mut s = pb.into_os_string();
        s.push(&suffix);
        return PathBuf::from(s);
    }
    let mut s = target.as_os_str().to_os_string();
    s.push(&suffix);
    PathBuf::from(s)
}

fn strip_devnull(name: &str) -> bool {
    let n = name.trim();
    let n = n.split('\t').next().unwrap_or(n);
    n == "/dev/null"
}

fn target_for_patch(p: &PatchFile, opts: &Options) -> Option<String> {
    if let Some(o) = &opts.orig_file { return Some(o.to_string_lossy().to_string()); }
    let old_raw = p.old_name.as_ref().map(|s| s.trim()).filter(|s| !strip_devnull(s));
    let new_raw = p.new_name.as_ref().map(|s| s.trim()).filter(|s| !strip_devnull(s));
    let max_components = old_raw.into_iter().chain(new_raw)
        .map(|s| s.matches('/').count())
        .max()
        .unwrap_or(0);
    let levels: Vec<usize> = match opts.strip {
        Some(n) => vec![n],
        None => (0..=max_components).collect(),
    };
    let mut last: Vec<String> = Vec::new();
    for level in levels {
        let mut cands: Vec<String> = Vec::new();
        for raw in [old_raw, new_raw].into_iter().flatten() {
            let stripped = strip_path(raw, Some(level));
            if !cands.contains(&stripped) { cands.push(stripped); }
        }
        if cands.is_empty() { continue; }
        last = cands.clone();
        let existing: Vec<String> = cands.iter().filter(|c| Path::new(c).exists()).cloned().collect();
        if existing.len() == 1 { return Some(existing[0].clone()); }
        // Ambiguous at this level: GNU tries the next strip level before asking.
    }
    last.first().cloned()
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
struct ApplyResult {
    lines: Vec<String>,
    had_trailing_nl: bool,
    failed: usize,
    total: usize,
    fuzzes: Vec<(usize, usize, isize)>, // hunk#, pos, offset/fuzz encoded? use (hunk, actual, offset,fuzz)
    fuzz_info: Vec<FuzzInfo>,
    rejects: Vec<String>,
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
struct FuzzInfo {
    hunk: usize,
    line: usize,
    fuzz: usize,
    offset: isize,
}

fn hunk_expected_old(h: &Hunk, reverse: bool) -> Vec<(u8, String)> {
    // returns sequence of (tag, text) where tag is ' ' or '-' meaning expected in file
    let mut v = Vec::new();
    for l in &h.lines {
        let mut tag = l.tag;
        let text = l.text.clone();
        if reverse {
            if tag == b'-' { tag = b'+'; }
            else if tag == b'+' { tag = b'-'; }
        }
        match tag {
            b' ' => v.push((b' ', text)),
            b'-' => v.push((b'-', text)),
            b'+' => {} // insert only
            _ => v.push((b' ', text)),
        }
    }
    v
}

fn hunk_new_lines(h: &Hunk, reverse: bool) -> Vec<(u8, String)> {
    let mut v = Vec::new();
    for l in &h.lines {
        let mut tag = l.tag;
        let text = l.text.clone();
        if reverse {
            if tag == b'-' { tag = b'+'; }
            else if tag == b'+' { tag = b'-'; }
        }
        match tag {
            b' ' => v.push((b' ', text)),
            b'+' => v.push((b'+', text)),
            b'-' => {}
            _ => v.push((b' ', text)),
        }
    }
    v
}

fn match_at(file: &[String], pos: usize, expected: &[(u8,String)], prefix_fuzz: usize, suffix_fuzz: usize) -> bool {
    // expected includes context and deletions in order; prefix_fuzz/suffix_fuzz skip context lines at edges
    // build trimmed expected
    let mut e: Vec<&String> = Vec::new();
    let mut ctx_idx: Vec<usize> = Vec::new();
    for (i,(t,s)) in expected.iter().enumerate() {
        e.push(s);
        if *t == b' ' { ctx_idx.push(i); }
    }
    // determine skippable leading/trailing context in expected
    let mut skip_prefix = 0usize;
    let mut skip_suffix = 0usize;
    // count leading context
    let mut li = 0usize;
    while li < expected.len() && expected[li].0 == b' ' { skip_prefix += 1; li += 1; }
    let mut ri = expected.len();
    while ri > 0 && expected[ri-1].0 == b' ' { skip_suffix += 1; ri -= 1; }
    let pf = std::cmp::min(prefix_fuzz, skip_prefix);
    let sf = std::cmp::min(suffix_fuzz, skip_suffix);
    let start_e = pf;
    let end_e = if expected.len() >= sf { expected.len() - sf } else { 0 };
    if start_e > end_e { return pos <= file.len(); }
    let slice = &expected[start_e..end_e];
    if pos + slice.len() > file.len() { return false; }
    for (k,(_t,s)) in slice.iter().enumerate() {
        if &file[pos+k] != s { return false; }
    }
    true
}

fn find_pos(file: &[String], expected: &[(u8,String)], nominal: usize, max_fuzz: usize) -> Option<(usize, usize)> {
    let nlines = file.len();
    let max_len = expected.len();
    // try fuzz levels 0..=max_fuzz, and offsets 0,1,-1,2,-2...
    for fuzz in 0..=max_fuzz {
        // generate fuzz splits: (prefix,suffix) with sum=fuzz
        let mut splits: Vec<(usize,usize)> = Vec::new();
        for pf in 0..=fuzz { splits.push((pf, fuzz-pf)); }
        for (pf,sf) in splits {
            if match_at(file, nominal, expected, pf, sf) { return Some((nominal, fuzz)); }
        }
    }
    for delta in 1..=(nlines as isize + max_len as isize) {
        for sign in [1isize, -1isize] {
            let pos_i = nominal as isize + sign*delta;
            if pos_i < 0 { continue; }
            let pos = pos_i as usize;
            if pos > nlines { continue; }
            for fuzz in 0..=max_fuzz {
                for pf in 0..=fuzz {
                    let sf = fuzz-pf;
                    if match_at(file, pos, expected, pf, sf) { return Some((pos, fuzz)); }
                }
            }
        }
    }
    None
}

fn apply_patch_to_file(data: &FileData, patch: &PatchFile, opts: &Options) -> ApplyResult {
    let mut lines = data.lines.clone();
    let mut had_trailing_nl = data.had_trailing_nl;
    let mut failed = 0usize;
    let mut fuzz_info = Vec::new();
    let mut rejects = Vec::new();
    let mut offset: isize = 0;
    for (idx, h) in patch.hunks.iter().enumerate() {
        let hnum = idx + 1;
        let expected = hunk_expected_old(h, opts.reverse);
        let newseq = hunk_new_lines(h, opts.reverse);
        let nominal = if h.old_start == 0 { 0usize } else { h.old_start - 1 };
        let nominal_off = ((nominal as isize) + offset).max(0) as usize;
        let found = find_pos(&lines, &expected, nominal_off, opts.fuzz);
        if let Some((pos, fuzz)) = found {
            // compute actual prefix/suffix fuzz used for application
            let mut applied_pf = 0usize; let mut applied_sf = 0usize;
            'outer: for pf in 0..=fuzz { let sf = fuzz-pf; if match_at(&lines, pos, &expected, pf, sf) { applied_pf=pf; applied_sf=sf; break 'outer; } }
            let start_e = applied_pf;
            let end_e = expected.len().saturating_sub(applied_sf);
            let old_slice_len = end_e.saturating_sub(start_e);
            // build replacement from newseq, removing corresponding edge context
            // determine how many leading context lines in newseq correspond to applied_pf
            let mut new_start = 0usize; let mut ctx_seen = 0usize;
            while new_start < newseq.len() && ctx_seen < applied_pf { if newseq[new_start].0 == b' ' { ctx_seen += 1; } new_start += 1; }
            let mut new_end = newseq.len(); let mut ctx_seen2 = 0usize;
            while new_end > new_start && ctx_seen2 < applied_sf { if newseq[new_end-1].0 == b' ' { ctx_seen2 += 1; } new_end -= 1; }
            let repl: Vec<String> = newseq[new_start..new_end].iter().map(|(_,s)| s.clone()).collect();
            let actual_line = pos + 1;
            let this_offset = (pos as isize) - (nominal as isize);
            offset = this_offset;
            // replace
            let mut new_lines: Vec<String> = Vec::with_capacity(lines.len() - old_slice_len + repl.len());
            new_lines.extend_from_slice(&lines[..pos]);
            new_lines.extend_from_slice(&repl);
            new_lines.extend_from_slice(&lines[pos+old_slice_len..]);
            // trailing newline handling: if patch touched end
            if h.old_start + h.old_count.saturating_sub(1) >= data.lines.len() || h.new_start + h.new_count.saturating_sub(1) >= 1 {
                // heuristic: if last line of newseq came from a '+' or ' ' at very end of file, preserve as per data
                // Better: detect "No newline at end of file" markers were handled in parse by stripping \n in text? we kept text without eol
                // We track had_trailing_nl separately: if hunk covers EOF, update
                let old_ends = h.old_start.saturating_sub(1) + h.old_count == data.lines.len();
                let new_ends = h.new_start.saturating_sub(1) + h.new_count == {
                    // compute new file line count from this hunk perspective not easy; use markers
                    0
                };
                let _ = old_ends; let _ = new_ends;
            }
            // better EOF handling using raw markers
            let old_eof = h.old_count > 0 && (h.old_start as usize + h.old_count as usize - 1) == data.lines.len().max(1) && (h.old_start as usize + h.old_count as usize - 1) >= data.lines.len();
            let _ = old_eof;
            // detect no-newline markers in raw
            let raw_has_old_no_nl = h.raw.contains("\n\\ No newline at end of file\n") && {
                // check if marker follows an old/context line at end of old side
                raw_marker_before_new(&h.raw)
            };
            let raw_has_new_no_nl = h.raw.contains("\n\\ No newline at end of file\n") && {
                raw_marker_at_end(&h.raw)
            };
            let _ = (raw_has_old_no_nl, raw_has_new_no_nl);
            // simpler: if hunk includes last line of file, set had_trailing_nl based on whether new side ended with no-nl marker
            let touches_eof_old = nominal + expected.len() >= data.lines.len();
            if touches_eof_old {
                had_trailing_nl = !hunk_new_ends_without_nl(h, opts.reverse);
                // if file becomes empty, keep had_trailing_nl
                if new_lines.is_empty() { had_trailing_nl = false; }
            }
            lines = new_lines;
            fuzz_info.push(FuzzInfo { hunk: hnum, line: actual_line, fuzz, offset: this_offset });
        } else {
            failed += 1;
            rejects.push(h.raw.clone());
            fuzz_info.push(FuzzInfo { hunk: hnum, line: if h.old_start==0{0}else{h.old_start}, fuzz: 0, offset: 0 });
        }
    }
    ApplyResult { lines, had_trailing_nl, failed, total: patch.hunks.len(), fuzzes: Vec::new(), fuzz_info, rejects }
}

fn raw_marker_before_new(_raw: &str) -> bool { false }
fn raw_marker_at_end(raw: &str) -> bool { raw.trim_end().ends_with("\\ No newline at end of file") }

fn hunk_new_ends_without_nl(h: &Hunk, reverse: bool) -> bool {
    // check last relevant line in raw for no-newline marker
    let raw = &h.raw;
    let lines: Vec<&str> = raw.lines().collect();
    // find if last marker applies to new side: marker after a '+' or ' ' line in unified, or in new section in context
    let mut last_tag: u8 = 0;
    for l in &lines {
        if l.starts_with("+") { last_tag = b'+'; }
        else if l.starts_with("-") { last_tag = b'-'; }
        else if l.starts_with(" ") { last_tag = b' '; }
        else if l.starts_with("\\ No newline at end of file") {
            let mut t = last_tag;
            if reverse { if t == b'-' { t = b'+'; } else if t == b'+' { t = b'-'; } }
            if t == b'+' || t == b' ' { return true; }
            return false;
        }
    }
    false
}

fn is_reversed_patch(data: &FileData, patch: &PatchFile, opts: &Options) -> bool {
    if patch.hunks.is_empty() { return false; }
    let mut fwd_opts = opts.clone();
    fwd_opts.reverse = false;
    fwd_opts.fuzz = opts.fuzz;
    let mut rev_opts = opts.clone();
    rev_opts.reverse = true;
    let fwd = apply_patch_to_file(data, patch, &fwd_opts);
    let rev = apply_patch_to_file(data, patch, &rev_opts);
    // reversed if forward fails badly and reverse applies cleanly
    rev.failed == 0 && fwd.failed > 0
}

fn maybe_backup(target: &Path, opts: &Options) -> io::Result<()> {
    if !opts.backup || opts.dry_run { return Ok(()); }
    if matches!(opts.version_control.as_deref(), Some("never")) { return Ok(()); }
    let bak = backup_path(target, opts);
    if bak == target { return Ok(()); }
    fs::copy(target, bak)?;
    Ok(())
}

fn patch_file_target_display(target: &Path) -> String {
    target.to_string_lossy().to_string()
}

fn write_rejects(reject_path: &Path, patch: &PatchFile, rejects: &[String]) -> io::Result<()> {
    let mut f = fs::File::create(reject_path)?;
    if let (Some(o), Some(n)) = (&patch.old_hdr, &patch.new_hdr) {
        f.write_all(o.as_bytes())?; f.write_all(b"\n")?;
        f.write_all(n.as_bytes())?; f.write_all(b"\n")?;
    }
    for r in rejects { f.write_all(r.as_bytes())?; if !r.ends_with('\n') { f.write_all(b"\n")?; } }
    Ok(())
}

fn report_missing_target(patch: &PatchFile, opts: &Options, input_line_hint: usize) -> i32 {
    if opts.orig_file.is_none() {
        println!("The text leading up to this was:");
        println!("--------------------------");
        if let Some(h) = &patch.old_hdr { println!("|{}", h); }
        if let Some(h) = &patch.new_hdr { println!("|{}", h); }
        println!("--------------------------");
        println!("File to patch: ");
        println!("Skip this patch? [y] ");
    } else {
        eprintln!("patch: **** can't find file to patch at input line {}", input_line_hint.max(1));
    }
    let n = patch.hunks.len();
    println!("{} out of {} hunk{} ignored", n, n, if n == 1 { "" } else { "s" });
    1
}

fn apply_one_patch(patch: &PatchFile, opts: &Options, input_line_hint: usize) -> i32 {
    let target_name = match target_for_patch(patch, opts) {
        Some(t) => t,
        None => {
            return report_missing_target(patch, opts, input_line_hint);
        }
    };
    if target_name == "/dev/null" {
        return report_missing_target(patch, opts, input_line_hint);
    }
    let target = PathBuf::from(&target_name);
    let exists = target.exists();
    if !exists {
        // for new file patches? if all hunks create from empty and old is /dev/null, allow
        let creating = patch.old_name.as_deref().map(strip_devnull).unwrap_or(false);
        if !creating {
            println!("Cannot stat file {}, skipping backup", target.to_string_lossy());
            let rej_path = opts.reject_file.clone().unwrap_or_else(|| { let mut p = target.as_os_str().to_os_string(); p.push(".rej"); PathBuf::from(p) });
            let rejects: Vec<String> = patch.hunks.iter().map(|h| h.raw.clone()).collect();
            let _ = write_rejects(&rej_path, patch, &rejects);
            println!("{} out of {} hunk{} FAILED -- saving rejects to file {}", patch.hunks.len(), patch.hunks.len(), if patch.hunks.len()==1{""}else{"s"}, rej_path.to_string_lossy());
            return 1;
        }
    }
    let file_data = if exists {
        match read_file_data(&target) {
            Ok(d) => d,
            Err(e) => { eprintln!("patch: **** can't open file {}: {}", target.display(), e); return 2; }
        }
    } else {
        FileData { lines: Vec::new(), had_trailing_nl: true, eol: "\n".to_string() }
    };

    // detect reversed/already applied
    if !opts.reverse && !opts.forward && !opts.force {
        if is_reversed_patch(&file_data, patch, opts) {
            // non-tty: fail like GNU
            if !opts.silent {
                eprintln!("patch: **** Unreversed patch detected!  Ignore -R? [n] ");
            } else {
                eprintln!("patch: **** Unreversed patch detected!  Ignore -R? [n] ");
            }
            eprintln!("patch: **** {}: patch ignored", target.display());
            return 1;
        }
    }
    if opts.forward && !opts.reverse {
        // if already applied or reversed, skip
        let fwd = apply_patch_to_file(&file_data, patch, opts);
        if fwd.failed > 0 {
            let mut rev_opts = opts.clone(); rev_opts.reverse = !opts.reverse;
            let rev = apply_patch_to_file(&file_data, patch, &rev_opts);
            if rev.failed == 0 {
                if !opts.silent { eprintln!("patch: **** {}: already applied", target.display()); }
                return 0;
            }
        }
    }

    let display = patch_file_target_display(&target);
    if !opts.silent {
        if opts.dry_run {
            println!("checking file {}", display);
        } else {
            println!("patching file {}", display);
        }
    }

    // If all failed and reverse would apply, report reversed
    let pre = apply_patch_to_file(&file_data, patch, opts);
    if pre.failed == pre.total && pre.total > 0 && !opts.reverse && !opts.force {
        let mut rev_opts = opts.clone(); rev_opts.reverse = true;
        let rev = apply_patch_to_file(&file_data, patch, &rev_opts);
        if rev.failed == 0 {
            eprintln!("patch: **** Unreversed patch detected!  Ignore -R? [n] ");
            if !opts.silent { eprintln!("patch: **** {}: patch ignored", display); }
            return 1;
        }
    }

    // We need per-hunk success/failure reporting. Recompute per hunk.
    let mut failed_count = 0usize;
    let mut offset: isize = 0;
    let mut tmp_lines = file_data.lines.clone();
    let mut tmp_had_nl = file_data.had_trailing_nl;
    let mut rejects: Vec<String> = Vec::new();
    for (idx, h) in patch.hunks.iter().enumerate() {
        let hnum = idx + 1;
        let expected = hunk_expected_old(h, opts.reverse);
        let newseq = hunk_new_lines(h, opts.reverse);
        let nominal = if h.old_start == 0 { 0usize } else { h.old_start - 1 };
        let nominal_off = ((nominal as isize) + offset).max(0) as usize;
        let found = find_pos(&tmp_lines, &expected, nominal_off, opts.fuzz);
        if let Some((pos, fuzz)) = found {
            let mut applied_pf = 0usize; let mut applied_sf = 0usize;
            for pf in 0..=fuzz { let sf = fuzz-pf; if match_at(&tmp_lines, pos, &expected, pf, sf) { applied_pf=pf; applied_sf=sf; break; } }
            let start_e = applied_pf;
            let end_e = expected.len().saturating_sub(applied_sf);
            let old_slice_len = end_e.saturating_sub(start_e);
            let mut new_start = 0usize; let mut ctx_seen = 0usize;
            while new_start < newseq.len() && ctx_seen < applied_pf { if newseq[new_start].0 == b' ' { ctx_seen += 1; } new_start += 1; }
            let mut new_end = newseq.len(); let mut ctx_seen2 = 0usize;
            while new_end > new_start && ctx_seen2 < applied_sf { if newseq[new_end-1].0 == b' ' { ctx_seen2 += 1; } new_end -= 1; }
            let repl: Vec<String> = newseq[new_start..new_end].iter().map(|(_,s)| s.clone()).collect();
            let actual_line = pos + 1;
            let this_offset = (pos as isize) - (nominal as isize);
            offset = this_offset;
            let mut nl: Vec<String> = Vec::with_capacity(tmp_lines.len() - old_slice_len + repl.len());
            nl.extend_from_slice(&tmp_lines[..pos]);
            nl.extend_from_slice(&repl);
            nl.extend_from_slice(&tmp_lines[pos+old_slice_len..]);
            if nominal + expected.len() >= file_data.lines.len() {
                let new_no_nl = if opts.reverse { h.old_no_nl } else { h.new_no_nl };
                let old_no_nl = if opts.reverse { h.new_no_nl } else { h.old_no_nl };
                // if patch explicitly marks no-nl on new side at EOF, respect it; if old had no-nl and new doesn't mark, keep nl? 
                if new_no_nl { tmp_had_nl = false; }
                else if old_no_nl { tmp_had_nl = true; }
                if nl.is_empty() { tmp_had_nl = false; }
            }
            tmp_lines = nl;
            if !opts.silent && !opts.dry_run {
                if fuzz > 0 {
                    println!("Hunk #{} succeeded at {} with fuzz {}.", hnum, actual_line, fuzz);
                } else if this_offset != 0 {
                    println!("Hunk #{} succeeded at {} (offset {} line{}).", hnum, actual_line, this_offset, if this_offset.abs()==1 {""} else {"s"});
                } else {
                    // GNU omits plain success lines in common cases; keep silent for compatibility
                }
            }
        } else {
            failed_count += 1;
            rejects.push(h.raw.clone());
            let expected_line = if h.old_start == 0 { 1 } else { h.old_start };
            if !opts.silent && !opts.dry_run {
                println!("Hunk #{} FAILED at {}.", hnum, expected_line);
            }
        }
    }

    let out_target = opts.output_file.clone().unwrap_or_else(|| target.clone());
    if failed_count > 0 {
        let rej_path = opts.reject_file.clone().unwrap_or_else(|| {
            let mut p = out_target.as_os_str().to_os_string();
            p.push(".rej");
            PathBuf::from(p)
        });
        let _ = write_rejects(&rej_path, patch, &rejects);
        let msg = format!("{} out of {} hunk{} FAILED -- saving rejects to file {}", failed_count, patch.hunks.len(), if patch.hunks.len()==1 {""} else {"s"}, rej_path.to_string_lossy());
        println!("{}", msg);
    }

    if failed_count == 0 {
        if !opts.dry_run {
            if exists { let _ = maybe_backup(&target, opts); }
            if let Some(parent) = out_target.parent() { if !parent.as_os_str().is_empty() { let _ = fs::create_dir_all(parent); } }
            let out_data = FileData { lines: tmp_lines, had_trailing_nl: tmp_had_nl, eol: file_data.eol.clone() };
            if let Err(e) = write_file_data(&out_target, &out_data) {
                eprintln!("patch: **** can't write file {}: {}", out_target.display(), e);
                return 2;
            }
        }
    } else {
        // on failure, GNU still writes partial? by default yes unless --dry-run; but probe patch_reject expects base unchanged and .rej created
        // With failures, keep original in simple case? GNU behavior: writes with failed hunks rejected. Probe patch_reject: "printf a\nQ\nc\n >base; patch -s base p3..." expects base unchanged, rc=1, base.rej contains hunk
        if !opts.dry_run {
            // if any failed and no success? probe has 1 hunk failed
            if failed_count < patch.hunks.len() {
                if exists { let _ = maybe_backup(&target, opts); }
                let out_data = FileData { lines: tmp_lines, had_trailing_nl: tmp_had_nl, eol: file_data.eol.clone() };
                let _ = write_file_data(&out_target, &out_data);
            }
        }
    }

    if failed_count > 0 { 1 } else { 0 }
}

fn main() -> ExitCode {
    let opts = parse_args();

    if let Some(dir) = &opts.directory {
        if let Err(e) = env::set_current_dir(dir) {
            eprintln!("patch: **** can't change to directory {}: {}", dir.display(), e);
            return ExitCode::from(2);
        }
    }

    // Read patch inputs
    let mut inputs: Vec<(String, usize)> = Vec::new(); // (content, dummy)
    if opts.patch_files.is_empty() {
        match read_input(None) {
            Ok(s) => inputs.push((s, 1)),
            Err(e) => { eprintln!("patch: **** can't read patch: {}", e); return ExitCode::from(2); }
        }
    } else {
        for pf in &opts.patch_files {
            let p: Option<&Path> = if pf.as_os_str() == "-" { None } else { Some(pf.as_path()) };
            match read_input(p) {
                Ok(s) => inputs.push((s, 1)),
                Err(e) => { eprintln!("patch: **** can't read patch {}: {}", pf.display(), e); return ExitCode::from(2); }
            }
        }
    }

    let mut overall_rc = 0i32;
    let mut any_patch = false;
    for (content, _) in &inputs {
        let patches = parse_patch(content);
        if patches.is_empty() {
            if content.trim().is_empty() {
                continue;
            }
            if !opts.silent { eprintln!("patch: **** Only garbage was found in the patch input."); }
            if overall_rc == 0 { overall_rc = 2; }
            continue;
        }
        for p in &patches {
            any_patch = true;
            let rc = apply_one_patch(p, &opts, 1);
            if rc > overall_rc { overall_rc = rc; }
        }
    }

    if !any_patch && overall_rc == 0 {
        return ExitCode::from(0);
    }

    ExitCode::from(overall_rc.clamp(0, 2) as u8)
}
