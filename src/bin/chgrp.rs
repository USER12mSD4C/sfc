use std::env;
use std::ffi::CString;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn get_gid(name: &str) -> Option<u32> {
    if let Ok(gid) = name.parse::<u32>() {
        return Some(gid);
    }
    let c_name = CString::new(name).ok()?;
    unsafe {
        let grp = libc::getgrnam(c_name.as_ptr());
        if !grp.is_null() {
            Some((*grp).gr_gid)
        } else {
            None
        }
    }
}

fn chgrp_one(path: &Path, gid: u32, no_dereference: bool) -> std::io::Result<()> {
    let c_path = CString::new(path.as_os_str().as_bytes())
        .map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidInput, "invalid path"))?;
    let res = unsafe {
        if no_dereference {
            libc::lchown(c_path.as_ptr(), u32::MAX, gid)
        } else {
            libc::chown(c_path.as_ptr(), u32::MAX, gid)
        }
    };
    if res < 0 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(())
    }
}

fn chgrp_path(
    path: &Path,
    gid: u32,
    recursive: bool,
    no_dereference: bool,
    quiet: bool,
) -> bool {
    let mut ok = true;
    if let Err(e) = chgrp_one(path, gid, no_dereference) {
        if !quiet {
            eprintln!("chgrp: cannot access '{}': {}", path.display(), e);
        }
        ok = false;
    }
    if recursive {
        if let Ok(meta) = fs::symlink_metadata(path) {
            if meta.is_dir() {
                if let Ok(entries) = fs::read_dir(path) {
                    for entry in entries.flatten() {
                        if !chgrp_path(
                            &entry.path(),
                            gid,
                            recursive,
                            no_dereference,
                            quiet,
                        ) {
                            ok = false;
                        }
                    }
                }
            }
        }
    }
    ok
}

fn main() -> ExitCode {
    let mut recursive = false;
    let mut quiet = false;
    let mut no_dereference = false;
    let mut reference: Option<PathBuf> = None;
    let mut operands: Vec<PathBuf> = Vec::new();
    let mut end_of_opts = false;
    let args: Vec<_> = env::args_os().skip(1).collect();
    let mut i = 0;

    while i < args.len() {
        let arg = args[i].clone();
        i += 1;
        let s = arg.to_string_lossy();
        if !end_of_opts && s.starts_with('-') && s.len() > 1 {
            match s.as_ref() {
                "--" => end_of_opts = true,
                "--help" => {
                    println!("Usage: chgrp [OPTION]... GROUP FILE...");
                    return ExitCode::from(0);
                }
                "--version" => {
                    println!("chgrp (sfc coreutils) 1.6.0");
                    return ExitCode::from(0);
                }
                "--recursive" => recursive = true,
                "--silent" | "--quiet" => quiet = true,
                "--no-dereference" => no_dereference = true,
                "--reference" => {
                    if i >= args.len() {
                        eprintln!("chgrp: option '--reference' requires an argument");
                        return ExitCode::from(1);
                    }
                    reference = Some(PathBuf::from(&args[i]));
                    i += 1;
                }
                _ if s.starts_with("--reference=") => {
                    reference = Some(PathBuf::from(&s["--reference=".len()..]));
                }
                _ => {
                    for c in s.chars().skip(1) {
                        match c {
                            'R' => recursive = true,
                            'f' => quiet = true,
                            'h' => no_dereference = true,
                            _ => {
                                eprintln!("chgrp: invalid option -- '{}'", c);
                                return ExitCode::from(1);
                            }
                        }
                    }
                }
            }
        } else {
            operands.push(PathBuf::from(arg));
        }
    }

    let gid = if let Some(ref r) = reference {
        match fs::metadata(r) {
            Ok(m) => m.gid(),
            Err(e) => {
                eprintln!("chgrp: cannot access '{}': {}", r.display(), e);
                return ExitCode::from(1);
            }
        }
    } else {
        if operands.is_empty() {
            eprintln!("chgrp: missing group operand");
            return ExitCode::from(1);
        }
        let group = operands.remove(0);
        let group_str = group.to_string_lossy();
        match get_gid(&group_str) {
            Some(g) => g,
            None => {
                eprintln!("chgrp: invalid group: '{}'", group_str);
                return ExitCode::from(1);
            }
        }
    };

    if operands.is_empty() {
        eprintln!("chgrp: missing file operand");
        return ExitCode::from(1);
    }

    let mut had_error = false;
    for path in &operands {
        if !chgrp_path(path, gid, recursive, no_dereference, quiet) {
            had_error = true;
        }
    }

    if had_error {
        ExitCode::from(1)
    } else {
        ExitCode::from(0)
    }
}
