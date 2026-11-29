use std::env;
use std::ffi::{CString, OsString};
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::Path;
use std::process::ExitCode;

const VERSION: &str = "chmod (sfc coreutils) 1.6.0";
const HELP: &str = "Usage: chmod [OPTION]... MODE[,MODE]... FILE...\n\
       or:  chmod [OPTION]... OCTAL-MODE FILE...\n\
       or:  chmod [OPTION]... --reference=RFILE FILE...\n\
Change the mode of each FILE to MODE.\n\
\n\
  -c, --changes          like verbose but report only when a change is made\n\
  -f, --silent, --quiet  suppress most error messages\n\
  -v, --verbose          output a diagnostic for every file processed\n\
  -h, --no-dereference   affect symbolic links instead of any referenced file\n\
  -R, --recursive        change files and directories recursively\n\
      --reference=RFILE  use RFILE's mode instead of MODE values\n\
      --preserve-root    fail to operate recursively on '/' (default)\n\
      --no-preserve-root do not treat '/' specially\n\
      --help             display this help and exit\n\
      --version          output version information and exit\n\
\n\
Each MODE is of the form '[ugoa]*([-+=]([rwxXst]*|[ugo]))+|[-+=][0-7]+'.";

struct Options {
    recursive: bool,
    verbose: bool,
    changes: bool,
    quiet: bool,
    no_dereference: bool,
    preserve_root: bool,
    reference: Option<OsString>,
}

fn main() -> ExitCode {
    let mut opts = Options {
        recursive: false,
        verbose: false,
        changes: false,
        quiet: false,
        no_dereference: false,
        preserve_root: true,
        reference: None,
    };

    let args: Vec<OsString> = env::args_os().skip(1).collect();
    let mut operands: Vec<OsString> = Vec::new();
    let mut end_of_opts = false;
    let mut i = 0;

    while i < args.len() {
        let arg = &args[i];
        let bytes = arg.as_bytes();

        if !end_of_opts && bytes.len() > 1 && bytes[0] == b'-' {
            let s = arg.to_string_lossy();

            if s == "--" {
                end_of_opts = true;
                i += 1;
                continue;
            }

            if s == "--help" {
                println!("{}", HELP);
                return ExitCode::from(0);
            }

            if s == "--version" {
                println!("{}", VERSION);
                return ExitCode::from(0);
            }

            if s == "--recursive" {
                opts.recursive = true;
                i += 1;
                continue;
            }

            if s == "--verbose" {
                opts.verbose = true;
                i += 1;
                continue;
            }

            if s == "--changes" {
                opts.changes = true;
                i += 1;
                continue;
            }

            if s == "--silent" || s == "--quiet" {
                opts.quiet = true;
                i += 1;
                continue;
            }

            if s == "--no-dereference" {
                opts.no_dereference = true;
                i += 1;
                continue;
            }

            if s == "--preserve-root" {
                opts.preserve_root = true;
                i += 1;
                continue;
            }

            if s == "--no-preserve-root" {
                opts.preserve_root = false;
                i += 1;
                continue;
            }

            if s == "--reference" {
                i += 1;

                if i >= args.len() {
                    usage_error("option '--reference' requires an argument");
                    return ExitCode::from(1);
                }

                opts.reference = Some(args[i].clone());
                i += 1;
                continue;
            }

            if let Some(path) = s.strip_prefix("--reference=") {
                opts.reference = Some(OsString::from(path));
                i += 1;
                continue;
            }

            if s.starts_with("--") {
                usage_error(&format!("unrecognized option '{}'", s));
                return ExitCode::from(1);
            }

            let mut unknown_as_mode = false;

            for c in s.chars().skip(1) {
                match c {
                    'R' => opts.recursive = true,
                    'c' => opts.changes = true,
                    'f' => opts.quiet = true,
                    'v' => opts.verbose = true,
                    'h' => opts.no_dereference = true,
                    'H' | 'L' | 'P' => {}
                    _ => {
                        unknown_as_mode = true;
                        break;
                    }
                }
            }

            if unknown_as_mode {
                operands.push(arg.clone());
                i += 1;
                continue;
            }

            i += 1;
            continue;
        }

        operands.push(arg.clone());
        i += 1;
    }

    let umask = get_umask();

    let mode: Option<OsString>;
    let files: Vec<OsString>;

    if opts.reference.is_some() {
        mode = None;
        files = operands;
    } else {
        let mut it = operands.into_iter();
        mode = it.next();
        files = it.collect();
    }

    if files.is_empty() {
        if let Some(spec) = &mode {
            usage_error(&format!(
                "missing operand after '{}'",
                Path::new(spec).display()
            ));
        } else {
            usage_error("missing operand");
        }
        return ExitCode::from(1);
    }

    let mode_str: Option<String> = mode.as_ref().map(|m| m.to_string_lossy().into_owned());

    if let Some(spec) = &mode_str {
        if let Err(e) = parse_mode(spec, 0, false, umask) {
            usage_error(&e);
            return ExitCode::from(1);
        }
    }

    let ref_mode: Option<u32> = if let Some(reference) = &opts.reference {
        match fs::metadata(reference) {
            Ok(m) => Some(m.mode() & 0o7777),
            Err(e) => {
                eprintln!(
                    "chmod: failed to get attributes of '{}': {}",
                    Path::new(reference).display(),
                    gnu_io_error(&e)
                );
                return ExitCode::from(1);
            }
        }
    } else {
        None
    };

    let mut rc = 0;

    for file in &files {
        let path = Path::new(file);
        let r = chmod_path(path, &opts, mode_str.as_deref(), umask, ref_mode, true);

        if r != 0 {
            rc = r;
        }
    }

    ExitCode::from(rc as u8)
}

fn get_umask() -> u32 {
    unsafe {
        let m = libc::umask(0);
        libc::umask(m);
        m as u32
    }
}

// Rust appends " (os error N)" to io::Error::to_string(); GNU coreutils do not.
fn gnu_io_error(e: &std::io::Error) -> String {
    let text = e.to_string();
    match text.rfind(" (os error ") {
        Some(pos) if text.ends_with(')') => text[..pos].to_string(),
        _ => text,
    }
}

fn usage_error(message: &str) {
    eprintln!("chmod: {}", message);
    eprintln!("Try 'chmod --help' for more information.");
}

// Render the nine permission bits the way GNU chmod's -v/-c diagnostics do,
// including s/S/t/T glyphs for setuid, setgid and sticky bits.
fn mode_string(mode: u32) -> String {
    let mut out = String::with_capacity(9);
    for (shift, special) in [(6u32, libc::S_ISUID), (3, libc::S_ISGID), (0, libc::S_ISVTX)] {
        let class = (mode >> shift) & 0o7;
        out.push(if class & 0o4 != 0 { 'r' } else { '-' });
        out.push(if class & 0o2 != 0 { 'w' } else { '-' });
        let exec = class & 0o1 != 0;
        if mode & special != 0 {
            match shift {
                6 => out.push(if exec { 's' } else { 'S' }),
                3 => out.push(if exec { 's' } else { 'S' }),
                _ => out.push(if exec { 't' } else { 'T' }),
            }
        } else {
            out.push(if exec { 'x' } else { '-' });
        }
    }
    out
}

fn chmod_path(
    path: &Path,
    opts: &Options,
    mode_spec: Option<&str>,
    umask: u32,
    ref_mode: Option<u32>,
    top_level: bool,
) -> i32 {
    if opts.recursive && opts.preserve_root && path.as_os_str() == "/" {
        if !opts.quiet {
            eprintln!("chmod: it is dangerous to operate recursively on '/'");
            eprintln!("chmod: use --no-preserve-root to override");
        }

        return 1;
    }

    if opts.recursive && !opts.no_dereference && !top_level {
        // GNU chmod's -R defaults to -P: symlinks found while walking are
        // neither changed nor traversed. Command-line symlinks are followed.
        if let Ok(sym) = fs::symlink_metadata(path) {
            if sym.file_type().is_symlink() {
                return 0;
            }
        }
    }

    let mut rc = chmod_one(path, opts, mode_spec, umask, ref_mode);

    if opts.recursive {
        // Command-line symlinks are followed even in the default -P mode;
        // symlinks discovered below this point are skipped above.
        let meta = if top_level {
            fs::metadata(path)
        } else {
            fs::symlink_metadata(path)
        };
        let sym = match meta {
            Ok(m) => m,
            Err(_) => return rc,
        };

        if sym.is_dir() {
            match fs::read_dir(path) {
                Ok(entries) => {
                    for entry in entries.flatten() {
                        let r = chmod_path(&entry.path(), opts, mode_spec, umask, ref_mode, false);

                        if r != 0 {
                            rc = r;
                        }
                    }
                }
                Err(e) => {
                    if !opts.quiet {
                        eprintln!(
                            "chmod: reading directory '{}': {}",
                            path.display(),
                            gnu_io_error(&e)
                        );
                    }

                    rc = 1;
                }
            }
        }
    }

    rc
}

fn chmod_one(
    path: &Path,
    opts: &Options,
    mode_spec: Option<&str>,
    umask: u32,
    ref_mode: Option<u32>,
) -> i32 {
    let meta = if opts.no_dereference {
        fs::symlink_metadata(path)
    } else {
        fs::metadata(path)
    };

    let meta = match meta {
        Ok(m) => m,
        Err(e) => {
            if !opts.quiet {
                eprintln!(
                    "chmod: cannot access '{}': {}",
                    path.display(),
                    gnu_io_error(&e)
                );
            }

            return 1;
        }
    };

    let old_mode = meta.mode() & 0o7777;

    let new_mode = if let Some(r) = ref_mode {
        r
    } else {
        match parse_mode(mode_spec.unwrap_or(""), meta.mode(), meta.is_dir(), umask) {
            Ok(m) => m,
            Err(e) => {
                if !opts.quiet {
                    eprintln!("chmod: {}", e);
                }

                return 1;
            }
        }
    };

    if new_mode != old_mode {
        let res = if opts.no_dereference && meta.file_type().is_symlink() {
            chmod_nofollow(path, new_mode)
        } else {
            fs::set_permissions(path, fs::Permissions::from_mode(new_mode))
        };

        match res {
            Ok(()) => {
                if opts.verbose || opts.changes {
                    println!(
                        "mode of '{}' changed from {:04o} ({}) to {:04o} ({})",
                        path.display(),
                        old_mode,
                        mode_string(old_mode),
                        new_mode,
                        mode_string(new_mode)
                    );
                }
            }
            Err(e) => {
                if !opts.quiet {
                    eprintln!(
                        "chmod: changing permissions of '{}': {}",
                        path.display(),
                        gnu_io_error(&e)
                    );
                }

                return 1;
            }
        }
    } else if opts.verbose {
        println!(
            "mode of '{}' retained as {:04o} ({})",
            path.display(),
            old_mode,
            mode_string(old_mode)
        );
    }

    0
}

fn chmod_nofollow(path: &Path, mode: u32) -> std::io::Result<()> {
    let c = CString::new(path.as_os_str().as_bytes())
        .map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidInput, "invalid path"))?;

    let res = unsafe {
        libc::fchmodat(
            libc::AT_FDCWD,
            c.as_ptr(),
            mode as libc::mode_t,
            libc::AT_SYMLINK_NOFOLLOW,
        )
    };

    if res == 0 {
        Ok(())
    } else {
        Err(std::io::Error::last_os_error())
    }
}

fn parse_mode(spec: &str, current_mode: u32, is_dir: bool, umask: u32) -> Result<u32, String> {
    if !spec.is_empty() && spec.chars().all(|c| ('0'..='7').contains(&c)) {
        let v = u32::from_str_radix(spec, 8).map_err(|_| format!("invalid mode: '{}'", spec))?;

        if v > 0o7777 {
            return Err(format!("invalid mode: '{}'", spec));
        }

        return Ok(v);
    }

    parse_symbolic(spec, current_mode, is_dir, umask)
}

fn parse_symbolic(spec: &str, current_mode: u32, is_dir: bool, umask: u32) -> Result<u32, String> {
    let mut mode = current_mode & 0o7777;

    for clause in spec.split(',') {
        if clause.is_empty() {
            return Err(format!("invalid mode: '{}'", spec));
        }

        let mut chars = clause.chars().peekable();
        let mut who_mask: u32 = 0;
        let mut who_empty = true;
        let mut has_u = false;
        let mut has_g = false;
        let mut _has_o = false;
        let mut has_a = false;

        while let Some(&c) = chars.peek() {
            match c {
                'u' => {
                    who_mask |= 0o700;
                    has_u = true;
                    who_empty = false;
                    chars.next();
                }
                'g' => {
                    who_mask |= 0o070;
                    has_g = true;
                    who_empty = false;
                    chars.next();
                }
                'o' => {
                    who_mask |= 0o007;
                    _has_o = true;
                    who_empty = false;
                    chars.next();
                }
                'a' => {
                    who_mask |= 0o777;
                    has_a = true;
                    who_empty = false;
                    chars.next();
                }
                _ => break,
            }
        }

        if who_empty {
            who_mask = 0o777;
        }

        if chars.peek().is_none() {
            return Err(format!("invalid mode: '{}'", spec));
        }

        while let Some(&op) = chars.peek() {
            if op != '+' && op != '-' && op != '=' {
                return Err(format!("invalid mode: '{}'", spec));
            }

            chars.next();

            // GNU accepts a single u/g/o after '=' as a source class whose
            // permission bits are copied into every selected class, e.g.
            // `g=u` or `ug=g`. Longer forms such as `u=uu` are invalid.
            if op == '=' {
                let rest: Vec<char> = chars.clone().collect();
                if let [who] = rest.as_slice() {
                    let (src_mask, src_shift) = match who {
                        'u' => (0o700u32, 6u32),
                        'g' => (0o070u32, 3u32),
                        'o' => (0o007u32, 0u32),
                        _ => (0, 0),
                    };
                    if src_mask != 0 {
                        chars.next();
                        let bits = (current_mode & src_mask) >> src_shift;
                        mode &= !who_mask;
                        for (dst_mask, dst_shift) in [(0o700u32, 6u32), (0o070u32, 3u32), (0o007u32, 0u32)] {
                            if who_mask & dst_mask != 0 {
                                mode |= bits << dst_shift;
                            }
                        }
                        continue;
                    }
                }
            }

            let mut bits: u32 = 0;
            let mut setuid = false;
            let mut setgid = false;
            let mut sticky = false;

            while let Some(&c) = chars.peek() {
                if c == '+' || c == '-' || c == '=' || c == ',' {
                    break;
                }

                chars.next();

                match c {
                    'r' => bits |= 0o444,
                    'w' => bits |= 0o222,
                    'x' => bits |= 0o111,
                    'X' => {
                        if is_dir || (current_mode & 0o111) != 0 {
                            bits |= 0o111;
                        }
                    }
                    's' => {
                        setuid = true;
                        setgid = true;
                    }
                    't' => sticky = true,
                    _ => return Err(format!("invalid mode: '{}'", spec)),
                }
            }

            let selected = bits & who_mask;

            match op {
                '+' => {
                    let mut add = selected;

                    if who_empty {
                        add &= !umask;
                    }

                    mode |= add;

                    if setuid {
                        if who_empty || has_u || has_a {
                            mode |= libc::S_ISUID as u32;
                        }

                        if who_empty || has_g || has_a {
                            mode |= libc::S_ISGID as u32;
                        }
                    }

                    if sticky {
                        mode |= libc::S_ISVTX as u32;
                    }
                }
                '-' => {
                    mode &= !selected;

                    if setuid {
                        if who_empty || has_u || has_a {
                            mode &= !(libc::S_ISUID as u32);
                        }

                        if who_empty || has_g || has_a {
                            mode &= !(libc::S_ISGID as u32);
                        }
                    }

                    if sticky {
                        mode &= !(libc::S_ISVTX as u32);
                    }
                }
                '=' => {
                    mode &= !who_mask;

                    if (has_u || has_a || who_empty) && !setuid {
                        mode &= !(libc::S_ISUID as u32);
                    }

                    if (has_g || has_a || who_empty) && !setgid {
                        mode &= !(libc::S_ISGID as u32);
                    }

                    let _ = _has_o;

                    let mut add = selected;

                    if who_empty {
                        add &= !umask;
                    }

                    mode |= add;

                    if setuid {
                        if who_empty || has_u || has_a {
                            mode |= libc::S_ISUID as u32;
                        }

                        if who_empty || has_g || has_a {
                            mode |= libc::S_ISGID as u32;
                        }
                    }

                    if sticky {
                        mode |= libc::S_ISVTX as u32;
                    }
                }
                _ => unreachable!(),
            }
        }
    }

    Ok(mode)
}
