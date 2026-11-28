use std::env;
use std::ffi::CString;
use std::io::{self, Write};
use std::path::Path;

const VERSION: &str = "who (sfc coreutils) 0.1.0";
const HELP: &str = "Usage: who [OPTION]... [ FILE | ARG1 ARG2 ]\n\
Print information about users who are currently logged in.\n\
\n\
  -a, --all         same as -b -d --login -p -r -t -T -u\n\
  -b, --boot        time of last system boot\n\
  -d, --dead        print dead processes\n\
  -H, --heading     print line of column headings\n\
  -l, --login       print system login processes\n\
  -m                only hostname and user associated with stdin\n\
  -p, --process     print active processes spawned by init\n\
  -q, --count       all login names and number of users logged on\n\
  -r, --runlevel    print current runlevel\n\
  -s, --short       print only name, line, and time (default)\n\
  -t, --time        print last system clock change\n\
  -T, -w, --mesg    add user's message status as +, - or ?\n\
  -u, --users       list users logged in, including idle time\n\
      --help        display this help and exit\n\
      --version     output version information and exit\n";

#[derive(Default)]
struct Options {
    all: bool,
    boot: bool,
    dead: bool,
    heading: bool,
    login: bool,
    current: bool,
    process: bool,
    count: bool,
    runlevel: bool,
    short: bool,
    time_change: bool,
    mesg: bool,
    users: bool,
    file: Option<String>,
}

fn parse_args() -> Result<Options, String> {
    let mut opts = Options::default();
    let mut operands = Vec::new();
    for arg in env::args().skip(1) {
        match arg.as_str() {
            "--help" => {
                print!("{HELP}");
                std::process::exit(0);
            }
            "--version" => {
                println!("{VERSION}");
                std::process::exit(0);
            }
            "-a" | "--all" => opts.all = true,
            "-b" | "--boot" => opts.boot = true,
            "-d" | "--dead" => opts.dead = true,
            "-H" | "--heading" => opts.heading = true,
            "-l" | "--login" => opts.login = true,
            "-m" => opts.current = true,
            "-p" | "--process" => opts.process = true,
            "-q" | "--count" => opts.count = true,
            "-r" | "--runlevel" => opts.runlevel = true,
            "-s" | "--short" => opts.short = true,
            "-t" | "--time" => opts.time_change = true,
            "-T" | "-w" | "--mesg" | "--message" | "--writable" => opts.mesg = true,
            "-u" | "--users" => opts.users = true,
            _ if arg.starts_with('-') && arg.len() > 1 => {
                for c in arg.chars().skip(1) {
                    match c {
                        'a' => opts.all = true,
                        'b' => opts.boot = true,
                        'd' => opts.dead = true,
                        'H' => opts.heading = true,
                        'l' => opts.login = true,
                        'm' => opts.current = true,
                        'p' => opts.process = true,
                        'q' => opts.count = true,
                        'r' => opts.runlevel = true,
                        's' => opts.short = true,
                        't' => opts.time_change = true,
                        'T' | 'w' => opts.mesg = true,
                        'u' => opts.users = true,
                        _ => return Err(format!("invalid option -- '{c}'")),
                    }
                }
            }
            _ => operands.push(arg),
        }
    }
    if operands.len() >= 2 {
        opts.current = true;
    } else if let Some(file) = operands.first() {
        opts.file = Some(file.clone());
    }
    if opts.all {
        opts.boot = true;
        opts.dead = true;
        opts.login = true;
        opts.process = true;
        opts.runlevel = true;
        opts.time_change = true;
        opts.mesg = true;
        opts.users = true;
    }
    Ok(opts)
}

fn field(bytes: &[libc::c_char]) -> String {
    let mut len = 0;
    while len < bytes.len() && bytes[len] != 0 {
        len += 1;
    }
    let raw: Vec<u8> = bytes[..len].iter().map(|&c| c as u8).collect();
    String::from_utf8_lossy(&raw).into_owned()
}

fn c_locale() -> bool {
    let value = env::var("LC_ALL")
        .or_else(|_| env::var("LC_TIME"))
        .or_else(|_| env::var("LANG"))
        .unwrap_or_default();
    matches!(value.as_str(), "" | "C" | "POSIX")
}

fn time_string(secs: libc::time_t) -> String {
    let mut tm = unsafe { std::mem::zeroed::<libc::tm>() };
    unsafe {
        libc::localtime_r(&secs, &mut tm);
    }
    let pattern: &[u8] = if c_locale() {
        b"%b %e %H:%M\0"
    } else {
        b"%Y-%m-%d %H:%M\0"
    };
    let mut buf = [0u8; 64];
    let len = unsafe {
        libc::strftime(
            buf.as_mut_ptr() as *mut libc::c_char,
            buf.len(),
            pattern.as_ptr() as *const libc::c_char,
            &tm,
        )
    };
    String::from_utf8_lossy(&buf[..len]).into_owned()
}

fn mesg_state(line: &str) -> char {
    if line.is_empty() {
        return '?';
    }
    let path = CString::new(format!("/dev/{line}")).unwrap_or_default();
    let mut st: libc::stat = unsafe { std::mem::zeroed() };
    if unsafe { libc::stat(path.as_ptr(), &mut st) } != 0 {
        return '?';
    }
    if st.st_mode & (libc::S_IWGRP | libc::S_IWOTH) != 0 {
        '+'
    } else {
        '-'
    }
}

fn current_tty() -> String {
    unsafe {
        let ptr = libc::ttyname(0);
        if ptr.is_null() {
            return String::new();
        }
        let name = std::ffi::CStr::from_ptr(ptr).to_string_lossy().into_owned();
        Path::new(&name)
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or(name)
    }
}

fn should_print(ut: &libc::utmpx, opts: &Options) -> bool {
    let kind = ut.ut_type as libc::c_int;
    match kind {
        x if x == libc::USER_PROCESS as libc::c_int => {
            if opts.count {
                false
            } else if opts.current {
                field(&ut.ut_line) == current_tty()
            } else if opts.all || opts.users {
                true
            } else {
                !(opts.boot || opts.dead || opts.login || opts.process || opts.runlevel || opts.time_change)
            }
        }
        x if x == libc::BOOT_TIME as libc::c_int => opts.boot && !opts.count,
        x if x == libc::DEAD_PROCESS as libc::c_int => opts.dead && !opts.count,
        x if x == libc::RUN_LVL as libc::c_int => opts.runlevel && !opts.count,
        x if x == libc::LOGIN_PROCESS as libc::c_int => opts.login && !opts.count,
        x if x == libc::INIT_PROCESS as libc::c_int => opts.process && !opts.count,
        x if x == libc::NEW_TIME as libc::c_int || x == libc::OLD_TIME as libc::c_int => {
            opts.time_change && !opts.count
        }
        _ => false,
    }
}

fn print_record<W: Write>(out: &mut W, ut: &libc::utmpx, opts: &Options) -> io::Result<()> {
    let user = field(&ut.ut_user);
    let line = field(&ut.ut_line);
    let host = field(&ut.ut_host);
    let id = field(&ut.ut_id);
    let time = time_string(ut.ut_tv.tv_sec as libc::time_t);
    let kind = ut.ut_type as libc::c_int;

    if kind == libc::USER_PROCESS as libc::c_int {
        if opts.mesg {
            write!(out, "{user:<8} {} {line:<12} ", mesg_state(&line))?;
        } else {
            write!(out, "{user:<8} {line:<12} ")?;
        }
        write!(out, "{time}")?;
        if !host.is_empty() {
            write!(out, " ({host})")?;
        }
        if opts.users {
            write!(out, "  {:<11} {}", "old", ut.ut_pid)?;
        }
        writeln!(out)?;
        return Ok(());
    }

    let user = match kind {
        x if x == libc::LOGIN_PROCESS as libc::c_int => "LOGIN",
        _ => "",
    };
    if opts.mesg {
        write!(out, "{user:<8}   ")?;
    } else {
        write!(out, "{user:<8} ")?;
    }
    let line = match kind {
        x if x == libc::BOOT_TIME as libc::c_int => "system boot".to_string(),
        x if x == libc::RUN_LVL as libc::c_int => {
            let current = (ut.ut_pid % 256) as u8 as char;
            format!("run-level {current}")
        }
        _ => line,
    };
    write!(out, "{line:<12} ")?;
    write!(out, "{time}")?;
    match kind {
        x if x == libc::RUN_LVL as libc::c_int => {
            let previous = (ut.ut_pid / 256) as u8;
            if previous.is_ascii_graphic() {
                let previous = if previous == b'N' { 'S' } else { previous as char };
                write!(out, "                   last={previous}")?;
            }
        }
        x if x == libc::DEAD_PROCESS as libc::c_int
            || x == libc::INIT_PROCESS as libc::c_int =>
        {
            write!(
                out,
                "{:>18} id={:<5} term={} exit={}",
                ut.ut_pid,
                id,
                ut.ut_exit.e_termination,
                ut.ut_exit.e_exit
            )?;
        }
        x if x == libc::LOGIN_PROCESS as libc::c_int => {
            write!(out, "{:>18} id={}", ut.ut_pid, id)?;
        }
        _ => {}
    }
    writeln!(out)?;
    Ok(())
}

fn main() -> io::Result<()> {
    let opts = match parse_args() {
        Ok(o) => o,
        Err(e) => {
            eprintln!("who: {e}");
            eprintln!("Try 'who --help' for more information.");
            std::process::exit(1);
        }
    };

    if let Some(file) = &opts.file {
        if let Ok(c_file) = CString::new(file.as_str()) {
            unsafe {
                libc::utmpname(c_file.as_ptr());
            }
        }
    }

    let stdout = io::stdout();
    let mut out = stdout.lock();
    if opts.heading && !opts.count {
        writeln!(out, "NAME     LINE         TIME         COMMENT")?;
    }
    unsafe {
        libc::setutxent();
        let mut names = Vec::new();
        let mut count = 0;
        loop {
            let ut = libc::getutxent();
            if ut.is_null() {
                break;
            }
            let ut = &*ut;
            if ut.ut_type as libc::c_int == libc::USER_PROCESS as libc::c_int {
                count += 1;
                names.push(field(&ut.ut_user));
            }
            if should_print(ut, &opts) {
                print_record(&mut out, ut, &opts)?;
            }
        }
        libc::endutxent();

        if opts.count {
            for name in names {
                writeln!(out, "{name}")?;
            }
            writeln!(out, "# users={count}")?;
        }
    }
    Ok(())
}
