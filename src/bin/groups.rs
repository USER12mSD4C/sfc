use std::env;
use std::ffi::{CStr, CString};

const VERSION: &str = "groups (sfc coreutils) 1.6.0";
const HELP: &str = "Usage: groups [OPTION]... [USERNAME]...\n\
Print group memberships for each USERNAME or, if no USERNAME is specified, for\n\
the current process (which may differ if the groups database has changed).\n\
\n\
      --help     display this help and exit\n\
      --version  output version information and exit\n";

fn get_group_name(gid: libc::gid_t) -> String {
    unsafe {
        let grp = libc::getgrgid(gid);
        if !grp.is_null() {
            CStr::from_ptr((*grp).gr_name)
                .to_string_lossy()
                .into_owned()
        } else {
            gid.to_string()
        }
    }
}

fn current_groups() -> Vec<String> {
    unsafe {
        let egid = libc::getegid();
        let mut gids = [0 as libc::gid_t; 1024];
        let num = libc::getgroups(gids.len() as libc::c_int, gids.as_mut_ptr());
        if num < 0 {
            return vec![get_group_name(egid)];
        }
        let mut names = vec![get_group_name(egid)];
        for &gid in &gids[..num as usize] {
            if gid != egid {
                names.push(get_group_name(gid));
            }
        }
        names
    }
}

fn user_groups(user: &str) -> Option<Vec<String>> {
    let c_user = CString::new(user).ok()?;
    unsafe {
        let pwd = libc::getpwnam(c_user.as_ptr());
        if pwd.is_null() {
            return None;
        }
        let gid = (*pwd).pw_gid;
        let mut count: libc::c_int = 64;
        loop {
            let mut gids = vec![0 as libc::gid_t; count as usize];
            let result = libc::getgrouplist(
                c_user.as_ptr(),
                gid,
                gids.as_mut_ptr(),
                &mut count,
            );
            if result >= 0 {
                let mut names = vec![get_group_name(gid)];
                for &group in &gids[..result as usize] {
                    if group != gid {
                        names.push(get_group_name(group));
                    }
                }
                return Some(names);
            }
            if count as usize <= gids.len() {
                return None;
            }
        }
    }
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    for arg in &args {
        if arg == "--help" {
            print!("{HELP}");
            return;
        }
        if arg == "--version" {
            println!("{VERSION}");
            return;
        }
    }

    if args.is_empty() {
        println!("{}", current_groups().join(" "));
        return;
    }

    let mut had_error = false;
    for user in args {
        match user_groups(&user) {
            Some(groups) => println!("{} : {}", user, groups.join(" ")),
            None => {
                eprintln!("groups: '{}': no such user", user);
                had_error = true;
            }
        }
    }
    if had_error {
        std::process::exit(1);
    }
}
