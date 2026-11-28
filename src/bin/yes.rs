use std::env;
use std::io::{self, Write};

const VERSION: &str = "yes (sfc coreutils) 1.6.0";
const HELP: &str = "Usage: yes [STRING]...\n  or:  yes OPTION\n\
Repeatedly output a line with all specified STRING(s), or 'y'.\n\
\n\
      --help     display this help and exit\n\
      --version  output version information and exit";

fn main() {
    let args: Vec<_> = env::args_os().collect();
    let mut index = 1;
    if let Some(first) = args.get(index) {
        match first.to_string_lossy().as_ref() {
            "--help" => {
                println!("{}", HELP);
                return;
            }
            "--version" => {
                println!("{}", VERSION);
                return;
            }
            "--" => index += 1,
            _ => {}
        }
    }

    let string_to_print = if index < args.len() {
        let parts: Vec<String> = args[index..]
            .iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        let mut s = parts.join(" ");
        s.push('\n');
        s
    } else {
        "y\n".to_string()
    };

    let bytes = string_to_print.as_bytes();

    // 64 KB buffer
    let mut buffer = Vec::with_capacity(65536);
    while buffer.len() + bytes.len() <= 65536 {
        buffer.extend_from_slice(bytes);
    }
    if buffer.is_empty() {
        buffer.extend_from_slice(bytes);
    }

    let mut stdout = io::stdout().lock();
    loop {
        if stdout.write_all(&buffer).is_err() {
            break;
        }
    }
}
