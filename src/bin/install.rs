use std::env;
use std::ffi::CString;
use std::fs;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

struct Options {
    create_dirs: bool,
    create_leading: bool,
    no_target_dir: bool,
    preserve_timestamps: bool,
    verbose: bool,
    compare: bool,
    strip: bool,
    backup: bool,
    backup_suffix: String,
    mode: u32,
    owner: Option<u32>,
    group: Option<u32>,
    target_dir: Option<PathBuf>,
    operands: Vec<PathBuf>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            create_dirs: false,
            create_leading: false,
            no_target_dir: false,
            preserve_timestamps: false,
            verbose: false,
            compare: false,
            strip: false,
            backup: false,
            backup_suffix: "~".to_string(),
            mode: 0o755,
            owner: None,
            group: None,
            target_dir: None,
            operands: Vec::new(),
        }
    }
}

fn parse_mode(s: &str) -> Result<u32, String> {
    if s.is_empty() || !s.chars().all(|c| ('0'..='7').contains(&c)) {
        return Err(format!("invalid mode: '{}'", s));
    }
    let m = u32::from_str_radix(s, 8).map_err(|_| format!("invalid mode: '{}'", s))?;
    if m > 0o7777 {
        return Err(format!("invalid mode: '{}'", s));
    }
    Ok(m)
}

fn numeric_or_name(s: &str, user: bool) -> Result<u32, String> {
    if let Ok(id) = s.parse::<u32>() {
        return Ok(id);
    }
    let name = CString::new(s).map_err(|_| {
        if user {
            format!("invalid user: '{}'", s)
        } else {
            format!("invalid group: '{}'", s)
        }
    })?;
    unsafe {
        if user {
            let entry = libc::getpwnam(name.as_ptr());
            if !entry.is_null() {
                return Ok((*entry).pw_uid);
            }
        } else {
            let entry = libc::getgrnam(name.as_ptr());
            if !entry.is_null() {
                return Ok((*entry).gr_gid);
            }
        }
    }
    Err(if user {
        format!("invalid user: '{}'", s)
    } else {
        format!("invalid group: '{}'", s)
    })
}

fn primary_gid(uid: u32) -> Option<u32> {
    unsafe {
        let entry = libc::getpwuid(uid);
        if entry.is_null() {
            None
        } else {
            Some((*entry).pw_gid)
        }
    }
}

fn chown_path(path: &Path, opts: &Options) -> io::Result<()> {
    let (owner, group) = match (opts.owner, opts.group) {
        (None, None) => return Ok(()),
        (owner, group) => (owner.unwrap_or(u32::MAX), group.unwrap_or(u32::MAX)),
    };
    let path = CString::new(path.as_os_str().as_bytes())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "path contains NUL"))?;
    if unsafe { libc::chown(path.as_ptr(), owner, group) } < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

fn make_parents(path: &Path) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    Ok(())
}

fn backup_dest(dest: &Path, opts: &Options) -> std::io::Result<()> {
    if !opts.backup || fs::symlink_metadata(dest).is_err() {
        return Ok(());
    }
    let mut backup = dest.as_os_str().to_os_string();
    backup.push(&opts.backup_suffix);
    let backup = PathBuf::from(backup);
    if fs::symlink_metadata(&backup).is_ok() {
        let _ = if backup.is_dir() {
            fs::remove_dir_all(&backup)
        } else {
            fs::remove_file(&backup)
        };
    }
    fs::rename(dest, backup)
}

fn same_contents(a: &Path, b: &Path) -> bool {
    match (fs::read(a), fs::read(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

fn copy_timestamps(src: &Path, dest: &Path) -> std::io::Result<()> {
    let meta = fs::metadata(src)?;
    let times = [
        libc::timespec {
            tv_sec: meta.atime(),
            tv_nsec: meta.atime_nsec(),
        },
        libc::timespec {
            tv_sec: meta.mtime(),
            tv_nsec: meta.mtime_nsec(),
        },
    ];
    let path = CString::new(dest.as_os_str().as_bytes()).map_err(|_| {
        std::io::Error::new(std::io::ErrorKind::InvalidInput, "path contains NUL")
    })?;
    if unsafe { libc::utimensat(libc::AT_FDCWD, path.as_ptr(), times.as_ptr(), 0) } < 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

fn parse_args() -> Result<Options, String> {
    let mut opts = Options::default();
    let args: Vec<_> = env::args_os().skip(1).collect();
    let mut i = 0;
    let mut end_of_opts = false;

    while i < args.len() {
        let arg = args[i].clone();
        i += 1;
        let s = arg.to_string_lossy().into_owned();
        if end_of_opts || !s.starts_with('-') || s == "-" {
            opts.operands.push(PathBuf::from(arg));
            continue;
        }
        match s.as_str() {
            "--" => end_of_opts = true,
            "--help" => {
                println!("Usage: install [OPTION]... [-T] SOURCE DEST");
                std::process::exit(0);
            }
            "--version" => {
                println!("install (sfc coreutils) 1.6.0");
                std::process::exit(0);
            }
            "-d" | "--directory" => opts.create_dirs = true,
            "-D" => {
                opts.create_leading = true;
                opts.create_dirs = false;
            }
            "-T" | "--no-target-directory" => opts.no_target_dir = true,
            "-p" | "--preserve-timestamps" => opts.preserve_timestamps = true,
            "-v" | "--verbose" => opts.verbose = true,
            "-C" | "--compare" => opts.compare = true,
            "-s" | "--strip" => opts.strip = true,
            "-c" => {}
            "-b" | "--backup" => opts.backup = true,
            "-m" | "--mode" => {
                let v = args
                    .get(i)
                    .map(|a| a.to_string_lossy().into_owned())
                    .ok_or("option requires an argument -- 'mode'")?;
                opts.mode = parse_mode(&v)?;
                i += 1;
            }
            "-o" | "--owner" => {
                let v = args
                    .get(i)
                    .map(|a| a.to_string_lossy().into_owned())
                    .ok_or("option requires an argument -- 'owner'")?;
                let uid = numeric_or_name(&v, true)?;
                opts.owner = Some(uid);
                if opts.group.is_none() {
                    opts.group = primary_gid(uid);
                }
                i += 1;
            }
            "-g" | "--group" => {
                let v = args
                    .get(i)
                    .map(|a| a.to_string_lossy().into_owned())
                    .ok_or("option requires an argument -- 'group'")?;
                opts.group = Some(numeric_or_name(&v, false)?);
                i += 1;
            }
            "-t" | "--target-directory" => {
                let v = args
                    .get(i)
                    .map(PathBuf::from)
                    .ok_or("option requires an argument -- 'target-directory'")?;
                opts.target_dir = Some(v);
                i += 1;
            }
            "-S" => {
                let v = args
                    .get(i)
                    .map(|a| a.to_string_lossy().into_owned())
                    .ok_or("option requires an argument -- 'suffix'")?;
                opts.backup_suffix = v;
                opts.backup = true;
                i += 1;
            }
            "--suffix" => {
                let v = args
                    .get(i)
                    .map(|a| a.to_string_lossy().into_owned())
                    .ok_or("option requires an argument -- 'suffix'")?;
                opts.backup_suffix = v;
                opts.backup = true;
                i += 1;
            }
            _ => {
                if let Some(v) = s.strip_prefix("--mode=") {
                    opts.mode = parse_mode(v)?;
                } else if let Some(v) = s.strip_prefix("--owner=") {
                    let uid = numeric_or_name(v, true)?;
                    opts.owner = Some(uid);
                    if opts.group.is_none() {
                        opts.group = primary_gid(uid);
                    }
                } else if let Some(v) = s.strip_prefix("--group=") {
                    opts.group = Some(numeric_or_name(v, false)?);
                } else if let Some(v) = s.strip_prefix("--target-directory=") {
                    opts.target_dir = Some(PathBuf::from(v));
                } else if let Some(v) = s.strip_prefix("--suffix=") {
                    opts.backup_suffix = v.to_string();
                    opts.backup = true;
                } else if let Some(v) = s.strip_prefix("--backup=") {
                    opts.backup = v != "none";
                    if !matches!(v, "none" | "numbered" | "simple" | "existing") {
                        opts.backup_suffix = v.to_string();
                    }
                } else if s.len() > 2 && s.starts_with("-m") {
                    opts.mode = parse_mode(&s[2..])?;
                } else if s.len() > 2 && s.starts_with("-o") {
                    let uid = numeric_or_name(&s[2..], true)?;
                    opts.owner = Some(uid);
                    if opts.group.is_none() {
                        opts.group = primary_gid(uid);
                    }
                } else if s.len() > 2 && s.starts_with("-g") {
                    opts.group = Some(numeric_or_name(&s[2..], false)?);
                } else if s.len() > 2 && s.starts_with("-t") {
                    opts.target_dir = Some(PathBuf::from(&s[2..]));
                } else if s.len() > 2 && s.starts_with("-S") {
                    opts.backup_suffix = s[2..].to_string();
                    opts.backup = true;
                } else {
                    return Err(format!("invalid option: {}", s));
                }
            }
        }
    }
    Ok(opts)
}

fn main() -> ExitCode {
    let opts = match parse_args() {
        Ok(o) => o,
        Err(e) => {
            eprintln!("install: {}", e);
            return ExitCode::from(1);
        }
    };

    let mut had_error = false;
    if opts.create_dirs {
        if opts.operands.is_empty() {
            eprintln!("install: missing file operand");
            return ExitCode::from(1);
        }
        for path in &opts.operands {
            if let Err(e) = make_parents(path) {
                eprintln!("install: cannot create directory '{}': {}", path.display(), e);
                had_error = true;
                continue;
            }
            let mut builder = fs::DirBuilder::new();
            builder.mode(opts.mode);
            if let Err(e) = builder.create(path) {
                if !path.is_dir() {
                    eprintln!("install: cannot create directory '{}': {}", path.display(), e);
                    had_error = true;
                }
            } else if opts.verbose {
                println!("creating directory '{}'", path.display());
            }
            if path.is_dir() {
                if let Err(e) = chown_path(path, &opts) {
                    eprintln!(
                        "install: cannot change ownership of '{}': {}",
                        path.display(),
                        e
                    );
                    had_error = true;
                }
            }
        }
        return if had_error {
            ExitCode::from(1)
        } else {
            ExitCode::from(0)
        };
    }

    let (dest_base, sources): (PathBuf, Vec<PathBuf>) = if let Some(dir) = &opts.target_dir {
        (dir.clone(), opts.operands.clone())
    } else if opts.operands.len() >= 2 {
        let last = opts.operands.last().unwrap().clone();
        (last, opts.operands[..opts.operands.len() - 1].to_vec())
    } else {
        eprintln!("install: missing destination file operand");
        return ExitCode::from(1);
    };

    if sources.is_empty() {
        eprintln!("install: missing source file operand");
        return ExitCode::from(1);
    }
    if sources.len() > 1 && !opts.no_target_dir && !dest_base.is_dir() {
        eprintln!("install: target '{}' is not a directory", dest_base.display());
        return ExitCode::from(1);
    }

    for src in &sources {
        let dest = if !opts.no_target_dir && dest_base.is_dir() {
            dest_base.join(src.file_name().unwrap_or(src.as_os_str()))
        } else {
            dest_base.clone()
        };
        if opts.create_leading {
            if let Err(e) = make_parents(&dest) {
                eprintln!("install: cannot create directory '{}': {}", dest.display(), e);
                had_error = true;
                continue;
            }
        }
        if opts.compare && same_contents(src, &dest) {
            continue;
        }
        if let Err(e) = backup_dest(&dest, &opts) {
            eprintln!("install: cannot back up '{}': {}", dest.display(), e);
            had_error = true;
            continue;
        }
        if let Err(e) = fs::copy(src, &dest)
            .and_then(|_| chown_path(&dest, &opts))
            .and_then(|_| fs::set_permissions(&dest, fs::Permissions::from_mode(opts.mode)))
        {
            eprintln!(
                "install: cannot install '{}' to '{}': {}",
                src.display(),
                dest.display(),
                e
            );
            had_error = true;
            continue;
        }
        if opts.preserve_timestamps {
            if let Err(e) = copy_timestamps(src, &dest) {
                eprintln!(
                    "install: cannot preserve timestamps of '{}': {}",
                    src.display(),
                    e
                );
                had_error = true;
            }
            if opts.owner.is_none() && opts.group.is_none() {
                if let Ok(meta) = fs::metadata(src) {
                    let path = match CString::new(dest.as_os_str().as_bytes()) {
                        Ok(p) => p,
                        Err(_) => continue,
                    };
                    unsafe {
                        libc::chown(path.as_ptr(), meta.uid(), meta.gid());
                    }
                }
            }
        }
        if opts.strip {
            let strip_failed = !matches!(
                Command::new("strip").arg(&dest).status(),
                Ok(status) if status.success()
            );
            if strip_failed {
                let _ = fs::remove_file(&dest);
                eprintln!("install: strip process terminated abnormally");
                had_error = true;
            }
        }
        if opts.verbose {
            println!("'{}' -> '{}'", src.display(), dest.display());
        }
    }

    if had_error {
        ExitCode::from(1)
    } else {
        ExitCode::from(0)
    }
}
