use std::env;
use std::fs;
use std::io;

const VERSION: &str = "pathchk (sfc coreutils) 0.1.0";
const HELP: &str = "Usage: pathchk [OPTION]... NAME...\n\
Diagnose invalid or non-portable file names.\n\
\n\
  -p     check for most POSIX systems\n\
  -P     check for empty names and leading \"-\"\n\
      --portability\n\
         check for all POSIX systems (equivalent to -p -P)\n\
      --help     display this help and exit\n\
      --version  output version information and exit\n";

fn try_help() {
    eprintln!("Try 'pathchk --help' for more information.");
}

fn quotef(name: &str) -> String {
    let safe = !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'.' | b'_' | b'-' | b':' | b'+' | b'@' | b'%' | b'='));
    if safe {
        name.to_string()
    } else {
        quote(name)
    }
}

fn quote(name: &str) -> String {
    let mut out = String::from("'");
    for &byte in name.as_bytes() {
        match byte {
            b'\'' => out.push_str("'\\''"),
            0x20..=0x7e => out.push(byte as char),
            _ => out.push_str(&format!("\\{:03o}", byte)),
        }
    }
    out.push('\'');
    out
}

fn no_leading_hyphen(file: &str) -> bool {
    let mut at_start = true;
    for byte in file.bytes() {
        if byte == b'-' && at_start {
            eprintln!(
                "pathchk: leading '-' in a component of file name {}",
                quote(file)
            );
            return false;
        }
        at_start = byte == b'/';
    }
    true
}

fn portable_chars_only(file: &str) -> bool {
    for &byte in file.as_bytes() {
        let valid = byte.is_ascii_alphanumeric()
            || matches!(byte, b'/' | b'.' | b'_' | b'-');
        if !valid {
            eprintln!(
                "pathchk: non-portable character '\\{:03o}' in file name {}",
                byte,
                quote(file)
            );
            return false;
        }
    }
    true
}

fn components(file: &str) -> impl Iterator<Item = &str> {
    file.split('/').filter(|part| !part.is_empty())
}

fn validate(file: &str, basic: bool, extra: bool) -> bool {
    if extra && !no_leading_hyphen(file) {
        return false;
    }
    if (basic || extra) && file.is_empty() {
        eprintln!("pathchk: empty file name");
        return false;
    }
    if basic && !portable_chars_only(file) {
        return false;
    }

    let file_exists = if basic {
        false
    } else {
        match fs::symlink_metadata(file) {
            Ok(_) => true,
            Err(error) => {
                if error.kind() != io::ErrorKind::NotFound || file.is_empty() {
                    let message = match error.raw_os_error() {
                        Some(code) => unsafe {
                            std::ffi::CStr::from_ptr(libc::strerror(code))
                                .to_string_lossy()
                                .into_owned()
                        },
                        None => error.to_string(),
                    };
                    eprintln!("pathchk: {}: {}", quotef(file), message);
                    return false;
                }
                false
            }
        }
    };

    let max_size = if basic { 256 } else { 4096 };
    if basic || (!file_exists && max_size <= file.len()) {
        if max_size <= file.len() {
            eprintln!(
                "pathchk: limit {} exceeded by length {} of file name {}",
                max_size - 1,
                file.len(),
                quote(file)
            );
            return false;
        }
    }

    let name_max = if basic { 14 } else { 255 };
    let check_components = basic
        || (!file_exists && components(file).any(|part| part.len() > name_max));
    if check_components {
        for part in components(file) {
            if name_max < part.len() {
                eprintln!(
                    "pathchk: limit {} exceeded by length {} of file name component {}",
                    name_max,
                    part.len(),
                    quote(part)
                );
                return false;
            }
        }
    }
    true
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut basic = false;
    let mut extra = false;
    let mut operands = Vec::new();
    let mut stop_options = false;

    for arg in args {
        if stop_options {
            operands.push(arg);
            continue;
        }
        match arg.as_str() {
            "--" => stop_options = true,
            "--portability" => {
                basic = true;
                extra = true;
            }
            "--help" => {
                print!("{HELP}");
                return;
            }
            "--version" => {
                println!("{VERSION}");
                return;
            }
            _ if arg.starts_with('-') && arg.len() > 1 => {
                for c in arg.chars().skip(1) {
                    match c {
                        'p' => basic = true,
                        'P' => extra = true,
                        _ => {
                            eprintln!("pathchk: invalid option -- '{c}'");
                            try_help();
                            std::process::exit(1);
                        }
                    }
                }
            }
            _ => operands.push(arg),
        }
    }

    if operands.is_empty() {
        eprintln!("pathchk: missing operand");
        try_help();
        std::process::exit(1);
    }

    let mut ok = true;
    for name in operands {
        ok &= validate(&name, basic, extra);
    }
    if !ok {
        std::process::exit(1);
    }
}
