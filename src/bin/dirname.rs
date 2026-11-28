use std::env;

fn posix_dirname(s: &str) -> String {
    if s.is_empty() {
        return ".".to_string();
    }

    // Удаляем завершающие слеши (кроме случая, когда вся строка состоит из слешей)
    let mut trimmed = s;
    while trimmed.len() > 1 && trimmed.ends_with('/') {
        trimmed = &trimmed[..trimmed.len() - 1];
    }

    if trimmed == "/" {
        return "/".to_string();
    }

    // Ищем последний слеш
    if let Some(idx) = trimmed.rfind('/') {
        if idx == 0 {
            return "/".to_string();
        }
        let mut dir = &trimmed[..idx];
        // Удаляем завершающие слеши у получившегося пути
        while dir.len() > 1 && dir.ends_with('/') {
            dir = &dir[..dir.len() - 1];
        }
        dir.to_string()
    } else {
        ".".to_string()
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let mut operands = Vec::new();
    let mut options_done = false;
    let mut zero = false;

    for arg in &args[1..] {
        if !options_done && arg == "--" {
            options_done = true;
            continue;
        }
        if !options_done && arg.starts_with('-') && arg != "-" {
            match arg.as_str() {
                "--help" => {
                    println!("Usage: dirname [OPTION] NAME...");
                    return;
                }
                "--version" => {
                    println!("dirname (sfc) 0.1.0");
                    return;
                }
                "--zero" | "-z" => zero = true,
                _ => {
                    eprintln!("dirname: unrecognized option '{}'", arg);
                    std::process::exit(1);
                }
            }
            continue;
        }
        operands.push(arg);
    }

    if operands.is_empty() {
        eprintln!("dirname: missing operand");
        std::process::exit(1);
    }

    let mut stdout = std::io::stdout().lock();
    for arg in operands {
        let _ = std::io::Write::write_all(&mut stdout, posix_dirname(arg).as_bytes());
        let _ = std::io::Write::write_all(&mut stdout, if zero { b"\0" } else { b"\n" });
    }
}
