use std::env;
use std::io::{self, Write};

const VERSION: &str = "yes (sfc coreutils) 0.1.0";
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

    let string_to_print = if let Some(arg) = args.get(index) {
        let mut s = arg.to_string_lossy().into_owned();
        s.push('\n');
        s
    } else {
        "y\n".to_string()
    };

    let bytes = string_to_print.as_bytes();

    // Создаем большой буфер на 64 КБ
    let mut buffer = Vec::with_capacity(65536);
    while buffer.len() + bytes.len() <= 65536 {
        buffer.extend_from_slice(bytes);
    }
    if buffer.is_empty() {
        buffer.extend_from_slice(bytes);
    }

    let mut stdout = io::stdout().lock();
    loop {
        // Если труба (pipe) закрыта на чтение, мирно выходим из процесса
        if stdout.write_all(&buffer).is_err() {
            break;
        }
    }
}
