use std::env;
use std::ffi::{CString, OsStr, OsString};
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::process::ExitCode;

const VERSION: &str = "chown (sfc coreutils) 1.6.0";
const HELP: &str = "Usage: chown [OPTION]... [OWNER][:[GROUP]] FILE...\n\
       or:  chown [OPTION]... --reference=RFILE FILE...\n\
Change the owner and/or group of each FILE to OWNER and/or GROUP.\n\
\n\
  -c, --changes          like verbose but report only when a change is made\n\
  -f, --silent, --quiet  suppress most error messages\n\
  -v, --verbose          output a diagnostic for every file processed\n\
  -h, --no-dereference   affect symbolic links instead of any referenced file\n\
  -R, --recursive        operate on files and directories recursively\n\
      --reference=RFILE  use RFILE's owner and group rather than specifying\n\
      --preserve-root    fail to operate recursively on '/' (default)\n\
      --no-preserve-root do not treat '/' specially\n\
      --help             display this help and exit\n\
      --version          output version information and exit\n\
\n\
Owner is unchanged if missing. Group is unchanged if missing, but changed to\n\
login group if implied by a ':' following a symbolic OWNER.";

struct Options {
    recursive: bool,
    verbose: bool,
    changes: bool,
    quiet: bool,
    no_dereference: bool,
    preserve_root: bool,
    reference: Option<OsString>,
}

fn get_uid(name: &OsStr) -> Option<u32> {
    if let Some(s) = name.to_str() {
        if let Ok(uid) = s.parse::<u32>() {
            return Some(uid);
        }
    }
    let c_name = CString::new(name.as_encoded_bytes()).ok()?;
    unsafe {
        let mut pwd: libc::passwd = std::mem::zeroed();
        let mut buf = [0i8; 2048];
        let mut result: *mut libc::passwd = std::ptr::null_mut();
        let ret = libc::getpwnam_r(
            c_name.as_ptr(),
            &mut pwd,
            buf.as_mut_ptr(),
            buf.len(),
            &mut result,
        );
        if ret == 0 && !result.is_null() {
            Some((*result).pw_uid)
        } else {
            None
        }
    }
}

fn get_user_gid(name: &OsStr) -> Option<u32> {
    let c_name = CString::new(name.as_encoded_bytes()).ok()?;
    unsafe {
        let mut pwd: libc::passwd = std::mem::zeroed();
        let mut buf = [0i8; 2048];
        let mut result: *mut libc::passwd = std::ptr::null_mut();
        let ret = libc::getpwnam_r(
            c_name.as_ptr(),
            &mut pwd,
            buf.as_mut_ptr(),
            buf.len(),
            &mut result,
        );
        if ret == 0 && !result.is_null() {
            Some((*result).pw_gid)
        } else {
            None
        }
    }
}

fn get_gid(name: &OsStr) -> Option<u32> {
    if let Some(s) = name.to_str() {
        if let Ok(gid) = s.parse::<u32>() {
            return Some(gid);
        }
    }
    let c_name = CString::new(name.as_encoded_bytes()).ok()?;
    unsafe {
        let mut grp: libc::group = std::mem::zeroed();
        let mut buf = [0i8; 2048];
        let mut result: *mut libc::group = std::ptr::null_mut();
        let ret = libc::getgrnam_r(
            c_name.as_ptr(),
            &mut grp,
            buf.as_mut_ptr(),
            buf.len(),
            &mut result,
        );
        if ret == 0 && !result.is_null() {
            Some((*result).gr_gid)
        } else {
            None
        }
    }
}

fn get_uid_from_id(uid: u32) -> Option<String> {
    unsafe {
        let mut pwd: libc::passwd = std::mem::zeroed();
        let mut buf = [0i8; 2048];
        let mut result: *mut libc::passwd = std::ptr::null_mut();
        let ret = libc::getpwuid_r(uid, &mut pwd, buf.as_mut_ptr(), buf.len(), &mut result);
        if ret == 0 && !result.is_null() {
            Some(
                std::ffi::CStr::from_ptr((*result).pw_name)
                    .to_string_lossy()
                    .into_owned(),
            )
        } else {
            None
        }
    }
}

fn get_gid_from_id(gid: u32) -> Option<String> {
    unsafe {
        let mut grp: libc::group = std::mem::zeroed();
        let mut buf = [0i8; 2048];
        let mut result: *mut libc::group = std::ptr::null_mut();
        let ret = libc::getgrgid_r(gid, &mut grp, buf.as_mut_ptr(), buf.len(), &mut result);
        if ret == 0 && !result.is_null() {
            Some(
                std::ffi::CStr::from_ptr((*result).gr_name)
                    .to_string_lossy()
                    .into_owned(),
            )
        } else {
            None
        }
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
    eprintln!("chown: {}", message);
    eprintln!("Try 'chown --help' for more information.");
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

            let mut unknown_as_spec = false;

            for c in s.chars().skip(1) {
                match c {
                    'R' => opts.recursive = true,
                    'c' => opts.changes = true,
                    'f' => opts.quiet = true,
                    'v' => opts.verbose = true,
                    'h' => opts.no_dereference = true,
                    'H' | 'L' | 'P' => {}
                    _ => {
                        unknown_as_spec = true;
                        break;
                    }
                }
            }

            if unknown_as_spec {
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

    let spec: Option<OsString>;
    let files: Vec<OsString>;

    if opts.reference.is_some() {
        spec = None;
        files = operands;
    } else {
        let mut it = operands.into_iter();
        spec = it.next();
        files = it.collect();
    }

    if files.is_empty() {
        if let Some(s) = &spec {
            usage_error(&format!("missing operand after '{}'", s.to_string_lossy()));
        } else {
            usage_error("missing operand");
        }
        return ExitCode::from(1);
    }

    let mut target_uid: Option<u32> = None;
    let mut target_gid: Option<u32> = None;

    if let Some(ref reference) = opts.reference {
        match fs::metadata(reference) {
            Ok(m) => {
                target_uid = Some(m.uid());
                target_gid = Some(m.gid());
            }
            Err(e) => {
                eprintln!(
                    "chown: failed to get attributes of '{}': {}",
                    Path::new(reference).display(),
                    gnu_io_error(&e)
                );
                return ExitCode::from(1);
            }
        }
    } else if let Some(ref spec_os) = spec {
        let spec_str = spec_os.to_string_lossy();
        let colon = spec_str.find(':');
        let dot = spec_str.find('.');
        let separator = colon.or(dot);

        if dot.is_some() && colon.is_none() {
            eprintln!("chown: warning: '.' should be ':': '{}'", spec_str);
        }

        if let Some(pos) = separator {
            let owner = &spec_str[..pos];
            let group = &spec_str[pos + 1..];

            if !owner.is_empty() {
                match get_uid(OsStr::new(owner)) {
                    Some(uid) => target_uid = Some(uid),
                    None => {
                        eprintln!("chown: invalid user: '{}'", spec_str);
                        return ExitCode::from(1);
                    }
                }
            }

            if !group.is_empty() {
                match get_gid(OsStr::new(group)) {
                    Some(gid) => target_gid = Some(gid),
                    None => {
                        eprintln!("chown: invalid group: '{}'", spec_str);
                        return ExitCode::from(1);
                    }
                }
            } else if target_uid.is_some() {
                // `user:` implies the user's login group, not the caller's.
                target_gid = get_user_gid(OsStr::new(owner));
            }
        } else {
            match get_uid(spec_os) {
                Some(uid) => target_uid = Some(uid),
                None => {
                    eprintln!("chown: invalid user: '{}'", spec_str);
                    return ExitCode::from(1);
                }
            }
        }
    }

    // A bare ':' is a valid no-op specification in GNU chown.
    if target_uid.is_none()
        && target_gid.is_none()
        && opts.reference.is_none()
        && spec.as_deref() != Some(OsStr::new(":"))
    {
        eprintln!(
            "chown: missing operand after '{}'",
            spec.as_ref()
                .map(|s| s.to_string_lossy())
                .unwrap_or_default()
        );
        return ExitCode::from(1);
    }

    let mut rc = 0;

    for file in &files {
        let path = Path::new(file);
        let r = chown_path(path, &opts, target_uid, target_gid);

        if r != 0 {
            rc = r;
        }
    }

    ExitCode::from(rc as u8)
}

fn chown_path(
    path: &Path,
    opts: &Options,
    target_uid: Option<u32>,
    target_gid: Option<u32>,
) -> i32 {
    if opts.recursive && opts.preserve_root && path.as_os_str() == "/" {
        if !opts.quiet {
            eprintln!("chown: it is dangerous to operate recursively on '/'");
            eprintln!("chown: use --no-preserve-root to override");
        }
        return 1;
    }

    let mut rc = chown_one(path, opts, target_uid, target_gid);

    if opts.recursive {
        let sym = match fs::symlink_metadata(path) {
            Ok(m) => m,
            Err(_) => return rc,
        };

        if sym.is_dir() {
            match fs::read_dir(path) {
                Ok(entries) => {
                    for entry in entries.flatten() {
                        let r = chown_path(&entry.path(), opts, target_uid, target_gid);
                        if r != 0 {
                            rc = r;
                        }
                    }
                }
                Err(e) => {
                    if !opts.quiet {
                        eprintln!(
                            "chown: reading directory '{}': {}",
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

fn chown_one(path: &Path, opts: &Options, target_uid: Option<u32>, target_gid: Option<u32>) -> i32 {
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
                    "chown: cannot access '{}': {}",
                    path.display(),
                    gnu_io_error(&e)
                );
            }
            return 1;
        }
    };

    let old_uid = meta.uid();
    let old_gid = meta.gid();
    let new_uid = target_uid.unwrap_or(old_uid);
    let new_gid = target_gid.unwrap_or(old_gid);

    if new_uid != old_uid || new_gid != old_gid {
        let c_path = CString::new(path.as_os_str().as_bytes())
            .map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidInput, "invalid path"))
            .ok();

        let res = if let Some(c) = c_path {
            unsafe {
                if opts.no_dereference && meta.file_type().is_symlink() {
                    libc::lchown(c.as_ptr(), new_uid, new_gid)
                } else {
                    libc::chown(c.as_ptr(), new_uid, new_gid)
                }
            }
        } else {
            -1
        };

        if res == 0 {
            if opts.verbose || opts.changes {
                let old_user = get_uid_from_id(old_uid).unwrap_or_else(|| old_uid.to_string());
                let old_group = get_gid_from_id(old_gid).unwrap_or_else(|| old_gid.to_string());
                let new_user = get_uid_from_id(new_uid).unwrap_or_else(|| new_uid.to_string());
                let new_group = get_gid_from_id(new_gid).unwrap_or_else(|| new_gid.to_string());

                println!(
                    "changed ownership of '{}' from {}:{} to {}:{}",
                    path.display(),
                    old_user,
                    old_group,
                    new_user,
                    new_group
                );
            }
        } else {
            if !opts.quiet {
                eprintln!(
                    "chown: changing ownership of '{}': {}",
                    path.display(),
                    gnu_io_error(&std::io::Error::last_os_error())
                );
            }
            return 1;
        }
    } else if opts.verbose {
        let user = get_uid_from_id(old_uid).unwrap_or_else(|| old_uid.to_string());
        let group = get_gid_from_id(old_gid).unwrap_or_else(|| old_gid.to_string());
        match (target_uid, target_gid) {
            (Some(_), Some(_)) => println!(
                "ownership of '{}' retained as {}:{}",
                path.display(),
                user,
                group
            ),
            (Some(_), None) => println!("ownership of '{}' retained as {}", path.display(), user),
            (None, Some(_)) => println!("group of '{}' retained as {}", path.display(), group),
            (None, None) => println!("ownership of '{}' retained", path.display()),
        }
    }

    0
}
