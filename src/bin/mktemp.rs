use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::Path;

fn get_random_string(len: usize) -> String {
    let mut bytes = vec![0u8; len];
    if let Ok(mut f) = File::open("/dev/urandom") {
        let _ = f.read_exact(&mut bytes);
    } else {
        for i in 0..len {
            bytes[i] = (std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
                % 256) as u8;
        }
    }
    let charset = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
    bytes
        .iter()
        .map(|&b| charset[(b as usize) % charset.len()] as char)
        .collect()
}

const VERSION: &str = "mktemp (sfc coreutils) 0.1.0";
const HELP: &str = "Usage: mktemp [OPTION]... [TEMPLATE]\nCreate a temporary file or directory, safely, and print its name.\n\n  -d, --directory     create a directory, not a file\n  -u, --dry-run       do not create anything; merely print a name\n  -q, --quiet         suppress diagnostics about file/dir-creation failure\n  -p DIR, --tmpdir[=DIR]  interpret TEMPLATE relative to DIR\n  -t                  interpret TEMPLATE as a single file name component\n      --suffix=SUFF   append SUFF to TEMPLATE; SUFF must not contain a slash\n      --help     display this help and exit\n      --version  output version information and exit";

fn count_trailing_x(s: &str) -> usize {
    let mut c = 0;
    for ch in s.chars().rev() { if ch == 'X' { c += 1; } else { break; } }
    c
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut create_dir = false;
    let mut dry_run = false;
    let mut quiet = false;
    let mut tmpdir: Option<String> = None;
    let mut tmpdir_flag = false;
    let mut t_flag = false;
    let mut suffix = String::new();
    let mut template: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        let s = &args[i];
        match s.as_str() {
            "--help" => { println!("{}", HELP); return; }
            "--version" => { println!("{}", VERSION); return; }
            "-d" | "--directory" => { create_dir = true; i += 1; }
            "-u" | "--dry-run" => { dry_run = true; i += 1; }
            "-q" | "--quiet" => { quiet = true; i += 1; }
            "-t" => { t_flag = true; i += 1; }
            "-p" | "--tmpdir" => {
                tmpdir_flag = true;
                if i + 1 < args.len() && (!args[i+1].starts_with('-') || args[i+1] == "-") {
                    tmpdir = Some(args[i+1].clone());
                    i += 2;
                } else { i += 1; }
            }
            _ if s.starts_with("--tmpdir=") => { tmpdir_flag = true; tmpdir = Some(s["--tmpdir=".len()..].to_string()); i += 1; }
            _ if s.starts_with("--suffix=") => { suffix = s["--suffix=".len()..].to_string(); i += 1; }
            _ if s == "--suffix" => { i += 1; if i >= args.len() { eprintln!("mktemp: option requires an argument -- 'suffix'"); std::process::exit(1); } suffix = args[i].clone(); i += 1; }
            "--" => { i += 1; if i < args.len() && template.is_none() { template = Some(args[i].clone()); } i += 1; }
            _ if s.starts_with('-') && s.len() > 1 => {
                let mut chars = s[1..].chars().peekable();
                let mut ok = true;
                while let Some(c) = chars.next() {
                    match c {
                        'd' => create_dir = true,
                        'u' => dry_run = true,
                        'q' => quiet = true,
                        't' => t_flag = true,
                        'p' => {
                            tmpdir_flag = true;
                            let rest: String = chars.collect();
                            if !rest.is_empty() { tmpdir = Some(rest); } else if i + 1 < args.len() { i += 1; tmpdir = Some(args[i].clone()); }
                            break;
                        }
                        _ => { ok = false; break; }
                    }
                }
                if !ok { eprintln!("mktemp: invalid option -- '{}'", s); std::process::exit(1); }
                i += 1;
            }
            _ => { if template.is_none() { template = Some(s.clone()); } i += 1; }
        }
    }

    if suffix.contains('/') { if !quiet { eprintln!("mktemp: invalid suffix '{}', contains directory separator", suffix); } std::process::exit(1); }

    let default_tmp = env::var("TMPDIR").unwrap_or_else(|_| "/tmp".to_string());
    let base_dir = tmpdir.clone().unwrap_or_else(|| default_tmp.clone());
    let no_template = template.is_none();
    let tmpl = template.unwrap_or_else(|| "tmp.XXXXXXXXXX".to_string());
    let tmpl_body = tmpl.clone();
    if !suffix.is_empty() && !tmpl_body.ends_with('X') {
        if !quiet { eprintln!("mktemp: with --suffix, template '{}' must end in X", tmpl); }
        std::process::exit(1);
    }
    let x_count = count_trailing_x(&tmpl_body);
    if x_count < 3 { if !quiet { eprintln!("mktemp: too few X's in template '{}'", tmpl); } std::process::exit(1); }

    let use_dir = tmpdir_flag || t_flag || no_template;
    let (dir, leaf_body) = if use_dir {
        let leaf = Path::new(&tmpl_body).file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or(tmpl_body.clone());
        (base_dir, leaf)
    } else {
        let p = Path::new(&tmpl_body);
        let d = p.parent().map(|x| x.to_string_lossy().to_string()).unwrap_or_else(|| ".".to_string());
        let leaf = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or(tmpl_body.clone());
        (d, leaf)
    };

    let x_count_leaf = count_trailing_x(&leaf_body);
    if x_count_leaf < 3 { if !quiet { eprintln!("mktemp: too few X's in template '{}'", tmpl); } std::process::exit(1); }
    let prefix_len = leaf_body.len() - x_count_leaf;
    let prefix = &leaf_body[..prefix_len];

    for _ in 0..10000 {
        let rand = get_random_string(x_count_leaf);
        let name = format!("{}{}{}", prefix, rand, suffix);
        let path = Path::new(&dir).join(&name);
        if dry_run {
            if !path.exists() { println!("{}", path.to_string_lossy()); return; }
            continue;
        }
        if create_dir {
            let mut builder = fs::DirBuilder::new();
            builder.mode(0o700);
            match builder.create(&path) {
                Ok(_) => { println!("{}", path.to_string_lossy()); return; }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => { if !quiet { eprintln!("mktemp: failed to create directory via template '{}': {}", tmpl, e); } std::process::exit(1); }
            }
        } else {
            match OpenOptions::new().write(true).create_new(true).mode(0o600).open(&path) {
                Ok(_) => { println!("{}", path.to_string_lossy()); return; }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => { if !quiet { eprintln!("mktemp: failed to create file via template '{}': {}", tmpl, e); } std::process::exit(1); }
            }
        }
    }
    if !quiet { eprintln!("mktemp: failed to create file via template '{}'", tmpl); }
    std::process::exit(1);
}
