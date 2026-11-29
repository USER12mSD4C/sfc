// Self-written line-oriented diff, compatible with GNU diff for text files.
use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

const VERSION: &str = "diff (sfc diffutils) 1.6.0";
const HELP: &str = "Usage: diff [OPTION]... FILES\n\
Compare FILES line by line.\n\
\n\
Options:\n\
  -u, -U N, --unified[=N]   output N (default 3) lines of unified context\n\
  -c, -C N, --context[=N]   output N (default 3) lines of context\n\
  -q, --brief               report only whether the files differ\n\
  -s, --report-identical-files  report when two files are the same\n\
  -i, --ignore-case         ignore case differences in file contents\n\
  -w, --ignore-all-space    ignore all white space\n\
  -b, --ignore-space-change ignore changes in the amount of white space\n\
  -B, --ignore-blank-lines  ignore changes whose lines are all blank\n\
  -N, --new-file            treat absent files as empty\n\
      --help     display this help and exit\n\
      --version  output version information and exit\n\
\n\
With no FILE, or when FILE is -, read standard input.\n";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Format {
    Normal,
    Unified(usize),
    Context(usize),
}

struct Options {
    format: Format,
    brief: bool,
    report_identical: bool,
    ignore_case: bool,
    ignore_all_space: bool,
    ignore_space_change: bool,
    ignore_blank_lines: bool,
    new_file: bool,
    recursive: bool,
    option_tokens: Vec<String>,
    files: Vec<PathBuf>,
}

impl Options {
    fn new() -> Self {
        Self {
            format: Format::Normal,
            brief: false,
            report_identical: false,
            ignore_case: false,
            ignore_all_space: false,
            ignore_space_change: false,
            ignore_blank_lines: false,
            new_file: false,
            recursive: false,
            option_tokens: Vec::new(),
            files: Vec::new(),
        }
    }
}

fn usage_error(msg: &str) -> ExitCode {
    eprintln!("diff: {}", msg);
    eprintln!("diff: Try 'diff --help' for more information.");
    ExitCode::from(2)
}

fn parse_context(s: &str) -> Result<usize, String> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return Err(format!("invalid context length '{}'", s));
    }
    s.parse::<usize>()
        .map_err(|_| format!("invalid context length '{}'", s))
}

fn parse_args() -> Result<Options, String> {
    let mut opts = Options::new();
    let mut args = env::args_os().skip(1);
    let mut end_of_opts = false;
    while let Some(arg_os) = args.next() {
        let arg = arg_os.to_string_lossy().into_owned();
        if end_of_opts || arg == "-" || !arg.starts_with('-') || arg.is_empty() {
            opts.files.push(PathBuf::from(&arg_os));
            continue;
        }
        if arg == "--" {
            end_of_opts = true;
            continue;
        }
        if arg == "--help" {
            print!("{}", HELP);
            std::process::exit(0);
        }
        if arg == "--version" {
            println!("{}", VERSION);
            std::process::exit(0);
        }
        match arg.as_str() {
            "--unified" => {
                opts.format = Format::Unified(3);
                opts.option_tokens.push("-u".into());
                continue;
            }
            "--context" => {
                opts.format = Format::Context(3);
                opts.option_tokens.push("-c".into());
                continue;
            }
            "--brief" => {
                opts.brief = true;
                opts.option_tokens.push("-q".into());
                continue;
            }
            "--report-identical-files" => {
                opts.report_identical = true;
                opts.option_tokens.push("-s".into());
                continue;
            }
            "--ignore-case" => {
                opts.ignore_case = true;
                opts.option_tokens.push("-i".into());
                continue;
            }
            "--ignore-all-space" => {
                opts.ignore_all_space = true;
                opts.option_tokens.push("-w".into());
                continue;
            }
            "--ignore-space-change" => {
                opts.ignore_space_change = true;
                opts.option_tokens.push("-b".into());
                continue;
            }
            "--ignore-blank-lines" => {
                opts.ignore_blank_lines = true;
                opts.option_tokens.push("-B".into());
                continue;
            }
            "--new-file" => {
                opts.new_file = true;
                opts.option_tokens.push("-N".into());
                continue;
            }
            "--recursive" => {
                opts.recursive = true;
                opts.option_tokens.push("-r".into());
                continue;
            }
            "--normal" => {
                opts.format = Format::Normal;
                continue;
            }
            "--ignore-trailing-space" => {
                opts.ignore_space_change = true;
                continue;
            }
            _ => {}
        }
        if let Some(v) = arg.strip_prefix("--unified=") {
            opts.format = Format::Unified(parse_context(v)?);
            opts.option_tokens.push(format!("--unified={}", v));
            continue;
        }
        if let Some(v) = arg.strip_prefix("--context=") {
            opts.format = Format::Context(parse_context(v)?);
            opts.option_tokens.push(format!("--context={}", v));
            continue;
        }
        if arg.starts_with("--") {
            return Err(format!("unrecognized option '{}'", arg));
        }

        // Short options.  -U and -C take a required context length; -u and -c
        // accept an optional one attached to the flag.
        let chars: Vec<char> = arg[1..].chars().collect();
        let mut idx = 0usize;
        while idx < chars.len() {
            let c = chars[idx];
            idx += 1;
            match c {
                'u' | 'c' | 'U' | 'C' => {
                    let mut value: Option<String> = None;
                    let rest: String = chars[idx..].iter().collect();
                    if !rest.is_empty() {
                        if c == 'U' || c == 'C' || rest.bytes().all(|b| b.is_ascii_digit()) {
                            value = Some(rest);
                            idx = chars.len();
                        }
                    } else if c == 'U' || c == 'C' {
                        value = Some(
                            args.next()
                                .map(|s| s.to_string_lossy().into_owned())
                                .ok_or_else(|| format!("option requires an argument -- '{}'", c))?,
                        );
                    }
                    let n = match value {
                        Some(v) => parse_context(&v)?,
                        None => 3,
                    };
                    opts.format = if c == 'u' || c == 'U' {
                        Format::Unified(n)
                    } else {
                        Format::Context(n)
                    };
                    opts.option_tokens.push(arg.clone());
                }
                'q' => {
                    opts.brief = true;
                    opts.option_tokens.push("-q".into());
                }
                's' => {
                    opts.report_identical = true;
                    opts.option_tokens.push("-s".into());
                }
                'i' => {
                    opts.ignore_case = true;
                    opts.option_tokens.push("-i".into());
                }
                'w' => {
                    opts.ignore_all_space = true;
                    opts.option_tokens.push("-w".into());
                }
                'b' => {
                    opts.ignore_space_change = true;
                    opts.option_tokens.push("-b".into());
                }
                'B' => {
                    opts.ignore_blank_lines = true;
                    opts.option_tokens.push("-B".into());
                }
                'N' => {
                    opts.new_file = true;
                    opts.option_tokens.push("-N".into());
                }
                'r' => {
                    opts.recursive = true;
                    opts.option_tokens.push("-r".into());
                }
                'Z' => {
                    opts.ignore_space_change = true;
                    opts.option_tokens.push("-Z".into());
                }
                _ => return Err(format!("invalid option -- '{}'", c)),
            }
        }
    }
    if opts.files.len() < 2 {
        let after = match opts.files.first() {
            Some(p) => p.to_string_lossy().into_owned(),
            None => "diff".to_string(),
        };
        return Err(format!("missing operand after '{}'", after));
    }
    if opts.files.len() > 2 {
        return Err(format!("extra operand '{}'", opts.files[2].display()));
    }
    Ok(opts)
}

struct Line {
    text: Vec<u8>,
    has_nl: bool,
}

struct Input {
    name: PathBuf,
    raw: Vec<u8>,
    lines: Vec<Line>,
    mtime: SystemTime,
    binary: bool,
}

fn split_lines(raw: &[u8]) -> Vec<Line> {
    let mut lines = Vec::new();
    let mut start = 0usize;
    for (i, &b) in raw.iter().enumerate() {
        if b == b'\n' {
            lines.push(Line {
                text: raw[start..i].to_vec(),
                has_nl: true,
            });
            start = i + 1;
        }
    }
    if start < raw.len() {
        lines.push(Line {
            text: raw[start..].to_vec(),
            has_nl: false,
        });
    }
    lines
}

fn read_input(path: &Path, opts: &Options) -> io::Result<Input> {
    let (raw, mtime) = if path == Path::new("-") {
        let mut raw = Vec::new();
        io::stdin().lock().read_to_end(&mut raw)?;
        (raw, SystemTime::now())
    } else {
        match fs::read(path) {
            Ok(raw) => {
                let mtime = fs::metadata(path)
                    .and_then(|m| m.modified())
                    .unwrap_or(UNIX_EPOCH);
                (raw, mtime)
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound && opts.new_file => {
                (Vec::new(), UNIX_EPOCH)
            }
            Err(e) => return Err(e),
        }
    };
    let binary = raw.contains(&0);
    let lines = split_lines(&raw);
    Ok(Input {
        name: path.to_path_buf(),
        raw,
        lines,
        mtime,
        binary,
    })
}

#[derive(Clone, PartialEq, Eq)]
enum Key {
    Blank,
    Text(Vec<u8>),
}

fn is_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\r' | 0x0b | 0x0c)
}

fn make_key(line: &Line, opts: &Options) -> Key {
    let mut v = line.text.clone();
    if opts.ignore_case {
        for b in &mut v {
            *b = b.to_ascii_lowercase();
        }
    }
    if opts.ignore_all_space {
        v.retain(|b| !is_space(*b));
    } else if opts.ignore_space_change {
        let mut out = Vec::with_capacity(v.len());
        let mut in_blank = false;
        for b in v {
            if b == b' ' || b == b'\t' {
                if !in_blank {
                    out.push(b' ');
                    in_blank = true;
                }
            } else {
                out.push(b);
                in_blank = false;
            }
        }
        while out.last() == Some(&b' ') {
            out.pop();
        }
        v = out;
    }
    if opts.ignore_blank_lines && v.iter().all(|b| is_space(*b)) {
        Key::Blank
    } else {
        Key::Text(v)
    }
}

#[derive(Clone)]
enum Entry {
    Equal { a: usize, b: usize, a_pos: usize, b_pos: usize },
    Delete { a: usize, a_pos: usize, b_pos: usize },
    Insert { b: usize, a_pos: usize, b_pos: usize },
}

impl Entry {
    fn is_equal(&self) -> bool {
        matches!(self, Entry::Equal { .. })
    }
    fn positions(&self) -> (usize, usize) {
        match self {
            Entry::Equal { a_pos, b_pos, .. }
            | Entry::Delete { a_pos, b_pos, .. }
            | Entry::Insert { a_pos, b_pos, .. } => (*a_pos, *b_pos),
        }
    }
}

// Myers' shortest edit script.  Ties prefer deletions, which matches GNU's
// placement of change groups for the common cases.
fn diff_entries(a: &[Key], b: &[Key]) -> Vec<Entry> {
    let n = a.len();
    let m = b.len();
    let max = n + m;
    let offset = max + 2;
    let mut v = vec![0i32; 2 * max + 5];
    let mut trace: Vec<Vec<i32>> = Vec::new();
    let mut found = false;
    let mut end_d = 0usize;
    for d in 0..=max {
        let ds = d as isize;
        let mut k = -ds;
        while k <= ds {
            let idx = (k + offset as isize) as usize;
            let mut x = if k == -ds {
                v[idx + 1] as usize
            } else if k == ds {
                v[idx - 1] as usize + 1
            } else if v[idx - 1] < v[idx + 1] {
                v[idx + 1] as usize
            } else {
                v[idx - 1] as usize + 1
            };
            let mut y = x as isize - k;
            while x < n && y >= 0 && (y as usize) < m && a[x] == b[y as usize] {
                x += 1;
                y += 1;
            }
            v[idx] = x as i32;
            if x >= n && y >= m as isize {
                found = true;
            }
            k += 2;
        }
        trace.push(v.clone());
        if found {
            end_d = d;
            break;
        }
    }

    let mut rev = Vec::new();
    let mut x = n;
    let mut y = m;
    for d in (1..=end_d).rev() {
        let vv = &trace[d - 1];
        let ds = d as isize;
        let k = x as isize - y as isize;
        let idx = (k as usize) + offset;
        let prev_k = if k == -ds || (k != ds && vv[idx - 1] < vv[idx + 1]) {
            k + 1
        } else {
            k - 1
        };
        let prev_x = vv[(prev_k as usize) + offset] as usize;
        let prev_y = prev_x as isize - prev_k;
        while x > prev_x && (y as isize) > prev_y {
            x -= 1;
            y -= 1;
            rev.push(Entry::Equal { a: x, b: y, a_pos: x, b_pos: y });
        }
        if x == prev_x {
            y -= 1;
            rev.push(Entry::Insert { b: y, a_pos: x, b_pos: y });
        } else {
            x -= 1;
            rev.push(Entry::Delete { a: x, a_pos: x, b_pos: y });
        }
    }
    while x > 0 && y > 0 {
        x -= 1;
        y -= 1;
        rev.push(Entry::Equal { a: x, b: y, a_pos: x, b_pos: y });
    }
    if rev.is_empty() && n > 0 {
        for i in 0..n {
            rev.push(Entry::Equal { a: i, b: i, a_pos: i, b_pos: i });
        }
    }
    rev.reverse();
    rev
}

// GNU moves change groups forward through repeated identical lines.
fn shift_boundaries(entries: &mut Vec<Entry>, a: &[Key], b: &[Key]) {
    let mut i = 0usize;
    while i < entries.len() {
        if entries[i].is_equal() {
            i += 1;
            continue;
        }
        let mut start = i;
        while i < entries.len() && !entries[i].is_equal() {
            i += 1;
        }
        let all_del = entries[start..i].iter().all(|e| matches!(e, Entry::Delete { .. }));
        let all_ins = entries[start..i].iter().all(|e| matches!(e, Entry::Insert { .. }));
        loop {
            if i >= entries.len() {
                break;
            }
            let (a_next, b_next) = entries[i].positions();
            if all_del {
                let first = match entries[start] {
                    Entry::Delete { a, .. } => a,
                    _ => break,
                };
                if first < a.len() && b_next < b.len() && a[first] == b[b_next] {
                    entries[start] = Entry::Equal {
                        a: first,
                        b: b_next,
                        a_pos: first,
                        b_pos: b_next,
                    };
                    entries[i] = Entry::Delete { a: a_next, a_pos: a_next, b_pos: b_next };
                    start += 1;
                    i += 1;
                    continue;
                }
            } else if all_ins {
                let first = match entries[start] {
                    Entry::Insert { b, .. } => b,
                    _ => break,
                };
                if a_next < a.len() && first < b.len() && a[a_next] == b[first] {
                    entries[start] = Entry::Equal {
                        a: a_next,
                        b: first,
                        a_pos: a_next,
                        b_pos: first,
                    };
                    for e in &mut entries[start + 1..i] {
                        if let Entry::Insert { a_pos, .. } = e {
                            *a_pos = a_next + 1;
                        }
                    }
                    entries[i] = Entry::Insert { b: b_next, a_pos: a_next + 1, b_pos: b_next };
                    start += 1;
                    i += 1;
                    continue;
                }
            }
            break;
        }
    }
}

// Join a deletion and a later insertion into one change group when GNU would
// shift the insertion over matched lines that are identical to it.
fn coalesce_groups(entries: &mut Vec<Entry>, a: &[Key], b: &[Key]) {
    let mut i = 0usize;
    while i < entries.len() {
        if !matches!(entries[i], Entry::Delete { .. }) {
            i += 1;
            continue;
        }
        while i < entries.len() && matches!(entries[i], Entry::Delete { .. }) {
            i += 1;
        }
        let eq_start = i;
        while i < entries.len() && entries[i].is_equal() {
            i += 1;
        }
        let eq_end = i;
        let mut ins_end = i;
        while ins_end < entries.len() && matches!(entries[ins_end], Entry::Insert { .. }) {
            ins_end += 1;
        }
        if eq_end == eq_start || ins_end == eq_end {
            continue;
        }
        let mut ins_beg = eq_end;
        let mut eq = eq_end;
        while eq > eq_start {
            eq -= 1;
            let (a_prev, b_prev) = entries[eq].positions();
            if a_prev >= a.len() || b_prev >= b.len() {
                break;
            }
            let b_last = match entries[ins_end - 1] {
                Entry::Insert { b: bi, .. } => bi,
                _ => break,
            };
            if b_last >= b.len() || b[b_last] != a[a_prev] {
                break;
            }
            for e in &mut entries[ins_beg..ins_end] {
                if let Entry::Insert { a_pos, .. } = e {
                    *a_pos = a_prev;
                }
            }
            entries[eq] = Entry::Insert { b: b_prev, a_pos: a_prev, b_pos: b_prev };
            entries[ins_end - 1] = Entry::Equal {
                a: a_prev,
                b: b_last,
                a_pos: a_prev,
                b_pos: b_last,
            };
            ins_beg = eq;
            ins_end -= 1;
        }
    }
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m as u32, d as u32)
}

fn dur_secs(t: SystemTime) -> i64 {
    t.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() as i64
}

fn local_gmtoff(secs: i64) -> i64 {
    unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        let mut t: libc::time_t = secs as libc::time_t;
        if libc::localtime_r(&mut t, &mut tm).is_null() {
            return 0;
        }
        tm.tm_gmtoff
    }
}

fn time_parts(t: SystemTime) -> (i64, u32, u32, u32, u32, u32, u32) {
    let dur = t.duration_since(UNIX_EPOCH).unwrap_or_default();
    let secs = dur.as_secs() as i64 + local_gmtoff(dur.as_secs() as i64);
    let days = secs.div_euclid(86400);
    let sod = secs.rem_euclid(86400);
    let (y, mo, d) = civil_from_days(days);
    (
        y,
        mo,
        d,
        (sod / 3600) as u32,
        ((sod / 60) % 60) as u32,
        (sod % 60) as u32,
        dur.subsec_nanos(),
    )
}

fn unified_time(t: SystemTime) -> String {
    let (y, mo, d, h, mi, s, ns) = time_parts(t);
    let off = local_gmtoff(dur_secs(t));
    let sign = if off < 0 { '-' } else { '+' };
    let off = off.abs();
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:09} {}{:02}{:02}", y, mo, d, h, mi, s, ns, sign, off / 3600, (off % 3600) / 60)
}

fn context_time(t: SystemTime) -> String {
    static MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    static DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    let (y, mo, d, h, mi, s, _) = time_parts(t);
    let dur = t.duration_since(UNIX_EPOCH).unwrap_or_default();
    let days = (dur.as_secs() as i64).div_euclid(86400);
    let wd = ((days + 4).rem_euclid(7)) as usize;
    format!(
        "{} {} {:2} {:02}:{:02}:{:02} {:04}",
        DAYS[wd], MONTHS[(mo - 1) as usize], d, h, mi, s, y
    )
}

fn name_of(input: &Input) -> String {
    if input.name == Path::new("-") {
        "-".to_string()
    } else {
        input.name.display().to_string()
    }
}

fn write_line(out: &mut impl Write, prefix: &[u8], line: &Line) -> io::Result<()> {
    out.write_all(prefix)?;
    out.write_all(&line.text)?;
    out.write_all(b"\n")?;
    if !line.has_nl {
        out.write_all(b"\\ No newline at end of file\n")?;
    }
    Ok(())
}

fn fmt_range(start: usize, count: usize, unified: bool) -> String {
    if count == 0 {
        if unified {
            format!("{},0", start)
        } else {
            format!("{}", start)
        }
    } else if count == 1 {
        format!("{}", start + 1)
    } else if unified {
        format!("{},{}", start + 1, count)
    } else {
        format!("{},{}", start + 1, start + count)
    }
}

fn all_blank_group(entries: &[Entry], keys_a: &[Key], keys_b: &[Key]) -> bool {
    entries.iter().all(|e| match e {
        Entry::Delete { a, .. } => matches!(keys_a.get(*a), Some(Key::Blank)),
        Entry::Insert { b, .. } => matches!(keys_b.get(*b), Some(Key::Blank)),
        Entry::Equal { .. } => true,
    })
}

fn render_normal(
    out: &mut impl Write,
    entries: &[Entry],
    a: &[Line],
    b: &[Line],
    keys_a: &[Key],
    keys_b: &[Key],
) -> io::Result<()> {
    let mut i = 0usize;
    while i < entries.len() {
        if entries[i].is_equal() {
            i += 1;
            continue;
        }
        let start = i;
        while i < entries.len() && !entries[i].is_equal() {
            i += 1;
        }
        let group = &entries[start..i];
        if all_blank_group(group, keys_a, keys_b) {
            continue;
        }
        let (old_start, new_start) = group[0].positions();
        let old_count = group.iter().filter(|e| matches!(e, Entry::Delete { .. })).count();
        let new_count = group.iter().filter(|e| matches!(e, Entry::Insert { .. })).count();
        let cmd = if old_count > 0 && new_count > 0 {
            format!(
                "{}c{}",
                fmt_range(old_start, old_count, false),
                fmt_range(new_start, new_count, false)
            )
        } else if old_count > 0 {
            format!("{}d{}", fmt_range(old_start, old_count, false), new_start)
        } else {
            format!("{}a{}", old_start, fmt_range(new_start, new_count, false))
        };
        writeln!(out, "{}", cmd)?;
        for e in group {
            if let Entry::Delete { a: ai, .. } = e {
                write_line(out, b"< ", &a[*ai])?;
            }
        }
        if old_count > 0 && new_count > 0 {
            writeln!(out, "---")?;
        }
        for e in group {
            if let Entry::Insert { b: bi, .. } = e {
                write_line(out, b"> ", &b[*bi])?;
            }
        }
    }
    Ok(())
}

fn build_hunks(entries: &[Entry], context: usize) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    let mut i = 0usize;
    while i < entries.len() {
        if entries[i].is_equal() {
            i += 1;
            continue;
        }
        let start = i;
        while i < entries.len() && !entries[i].is_equal() {
            i += 1;
        }
        let mut hs = start;
        for _ in 0..context {
            if hs > 0 && entries[hs - 1].is_equal() {
                hs -= 1;
            } else {
                break;
            }
        }
        let mut he = i;
        for _ in 0..context {
            if he < entries.len() && entries[he].is_equal() {
                he += 1;
            } else {
                break;
            }
        }
        ranges.push((hs, he));
    }
    let mut merged: Vec<(usize, usize)> = Vec::new();
    for (s, e) in ranges {
        if let Some(last) = merged.last_mut() {
            if s <= last.1 {
                last.1 = last.1.max(e);
                continue;
            }
        }
        merged.push((s, e));
    }
    merged
}

fn hunk_counts(entries: &[Entry]) -> (usize, usize, usize, usize) {
    let (a_pos, b_pos) = entries[0].positions();
    let ac = entries
        .iter()
        .filter(|e| matches!(e, Entry::Equal { .. } | Entry::Delete { .. }))
        .count();
    let bc = entries
        .iter()
        .filter(|e| matches!(e, Entry::Equal { .. } | Entry::Insert { .. }))
        .count();
    (a_pos, ac, b_pos, bc)
}

fn render_unified(
    out: &mut impl Write,
    entries: &[Entry],
    a: &Input,
    b: &Input,
    context: usize,
) -> io::Result<()> {
    writeln!(out, "--- {}\t{}", name_of(a), unified_time(a.mtime))?;
    writeln!(out, "+++ {}\t{}", name_of(b), unified_time(b.mtime))?;
    for (s, e) in build_hunks(entries, context) {
        let (ap, ac, bp, bc) = hunk_counts(&entries[s..e]);
        writeln!(
            out,
            "@@ -{} +{} @@",
            fmt_range(ap, ac, true),
            fmt_range(bp, bc, true)
        )?;
        for entry in &entries[s..e] {
            match entry {
                Entry::Equal { a: ai, .. } => write_line(out, b" ", &a.lines[*ai])?,
                Entry::Delete { a: ai, .. } => write_line(out, b"-", &a.lines[*ai])?,
                Entry::Insert { b: bi, .. } => write_line(out, b"+", &b.lines[*bi])?,
            }
        }
    }
    Ok(())
}

fn render_context(
    out: &mut impl Write,
    entries: &[Entry],
    a: &Input,
    b: &Input,
    context: usize,
) -> io::Result<()> {
    writeln!(out, "*** {}\t{}", name_of(a), context_time(a.mtime))?;
    writeln!(out, "--- {}\t{}", name_of(b), context_time(b.mtime))?;
    for (s, e) in build_hunks(entries, context) {
        let hunk = &entries[s..e];
        let (ap, ac, bp, bc) = hunk_counts(hunk);
        let has_del = hunk.iter().any(|x| matches!(x, Entry::Delete { .. }));
        let has_ins = hunk.iter().any(|x| matches!(x, Entry::Insert { .. }));
        let mut marks: Vec<&[u8]> = vec![b"  "; hunk.len()];
        let mut g = 0usize;
        while g < hunk.len() {
            if hunk[g].is_equal() {
                g += 1;
                continue;
            }
            let gs = g;
            while g < hunk.len() && !hunk[g].is_equal() {
                g += 1;
            }
            let gd = hunk[gs..g].iter().any(|x| matches!(x, Entry::Delete { .. }));
            let gi = hunk[gs..g].iter().any(|x| matches!(x, Entry::Insert { .. }));
            let mark: &[u8] = if gd && gi { b"! " } else if gd { b"- " } else { b"+ " };
            for m in &mut marks[gs..g] {
                *m = mark;
            }
        }
        writeln!(out, "***************")?;
        writeln!(out, "*** {} ****", fmt_range(ap, ac, false))?;
        if has_del {
            for (idx, entry) in hunk.iter().enumerate() {
                match entry {
                    Entry::Equal { a: ai, .. } => write_line(out, b"  ", &a.lines[*ai])?,
                    Entry::Delete { a: ai, .. } => write_line(out, marks[idx], &a.lines[*ai])?,
                    Entry::Insert { .. } => {}
                }
            }
        }
        writeln!(out, "--- {} ----", fmt_range(bp, bc, false))?;
        if has_ins {
            for (idx, entry) in hunk.iter().enumerate() {
                match entry {
                    Entry::Equal { b: bi, .. } => write_line(out, b"  ", &b.lines[*bi])?,
                    Entry::Insert { b: bi, .. } => write_line(out, marks[idx], &b.lines[*bi])?,
                    Entry::Delete { .. } => {}
                }
            }
        }
    }
    Ok(())
}

fn identical_message(a: &Path, b: &Path) {
    println!("Files {} and {} are identical", a.display(), b.display());
}

fn compare_files(a_path: &Path, b_path: &Path, opts: &Options, header: Option<&str>) -> io::Result<i32> {
    let a = read_input(a_path, opts)?;
    let b = read_input(b_path, opts)?;
    if a.binary || b.binary {
        if a.raw == b.raw {
            if opts.report_identical {
                identical_message(a_path, b_path);
            }
            return Ok(0);
        }
        if opts.brief {
            println!("Files {} and {} differ", a_path.display(), b_path.display());
        } else {
            if let Some(h) = header {
                println!("{}", h);
            }
            println!("Binary files {} and {} differ", a_path.display(), b_path.display());
        }
        return Ok(1);
    }
    let keys_a: Vec<Key> = a.lines.iter().map(|l| make_key(l, opts)).collect();
    let keys_b: Vec<Key> = b.lines.iter().map(|l| make_key(l, opts)).collect();
    let mut entries = diff_entries(&keys_a, &keys_b);
    shift_boundaries(&mut entries, &keys_a, &keys_b);
    coalesce_groups(&mut entries, &keys_a, &keys_b);
    let differ = entries.iter().any(|e| !e.is_equal())
        && !entries
            .iter()
            .enumerate()
            .filter(|(_, e)| !e.is_equal())
            .all(|(_, e)| all_blank_group(std::slice::from_ref(e), &keys_a, &keys_b));
    if !differ {
        if opts.report_identical {
            identical_message(a_path, b_path);
        }
        return Ok(0);
    }
    if opts.brief {
        println!("Files {} and {} differ", a_path.display(), b_path.display());
        return Ok(1);
    }
    if let Some(h) = header {
        println!("{}", h);
    }
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());
    match opts.format {
        Format::Normal => render_normal(&mut out, &entries, &a.lines, &b.lines, &keys_a, &keys_b)?,
        Format::Unified(n) => render_unified(&mut out, &entries, &a, &b, n)?,
        Format::Context(n) => render_context(&mut out, &entries, &a, &b, n)?,
    }
    out.flush()?;
    Ok(1)
}

fn option_prefix(opts: &Options) -> String {
    if opts.option_tokens.is_empty() {
        "diff".to_string()
    } else {
        format!("diff {}", opts.option_tokens.join(" "))
    }
}

fn is_dir(path: &Path) -> bool {
    fs::metadata(path).map(|m| m.is_dir()).unwrap_or(false)
}

fn compare_dirs(d1: &Path, d2: &Path, opts: &Options) -> io::Result<i32> {
    let mut names = BTreeSet::new();
    for dir in [d1, d2] {
        for item in fs::read_dir(dir)? {
            names.insert(item?.file_name());
        }
    }
    let mut status = 0;
    for name in names {
        let p1 = d1.join(&name);
        let p2 = d2.join(&name);
        let e1 = p1.exists();
        let e2 = p2.exists();
        if e1 && e2 {
            if is_dir(&p1) && is_dir(&p2) {
                if opts.recursive {
                    let rc = compare_dirs(&p1, &p2, opts)?;
                    if rc == 2 {
                        return Ok(2);
                    }
                    if rc == 1 {
                        status = 1;
                    }
                } else {
                    println!("Common subdirectories: {} and {}", p1.display(), p2.display());
                }
            } else if is_dir(&p1) || is_dir(&p2) {
                println!("File {} is a directory while file {} is a regular file", p1.display(), p2.display());
                status = 1;
            } else {
                let header = format!("{} {} {}", option_prefix(opts), p1.display(), p2.display());
                let rc = compare_files(&p1, &p2, opts, Some(&header))?;
                if rc == 1 {
                    status = 1;
                }
            }
        } else if opts.new_file {
            let (present, absent) = if e1 { (&p1, &p2) } else { (&p2, &p1) };
            let header = format!("{} {} {}", option_prefix(opts), present.display(), absent.display());
            let rc = compare_files(present, absent, opts, Some(&header))?;
            if rc == 1 {
                status = 1;
            }
        } else {
            let (dir, file) = if e1 { (d1, &name) } else { (d2, &name) };
            println!("Only in {}: {}", dir.display(), Path::new(file).display());
            status = 1;
        }
    }
    Ok(status)
}

fn compare_paths(opts: &Options) -> io::Result<i32> {
    let p1 = &opts.files[0];
    let p2 = &opts.files[1];
    let d1 = p1 != Path::new("-") && is_dir(p1);
    let d2 = p2 != Path::new("-") && is_dir(p2);
    if d1 && d2 {
        return compare_dirs(p1, p2, opts);
    }
    if d1 || d2 {
        let file = if d1 { p2 } else { p1 };
        let base = Path::new(file.file_name().unwrap_or_default());
        let left = if d1 { p1.join(base) } else { p1.to_path_buf() };
        let right = if d2 { p2.join(base) } else { p2.to_path_buf() };
        return compare_files(&left, &right, opts, None);
    }
    compare_files(p1, p2, opts, None)
}

fn main() -> ExitCode {
    let opts = match parse_args() {
        Ok(o) => o,
        Err(e) => return usage_error(&e),
    };
    if !opts.new_file {
        let mut missing = false;
        for p in &opts.files {
            if p != Path::new("-") && !p.exists() {
                eprintln!("diff: {}: No such file or directory", p.display());
                missing = true;
            }
        }
        if missing {
            return ExitCode::from(2);
        }
    }
    match compare_paths(&opts) {
        Ok(0) => ExitCode::SUCCESS,
        Ok(1) => ExitCode::from(1),
        Ok(_) => ExitCode::from(2),
        Err(e) => {
            eprintln!("diff: {}", e);
            ExitCode::from(2)
        }
    }
}
