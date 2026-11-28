use std::env;
use std::ffi::{CString, OsString};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::process::ExitCode;

const VERSION: &str = "chroot (sfc coreutils) 1.6.0";
const HELP: &str = "Usage: chroot [OPTION] NEWROOT [COMMAND [ARG]...]\n\
       or:  chroot OPTION\n\
Run COMMAND with root directory set to NEWROOT.\n\
\n\
      --groups=G_LIST        specify supplementary groups as g1,g2,..,gN\n\
      --userspec=USER:GROUP  specify user and group (ID or name) to use\n\
      --skip-chdir           do not change working directory to '/'\n\
      --help                 display this help and exit\n\
      --version              output version information and exit\n\
\n\
If no command is given, run the sfsh shell interactively.";

fn main() -> ExitCode {
    let args: Vec<OsString> = env::args_os().skip(1).collect();
    let mut new_root: Option<OsString> = None;
    let mut command: Vec<OsString> = Vec::new();
    let mut userspec: Option<String> = None;
    let mut groups: Option<String> = None;
    let mut skip_chdir = false;
    let mut end_of_opts = false;
    let mut i = 0;

    while i < args.len() {
        let arg = &args[i];
        let bytes = arg.as_bytes();

        if !end_of_opts && new_root.is_none() && bytes.len() > 1 && bytes[0] == b'-' {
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

            if s == "--skip-chdir" {
                skip_chdir = true;
                i += 1;
                continue;
            }

            if s == "--userspec" {
                i += 1;
                if i >= args.len() {
                    eprintln!("chroot: option '--userspec' requires an argument");
                    return ExitCode::from(125);
                }
                userspec = Some(args[i].to_string_lossy().into_owned());
                i += 1;
                continue;
            }

            if let Some(spec) = s.strip_prefix("--userspec=") {
                userspec = Some(spec.to_string());
                i += 1;
                continue;
            }

            if s == "--groups" {
                i += 1;
                if i >= args.len() {
                    eprintln!("chroot: option '--groups' requires an argument");
                    return ExitCode::from(125);
                }
                groups = Some(args[i].to_string_lossy().into_owned());
                i += 1;
                continue;
            }

            if let Some(grp) = s.strip_prefix("--groups=") {
                groups = Some(grp.to_string());
                i += 1;
                continue;
            }

            if s.starts_with("--") {
                eprintln!("chroot: unrecognized option '{}'", s);
                return ExitCode::from(125);
            }

            eprintln!("chroot: unrecognized option '{}'", s);
            return ExitCode::from(125);
        }

        if new_root.is_none() {
            new_root = Some(arg.clone());
        } else {
            command.push(arg.clone());
        }
        i += 1;
    }

    let new_root = match new_root {
        Some(r) => r,
        None => {
            eprintln!("chroot: missing operand");
            eprintln!("Try 'chroot --help' for more information.");
            return ExitCode::from(125);
        }
    };

    let target_uid: u32;
    let target_gid: u32;

    if let Some(spec) = userspec {
        let parts: Vec<&str> = spec.split(':').collect();
        let user_str = parts[0];
        let group_str = parts.get(1).copied().unwrap_or("");

        target_uid = if user_str.is_empty() {
            unsafe { libc::getuid() }
        } else if let Ok(uid) = user_str.parse::<u32>() {
            uid
        } else {
            let c_name = CString::new(user_str).unwrap();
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
                    (*result).pw_uid
                } else {
                    eprintln!("chroot: invalid user: '{}'", user_str);
                    return ExitCode::from(125);
                }
            }
        };

        target_gid = if group_str.is_empty() {
            unsafe { libc::getgid() }
        } else if let Ok(gid) = group_str.parse::<u32>() {
            gid
        } else {
            let c_name = CString::new(group_str).unwrap();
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
                    (*result).gr_gid
                } else {
                    eprintln!("chroot: invalid group: '{}'", group_str);
                    return ExitCode::from(125);
                }
            }
        };
    } else {
        target_uid = unsafe { libc::getuid() };
        target_gid = unsafe { libc::getgid() };
    }

    let mut supplementary_groups: Vec<u32> = Vec::new();
    if let Some(grp_list) = groups {
        for g in grp_list.split(',') {
            let g = g.trim();
            if g.is_empty() {
                continue;
            }
            if let Ok(gid) = g.parse::<u32>() {
                supplementary_groups.push(gid);
            } else {
                let c_name = CString::new(g).unwrap();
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
                        supplementary_groups.push((*result).gr_gid);
                    } else {
                        eprintln!("chroot: invalid group: '{}'", g);
                        return ExitCode::from(125);
                    }
                }
            }
        }
    }

    let c_root = CString::new(new_root.as_bytes()).unwrap();

    if unsafe { libc::chroot(c_root.as_ptr()) } < 0 {
        eprintln!(
            "chroot: cannot change root directory to '{}': {}",
            Path::new(&new_root).display(),
            std::io::Error::last_os_error()
        );
        return ExitCode::from(125);
    }

    if !skip_chdir {
        if let Err(e) = env::set_current_dir("/") {
            eprintln!("chroot: cannot change directory to '/': {}", e);
            return ExitCode::from(125);
        }
    }

    if !supplementary_groups.is_empty() {
        let res =
            unsafe { libc::setgroups(supplementary_groups.len(), supplementary_groups.as_ptr()) };
        if res < 0 {
            eprintln!(
                "chroot: cannot set supplementary groups: {}",
                std::io::Error::last_os_error()
            );
            return ExitCode::from(125);
        }
    }

    if unsafe { libc::setgid(target_gid) } < 0 {
        eprintln!(
            "chroot: cannot set group to {}: {}",
            target_gid,
            std::io::Error::last_os_error()
        );
        return ExitCode::from(125);
    }

    if unsafe { libc::setuid(target_uid) } < 0 {
        eprintln!(
            "chroot: cannot set user to {}: {}",
            target_uid,
            std::io::Error::last_os_error()
        );
        return ExitCode::from(125);
    }

    let cmd = if command.is_empty() {
        let sfsh = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|dir| dir.join("sfsh").into_os_string()))
            .unwrap_or_else(|| OsString::from("sfsh"));
        vec![sfsh, OsString::from("-i")]
    } else {
        command
    };

    let err = std::process::Command::new(&cmd[0]).args(&cmd[1..]).exec();

    eprintln!(
        "chroot: failed to run command '{}': {}",
        Path::new(&cmd[0]).display(),
        err
    );

    if err.kind() == std::io::ErrorKind::NotFound {
        ExitCode::from(127)
    } else {
        ExitCode::from(126)
    }
}

use std::os::unix::process::CommandExt;
