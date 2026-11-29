use std::env;
use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const PSEUDO_FS: &[&str] = &[
    "proc", "sysfs", "devpts", "cgroup", "cgroup2", "mqueue", "debugfs", "tracefs",
    "fusectl", "selinuxfs", "binfmt_misc", "fuse.portal", "securityfs", "pstore",
    "bpf", "configfs", "hugetlbfs", "ramfs", "autofs", "nsfs", "overlay",
];

// The order is the one GNU uses when --output is given without a field list.
const OUTPUT_FIELDS: &[&str] = &[
    "source", "fstype", "itotal", "iused", "iavail", "ipcent", "size", "used", "avail",
    "pcent", "file", "target",
];

#[derive(Clone)]
struct Mount {
    source: String,
    fstype: String,
    point: String,
}

struct Config {
    human: bool,
    si: bool,
    posix: bool,
    inodes: bool,
    types: bool,
    megabytes: bool,
    all: bool,
    total: bool,
    include: Vec<String>,
    exclude: Vec<String>,
    output: Option<Vec<String>>,
    paths: Vec<OsString>,
}

fn io_message(e: &io::Error) -> String {
    if let Some(code) = e.raw_os_error() {
        unsafe {
            let ptr = libc::strerror(code);
            if !ptr.is_null() {
                return std::ffi::CStr::from_ptr(ptr).to_string_lossy().into_owned();
            }
        }
    }
    e.to_string()
}

fn format_size(bytes: u64, si: bool) -> String {
    let mut value = bytes as f64;
    let units: [&str; 7] = if si {
        ["", "k", "M", "G", "T", "P", "E"]
    } else {
        ["", "K", "M", "G", "T", "P", "E"]
    };
    let mut idx = 0;
    let base = if si { 1000.0 } else { 1024.0 };
    while value >= base && idx < units.len() - 1 {
        value /= base;
        idx += 1;
    }
    if idx == 0 {
        return bytes.to_string();
    }
    let scale = if value < 10.0 { 10.0 } else { 1.0 };
    let rounded = (value * scale).ceil() / scale;
    if value < 10.0 {
        format!("{rounded:.1}{}", units[idx])
    } else {
        format!("{rounded:.0}{}", units[idx])
    }
}

fn unescape_mount(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('x') => {
                let hex: String = chars.by_ref().take(2).collect();
                if let Ok(v) = u8::from_str_radix(&hex, 16) {
                    out.push(v as char);
                }
            }
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }
    out
}

fn read_mounts() -> Vec<Mount> {
    let mut mounts = Vec::new();
    if let Ok(text) = fs::read_to_string("/proc/self/mountinfo") {
        for line in text.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if let Some(sep) = parts.iter().position(|p| *p == "-") {
                if parts.len() > sep + 2 {
                    mounts.push(Mount {
                        source: unescape_mount(parts[sep + 2]),
                        fstype: unescape_mount(parts[sep + 1]),
                        point: unescape_mount(parts[4]),
                    });
                }
            }
        }
    }
    mounts
}

fn best_mount<'a>(mounts: &'a [Mount], path: &Path) -> Option<&'a Mount> {
    let mut best: Option<&Mount> = None;
    for m in mounts {
        let point = Path::new(&m.point);
        if path.starts_with(point) {
            if best.is_none_or(|b| m.point.len() > b.point.len()) {
                best = Some(m);
            }
        }
    }
    best
}

fn statvfs_at(path: &str) -> Result<libc::statvfs, i32> {
    let c_path = match std::ffi::CString::new(path.as_bytes()) {
        Ok(c) => c,
        Err(_) => return Err(libc::EINVAL),
    };
    let mut stats: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(c_path.as_ptr(), &mut stats) } < 0 {
        Err(unsafe { *libc::__errno_location() })
    } else {
        Ok(stats)
    }
}

fn div_ceil(value: u64, divisor: u64) -> u64 {
    value / divisor + u64::from(value % divisor != 0)
}

fn percent(used: u64, avail: u64) -> String {
    if used + avail == 0 {
        "-".to_string()
    } else {
        // GNU rounds the percentage up.
        format!("{}%", (used * 100 + used + avail - 1) / (used + avail))
    }
}

struct Row {
    source: String,
    fstype: String,
    a: String,
    b: String,
    c: String,
    d: String,
    point: String,
    // Values used by --output's inode fields, independent of -i.
    inodes: [String; 4],
    // The operand shown by --output=file ("-" when no operand was given).
    file: String,
}

fn make_row(m: &Mount, cfg: &Config, stats: libc::statvfs, file: &str) -> Row {
    let block = stats.f_frsize as u64;
    let itotal = stats.f_files as u64;
    let iused = itotal.saturating_sub(stats.f_ffree as u64);
    let iavail = stats.f_favail as u64;
    let fmt_inode = |value: u64| {
        if cfg.human {
            format_size(value, cfg.si)
        } else {
            value.to_string()
        }
    };
    let inodes = [
        fmt_inode(itotal),
        fmt_inode(iused),
        fmt_inode(iavail),
        percent(iused, iavail),
    ];
    if cfg.inodes {
        Row {
            source: m.source.clone(),
            fstype: m.fstype.clone(),
            a: inodes[0].clone(),
            b: inodes[1].clone(),
            c: inodes[2].clone(),
            d: inodes[3].clone(),
            point: m.point.clone(),
            inodes,
            file: file.to_string(),
        }
    } else {
        let total_bytes = stats.f_blocks as u64 * block;
        let free_bytes = stats.f_bfree as u64 * block;
        let avail_bytes = stats.f_bavail as u64 * block;
        let used_bytes = total_bytes.saturating_sub(free_bytes);
        let pct = percent(used_bytes, avail_bytes);
        if cfg.human {
            Row {
                source: m.source.clone(),
                fstype: m.fstype.clone(),
                a: format_size(total_bytes, cfg.si),
                b: format_size(used_bytes, cfg.si),
                c: format_size(avail_bytes, cfg.si),
                d: pct,
                point: m.point.clone(),
                inodes,
                file: file.to_string(),
            }
        } else {
            let divisor = if cfg.megabytes { 1024 * 1024 } else { 1024 };
            Row {
                source: m.source.clone(),
                fstype: m.fstype.clone(),
                a: div_ceil(total_bytes, divisor).to_string(),
                b: div_ceil(used_bytes, divisor).to_string(),
                c: div_ceil(avail_bytes, divisor).to_string(),
                d: pct,
                point: m.point.clone(),
                inodes,
                file: file.to_string(),
            }
        }
    }
}

#[derive(Default)]
struct Totals {
    bytes_total: u64,
    bytes_used: u64,
    bytes_avail: u64,
    inodes_total: u64,
    inodes_used: u64,
    inodes_avail: u64,
}

fn add_totals(totals: &mut Totals, stats: libc::statvfs) {
    let block = stats.f_frsize as u64;
    let total = (stats.f_blocks as u64).saturating_mul(block);
    let free = (stats.f_bfree as u64).saturating_mul(block);
    totals.bytes_total = totals.bytes_total.saturating_add(total);
    totals.bytes_used = totals
        .bytes_used
        .saturating_add(total.saturating_sub(free));
    totals.bytes_avail = totals
        .bytes_avail
        .saturating_add((stats.f_bavail as u64).saturating_mul(block));
    let itotal = stats.f_files as u64;
    totals.inodes_total = totals.inodes_total.saturating_add(itotal);
    totals.inodes_used = totals
        .inodes_used
        .saturating_add(itotal.saturating_sub(stats.f_ffree as u64));
    totals.inodes_avail = totals
        .inodes_avail
        .saturating_add(stats.f_favail as u64);
}

// GNU derives the total row from the raw sums, then applies the selected
// output mode to the result.  A synthetic statvfs lets make_row do that.
fn total_row(totals: &Totals, cfg: &Config) -> Row {
    let mut stats: libc::statvfs = unsafe { std::mem::zeroed() };
    stats.f_frsize = 1;
    stats.f_blocks = totals.bytes_total as _;
    stats.f_bfree = totals.bytes_total.saturating_sub(totals.bytes_used) as _;
    stats.f_bavail = totals.bytes_avail as _;
    stats.f_files = totals.inodes_total as _;
    stats.f_ffree = totals.inodes_total.saturating_sub(totals.inodes_used) as _;
    stats.f_favail = totals.inodes_avail as _;
    let mount = Mount {
        source: "total".to_string(),
        fstype: "-".to_string(),
        point: "-".to_string(),
    };
    make_row(&mount, cfg, stats, "-")
}

// GNU switches between ASCII and typographic quotes according to the
// message locale; the compatibility probes run under LC_ALL=C.
fn quote(text: &str) -> String {
    let locale = env::var("LC_ALL")
        .or_else(|_| env::var("LC_MESSAGES"))
        .or_else(|_| env::var("LANG"))
        .unwrap_or_default();
    if matches!(locale.as_str(), "C" | "POSIX" | "") {
        format!("'{text}'")
    } else {
        format!("‘{text}’")
    }
}

fn parse_output_fields(list: &str) -> Result<Vec<String>, String> {
    let mut fields = Vec::new();
    for field in list.split(',') {
        if !OUTPUT_FIELDS.contains(&field) {
            return Err(format!("option --output: field {} unknown", quote(field)));
        }
        if fields.iter().any(|f| f == field) {
            return Err(format!(
                "option --output: field {} used more than once",
                quote(field)
            ));
        }
        fields.push(field.to_string());
    }
    Ok(fields)
}

fn print_rows(rows: &[Row], cfg: &Config) {
    // GNU only switches to the POSIX captions when neither -i nor an
    // auto-scaling (-h/-H) mode is in effect.  -P -m still uses POSIX
    // captions, with the block size spelled out numerically.
    let headers = if cfg.inodes {
        vec!["Filesystem", "Inodes", "IUsed", "IFree", "IUse%", "Mounted on"]
    } else if cfg.human {
        vec!["Filesystem", "Size", "Used", "Avail", "Use%", "Mounted on"]
    } else if cfg.posix {
        let blocks = if cfg.megabytes { "1048576-blocks" } else { "1024-blocks" };
        vec!["Filesystem", blocks, "Used", "Available", "Capacity", "Mounted on"]
    } else if cfg.megabytes {
        vec!["Filesystem", "1M-blocks", "Used", "Available", "Use%", "Mounted on"]
    } else {
        vec!["Filesystem", "1K-blocks", "Used", "Available", "Use%", "Mounted on"]
    };

    // GNU's source column is at least 14 columns wide; it does not add
    // four columns after longer names.
    let mut w_fs = headers[0].len().max(14);
    let mut w_type = 4;
    let mut w_a = headers[1].len();
    let mut w_b = headers[2].len();
    let mut w_c = headers[3].len();
    let mut w_d = headers[4].len();
    for r in rows {
        w_fs = w_fs.max(r.source.len());
        w_a = w_a.max(r.a.len());
        w_b = w_b.max(r.b.len());
        w_c = w_c.max(r.c.len());
        w_d = w_d.max(r.d.len());
        if cfg.types {
            w_type = w_type.max(r.fstype.len());
        }
    }
    let fs_field = w_fs;
    let human = cfg.human && !cfg.inodes;
    if human {
        // GNU gives the human Size column at least five columns.
        w_a = w_a.max(5);
    }
    let sep1 = if human || (!cfg.inodes && rows.iter().all(|r| r.a == "0")) { 2 } else { 1 };
    // In the ordinary block modes GNU reserves at least five columns for
    // Used; the human-readable and all-zero layouts use a wider separator
    // instead and keep the column at the header's width.
    if sep1 == 1 {
        w_b = w_b.max(5);
    }

    let mut line = format!("{:<fs_field$} ", headers[0]);
    if cfg.types {
        line.push_str(&format!("{:<w_type$} ", "Type"));
    }
    line.push_str(&format!(
        "{:>w_a$}{:sep1$}{:>w_b$} {:>w_c$} {:>w_d$} {}",
        headers[1], "", headers[2], headers[3], headers[4], headers[5]
    ));
    println!("{line}");

    for r in rows {
        let mut line = format!("{:<fs_field$} ", r.source);
        if cfg.types {
            line.push_str(&format!("{:<w_type$} ", r.fstype));
        }
        line.push_str(&format!(
            "{:>w_a$}{:sep1$}{:>w_b$} {:>w_c$} {:>w_d$} {}",
            r.a, "", r.b, r.c, r.d, r.point
        ));
        println!("{line}");
    }
}

fn output_header(field: &str, cfg: &Config) -> &'static str {
    match field {
        "source" => "Filesystem",
        "fstype" => "Type",
        "size" => {
            if cfg.human {
                "Size"
            } else if cfg.megabytes {
                "1M-blocks"
            } else {
                "1K-blocks"
            }
        }
        "used" => "Used",
        "avail" => "Avail",
        "pcent" => "Use%",
        "target" => "Mounted on",
        "itotal" => "Inodes",
        "iused" => "IUsed",
        "iavail" => "IFree",
        "ipcent" => "IUse%",
        "file" => "File",
        _ => "",
    }
}

fn output_value<'a>(field: &str, row: &'a Row) -> &'a str {
    match field {
        "source" => &row.source,
        "fstype" => &row.fstype,
        "size" => &row.a,
        "used" => &row.b,
        "avail" => &row.c,
        "pcent" => &row.d,
        "target" => &row.point,
        "itotal" => &row.inodes[0],
        "iused" => &row.inodes[1],
        "iavail" => &row.inodes[2],
        "ipcent" => &row.inodes[3],
        "file" => &row.file,
        _ => "",
    }
}

fn output_left_aligned(field: &str) -> bool {
    matches!(field, "source" | "fstype" | "target" | "file")
}

fn print_output(rows: &[Row], cfg: &Config) {
    let fields = cfg.output.as_ref().expect("--output fields");
    let mut widths: Vec<usize> = fields
        .iter()
        .map(|f| output_header(f, cfg).len())
        .collect();
    for (i, field) in fields.iter().enumerate() {
        match field.as_str() {
            "source" => widths[i] = widths[i].max(14),
            // These are GNU's minimum widths for otherwise narrow columns.
            "used" => widths[i] = widths[i].max(5),
            "size" if cfg.human => widths[i] = widths[i].max(5),
            _ => {}
        }
    }
    for row in rows {
        for (i, field) in fields.iter().enumerate() {
            widths[i] = widths[i].max(output_value(field, row).len());
        }
    }

    let print_line = |values: Vec<&str>| {
        let last = values.len() - 1;
        let line = values
            .iter()
            .enumerate()
            .map(|(i, value)| {
                // GNU does not pad the final column when it is left aligned.
                if i == last && output_left_aligned(&fields[i]) {
                    (*value).to_string()
                } else if output_left_aligned(&fields[i]) {
                    format!("{value:<width$}", width = widths[i])
                } else {
                    format!("{value:>width$}", width = widths[i])
                }
            })
            .collect::<Vec<_>>()
            .join(" ");
        println!("{line}");
    };

    print_line(fields.iter().map(|f| output_header(f, cfg)).collect());
    for row in rows {
        print_line(fields.iter().map(|f| output_value(f, row)).collect());
    }
}

fn main() -> ExitCode {
    // Rust ignores SIGPIPE at startup; restore the default handler so a
    // downstream `head` terminates us with SIGPIPE like GNU coreutils.
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }

    let args: Vec<OsString> = env::args_os().collect();
    let mut cfg = Config {
        human: false,
        si: false,
        posix: false,
        inodes: false,
        types: false,
        megabytes: false,
        all: false,
        total: false,
        include: Vec::new(),
        exclude: Vec::new(),
        output: None,
        paths: Vec::new(),
    };
    let mut only_paths = false;
    let mut idx = 1;
    while idx < args.len() {
        let s = args[idx].to_string_lossy().into_owned();
        idx += 1;
        if only_paths || !s.starts_with('-') || s == "-" {
            cfg.paths.push(args[idx - 1].clone());
        } else if s == "--" {
            only_paths = true;
        } else if s == "--human-readable" {
            cfg.human = true;
        } else if s == "--si" {
            cfg.human = true;
            cfg.si = true;
        } else if s == "--portability" {
            cfg.posix = true;
        } else if s == "--print-type" {
            cfg.types = true;
        } else if s == "--inodes" {
            cfg.inodes = true;
        } else if s == "--all" {
            cfg.all = true;
        } else if s == "--megabytes" {
            cfg.megabytes = true;
        } else if s == "--total" {
            cfg.total = true;
        } else if s == "--type" {
            if idx >= args.len() {
                eprintln!("df: option '--type' requires an argument");
                eprintln!("Try 'df --help' for more information.");
                return ExitCode::from(1);
            }
            cfg.include.push(args[idx].to_string_lossy().into_owned());
            idx += 1;
        } else if let Some(value) = s.strip_prefix("--type=") {
            cfg.include.push(value.to_string());
        } else if s == "--exclude-type" {
            if idx >= args.len() {
                eprintln!("df: option '--exclude-type' requires an argument");
                eprintln!("Try 'df --help' for more information.");
                return ExitCode::from(1);
            }
            cfg.exclude.push(args[idx].to_string_lossy().into_owned());
            idx += 1;
        } else if let Some(value) = s.strip_prefix("--exclude-type=") {
            cfg.exclude.push(value.to_string());
        } else if s == "--output" {
            cfg.output = Some(
                OUTPUT_FIELDS
                    .iter()
                    .map(|f| (*f).to_string())
                    .collect(),
            );
        } else if let Some(list) = s.strip_prefix("--output=") {
            match parse_output_fields(list) {
                Ok(fields) => cfg.output = Some(fields),
                Err(message) => {
                    eprintln!("df: {message}");
                    eprintln!("Try 'df --help' for more information.");
                    return ExitCode::from(1);
                }
            }
        } else if s.starts_with("--") {
            eprintln!("df: unrecognized option '{s}'");
            eprintln!("Try 'df --help' for more information.");
            return ExitCode::from(1);
        } else {
            // Short options may be clustered; -t and -x consume the rest
            // of the cluster as their argument, or the following argv
            // element.
            let mut opts = s.char_indices().skip(1).peekable();
            while let Some((_, c)) = opts.next() {
                match c {
                    't' | 'x' => {
                        let value = match opts.peek() {
                            Some(&(pos, _)) => s[pos..].to_string(),
                            None => {
                                if idx >= args.len() {
                                    eprintln!("df: option requires an argument -- '{c}'");
                                    eprintln!("Try 'df --help' for more information.");
                                    return ExitCode::from(1);
                                }
                                let value = args[idx].to_string_lossy().into_owned();
                                idx += 1;
                                value
                            }
                        };
                        if c == 't' {
                            cfg.include.push(value);
                        } else {
                            cfg.exclude.push(value);
                        }
                        break;
                    }
                    'h' => cfg.human = true,
                    'H' => {
                        cfg.human = true;
                        cfg.si = true;
                    }
                    'T' => cfg.types = true,
                    'i' => cfg.inodes = true,
                    'a' => cfg.all = true,
                    'm' => cfg.megabytes = true,
                    'P' => cfg.posix = true,
                    'k' | 'l' => {}
                    other => {
                        eprintln!("df: invalid option -- '{other}'");
                        eprintln!("Try 'df --help' for more information.");
                        return ExitCode::from(1);
                    }
                }
            }
        }
    }

    if cfg.output.is_some() {
        for (option, conflict) in [
            ("-P", cfg.posix),
            ("-i", cfg.inodes),
            ("-T", cfg.types),
        ] {
            if conflict {
                eprintln!("df: options {option} and --output are mutually exclusive");
                eprintln!("Try 'df --help' for more information.");
                return ExitCode::from(1);
            }
        }
    }

    for fstype in &cfg.include {
        if cfg.exclude.iter().any(|excluded| excluded == fstype) {
            eprintln!(
                "df: file system type {} both selected and excluded",
                quote(fstype)
            );
            return ExitCode::from(1);
        }
    }

    let mounts = read_mounts();
    let is_selected = |m: &Mount| {
        (cfg.include.is_empty() || cfg.include.iter().any(|t| *t == m.fstype))
            && !cfg.exclude.iter().any(|t| *t == m.fstype)
    };
    let mut rows = Vec::new();
    let mut totals = Totals::default();
    let mut failed = false;

    if cfg.paths.is_empty() {
        for m in &mounts {
            if !cfg.all && PSEUDO_FS.contains(&m.fstype.as_str()) {
                continue;
            }
            if !is_selected(m) {
                continue;
            }
            match statvfs_at(&m.point) {
                Ok(stats) => {
                    add_totals(&mut totals, stats);
                    rows.push(make_row(m, &cfg, stats, "-"));
                }
                // GNU reports unexpected stat failures when listing all
                // file systems; EACCES/ENOENT are treated as inaccessible
                // entries rather than diagnostics.
                Err(errno) if cfg.all && errno != libc::EACCES && errno != libc::ENOENT => {
                    let e = io::Error::from_raw_os_error(errno);
                    eprintln!("df: {}: {}", m.point, io_message(&e));
                    failed = true;
                }
                Err(_) => {}
            }
        }
    } else {
        for path in &cfg.paths {
            let path = PathBuf::from(path);
            let absolute = if path.is_absolute() {
                path.clone()
            } else {
                match env::current_dir() {
                    Ok(cwd) => cwd.join(&path),
                    Err(_) => path.clone(),
                }
            };
            // GNU diagnoses an unusable operand before applying the type
            // filters, so a nonexistent path is reported even when its
            // filesystem would have been excluded.
            let stats = match statvfs_at(&path.to_string_lossy()) {
                Ok(stats) => stats,
                Err(errno) => {
                    let e = io::Error::from_raw_os_error(errno);
                    eprintln!("df: {}: {}", path.display(), io_message(&e));
                    failed = true;
                    continue;
                }
            };
            let m = match best_mount(&mounts, &absolute) {
                Some(m) => m.clone(),
                None => {
                    eprintln!("df: {}: No such file or directory", path.display());
                    failed = true;
                    continue;
                }
            };
            if !is_selected(&m) {
                continue;
            }
            add_totals(&mut totals, stats);
            rows.push(make_row(&m, &cfg, stats, &path.to_string_lossy()));
        }
    }

    if rows.is_empty()
        && !failed
        && (!cfg.include.is_empty() || !cfg.exclude.is_empty())
    {
        eprintln!("df: no file systems processed");
        failed = true;
    }
    if cfg.total && !rows.is_empty() {
        rows.push(total_row(&totals, &cfg));
    }
    if !rows.is_empty() {
        if cfg.output.is_some() {
            print_output(&rows, &cfg);
        } else {
            print_rows(&rows, &cfg);
        }
    }
    let _ = io::stdout().flush();
    if failed {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}
