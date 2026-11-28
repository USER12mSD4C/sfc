use std::env;
use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

fn format_time(t: SystemTime) -> String {
    if let Ok(duration) = t.duration_since(UNIX_EPOCH) {
        let secs = duration.as_secs();
        let mut tm = unsafe { std::mem::zeroed::<libc::tm>() };
        unsafe {
            libc::localtime_r(&(secs as libc::time_t), &mut tm);
        }
        let mut buf = [0u8; 64];
        let len = unsafe {
            libc::strftime(
                buf.as_mut_ptr() as *mut libc::c_char,
                buf.len(),
                b"%Y-%m-%d %H:%M:%S\0".as_ptr() as *const libc::c_char,
                &tm,
            )
        };
        if len > 0 {
            return String::from_utf8_lossy(&buf[..len]).into_owned();
        }
    }
    "-".to_string()
}

fn format_time_full(secs: i64, nsec: i64) -> String {
    let mut tm = unsafe { std::mem::zeroed::<libc::tm>() };
    let raw_time = secs as libc::time_t;
    unsafe {
        libc::localtime_r(&raw_time, &mut tm);
    }
    let mut buf = [0u8; 64];
    let len = unsafe {
        libc::strftime(
            buf.as_mut_ptr() as *mut libc::c_char,
            buf.len(),
            b"%Y-%m-%d %H:%M:%S\0".as_ptr() as *const libc::c_char,
            &tm,
        )
    };
    if len == 0 {
        return "-".to_string();
    }

    let mut result = String::from_utf8_lossy(&buf[..len]).into_owned();
    result.push_str(&format!(".{:09}", nsec.max(0) as u32));
    let offset = tm.tm_gmtoff as i64;
    let sign = if offset < 0 { '-' } else { '+' };
    let offset = offset.abs();
    result.push_str(&format!(
        "{}{:02}{:02}",
        sign,
        offset / 3600,
        (offset % 3600) / 60
    ));
    result
}

fn type_char(mode: u32) -> char {
    match mode & 0o170000 {
        0o100000 => '-',
        0o040000 => 'd',
        0o120000 => 'l',
        0o010000 => 'p',
        0o020000 => 'c',
        0o060000 => 'b',
        0o140000 => 's',
        _ => '?',
    }
}

fn type_name(mode: u32) -> &'static str {
    match mode & 0o170000 {
        0o100000 => "regular file",
        0o040000 => "directory",
        0o120000 => "symbolic link",
        0o010000 => "FIFO",
        0o020000 => "character special file",
        0o060000 => "block special file",
        0o140000 => "socket",
        _ => "unknown",
    }
}

fn perm_triple(mode: u32, shift: u32, special: Option<(u32, char, char)>) -> String {
    let mut result = String::with_capacity(3);
    result.push(if mode & (0o400 << shift) != 0 { 'r' } else { '-' });
    result.push(if mode & (0o200 << shift) != 0 { 'w' } else { '-' });
    let execute = mode & (0o100 << shift) != 0;
    if let Some((bit, set_char, clear_char)) = special {
        if mode & bit != 0 {
            result.push(if execute { set_char } else { clear_char });
        } else {
            result.push(if execute { 'x' } else { '-' });
        }
    } else {
        result.push(if execute { 'x' } else { '-' });
    }
    result
}

fn mode_string(mode: u32) -> String {
    let mut result = String::with_capacity(10);
    result.push(type_char(mode));
    result.push_str(&perm_triple(mode, 6, Some((0o4000, 's', 'S'))));
    result.push_str(&perm_triple(mode, 3, Some((0o2000, 's', 'S'))));
    result.push_str(&perm_triple(mode, 0, Some((0o1000, 't', 'T'))));
    result
}

fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

fn format_spec(spec: char, path: &Path, meta: &fs::Metadata) -> String {
    match spec {
        'n' => path.to_string_lossy().into_owned(),
        'N' => {
            let name = shell_quote(&path.to_string_lossy());
            if meta.is_symlink() {
                match fs::read_link(path) {
                    Ok(target) => format!("{} -> {}", name, shell_quote(&target.to_string_lossy())),
                    Err(_) => name,
                }
            } else {
                name
            }
        }
        's' => meta.len().to_string(),
        'a' => format!("{:o}", meta.mode() & 0o7777),
        'A' => mode_string(meta.mode()),
        'U' => meta.uid().to_string(),
        'G' => meta.gid().to_string(),
        'u' => meta.uid().to_string(),
        'g' => meta.gid().to_string(),
        'h' => meta.nlink().to_string(),
        'i' => meta.ino().to_string(),
        'b' => meta.blocks().to_string(),
        'o' => meta.blksize().to_string(),
        'y' => format_time_full(meta.mtime(), meta.mtime_nsec()),
        'x' => format_time_full(meta.atime(), meta.atime_nsec()),
        'z' => format_time_full(meta.ctime(), meta.ctime_nsec()),
        'F' => type_name(meta.mode()).to_string(),
        'd' => meta.dev().to_string(),
        'D' => meta.rdev().to_string(),
        other => format!("%{other}"),
    }
}

fn expand_format(fmt: &str, path: &Path, meta: &fs::Metadata) -> String {
    let mut result = String::new();
    let mut chars = fmt.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '%' => match chars.next() {
                Some('%') => result.push('%'),
                Some(spec) => result.push_str(&format_spec(spec, path, meta)),
                None => result.push('%'),
            },
            '\\' => match chars.next() {
                Some('n') => result.push('\n'),
                Some('t') => result.push('\t'),
                Some('\\') => result.push('\\'),
                Some(other) => {
                    result.push('\\');
                    result.push(other);
                }
                None => result.push('\\'),
            },
            other => result.push(other),
        }
    }
    result
}

fn take_value(attached: &str, args: &[OsString], i: &mut usize) -> Option<String> {
    if !attached.is_empty() {
        return Some(attached.to_string());
    }
    if *i < args.len() {
        let value = args[*i].to_string_lossy().into_owned();
        *i += 1;
        Some(value)
    } else {
        None
    }
}

fn main() -> io::Result<()> {
    let args: Vec<OsString> = env::args_os().collect();

    let mut format: Option<(String, bool)> = None;
    let mut files: Vec<OsString> = Vec::new();
    let mut i = 1;
    while i < args.len() {
        let s = args[i].to_string_lossy().into_owned();
        i += 1;

        if s == "--" {
            files.extend(args[i..].iter().cloned());
            break;
        } else if let Some(value) = s.strip_prefix("--format=") {
            format = Some((value.to_string(), true));
        } else if s == "--format" {
            match take_value("", &args, &mut i) {
                Some(value) => format = Some((value, true)),
                None => {
                    eprintln!("stat: option '--format' requires an argument");
                    std::process::exit(1);
                }
            }
        } else if let Some(value) = s.strip_prefix("--printf=") {
            format = Some((value.to_string(), false));
        } else if s == "--printf" {
            match take_value("", &args, &mut i) {
                Some(value) => format = Some((value, false)),
                None => {
                    eprintln!("stat: option '--printf' requires an argument");
                    std::process::exit(1);
                }
            }
        } else if s == "-c" {
            match take_value("", &args, &mut i) {
                Some(value) => format = Some((value, true)),
                None => {
                    eprintln!("stat: option '-c' requires an argument");
                    std::process::exit(1);
                }
            }
        } else if let Some(value) = s.strip_prefix("-c") {
            if !value.is_empty() {
                format = Some((value.to_string(), true));
            }
        } else if s.starts_with('-') && s.len() > 1 {
            eprintln!("stat: invalid option: {s}");
            std::process::exit(1);
        } else {
            files.push(args[i - 1].clone());
        }
    }

    if files.is_empty() {
        eprintln!("Usage: stat <file1> [file2 ...]");
        std::process::exit(1);
    }

    if let Some((fmt, add_newline)) = format {
        let stdout = io::stdout();
        let mut out = stdout.lock();
        let mut failed = false;
        for file in &files {
            let path = Path::new(file);
            let meta = match fs::symlink_metadata(path) {
                Ok(meta) => meta,
                Err(e) => {
                    eprintln!("stat: cannot stat '{}': {e}", path.display());
                    failed = true;
                    continue;
                }
            };
            let mut line = expand_format(&fmt, path, &meta);
            if add_newline {
                line.push('\n');
            }
            let _ = out.write_all(line.as_bytes());
        }
        let _ = out.flush();
        if failed {
            std::process::exit(1);
        }
        return Ok(());
    }

    for file in &files {
        let path = Path::new(file);
        let meta = fs::symlink_metadata(path)?;

        println!("  File: {}", path.to_string_lossy());
        println!(
            "  Size: {:<15} Blocks: {:<10} IO Block: {:<10} {}",
            meta.len(),
            meta.blocks(),
            meta.blksize(),
            if meta.is_dir() {
                "directory"
            } else if meta.is_symlink() {
                "symbolic link"
            } else {
                "regular file"
            }
        );
        println!(
            "Device: {:<15} Inode: {:<10} Links: {:<10}",
            meta.dev(),
            meta.ino(),
            meta.nlink()
        );
        println!(
            "Access: ({:04o})  Uid: ({:<5})   Gid: ({:<5})",
            meta.mode() & 0o7777,
            meta.uid(),
            meta.gid()
        );

        if let Ok(atime) = meta.accessed() {
            println!("Access: {}", format_time(atime));
        }
        if let Ok(mtime) = meta.modified() {
            println!("Modify: {}", format_time(mtime));
        }
    }
    Ok(())
}
