// src/bin/cp.rs
use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::os::unix::io::AsRawFd;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const VERSION: &str = "cp (sfc coreutils) 1.6.0";
const HELP: &str = "Usage: cp [OPTION]... [-T] SOURCE DEST\n\
       or:  cp [OPTION]... SOURCE... DIRECTORY\n\
       or:  cp [OPTION]... -t DIRECTORY SOURCE...\n\
Copy SOURCE to DEST, or multiple SOURCE(s) to DIRECTORY.\n\
\n\
  -a, --archive                same as -dR --preserve=all\n\
  -d                           same as --no-dereference --preserve=links\n\
  -f, --force                  remove existing destination files\n\
  -i, --interactive            prompt before overwrite\n\
  -n, --no-clobber             do not overwrite an existing file\n\
  -p                           same as --preserve=mode,ownership,timestamps\n\
      --preserve[=ATTR_LIST]   preserve mode,ownership,timestamps,links,all\n\
      --no-preserve=ATTR_LIST  don't preserve the specified attributes\n\
  -R, -r, --recursive          copy directories recursively\n\
      --reflink[=WHEN]         control clone/CoW copies (auto,always,never)\n\
      --sparse[=WHEN]          control creation of sparse files\n\
  -v, --verbose                explain what is being done\n\
  -t, --target-directory=DIRECTORY  copy all SOURCE arguments into DIRECTORY\n\
  -T, --no-target-directory    treat DEST as a normal file\n\
      --help     display this help and exit\n\
      --version  output version information and exit";

const FICLONE: libc::c_ulong = 0x40049409;

#[derive(Clone, Copy, PartialEq)]
enum When {
    Auto,
    Always,
    Never,
}

#[derive(Clone, Copy, PartialEq)]
enum BackupMode {
    None,
    Simple,
    Numbered,
    Existing,
}

struct Options {
    recursive: bool,
    force: bool,
    interactive: bool,
    no_clobber: bool,
    verbose: bool,
    dereference: bool,
    no_dereference: bool,
    preserve_mode: bool,
    preserve_ownership: bool,
    preserve_timestamps: bool,
    preserve_links: bool,
    // GNU cp gives a newly created file the default (0666 & ~umask) mode when
    // --no-preserve=mode (or --no-preserve=all) is in effect for mode.
    default_mode: bool,
    reflink: When,
    sparse: When,
    target_dir: Option<PathBuf>,
    no_target_dir: bool,
    parents: bool,
    backup: BackupMode,
    backup_suffix: String,
    update: bool,
    symbolic_link: bool,
    hard_link: bool,
    sources: Vec<PathBuf>,
}

fn parse_backup_control(value: &str) -> Result<BackupMode, String> {
    match value {
        "none" | "off" => Ok(BackupMode::None),
        "numbered" | "t" => Ok(BackupMode::Numbered),
        "existing" | "nil" => Ok(BackupMode::Existing),
        "simple" | "never" => Ok(BackupMode::Simple),
        _ => Err(format!("invalid backup control: {}", value)),
    }
}

fn set_preserve_attrs(opts: &mut Options, attrs: &str, preserve: bool) -> Result<(), String> {
    for attr in attrs.split(',') {
        match attr {
            "mode" => {
                opts.preserve_mode = preserve;
                opts.default_mode = !preserve;
            }
            "ownership" => opts.preserve_ownership = preserve,
            "timestamps" => opts.preserve_timestamps = preserve,
            "links" => opts.preserve_links = preserve,
            // context and xattr are never copied by this implementation, so
            // accepting them here only needs to clear them when negated.
            "context" | "xattr" => {}
            "all" => {
                opts.preserve_mode = preserve;
                opts.preserve_ownership = preserve;
                opts.preserve_timestamps = preserve;
                opts.preserve_links = preserve;
                opts.default_mode = !preserve;
            }
            _ => return Err(format!("invalid attribute: {}", attr)),
        }
    }
    Ok(())
}

fn parse_args() -> Result<Options, String> {
    let mut opts = Options {
        recursive: false,
        force: false,
        interactive: false,
        no_clobber: false,
        verbose: false,
        dereference: false,
        no_dereference: false,
        preserve_mode: false,
        preserve_ownership: false,
        preserve_timestamps: false,
        preserve_links: false,
        default_mode: false,
        reflink: When::Never,
        sparse: When::Auto,
        target_dir: None,
        no_target_dir: false,
        parents: false,
        backup: BackupMode::None,
        backup_suffix: "~".to_string(),
        update: false,
        symbolic_link: false,
        hard_link: false,
        sources: Vec::new(),
    };

    let mut args = env::args().skip(1).peekable();
    let mut end_of_opts = false;

    while let Some(arg) = args.next() {
        if !end_of_opts && arg.starts_with('-') && arg.len() > 1 {
            if arg == "--" {
                end_of_opts = true;
                continue;
            }
            if arg == "--help" {
                println!("{}", HELP);
                std::process::exit(0);
            }
            if arg == "--version" {
                println!("{}", VERSION);
                std::process::exit(0);
            }

            if let Some(attrs) = arg.strip_prefix("--preserve=") {
                set_preserve_attrs(&mut opts, attrs, true)?;
                continue;
            }
            if arg == "--preserve" {
                opts.preserve_mode = true;
                opts.preserve_ownership = true;
                opts.preserve_timestamps = true;
                opts.default_mode = false;
                continue;
            }
            if let Some(attrs) = arg.strip_prefix("--no-preserve=") {
                set_preserve_attrs(&mut opts, attrs, false)?;
                continue;
            }
            if arg == "--no-preserve" {
                let attrs = args.next().ok_or("--no-preserve requires an argument")?;
                set_preserve_attrs(&mut opts, &attrs, false)?;
                continue;
            }
            if arg.starts_with("--reflink=") {
                opts.reflink = match &arg[10..] {
                    "auto" => When::Auto,
                    "always" => When::Always,
                    "never" => When::Never,
                    _ => return Err("invalid reflink option".into()),
                };
                continue;
            }
            if arg == "--reflink" {
                opts.reflink = When::Auto;
                continue;
            }
            if arg.starts_with("--sparse=") {
                opts.sparse = match &arg[9..] {
                    "auto" => When::Auto,
                    "always" => When::Always,
                    "never" => When::Never,
                    _ => return Err("invalid sparse option".into()),
                };
                continue;
            }
            if arg == "--sparse" {
                opts.sparse = When::Auto;
                continue;
            }
            if arg.starts_with("-t") {
                let dir = if arg.len() > 2 {
                    arg[2..].to_string()
                } else {
                    args.next().ok_or("-t requires argument")?
                };
                opts.target_dir = Some(PathBuf::from(dir));
                continue;
            }
            if arg == "--target-directory" {
                opts.target_dir = Some(PathBuf::from(
                    args.next().ok_or("--target-directory requires argument")?,
                ));
                continue;
            }

            if arg == "--no-target-directory" || arg == "-T" {
                opts.no_target_dir = true;
                continue;
            }
            if arg == "--parents" {
                opts.parents = true;
                continue;
            }
            if arg == "--update" {
                opts.update = true;
                continue;
            }
            if arg == "--symbolic-link" {
                opts.symbolic_link = true;
                continue;
            }
            if arg == "--link" {
                opts.hard_link = true;
                continue;
            }
            if arg == "--backup" || arg.starts_with("--backup=") {
                opts.backup = match arg.strip_prefix("--backup=") {
                    Some("") | None => BackupMode::Simple,
                    Some(value) => parse_backup_control(value)?,
                };
                continue;
            }
            if let Some(value) = arg.strip_prefix("--suffix=") {
                opts.backup_suffix = value.to_string();
                if opts.backup == BackupMode::None {
                    opts.backup = BackupMode::Simple;
                }
                continue;
            }
            if arg.starts_with("-S") && arg.len() > 2 {
                opts.backup_suffix = arg[2..].to_string();
                if opts.backup == BackupMode::None {
                    opts.backup = BackupMode::Simple;
                }
                continue;
            }
            if arg == "-S" {
                opts.backup_suffix = args.next().ok_or("-S requires argument")?;
                if opts.backup == BackupMode::None {
                    opts.backup = BackupMode::Simple;
                }
                continue;
            }

            for c in arg.chars().skip(1) {
                match c {
                    'a' => {
                        opts.recursive = true;
                        opts.preserve_links = true;
                        opts.no_dereference = true;
                        opts.dereference = false;
                        opts.preserve_mode = true;
                        opts.preserve_ownership = true;
                        opts.preserve_timestamps = true;
                        opts.default_mode = false;
                    }
                    'd' => {
                        opts.preserve_links = true;
                        opts.no_dereference = true;
                        opts.dereference = false;
                    }
                    'f' => opts.force = true,
                    'i' => opts.interactive = true,
                    'n' => opts.no_clobber = true,
                    'p' => {
                        opts.preserve_mode = true;
                        opts.preserve_ownership = true;
                        opts.preserve_timestamps = true;
                        opts.default_mode = false;
                    }
                    'r' | 'R' => opts.recursive = true,
                    'b' => opts.backup = BackupMode::Simple,
                    'u' => opts.update = true,
                    's' => opts.symbolic_link = true,
                    'l' => opts.hard_link = true,
                    'v' => opts.verbose = true,
                    'L' => {
                        opts.dereference = true;
                        opts.no_dereference = false;
                    }
                    'P' => {
                        opts.dereference = false;
                        opts.no_dereference = true;
                    }
                    'T' => opts.no_target_dir = true,
                    _ => return Err(format!("invalid option -- '{}'", c)),
                }
            }
        } else {
            opts.sources.push(PathBuf::from(arg));
        }
    }

    if opts.sources.is_empty() {
        return Err("missing file operand".into());
    }

    Ok(opts)
}

// GNU cp treats a source ending in "/." as "copy the contents of this
// directory" instead of copying the directory itself. Scripts rely on that
// behaviour (e.g. `cp -a src/. dest`), so match it here.
fn trailing_dot_source(src: &Path) -> bool {
    let bytes = src.as_os_str().as_bytes();
    bytes == b"." || bytes.ends_with(b"/.")
}

fn source_without_trailing_dot(src: &Path) -> PathBuf {
    let bytes = src.as_os_str().as_bytes();
    if bytes == b"." {
        PathBuf::from(".")
    } else {
        PathBuf::from(std::ffi::OsStr::from_bytes(&bytes[..bytes.len() - 2]))
    }
}

fn main() -> ExitCode {
    let opts = match parse_args() {
        Ok(o) => o,
        Err(e) => {
            eprintln!("cp: {}", e);
            eprintln!("Try 'cp --help' for more information.");
            return ExitCode::from(1);
        }
    };

    let dest: PathBuf;
    let sources: &[PathBuf];

    if let Some(ref t) = opts.target_dir {
        dest = t.clone();
        sources = &opts.sources;
    } else if opts.sources.len() > 1 && !opts.no_target_dir {
        let last = opts.sources.last().unwrap();
        if last.is_dir() {
            dest = last.clone();
            sources = &opts.sources[..opts.sources.len() - 1];
        } else if opts.sources.len() == 2 {
            dest = last.clone();
            sources = &opts.sources[..1];
        } else {
            eprintln!("cp: target '{}' is not a directory", last.display());
            return ExitCode::from(1);
        }
    } else if opts.sources.len() == 1 {
        eprintln!(
            "cp: missing destination file operand after '{}'",
            opts.sources[0].display()
        );
        return ExitCode::from(1);
    } else {
        dest = opts.sources.last().unwrap().clone();
        sources = &opts.sources[..opts.sources.len() - 1];
    }

    let mut had_error = false;

    for src in sources {
        let copy_contents = trailing_dot_source(src);
        let effective_src = if copy_contents {
            source_without_trailing_dot(src)
        } else {
            src.clone()
        };
        let final_dest = if opts.parents {
            let raw = src.to_string_lossy();
            dest.join(raw.trim_start_matches("./"))
        } else if dest.is_dir() && !opts.no_target_dir && !copy_contents {
            dest.join(src.file_name().unwrap_or(src.as_os_str()))
        } else {
            dest.clone()
        };

        if let (Ok(sm), Ok(dm)) =
            (fs::metadata(&effective_src), fs::metadata(&final_dest))
        {
            if sm.dev() == dm.dev() && sm.ino() == dm.ino() {
                eprintln!(
                    "cp: '{}' and '{}' are the same file",
                    src.display(),
                    final_dest.display()
                );
                had_error = true;
                continue;
            }
        }

        // GNU cp -r/-a/-d/-P copy symlinks as symlinks by default; a plain cp
        // follows a command-line symlink.  -L always follows.
        let follow = opts.dereference || (!opts.no_dereference && !opts.recursive);
        let meta = if follow {
            fs::metadata(&effective_src)
        } else {
            fs::symlink_metadata(&effective_src)
        };

        let meta = match meta {
            Ok(m) => m,
            Err(e) => {
                eprintln!("cp: cannot stat '{}': {}", src.display(), e);
                had_error = true;
                continue;
            }
        };

        let res = if opts.symbolic_link {
            create_symbolic_link(src, &final_dest, &opts)
        } else if opts.hard_link {
            create_hard_link(&effective_src, &final_dest, &opts)
        } else if should_skip_update(&effective_src, &final_dest, &opts) {
            Ok(())
        } else if meta.file_type().is_symlink() {
            copy_symlink(&effective_src, &final_dest, &opts)
        } else if meta.is_dir() {
            if !opts.recursive {
                eprintln!(
                    "cp: -r not specified; omitting directory '{}'",
                    effective_src.display()
                );
                had_error = true;
                continue;
            }
            if copy_contents {
                copy_dir_contents(&effective_src, &final_dest, &opts)
            } else {
                copy_dir(&effective_src, &final_dest, &opts)
            }
        } else {
            copy_file(&effective_src, &final_dest, &meta, &opts)
        };

        if let Err(e) = res {
            eprintln!(
                "cp: cannot copy '{}' to '{}': {}",
                effective_src.display(),
                final_dest.display(),
                e
            );
            had_error = true;
        }
    }

    if had_error {
        ExitCode::from(1)
    } else {
        ExitCode::from(0)
    }
}

fn backup_dest(dest: &Path, opts: &Options) -> io::Result<()> {
    let mode = effective_backup_mode(dest, opts.backup);
    if mode == BackupMode::None || fs::symlink_metadata(dest).is_err() {
        return Ok(());
    }
    let backup = backup_path(dest, mode, &opts.backup_suffix);
    if fs::symlink_metadata(&backup).is_ok() {
        let meta = fs::symlink_metadata(&backup)?;
        if meta.is_dir() {
            fs::remove_dir_all(&backup)?;
        } else {
            fs::remove_file(&backup)?;
        }
    }
    fs::rename(dest, backup)
}

fn effective_backup_mode(dest: &Path, mode: BackupMode) -> BackupMode {
    match mode {
        BackupMode::Existing => {
            if has_numbered_backups(dest) {
                BackupMode::Numbered
            } else {
                BackupMode::Simple
            }
        }
        other => other,
    }
}

fn has_numbered_backups(dest: &Path) -> bool {
    let name = match dest.file_name().and_then(|n| n.to_str()) {
        Some(n) => n,
        None => return false,
    };
    let parent = dest.parent().unwrap_or(Path::new("."));
    let prefix = format!("{}.~", name);
    let Ok(entries) = fs::read_dir(parent) else {
        return false;
    };
    for entry in entries.flatten() {
        let fname = entry.file_name();
        let Some(fname) = fname.to_str() else { continue };
        if let Some(num) = fname.strip_prefix(&prefix).and_then(|s| s.strip_suffix('~')) {
            if !num.is_empty() && num.chars().all(|c| c.is_ascii_digit()) {
                return true;
            }
        }
    }
    false
}

fn backup_path(dest: &Path, mode: BackupMode, suffix: &str) -> PathBuf {
    match mode {
        BackupMode::Numbered => {
            let mut n = 1u64;
            loop {
                let mut name = dest.as_os_str().to_os_string();
                name.push(format!(".~{}~", n));
                let cand = PathBuf::from(name);
                if fs::symlink_metadata(&cand).is_err() {
                    return cand;
                }
                n += 1;
            }
        }
        _ => {
            let mut name = dest.as_os_str().to_os_string();
            name.push(suffix);
            PathBuf::from(name)
        }
    }
}

fn should_skip_update(src: &Path, dest: &Path, opts: &Options) -> bool {
    if !opts.update {
        return false;
    }
    let dest_meta = match fs::symlink_metadata(dest) {
        Ok(m) => m,
        Err(_) => return false,
    };
    let src_meta = match if opts.dereference || (!opts.no_dereference && !opts.recursive) {
        fs::metadata(src)
    } else {
        fs::symlink_metadata(src)
    } {
        Ok(m) => m,
        Err(_) => return false,
    };
    dest_meta.mtime() > src_meta.mtime()
        || (dest_meta.mtime() == src_meta.mtime() && dest_meta.mtime_nsec() >= src_meta.mtime_nsec())
}

fn prepare_dest_overwrite(dest: &Path, opts: &Options) -> io::Result<bool> {
    if fs::symlink_metadata(dest).is_ok() {
        if opts.no_clobber {
            return Ok(false);
        }
        if opts.interactive {
            eprint!("cp: overwrite '{}'? ", dest.display());
            let mut ans = String::new();
            io::stdin().read_line(&mut ans)?;
            if !ans.starts_with('y') && !ans.starts_with('Y') {
                return Ok(false);
            }
        }
        backup_dest(dest, opts)?;
        if opts.force || fs::symlink_metadata(dest).is_ok() {
            let meta = fs::symlink_metadata(dest)?;
            if meta.is_dir() {
                // directories handled by callers when appropriate
            } else {
                let _ = fs::remove_file(dest);
            }
        }
    }
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)?;
    }
    Ok(true)
}

fn create_symbolic_link(src: &Path, dest: &Path, opts: &Options) -> io::Result<()> {
    if !prepare_dest_overwrite(dest, opts)? {
        return Ok(());
    }
    if fs::symlink_metadata(dest).is_ok() {
        if opts.force {
            let meta = fs::symlink_metadata(dest)?;
            if meta.is_dir() {
                fs::remove_dir(dest)?;
            } else {
                fs::remove_file(dest)?;
            }
        }
    }
    std::os::unix::fs::symlink(src, dest)?;
    if opts.verbose {
        println!("'{}' -> '{}'", src.display(), dest.display());
    }
    Ok(())
}

fn create_hard_link(src: &Path, dest: &Path, opts: &Options) -> io::Result<()> {
    if !prepare_dest_overwrite(dest, opts)? {
        return Ok(());
    }
    if fs::symlink_metadata(dest).is_ok() {
        if opts.force {
            let meta = fs::symlink_metadata(dest)?;
            if meta.is_dir() {
                fs::remove_dir(dest)?;
            } else {
                fs::remove_file(dest)?;
            }
        }
    }
    fs::hard_link(src, dest)?;
    if opts.verbose {
        println!("'{}' -> '{}'", src.display(), dest.display());
    }
    Ok(())
}

fn copy_symlink(src: &Path, dest: &Path, opts: &Options) -> io::Result<()> {
    let target = fs::read_link(src)?;
    if !prepare_dest_overwrite(dest, opts)? {
        return Ok(());
    }
    if fs::symlink_metadata(dest).is_ok() {
        if opts.force {
            let _ = fs::remove_file(dest);
        }
    }
    std::os::unix::fs::symlink(target, dest)?;
    if opts.verbose {
        println!("'{}' -> '{}'", src.display(), dest.display());
    }
    Ok(())
}

fn copy_file(src: &Path, dest: &Path, meta: &fs::Metadata, opts: &Options) -> io::Result<()> {
    if let Ok(dest_meta) = fs::symlink_metadata(dest) {
        if dest_meta.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::Other,
                "cannot overwrite directory with file",
            ));
        }
        if opts.no_clobber {
            return Ok(());
        }
        if opts.interactive {
            eprint!("cp: overwrite '{}'? ", dest.display());
            let mut ans = String::new();
            io::stdin().read_line(&mut ans)?;
            if !ans.starts_with('y') && !ans.starts_with('Y') {
                return Ok(());
            }
        }
        backup_dest(dest, opts)?;
        if opts.force {
            let _ = fs::remove_file(dest);
        }
    }

    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)?;
    }
    let src_file = File::open(src)?;
    let mut dest_file = OpenOptions::new()
        .write(true)
        .create(true)
        .mode(if opts.default_mode { 0o666 } else { meta.mode() })
        .open(dest)?;

    let src_fd = src_file.as_raw_fd();
    let dest_fd = dest_file.as_raw_fd();

    unsafe {
        libc::ftruncate(dest_fd, 0);
    }
    let mut copied = false;

    if opts.reflink != When::Never {
        let res = unsafe { libc::ioctl(dest_fd, FICLONE as _, src_fd) };
        if res == 0 {
            copied = true;
        } else if opts.reflink == When::Always {
            return Err(io::Error::new(io::ErrorKind::Other, "reflink failed"));
        }
    }

    if !copied {
        let mut offset: i64 = 0;
        let mut fallback = false;

        loop {
            let res = unsafe {
                libc::copy_file_range(
                    src_fd,
                    &mut offset,
                    dest_fd,
                    std::ptr::null_mut(),
                    1024 * 1024,
                    0,
                )
            };
            if res < 0 {
                let err = io::Error::last_os_error();
                if offset == 0
                    && (err.raw_os_error() == Some(libc::ENOSYS)
                        || err.raw_os_error() == Some(libc::EXDEV))
                {
                    fallback = true;
                    break;
                }
                return Err(err);
            } else if res == 0 {
                break;
            }
        }

        if fallback {
            let mut buf = [0u8; 128 * 1024];
            let mut written: u64 = 0;
            let mut src_file = src_file;
            loop {
                let n = src_file.read(&mut buf)?;
                if n == 0 {
                    break;
                }

                let do_sparse =
                    opts.sparse == When::Always || (opts.sparse == When::Auto && n == buf.len());
                if do_sparse && buf[..n].iter().all(|&b| b == 0) {
                    unsafe {
                        libc::lseek(dest_fd, n as i64, libc::SEEK_CUR);
                    }
                } else {
                    dest_file.write_all(&buf[..n])?;
                }
                written += n as u64;
            }
            if written < meta.len() {
                unsafe {
                    libc::ftruncate(dest_fd, meta.len() as i64);
                }
            }
        }
    }

    if opts.preserve_mode {
        unsafe {
            libc::fchmod(dest_fd, meta.mode());
        }
    }
    if opts.preserve_ownership {
        unsafe {
            libc::fchown(dest_fd, meta.uid(), meta.gid());
        }
    }
    if opts.preserve_timestamps {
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
        unsafe {
            libc::futimens(dest_fd, times.as_ptr());
        }
    }

    // Do not truncate here: ftruncate would update the destination mtime and
    // undo the timestamp preservation above.

    if opts.verbose {
        println!("'{}' -> '{}'", src.display(), dest.display());
    }
    Ok(())
}

fn copy_dir(src: &Path, dest: &Path, opts: &Options) -> io::Result<()> {
    copy_dir_inner(src, dest, opts, false)
}

fn copy_dir_contents(src: &Path, dest: &Path, opts: &Options) -> io::Result<()> {
    copy_dir_inner(src, dest, opts, true)
}

fn copy_dir_inner(
    src: &Path,
    dest: &Path,
    opts: &Options,
    contents_only: bool,
) -> io::Result<()> {
    let src_meta = fs::symlink_metadata(src)?;

    let created = !dest.is_dir();
    if contents_only {
        if created {
            fs::create_dir_all(dest)?;
        }
    } else {
        if let Ok(dest_meta) = fs::symlink_metadata(dest) {
            if !dest_meta.is_dir() {
                if opts.no_clobber {
                    return Ok(());
                }
                if opts.force {
                    let _ = fs::remove_file(dest);
                }
            }
        }
        // Reusing an existing destination directory must merge, not fail.
        fs::create_dir_all(dest)?;
    }

    let dest_c = std::ffi::CString::new(dest.as_os_str().as_bytes()).unwrap();
    if created {
        // Make a new directory writable while its contents are copied.
        unsafe {
            libc::chmod(dest_c.as_ptr(), src_meta.mode() | 0o700);
        }
    }

    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let src_path = entry.path();
        let dest_path = dest.join(entry.file_name());
        // Recursive copies do not follow symlinks unless -L was given.
        let meta = if opts.dereference {
            fs::metadata(&src_path)
        } else {
            fs::symlink_metadata(&src_path)
        }?;

        if meta.file_type().is_symlink() {
            copy_symlink(&src_path, &dest_path, opts)?;
        } else if meta.is_dir() {
            copy_dir(&src_path, &dest_path, opts)?;
        } else {
            copy_file(&src_path, &dest_path, &meta, opts)?;
        }
    }

    if (created && !opts.default_mode) || opts.preserve_mode {
        // Restore the source mode after copying (the temporary 0700 was only
        // to make a read-only source directory writable during the copy).
        unsafe {
            libc::chmod(dest_c.as_ptr(), src_meta.mode());
        }
    }
    if opts.preserve_ownership {
        unsafe {
            libc::chown(dest_c.as_ptr(), src_meta.uid(), src_meta.gid());
        }
    }
    if opts.preserve_timestamps {
        let times = [
            libc::timespec {
                tv_sec: src_meta.atime(),
                tv_nsec: src_meta.atime_nsec(),
            },
            libc::timespec {
                tv_sec: src_meta.mtime(),
                tv_nsec: src_meta.mtime_nsec(),
            },
        ];
        unsafe {
            libc::utimensat(libc::AT_FDCWD, dest_c.as_ptr(), times.as_ptr(), 0);
        }
    }

    Ok(())
}
