use std::env;
use std::io::{self, Write};

const VERSION: &str = "tty (sfc) 1.6.0";
const HELP: &str = "Usage: tty [OPTION]...\nPrint the file name of the terminal connected to standard input.\n\n  -s, --silent, --quiet   print nothing, only return an exit status\n      --help     display this help and exit\n      --version  output version information and exit\n";

fn main() -> io::Result<()> {
    let mut silent = false;
    for arg in env::args().skip(1) {
        match arg.as_str() {
            "-s" | "--silent" | "--quiet" => silent = true,
            "--help" => {
                print!("{HELP}");
                return Ok(());
            }
            "--version" => {
                println!("{VERSION}");
                return Ok(());
            }
            other if other.starts_with("--") => {
                eprintln!("tty: unrecognized option '{other}'");
                eprintln!("Try 'tty --help' for more information.");
                std::process::exit(2);
            }
            other => {
                let flag = other.trim_start_matches('-').chars().next().unwrap_or('?');
                eprintln!("tty: invalid option -- '{flag}'");
                eprintln!("Try 'tty --help' for more information.");
                std::process::exit(2);
            }
        }
    }

    let is_tty = unsafe { libc::isatty(libc::STDIN_FILENO) } != 0;
    if silent {
        std::process::exit(if is_tty { 0 } else { 1 });
    }
    if is_tty {
        let mut buf = [0u8; 1024];
        let res = unsafe {
            libc::ttyname_r(
                libc::STDIN_FILENO,
                buf.as_mut_ptr() as *mut libc::c_char,
                buf.len(),
            )
        };
        if res == 0 {
            let len = unsafe { libc::strlen(buf.as_ptr() as *const libc::c_char) };
            let mut stdout = io::stdout().lock();
            stdout.write_all(&buf[..len])?;
            stdout.write_all(b"\n")?;
            return Ok(());
        }
    }
    println!("not a tty");
    std::process::exit(1);
}
