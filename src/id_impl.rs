use std::env;
use std::ffi::{CStr, CString};
use std::path::Path;

const VERSION: &str = "id (sfc coreutils) 1.6.0\n";
const HELP: &str = "Usage: id [OPTION]... [USER]\nPrint user and group information for the specified USER,\nor (when USER omitted) for the current user.\n\n  -a             ignore, for compatibility with other versions\n  -Z, --context  print only the security context of the process\n  -g, --group    print only the effective group ID\n  -G, --groups   print all group IDs\n  -n, --name     print a name instead of a number, for -ugG\n  -r, --real     print the real ID instead of the effective ID, with -ugG\n  -u, --user     print only the effective user ID\n  -z, --zero     delimit entries with NUL characters, not whitespace\n      --help     display this help and exit\n      --version  output version information and exit\n";

unsafe fn ptr_to_string(p: *const libc::c_char, fallback: u32) -> String {
    if p.is_null() {
        fallback.to_string()
    } else {
        CStr::from_ptr(p).to_string_lossy().into_owned()
    }
}

fn user_name(uid: u32) -> String {
    unsafe {
        let pwd = libc::getpwuid(uid);
        if pwd.is_null() {
            uid.to_string()
        } else {
            ptr_to_string((*pwd).pw_name, uid)
        }
    }
}

fn group_name(gid: u32) -> String {
    unsafe {
        let grp = libc::getgrgid(gid);
        if grp.is_null() {
            gid.to_string()
        } else {
            ptr_to_string((*grp).gr_name, gid)
        }
    }
}

fn lookup_user(name: &str) -> Option<(u32, u32)> {
    let cname = CString::new(name).ok()?;
    unsafe {
        let pwd = libc::getpwnam(cname.as_ptr());
        if pwd.is_null() {
            None
        } else {
            Some(((*pwd).pw_uid, (*pwd).pw_gid))
        }
    }
}

fn all_groups(_uid: u32, gid: u32, user: &str) -> Vec<u32> {
    let cname = CString::new(user).unwrap_or_default();
    unsafe {
        let mut ngroups: libc::c_int = 64;
        let mut groups = vec![0u32; ngroups as usize];
        let rc = libc::getgrouplist(
            cname.as_ptr(),
            gid,
            groups.as_mut_ptr() as *mut libc::gid_t,
            &mut ngroups,
        );
        if rc < 0 && ngroups > 0 {
            groups.resize(ngroups as usize, 0);
            let rc = libc::getgrouplist(
                cname.as_ptr(),
                gid,
                groups.as_mut_ptr() as *mut libc::gid_t,
                &mut ngroups,
            );
            if rc < 0 {
                ngroups = 1;
            }
        }
        groups.truncate(ngroups.max(0) as usize);
        if groups.is_empty() {
            groups.push(gid);
        }
        if !groups.contains(&gid) {
            groups.insert(0, gid);
        }
        // GNU id lists the primary gid first, then supplementary gids in
        // ascending numeric order.
        let primary = groups.remove(0);
        groups.sort_unstable();
        groups.dedup();
        groups.insert(0, primary);
        groups
    }
}

fn main() {
    let args: Vec<_> = env::args_os().collect();
    let arg0 = args
        .first()
        .map(|s| {
            Path::new(s)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
        })
        .unwrap_or("");

    if arg0 == "whoami" {
        println!("{}", user_name(unsafe { libc::getuid() }));
        return;
    }

    let mut only_uid = false;
    let mut only_gid = false;
    let mut only_groups = false;
    let mut use_name = false;
    let mut use_real = false;
    let mut zero = false;
    let mut user_arg: Option<String> = None;
    let mut end_opts = false;

    for arg in args.iter().skip(1) {
        let s = arg.to_string_lossy();
        if !end_opts && s == "--" {
            end_opts = true;
            continue;
        }
        if !end_opts && (s == "--help" || s == "--version") {
            print!("{}", if s == "--help" { HELP } else { VERSION });
            return;
        }
        if !end_opts && s.starts_with("--") {
            match s.as_ref() {
                "--user" => only_uid = true,
                "--group" => only_gid = true,
                "--groups" => only_groups = true,
                "--name" => use_name = true,
                "--real" => use_real = true,
                "--zero" => zero = true,
                "--context" => {
                    // SELinux contexts are not supported by sfc.
                    eprintln!("id: --context is not supported by sfc");
                    std::process::exit(1);
                }
                _ => {
                    eprintln!("id: unrecognized option '{s}'");
                    std::process::exit(1);
                }
            }
            continue;
        }
        if !end_opts && s.starts_with('-') && s.len() > 1 {
            for c in s.chars().skip(1) {
                match c {
                    'a' => {}
                    'u' => only_uid = true,
                    'g' => only_gid = true,
                    'G' => only_groups = true,
                    'n' => use_name = true,
                    'r' => use_real = true,
                    'z' => zero = true,
                    'Z' => {
                        eprintln!("id: --context is not supported by sfc");
                        std::process::exit(1);
                    }
                    _ => {
                        eprintln!("id: invalid option -- '{c}'");
                        std::process::exit(1);
                    }
                }
            }
            continue;
        }
        if user_arg.is_some() {
            eprintln!("id: extra operand '{}'", s);
            std::process::exit(1);
        }
        user_arg = Some(s.into_owned());
    }

    let only_count = [only_uid, only_gid, only_groups]
        .iter()
        .filter(|&&x| x)
        .count();
    if only_count > 1 {
        eprintln!("id: cannot print \"only\" of more than one choice");
        std::process::exit(1);
    }
    if use_name && !only_uid && !only_gid && !only_groups {
        eprintln!("id: options '-n' requires '-u', '-g', or '-G'");
        std::process::exit(1);
    }
    if use_real && !only_uid && !only_gid && !only_groups {
        eprintln!("id: options '-r' requires '-u', '-g', or '-G'");
        std::process::exit(1);
    }

    let (uid, gid, name) = if let Some(ref user) = user_arg {
        match lookup_user(user) {
            Some((u, g)) => (u, g, user.clone()),
            None => {
                eprintln!("id: '{user}': no such user");
                std::process::exit(1);
            }
        }
    } else {
        let u = if use_real {
            unsafe { libc::getuid() }
        } else {
            unsafe { libc::geteuid() }
        };
        let g = if use_real {
            unsafe { libc::getgid() }
        } else {
            unsafe { libc::getegid() }
        };
        (u, g, user_name(u))
    };

    let groups = all_groups(uid, gid, &name);

    if only_uid {
        if use_name {
            println!("{}", user_name(uid));
        } else {
            println!("{uid}");
        }
    } else if only_gid {
        if use_name {
            println!("{}", group_name(gid));
        } else {
            println!("{gid}");
        }
    } else if only_groups {
        let items: Vec<String> = groups
            .iter()
            .map(|&g| {
                if use_name {
                    group_name(g)
                } else {
                    g.to_string()
                }
            })
            .collect();
        if zero {
            for item in &items {
                print!("{item}\0");
            }
        } else {
            println!("{}", items.join(" "));
        }
    } else {
        let group_list: Vec<String> = groups
            .iter()
            .map(|&g| format!("{}({})", g, group_name(g)))
            .collect();
        if zero {
            print!(
                "uid={}({}) gid={}({}) groups={}\0",
                uid,
                user_name(uid),
                gid,
                group_name(gid),
                group_list.join(",")
            );
        } else {
            println!(
                "uid={}({}) gid={}({}) groups={}",
                uid,
                user_name(uid),
                gid,
                group_name(gid),
                group_list.join(",")
            );
        }
    }
}
