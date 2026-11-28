use std::env;

const HELP: &str = "Usage: chcon [OPTION]... CONTEXT FILE...\n       chcon [OPTION]... [-u USER] [-r ROLE] [-t TYPE] FILE...\n       chcon [OPTION]... --reference=RFILE FILE...\n\nChange the SELinux security context of each FILE to CONTEXT.\n\nNOTE: sfc does not implement SELinux context changes. This stub exists so\nthat chcon remains present when coreutils is masked, but it always fails\nwith a clear diagnostic rather than silently leaving contexts unchanged.\n\n      --help        display this help and exit\n      --version     output version information and exit\n";
const VERSION: &str = "chcon (sfc) 0.1.0\n";

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help") {
        print!("{HELP}");
        return;
    }
    if args.iter().any(|a| a == "--version") {
        print!("{VERSION}");
        return;
    }
    eprintln!("chcon: SELinux context changes are not supported by sfc");
    std::process::exit(1);
}
