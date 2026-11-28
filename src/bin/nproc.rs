use std::env;

const VERSION: &str = "nproc (sfc) 1.6.0";
const HELP: &str = "Usage: nproc [OPTION]...\nPrint the number of processing units available to the current process,\nwhich may be less than the number of online processors.\n\n      --all        print the number of installed processors\n      --ignore=N   if possible, exclude N processing units\n      --help       display this help and exit\n      --version    output version information and exit\n";

fn parse_ignore(value: &str) -> Result<usize, ()> {
    let n: usize = value.parse().map_err(|_| ())?;
    if value.starts_with('-') { return Err(()); }
    Ok(n)
}

fn main() {
    let mut ignore: Option<usize> = None;
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--all" {
            continue;
        } else if arg == "--ignore" {
            let value = match args.next() {
                Some(v) => v,
                None => {
                    eprintln!("nproc: option '--ignore' requires an argument");
                    std::process::exit(1);
                }
            };
            ignore = Some(match parse_ignore(&value) {
                Ok(n) => n,
                Err(_) => {
                    eprintln!("nproc: invalid number: '{value}'");
                    std::process::exit(1);
                }
            });
        } else if let Some(value) = arg.strip_prefix("--ignore=") {
            ignore = Some(match parse_ignore(value) {
                Ok(n) => n,
                Err(_) => {
                    eprintln!("nproc: invalid number: '{value}'");
                    std::process::exit(1);
                }
            });
        } else if arg == "--help" {
            print!("{HELP}");
            return;
        } else if arg == "--version" {
            println!("{VERSION}");
            return;
        } else {
            eprintln!("nproc: unrecognized option '{arg}'");
            std::process::exit(1);
        }
    }

    let num_cpus = unsafe { libc::sysconf(libc::_SC_NPROCESSORS_ONLN) };
    if num_cpus > 0 {
        let count = match ignore {
            Some(n) => (num_cpus as usize).saturating_sub(n).max(1),
            None => num_cpus as usize,
        };
        println!("{count}");
    } else {
        println!("[FAILED]");
    }
}
