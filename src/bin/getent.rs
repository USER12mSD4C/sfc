// A self-contained implementation of the getent command.
//
// All lookups are performed through the C library's name service switch
// functions; no external helpers or shells are involved.

use std::env;
use std::ffi::{CStr, CString};
use std::io::Write;
use std::mem::{size_of, zeroed};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::ptr;

use libc::{c_char, c_int, c_void, size_t, socklen_t, AF_INET, AF_INET6};

// glibc values (kept local so the file builds against older libc crate
// releases that do not export these constants).
const AI_CANONNAME: c_int = 0x2;
const NI_NAMEREQD: c_int = 8;

const VERSION: &str = "getent (sfc coreutils) 1.6.0\n";
const HELP: &str = r#"Usage: getent [OPTION...] database [key ...]
Get entries from administrative database.

  -A, --no-addrconfig        do not filter out unsupported IPv4/IPv6 addresses
                             (with ahosts*)
  -i, --no-idn               disable IDN encoding
  -s, --service=CONFIG       Service configuration to be used
  -?, --help                 Give this help list
      --usage                Give a short usage message
  -V, --version              Print program version

Mandatory or optional arguments to long options are also mandatory or optional
for any corresponding short options.

Supported databases:
ahosts ahostsv4 ahostsv6 aliases ethers group gshadow hosts initgroups
netgroup networks passwd protocols rpc services shadow

For bug reporting instructions, please see:
<https://bugs.gentoo.org/>.
"#;
const USAGE: &str = r#"Usage: getent [-Ai?V] [-s CONFIG] [--no-addrconfig] [--no-idn]
            [--service=CONFIG] [--help] [--usage] [--version]
            database [key ...]
"#;
const TRY_HELP: &str = "Try `getent --help' or `getent --usage' for more information.\n";
const BUFSIZE: usize = 32768;

// These NSS entry points are not exposed by every libc crate release, so
// declare the small subset we need directly.  The types come from libc.
#[repr(C)]
struct Netent {
    n_name: *mut c_char,
    n_aliases: *mut *mut c_char,
    n_addrtype: c_int,
    n_net: u32,
}

extern "C" {
    fn getgrnam_r(
        name: *const c_char,
        grp: *mut libc::group,
        buf: *mut c_char,
        buflen: size_t,
        result: *mut *mut libc::group,
    ) -> c_int;
    fn getgrgid_r(
        gid: libc::gid_t,
        grp: *mut libc::group,
        buf: *mut c_char,
        buflen: size_t,
        result: *mut *mut libc::group,
    ) -> c_int;

    fn getservbyname_r(
        name: *const c_char,
        proto: *const c_char,
        serv: *mut libc::servent,
        buf: *mut c_char,
        buflen: size_t,
        result: *mut *mut libc::servent,
    ) -> c_int;
    fn getservbyport_r(
        port: c_int,
        proto: *const c_char,
        serv: *mut libc::servent,
        buf: *mut c_char,
        buflen: size_t,
        result: *mut *mut libc::servent,
    ) -> c_int;
    fn getservent_r(
        serv: *mut libc::servent,
        buf: *mut c_char,
        buflen: size_t,
        result: *mut *mut libc::servent,
    ) -> c_int;

    fn getprotobyname_r(
        name: *const c_char,
        proto: *mut libc::protoent,
        buf: *mut c_char,
        buflen: size_t,
        result: *mut *mut libc::protoent,
    ) -> c_int;
    fn getprotobynumber_r(
        number: c_int,
        proto: *mut libc::protoent,
        buf: *mut c_char,
        buflen: size_t,
        result: *mut *mut libc::protoent,
    ) -> c_int;
    fn getprotoent_r(
        proto: *mut libc::protoent,
        buf: *mut c_char,
        buflen: size_t,
        result: *mut *mut libc::protoent,
    ) -> c_int;

    fn getnetbyname_r(
        name: *const c_char,
        net: *mut Netent,
        buf: *mut c_char,
        buflen: size_t,
        result: *mut *mut Netent,
        h_errnop: *mut c_int,
    ) -> c_int;
    fn getnetbyaddr_r(
        net: u32,
        ty: c_int,
        ent: *mut Netent,
        buf: *mut c_char,
        buflen: size_t,
        result: *mut *mut Netent,
        h_errnop: *mut c_int,
    ) -> c_int;
    fn getnetent_r(
        ent: *mut Netent,
        buf: *mut c_char,
        buflen: size_t,
        result: *mut *mut Netent,
        h_errnop: *mut c_int,
    ) -> c_int;
    fn setnetent(stayopen: c_int);
    fn endnetent();

    fn gethostbyname2_r(
        name: *const c_char,
        af: c_int,
        host: *mut libc::hostent,
        buf: *mut c_char,
        buflen: size_t,
        result: *mut *mut libc::hostent,
        h_errnop: *mut c_int,
    ) -> c_int;
    fn gethostbyaddr_r(
        addr: *const c_void,
        len: socklen_t,
        ty: c_int,
        host: *mut libc::hostent,
        buf: *mut c_char,
        buflen: size_t,
        result: *mut *mut libc::hostent,
        h_errnop: *mut c_int,
    ) -> c_int;

    fn setservent(stayopen: c_int);
    fn endservent();
    fn setprotoent(stayopen: c_int);
    fn endprotoent();
}

fn text(p: *const c_char) -> String {
    unsafe {
        if p.is_null() {
            String::new()
        } else {
            CStr::from_ptr(p).to_string_lossy().into_owned()
        }
    }
}

fn string_list(mut p: *mut *mut c_char) -> Vec<String> {
    let mut out = Vec::new();
    unsafe {
        if p.is_null() {
            return out;
        }
        for _ in 0..4096 {
            let item = *p;
            if item.is_null() {
                break;
            }
            out.push(text(item));
            p = p.add(1);
        }
    }
    out
}

fn with_aliases(base: String, aliases: Vec<String>) -> String {
    if aliases.is_empty() {
        base
    } else {
        format!("{} {}", base, aliases.join(" "))
    }
}

// Passwd -------------------------------------------------------------------

fn passwd_line(p: &libc::passwd) -> String {
    format!(
        "{}:{}:{}:{}:{}:{}:{}",
        text(p.pw_name),
        text(p.pw_passwd),
        p.pw_uid,
        p.pw_gid,
        text(p.pw_gecos),
        text(p.pw_dir),
        text(p.pw_shell)
    )
}

fn passwd_lookup(key: &str) -> Option<String> {
    let mut buf = vec![0 as c_char; BUFSIZE];
    unsafe {
        let mut entry: libc::passwd = zeroed();
        let mut result: *mut libc::passwd = ptr::null_mut();
        let rc = if let Ok(uid) = key.parse::<u32>() {
            libc::getpwuid_r(
                uid,
                &mut entry,
                buf.as_mut_ptr(),
                buf.len(),
                &mut result,
            )
        } else {
            let name = CString::new(key).ok()?;
            libc::getpwnam_r(
                name.as_ptr(),
                &mut entry,
                buf.as_mut_ptr(),
                buf.len(),
                &mut result,
            )
        };
        if rc != 0 || result.is_null() {
            return None;
        }
        Some(passwd_line(&entry))
    }
}

fn passwd_all() -> Vec<String> {
    let mut out = Vec::new();
    let mut buf = vec![0 as c_char; BUFSIZE];
    unsafe {
        libc::setpwent();
        loop {
            let mut entry: libc::passwd = zeroed();
            let mut result: *mut libc::passwd = ptr::null_mut();
            let rc = libc::getpwent_r(
                &mut entry,
                buf.as_mut_ptr(),
                buf.len(),
                &mut result,
            );
            if rc != 0 || result.is_null() {
                break;
            }
            out.push(passwd_line(&entry));
            if out.len() >= 100_000 {
                break;
            }
        }
        libc::endpwent();
    }
    out
}

// Group --------------------------------------------------------------------

fn group_line(g: &libc::group) -> String {
    format!(
        "{}:{}:{}:{}",
        text(g.gr_name),
        text(g.gr_passwd),
        g.gr_gid,
        string_list(g.gr_mem).join(",")
    )
}

fn group_lookup(key: &str) -> Option<String> {
    let mut buf = vec![0 as c_char; BUFSIZE];
    unsafe {
        let mut entry: libc::group = zeroed();
        let mut result: *mut libc::group = ptr::null_mut();
        let rc = if let Ok(gid) = key.parse::<u32>() {
            getgrgid_r(gid, &mut entry, buf.as_mut_ptr(), buf.len(), &mut result)
        } else {
            let name = CString::new(key).ok()?;
            getgrnam_r(
                name.as_ptr(),
                &mut entry,
                buf.as_mut_ptr(),
                buf.len(),
                &mut result,
            )
        };
        if rc != 0 || result.is_null() {
            return None;
        }
        Some(group_line(&entry))
    }
}

fn group_all() -> Vec<String> {
    let mut out = Vec::new();
    let mut buf = vec![0 as c_char; BUFSIZE];
    unsafe {
        libc::setgrent();
        loop {
            let mut entry: libc::group = zeroed();
            let mut result: *mut libc::group = ptr::null_mut();
            let rc = libc::getgrent_r(
                &mut entry,
                buf.as_mut_ptr(),
                buf.len(),
                &mut result,
            );
            if rc != 0 || result.is_null() {
                break;
            }
            out.push(group_line(&entry));
            if out.len() >= 100_000 {
                break;
            }
        }
        libc::endgrent();
    }
    out
}

// Hosts --------------------------------------------------------------------

fn hostent_addresses(h: &libc::hostent) -> Vec<IpAddr> {
    let mut out = Vec::new();
    unsafe {
        if h.h_addr_list.is_null() {
            return out;
        }
        let len = h.h_length.max(0) as usize;
        let mut p = h.h_addr_list;
        for _ in 0..4096 {
            let raw = *p;
            if raw.is_null() {
                break;
            }
            let bytes = std::slice::from_raw_parts(raw as *const u8, len);
            match h.h_addrtype {
                t if t == AF_INET && bytes.len() >= 4 => {
                    let mut a = [0u8; 4];
                    a.copy_from_slice(&bytes[..4]);
                    out.push(IpAddr::V4(Ipv4Addr::from(a)));
                }
                t if t == AF_INET6 && bytes.len() >= 16 => {
                    let mut a = [0u8; 16];
                    a.copy_from_slice(&bytes[..16]);
                    out.push(IpAddr::V6(Ipv6Addr::from(a)));
                }
                _ => {}
            }
            p = p.add(1);
        }
    }
    out
}

fn reverse_lookup(ip: IpAddr) -> (String, Vec<String>) {
    unsafe {
        let mut buf = vec![0 as c_char; BUFSIZE];
        let mut host: libc::hostent = zeroed();
        let mut result: *mut libc::hostent = ptr::null_mut();
        let mut h_errno: c_int = 0;
        let (af, bytes): (c_int, Vec<u8>) = match ip {
            IpAddr::V4(a) => (AF_INET, a.octets().to_vec()),
            IpAddr::V6(a) => (AF_INET6, a.octets().to_vec()),
        };
        let rc = gethostbyaddr_r(
            bytes.as_ptr() as *const c_void,
            bytes.len() as socklen_t,
            af,
            &mut host,
            buf.as_mut_ptr(),
            buf.len(),
            &mut result,
            &mut h_errno,
        );
        if rc == 0 && !result.is_null() && !host.h_name.is_null() {
            return (text(host.h_name), string_list(host.h_aliases));
        }

        // Fall back to getnameinfo when the NSS hostent lookup cannot supply
        // a name (for example with some DNS-only configurations).
        let mut namebuf = [0 as c_char; 1024];
        let mut sa_in: libc::sockaddr_in = zeroed();
        let mut sa_in6: libc::sockaddr_in6 = zeroed();
        let (sa, salen): (*const libc::sockaddr, socklen_t) = match ip {
            IpAddr::V4(a) => {
                sa_in.sin_family = AF_INET as u16;
                sa_in.sin_addr.s_addr = u32::from(a).to_be();
                (
                    &sa_in as *const libc::sockaddr_in as *const libc::sockaddr,
                    size_of::<libc::sockaddr_in>() as socklen_t,
                )
            }
            IpAddr::V6(a) => {
                sa_in6.sin6_family = AF_INET6 as u16;
                sa_in6.sin6_addr.s6_addr = a.octets();
                (
                    &sa_in6 as *const libc::sockaddr_in6 as *const libc::sockaddr,
                    size_of::<libc::sockaddr_in6>() as socklen_t,
                )
            }
        };
        let rc = libc::getnameinfo(
            sa,
            salen,
            namebuf.as_mut_ptr(),
            namebuf.len() as socklen_t,
            ptr::null_mut(),
            0,
            NI_NAMEREQD,
        );
        if rc == 0 {
            return (text(namebuf.as_ptr()), Vec::new());
        }
        (ip.to_string(), Vec::new())
    }
}

fn hosts_lookup(key: &str) -> Vec<String> {
    if let Ok(ip) = key.parse::<IpAddr>() {
        let (name, aliases) = reverse_lookup(ip);
        let mut names = vec![name];
        names.extend(aliases);
        return vec![format!("{:<15} {}", ip, names.join(" "))];
    }

    let name = match CString::new(key) {
        Ok(n) => n,
        Err(_) => return Vec::new(),
    };
    // GNU getent reports the first address family for which a host entry is
    // available, preferring IPv6.
    for af in [AF_INET6, AF_INET] {
        unsafe {
            let mut buf = vec![0 as c_char; BUFSIZE];
            let mut host: libc::hostent = zeroed();
            let mut result: *mut libc::hostent = ptr::null_mut();
            let mut h_errno: c_int = 0;
            let rc = gethostbyname2_r(
                name.as_ptr(),
                af,
                &mut host,
                buf.as_mut_ptr(),
                buf.len(),
                &mut result,
                &mut h_errno,
            );
            if rc != 0 || result.is_null() {
                continue;
            }
            let mut names = vec![text(host.h_name)];
            names.extend(string_list(host.h_aliases));
            let joined = names.join(" ");
            return hostent_addresses(&host)
                .into_iter()
                .map(|ip| format!("{:<15} {}", ip, joined))
                .collect();
        }
    }
    Vec::new()
}

fn socktype_name(ty: c_int) -> &'static str {
    if ty == libc::SOCK_STREAM {
        "STREAM"
    } else if ty == libc::SOCK_DGRAM {
        "DGRAM"
    } else if ty == libc::SOCK_RAW {
        "RAW"
    } else {
        ""
    }
}

fn ahosts_lookup(key: &str, family: c_int) -> Vec<String> {
    let node = match CString::new(key) {
        Ok(n) => n,
        Err(_) => return Vec::new(),
    };
    unsafe {
        let mut hints: libc::addrinfo = zeroed();
        hints.ai_family = family;
        hints.ai_socktype = 0;
        hints.ai_protocol = 0;
        hints.ai_flags = AI_CANONNAME;
        let mut res: *mut libc::addrinfo = ptr::null_mut();
        if libc::getaddrinfo(node.as_ptr(), ptr::null(), &hints, &mut res) != 0 || res.is_null() {
            return Vec::new();
        }
        let mut out = Vec::new();
        let mut cur = res;
        for _ in 0..4096 {
            let ai = &*cur;
            let ip = if ai.ai_family == AF_INET && !ai.ai_addr.is_null() {
                let sa = &*(ai.ai_addr as *const libc::sockaddr_in);
                Some(IpAddr::V4(Ipv4Addr::from(sa.sin_addr.s_addr.to_be())))
            } else if ai.ai_family == AF_INET6 && !ai.ai_addr.is_null() {
                let sa = &*(ai.ai_addr as *const libc::sockaddr_in6);
                Some(IpAddr::V6(Ipv6Addr::from(sa.sin6_addr.s6_addr)))
            } else {
                None
            };
            if let Some(ip) = ip {
                let canonical = if ai.ai_canonname.is_null() {
                    String::new()
                } else {
                    text(ai.ai_canonname)
                };
                out.push(format!(
                    "{:<15} {:<6} {}",
                    ip,
                    socktype_name(ai.ai_socktype),
                    canonical
                ));
            }
            if ai.ai_next.is_null() {
                break;
            }
            cur = ai.ai_next;
        }
        libc::freeaddrinfo(res);
        out
    }
}

// Services -----------------------------------------------------------------

fn service_line(s: &libc::servent) -> String {
    let port = u16::from_be(s.s_port as u16);
    let base = format!(
        "{:<22}{}/{}",
        text(s.s_name),
        port,
        text(s.s_proto)
    );
    with_aliases(base, string_list(s.s_aliases))
}

fn service_lookup(key: &str) -> Option<String> {
    let (name, proto) = match key.find('/') {
        Some(i) => (&key[..i], Some(&key[i + 1..])),
        None => (key, None),
    };
    let port: Option<u16> = name.parse().ok();
    let cname = CString::new(name).ok()?;
    let protocols: Vec<&str> = match proto {
        Some(p) => vec![p],
        None => vec!["tcp", "udp"],
    };
    for pr in protocols {
        let cproto = match CString::new(pr) {
            Ok(p) => p,
            Err(_) => continue,
        };
        let mut buf = vec![0 as c_char; BUFSIZE];
        unsafe {
            let mut ent: libc::servent = zeroed();
            let mut result: *mut libc::servent = ptr::null_mut();
            let rc = match port {
                Some(p) => getservbyport_r(
                    p.to_be() as c_int,
                    cproto.as_ptr(),
                    &mut ent,
                    buf.as_mut_ptr(),
                    buf.len(),
                    &mut result,
                ),
                None => getservbyname_r(
                    cname.as_ptr(),
                    cproto.as_ptr(),
                    &mut ent,
                    buf.as_mut_ptr(),
                    buf.len(),
                    &mut result,
                ),
            };
            if rc == 0 && !result.is_null() {
                return Some(service_line(&ent));
            }
        }
    }
    None
}

fn services_all() -> Vec<String> {
    let mut out = Vec::new();
    let mut buf = vec![0 as c_char; BUFSIZE];
    unsafe {
        setservent(0);
        loop {
            let mut ent: libc::servent = zeroed();
            let mut result: *mut libc::servent = ptr::null_mut();
            let rc = getservent_r(
                &mut ent,
                buf.as_mut_ptr(),
                buf.len(),
                &mut result,
            );
            if rc != 0 || result.is_null() {
                break;
            }
            out.push(service_line(&ent));
            if out.len() >= 100_000 {
                break;
            }
        }
        endservent();
    }
    out
}

// Protocols ----------------------------------------------------------------

fn protocol_line(p: &libc::protoent) -> String {
    let base = format!("{:<22}{}", text(p.p_name), p.p_proto);
    with_aliases(base, string_list(p.p_aliases))
}

fn protocol_lookup(key: &str) -> Option<String> {
    let mut buf = vec![0 as c_char; BUFSIZE];
    unsafe {
        let mut ent: libc::protoent = zeroed();
        let mut result: *mut libc::protoent = ptr::null_mut();
        let rc = if let Ok(number) = key.parse::<c_int>() {
            getprotobynumber_r(
                number,
                &mut ent,
                buf.as_mut_ptr(),
                buf.len(),
                &mut result,
            )
        } else {
            let name = CString::new(key).ok()?;
            getprotobyname_r(
                name.as_ptr(),
                &mut ent,
                buf.as_mut_ptr(),
                buf.len(),
                &mut result,
            )
        };
        if rc != 0 || result.is_null() {
            return None;
        }
        Some(protocol_line(&ent))
    }
}

fn protocols_all() -> Vec<String> {
    let mut out = Vec::new();
    let mut buf = vec![0 as c_char; BUFSIZE];
    unsafe {
        setprotoent(0);
        loop {
            let mut ent: libc::protoent = zeroed();
            let mut result: *mut libc::protoent = ptr::null_mut();
            let rc = getprotoent_r(
                &mut ent,
                buf.as_mut_ptr(),
                buf.len(),
                &mut result,
            );
            if rc != 0 || result.is_null() {
                break;
            }
            out.push(protocol_line(&ent));
            if out.len() >= 100_000 {
                break;
            }
        }
        endprotoent();
    }
    out
}

// Networks -----------------------------------------------------------------

fn network_line(n: &Netent) -> String {
    let base = format!("{:<22}{}", text(n.n_name), Ipv4Addr::from(n.n_net));
    with_aliases(base, string_list(n.n_aliases))
}

fn network_lookup(key: &str) -> Option<String> {
    let mut buf = vec![0 as c_char; BUFSIZE];
    unsafe {
        let mut ent: Netent = zeroed();
        let mut result: *mut Netent = ptr::null_mut();
        let mut h_errno: c_int = 0;
        let rc = if let Ok(addr) = key.parse::<Ipv4Addr>() {
            getnetbyaddr_r(
                u32::from(addr),
                AF_INET,
                &mut ent,
                buf.as_mut_ptr(),
                buf.len(),
                &mut result,
                &mut h_errno,
            )
        } else {
            let name = CString::new(key).ok()?;
            getnetbyname_r(
                name.as_ptr(),
                &mut ent,
                buf.as_mut_ptr(),
                buf.len(),
                &mut result,
                &mut h_errno,
            )
        };
        if rc != 0 || result.is_null() {
            return None;
        }
        Some(network_line(&ent))
    }
}

fn networks_all() -> Vec<String> {
    let mut out = Vec::new();
    let mut buf = vec![0 as c_char; BUFSIZE];
    unsafe {
        setnetent(0);
        loop {
            let mut ent: Netent = zeroed();
            let mut result: *mut Netent = ptr::null_mut();
            let mut h_errno: c_int = 0;
            let rc = getnetent_r(
                &mut ent,
                buf.as_mut_ptr(),
                buf.len(),
                &mut result,
                &mut h_errno,
            );
            if rc != 0 || result.is_null() {
                break;
            }
            out.push(network_line(&ent));
            if out.len() >= 100_000 {
                break;
            }
        }
        endnetent();
    }
    out
}

// Command line -------------------------------------------------------------

struct Args {
    database: String,
    keys: Vec<String>,
}

fn program_name() -> String {
    env::args().next().unwrap_or_else(|| "getent".to_string())
}

fn usage_error(msg: &str) -> ! {
    eprintln!("{}: {}", program_name(), msg);
    eprint!("{}", TRY_HELP);
    std::process::exit(1)
}

fn parse_args() -> Args {
    let mut positional = Vec::new();
    let mut it = env::args().skip(1);
    let mut end_options = false;
    while let Some(arg) = it.next() {
        if end_options {
            positional.push(arg);
            continue;
        }
        match arg.as_str() {
            "--" => end_options = true,
            "-?" | "--help" => {
                print!("{}", HELP);
                std::process::exit(0);
            }
            "--usage" => {
                print!("{}", USAGE);
                std::process::exit(0);
            }
            "-V" | "--version" => {
                print!("{}", VERSION);
                std::process::exit(0);
            }
            "-A" | "--no-addrconfig" | "-i" | "--no-idn" => {}
            "-s" | "--service" => {
                if it.next().is_none() {
                    usage_error("option requires an argument -- 's'");
                }
            }
            _ if arg.starts_with("--service=") => {}
            _ if arg.starts_with("-s") && arg.len() > 2 => {}
            _ if arg.starts_with('-') && arg.len() > 1 => {
                let c = arg.chars().nth(1).unwrap_or('?');
                eprintln!("{}: invalid option -- '{}'", program_name(), c);
                eprint!("{}", TRY_HELP);
                std::process::exit(64);
            }
            _ => positional.push(arg),
        }
    }

    if positional.is_empty() {
        eprintln!("{}: wrong number of arguments", program_name());
        print!("{}", TRY_HELP);
        std::process::exit(1);
    }
    let database = positional.remove(0);
    Args {
        database,
        keys: positional,
    }
}

fn main() {
    let args = parse_args();
    let db = args.database.as_str();
    let known = matches!(
        db,
        "passwd"
            | "group"
            | "hosts"
            | "ahosts"
            | "ahostsv4"
            | "ahostsv6"
            | "services"
            | "protocols"
            | "networks"
    );
    if !known {
        eprintln!("Unknown database: {}", db);
        print!("{}", TRY_HELP);
        std::process::exit(1);
    }

    let lookup = |key: &str| -> Vec<String> {
        match db {
            "passwd" => passwd_lookup(key).into_iter().collect(),
            "group" => group_lookup(key).into_iter().collect(),
            "hosts" => hosts_lookup(key),
            "ahosts" => ahosts_lookup(key, libc::AF_UNSPEC),
            "ahostsv4" => ahosts_lookup(key, AF_INET),
            "ahostsv6" => ahosts_lookup(key, AF_INET6),
            "services" => service_lookup(key).into_iter().collect(),
            "protocols" => protocol_lookup(key).into_iter().collect(),
            "networks" => network_lookup(key).into_iter().collect(),
            _ => Vec::new(),
        }
    };

    let mut all_found = true;
    let lines = if args.keys.is_empty() {
        match db {
            "passwd" => passwd_all(),
            "group" => group_all(),
            "services" => services_all(),
            "protocols" => protocols_all(),
            "networks" => networks_all(),
            // Host databases always require a key.
            _ => Vec::new(),
        }
    } else {
        let mut all = Vec::new();
        for key in &args.keys {
            let found = lookup(key);
            all_found &= !found.is_empty();
            all.extend(found);
        }
        all
    };

    let status = if lines.is_empty() || !all_found { 2 } else { 0 };
    let mut stdout = std::io::stdout().lock();
    for line in lines {
        let _ = writeln!(stdout, "{}", line);
    }
    if status != 0 {
        std::process::exit(status);
    }
}
