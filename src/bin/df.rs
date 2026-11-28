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
}

fn make_row(m: &Mount, cfg: &Config, stats: libc::statvfs) -> Row {
    let block = stats.f_frsize as u64;
    if cfg.inodes {
        let total = stats.f_files as u64;
        let used = total.saturating_sub(stats.f_ffree as u64);
        let avail = stats.f_favail as u64;
        Row {
            source: m.source.clone(),
            fstype: m.fstype.clone(),
            a: total.to_string(),
            b: used.to_string(),
            c: avail.to_string(),
            d: percent(used, avail),
            point: m.point.clone(),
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
            }
        }
    }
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

fn main() -> ExitCode {
    let args: Vec<OsString> = env::args_os().collect();
    let mut cfg = Config {
        human: false,
        si: false,
        posix: false,
        inodes: false,
        types: false,
        megabytes: false,
        all: false,
        paths: Vec::new(),
    };
    let mut only_paths = false;
    for arg in args.iter().skip(1) {
        let s = arg.to_string_lossy().into_owned();
        if only_paths || !s.starts_with('-') || s == "-" {
            cfg.paths.push(arg.clone());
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
        } else if s.starts_with("--") {
            eprintln!("df: unrecognized option '{s}'");
            return ExitCode::from(1);
        } else {
            for c in s[1..].chars() {
                match c {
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
                        return ExitCode::from(1);
                    }
                }
            }
        }
    }

    let mounts = read_mounts();
    let mut rows = Vec::new();
    let mut failed = false;

    if cfg.paths.is_empty() {
        for m in &mounts {
            if !cfg.all && PSEUDO_FS.contains(&m.fstype.as_str()) {
                continue;
            }
            match statvfs_at(&m.point) {
                Ok(stats) => rows.push(make_row(m, &cfg, stats)),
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
            let m = match best_mount(&mounts, &absolute) {
                Some(m) => m.clone(),
                None => {
                    eprintln!("df: {}: No such file or directory", path.display());
                    failed = true;
                    continue;
                }
            };
            match statvfs_at(&path.to_string_lossy()) {
                Ok(stats) => rows.push(make_row(&m, &cfg, stats)),
                Err(errno) => {
                    let e = io::Error::from_raw_os_error(errno);
                    eprintln!("df: {}: {}", path.display(), io_message(&e));
                    failed = true;
                }
            }
        }
    }

    if !rows.is_empty() {
        print_rows(&rows, &cfg);
    }
    let _ = io::stdout().flush();
    if failed {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}
