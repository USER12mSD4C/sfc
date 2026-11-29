use std::env;
use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::MetadataExt;
use std::path::Path;

const TERSE_FORMAT: &str = "%n %s %b %f %u %g %D %i %h %t %T %X %Y %Z %W %o";
const TERSE_FS_FORMAT: &str = "%n %i %l %t %s %S %b %f %a %c %d";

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
    result.push(' ');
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

fn type_name(mode: u32, size: u64) -> &'static str {
    match mode & 0o170000 {
        0o100000 => {
            if size == 0 {
                "regular empty file"
            } else {
                "regular file"
            }
        }
        0o040000 => "directory",
        0o120000 => "symbolic link",
        0o010000 => "fifo",
        0o020000 => "character special file",
        0o060000 => "block special file",
        0o140000 => "socket",
        _ => "unknown",
    }
}

fn perm_triple(mode: u32, shift: u32, special: Option<(u32, char, char)>) -> String {
    let mut result = String::with_capacity(3);
    result.push(if mode & (0o400 >> shift) != 0 { 'r' } else { '-' });
    result.push(if mode & (0o200 >> shift) != 0 { 'w' } else { '-' });
    let execute = mode & (0o100 >> shift) != 0;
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
    result.push_str(&perm_triple(mode, 0, Some((0o4000, 's', 'S'))));
    result.push_str(&perm_triple(mode, 3, Some((0o2000, 's', 'S'))));
    result.push_str(&perm_triple(mode, 6, Some((0o1000, 't', 'T'))));
    result
}

fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

// GNU quotes the File: field only when the name needs shell quoting.
fn display_name(s: &str) -> String {
    if s.is_empty()
        || s.chars().any(|c| {
            !c.is_ascii_alphanumeric() && !"/._-@+=,:".contains(c)
        })
    {
        shell_quote(s)
    } else {
        s.to_string()
    }
}

fn io_message(e: &io::Error) -> String {
    if let Some(code) = e.raw_os_error() {
        unsafe {
            let ptr = libc::strerror(code);
            if !ptr.is_null() {
                return std::ffi::CStr::from_ptr(ptr).to_string_lossy().into_owned();
            }
        }
    }
    e.to_string()
}

fn user_name(uid: u32) -> String {
    unsafe {
        let mut pwd: libc::passwd = std::mem::zeroed();
        let mut buf = [0i8; 2048];
        let mut result: *mut libc::passwd = std::ptr::null_mut();
        if libc::getpwuid_r(uid, &mut pwd, buf.as_mut_ptr(), buf.len(), &mut result) == 0
            && !result.is_null()
        {
            std::ffi::CStr::from_ptr((*result).pw_name)
                .to_string_lossy()
                .into_owned()
        } else {
            uid.to_string()
        }
    }
}

fn group_name(gid: u32) -> String {
    unsafe {
        let mut grp: libc::group = std::mem::zeroed();
        let mut buf = [0i8; 2048];
        let mut result: *mut libc::group = std::ptr::null_mut();
        if libc::getgrgid_r(gid, &mut grp, buf.as_mut_ptr(), buf.len(), &mut result) == 0
            && !result.is_null()
        {
            std::ffi::CStr::from_ptr((*result).gr_name)
                .to_string_lossy()
                .into_owned()
        } else {
            gid.to_string()
        }
    }
}

fn birth_time(path: &Path, follow: bool) -> Option<(i64, i64)> {
    let c_path = std::ffi::CString::new(path.as_os_str().as_encoded_bytes()).ok()?;
    let mut stx: libc::statx = unsafe { std::mem::zeroed() };
    if unsafe {
        libc::statx(
            libc::AT_FDCWD,
            c_path.as_ptr(),
            if follow { 0 } else { libc::AT_SYMLINK_NOFOLLOW },
            libc::STATX_BTIME,
            &mut stx,
        )
    } < 0
        || stx.stx_mask & libc::STATX_BTIME == 0
    {
        return None;
    }
    Some((stx.stx_btime.tv_sec, stx.stx_btime.tv_nsec as i64))
}

fn dev_major(dev: u64) -> u64 {
    ((dev >> 8) & 0xfff) | ((dev >> 32) & !0xfff)
}

fn dev_minor(dev: u64) -> u64 {
    (dev & 0xff) | ((dev >> 12) & !0xff)
}

fn fs_type_name(magic: i64) -> &'static str {
    match magic as u64 {
        0xef53 => "ext2/ext3",
        0x794c7630 => "overlayfs",
        0x858458f6 => "tmpfs",
        0x58465342 => "xfs",
        0x9123683e => "btrfs",
        0x6969 => "nfs",
        0x517b => "smb",
        _ => "unknown",
    }
}

fn statfs(path: &Path) -> Option<libc::statfs> {
    let c = std::ffi::CString::new(path.as_os_str().as_encoded_bytes()).ok()?;
    let mut buf: libc::statfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statfs(c.as_ptr(), &mut buf) } < 0 {
        None
    } else {
        Some(buf)
    }
}

fn fs_id_string(st: &libc::statfs) -> String {
    // GNU prints the two halves of f_fsid as lowercase hex, low half first.
    let words = unsafe { *(&st.f_fsid as *const libc::fsid_t as *const [u32; 2]) };
    format!("{:x}{:08x}", words[0], words[1])
}

fn expand_fs_format(fmt: &str, path: &Path, escapes: bool) -> String {
    let st = match statfs(path) {
        Some(st) => st,
        None => return String::new(),
    };
    let mut out = String::new();
    let mut chars = fmt.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '%' => match chars.next() {
                Some('%') => out.push('%'),
                Some('n') => out.push_str(&path.to_string_lossy()),
                Some('T') => out.push_str(fs_type_name(st.f_type)),
                Some('t') => out.push_str(&format!("{:x}", st.f_type)),
                Some('i') => out.push_str(&fs_id_string(&st)),
                Some('l') => out.push_str(&st.f_namelen.to_string()),
                Some('a') => out.push_str(&st.f_bavail.to_string()),
                Some('b') => out.push_str(&st.f_blocks.to_string()),
                Some('f') => out.push_str(&st.f_bfree.to_string()),
                Some('s') => out.push_str(&st.f_bsize.to_string()),
                Some('S') => out.push_str(&st.f_frsize.to_string()),
                Some('c') => out.push_str(&(st.f_files as u64).to_string()),
                Some('d') => out.push_str(&(st.f_ffree as u64).to_string()),
                Some(other) => {
                    out.push('%');
                    out.push(other);
                }
                None => out.push('%'),
            },
            '\\' if escapes => match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('r') => out.push('\r'),
                Some('a') => out.push('\x07'),
                Some('b') => out.push('\x08'),
                Some('f') => out.push('\x0c'),
                Some('v') => out.push('\x0b'),
                Some('0') => out.push('\0'),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            },
            other => out.push(other),
        }
    }
    out
}

fn format_spec(spec: char, path: &Path, meta: &fs::Metadata, deref: bool) -> String {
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
        'U' => user_name(meta.uid()),
        'G' => group_name(meta.gid()),
        'u' => meta.uid().to_string(),
        'g' => meta.gid().to_string(),
        'h' => meta.nlink().to_string(),
        'i' => meta.ino().to_string(),
        'b' => meta.blocks().to_string(),
        'o' => meta.blksize().to_string(),
        'B' => "512".to_string(),
        'f' => format!("{:x}", meta.mode()),
        't' => format!("{:x}", dev_major(meta.rdev())),
        'T' => format!("{:x}", dev_minor(meta.rdev())),
        'X' => meta.atime().to_string(),
        'Y' => meta.mtime().to_string(),
        'Z' => meta.ctime().to_string(),
        'W' => birth_time(path, deref).map(|(s, _)| s.to_string()).unwrap_or_default(),
        'w' => match birth_time(path, deref) {
            Some((s, ns)) => format_time_full(s, ns),
            None => "-".to_string(),
        },
        'y' => format_time_full(meta.mtime(), meta.mtime_nsec()),
        'x' => format_time_full(meta.atime(), meta.atime_nsec()),
        'z' => format_time_full(meta.ctime(), meta.ctime_nsec()),
        'F' => type_name(meta.mode(), meta.len()).to_string(),
        'd' => meta.dev().to_string(),
        'D' => format!("{:x}", meta.dev()),
        other => format!("%{other}"),
    }
}

fn expand_format(
    fmt: &str,
    path: &Path,
    meta: &fs::Metadata,
    escapes: bool,
    deref: bool,
) -> String {
    let mut result = String::new();
    let mut chars = fmt.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '%' => match chars.next() {
                Some('%') => result.push('%'),
                Some(spec) => result.push_str(&format_spec(spec, path, meta, deref)),
                None => result.push('%'),
            },
            '\\' if escapes => match chars.next() {
                Some('n') => result.push('\n'),
                Some('t') => result.push('\t'),
                Some('r') => result.push('\r'),
                Some('a') => result.push('\x07'),
                Some('b') => result.push('\x08'),
                Some('f') => result.push('\x0c'),
                Some('v') => result.push('\x0b'),
                Some('0') => result.push('\0'),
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

fn option_error(message: &str) -> ! {
    eprintln!("stat: {message}");
    eprintln!("Try 'stat --help' for more information.");
    std::process::exit(1)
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
    // Rust ignores SIGPIPE at startup; restore the default handler so a
    // downstream `head` terminates us with SIGPIPE like GNU coreutils.
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }

    let args: Vec<OsString> = env::args_os().collect();

    let mut format: Option<(String, bool, bool)> = None;
    let mut files: Vec<OsString> = Vec::new();
    let mut dereference = false;
    let mut fs_mode = false;
    let mut terse = false;
    let mut i = 1;
    while i < args.len() {
        let s = args[i].to_string_lossy().into_owned();
        i += 1;

        if s == "--" {
            files.extend(args[i..].iter().cloned());
            break;
        } else if let Some(value) = s.strip_prefix("--format=") {
            format = Some((value.to_string(), true, false));
        } else if s == "--format" {
            match take_value("", &args, &mut i) {
                Some(value) => format = Some((value, true, false)),
                None => option_error("option '--format' requires an argument"),
            }
        } else if let Some(value) = s.strip_prefix("--printf=") {
            format = Some((value.to_string(), false, true));
        } else if s == "--printf" {
            match take_value("", &args, &mut i) {
                Some(value) => format = Some((value, false, true)),
                None => option_error("option '--printf' requires an argument"),
            }
        } else if s == "--file-system" {
            fs_mode = true;
        } else if s == "--terse" {
            terse = true;
        } else if s == "--dereference" {
            dereference = true;
        } else if s == "--no-dereference" {
            dereference = false;
        } else if let Some(short) = s.strip_prefix('-') {
            if short.is_empty() {
                // A lone "-" is an operand, not an option.
                files.push(args[i - 1].clone());
                continue;
            }
            if short.starts_with('-') {
                option_error(&format!("unrecognized option '{s}'"));
            }
            // GNU-style short options may be combined: -LcFMT, -tf, -fL, ...
            let mut chars = short.char_indices().peekable();
            while let Some((_, c)) = chars.next() {
                match c {
                    'L' | 'H' => dereference = true,
                    'f' => fs_mode = true,
                    't' => terse = true,
                    'c' => {
                        // Any remaining characters belong to -c; if there are
                        // none, the format is the next argument (even if it
                        // begins with '-').
                        let attached = chars.peek().map(|&(idx, _)| &short[idx..]).unwrap_or("");
                        while chars.next().is_some() {}
                        match take_value(attached, &args, &mut i) {
                            Some(value) => format = Some((value.to_string(), true, false)),
                            None => option_error("option requires an argument -- 'c'"),
                        }
                    }
                    other => option_error(&format!("invalid option -- '{other}'")),
                }
            }
        } else {
            files.push(args[i - 1].clone());
        }
    }

    if files.is_empty() {
        eprintln!("stat: missing operand");
        eprintln!("Try 'stat --help' for more information.");
        std::process::exit(1);
    }

    // An explicit -c/--format/--printf wins over -t; otherwise -t selects the
    // terse format appropriate for the current (file or file-system) mode.
    let format = format.or_else(|| {
        if terse {
            Some((
                if fs_mode { TERSE_FS_FORMAT } else { TERSE_FORMAT }.to_string(),
                true,
                false,
            ))
        } else {
            None
        }
    });

    if let Some((fmt, add_newline, escapes)) = format {
        let stdout = io::stdout();
        let mut out = stdout.lock();
        let mut failed = false;
        for file in &files {
            let path = Path::new(file);
            let meta = if dereference {
                fs::metadata(path)
            } else {
                fs::symlink_metadata(path)
            };
            let meta = match meta {
                Ok(meta) => meta,
                Err(e) => {
                    eprintln!("stat: cannot statx '{}': {}", path.display(), io_message(&e));
                    failed = true;
                    continue;
                }
            };
            let mut line = if fs_mode {
                expand_fs_format(&fmt, path, escapes)
            } else {
                expand_format(&fmt, path, &meta, escapes, dereference)
            };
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

    if fs_mode {
        for file in &files {
            let path = Path::new(file);
            if let Some(st) = statfs(path) {
                // In file-system mode GNU always quotes the name with double quotes.
                println!("  File: \"{}\"", path.to_string_lossy());
                println!(
                    "    ID: {} Namelen: {}     Type: {}",
                    fs_id_string(&st),
                    st.f_namelen,
                    fs_type_name(st.f_type)
                );
                println!(
                    "Block size: {}       Fundamental block size: {}",
                    st.f_bsize, st.f_frsize
                );
                println!(
                    "Blocks: Total: {}  Free: {}   Available: {}",
                    st.f_blocks, st.f_bfree, st.f_bavail
                );
                println!(
                    "Inodes: Total: {}   Free: {}",
                    st.f_files, st.f_ffree
                );
            } else {
                eprintln!("stat: cannot statfs '{}': No such file or directory", path.display());
                std::process::exit(1);
            }
        }
        return Ok(());
    }

    let mut failed = false;
    for file in &files {
        let path = Path::new(file);
        let meta = if dereference {
            fs::metadata(path)
        } else {
            fs::symlink_metadata(path)
        };
        let meta = match meta {
            Ok(meta) => meta,
            Err(e) => {
                eprintln!("stat: cannot statx '{}': {}", path.display(), io_message(&e));
                failed = true;
                continue;
            }
        };

        let name = if meta.is_symlink() {
            match fs::read_link(path) {
                Ok(target) => format!(
                    "{} -> {}",
                    display_name(&path.to_string_lossy()),
                    display_name(&target.to_string_lossy())
                ),
                Err(_) => display_name(&path.to_string_lossy()),
            }
        } else {
            display_name(&path.to_string_lossy())
        };
        println!("  File: {name}");
        println!(
            "  Size: {:<10}\tBlocks: {:<10} IO Block: {:<7}{}",
            meta.len(),
            meta.blocks(),
            meta.blksize(),
            type_name(meta.mode(), meta.len())
        );
        println!(
            "Device: {},{}\tInode: {:<11} Links: {}",
            dev_major(meta.dev()),
            dev_minor(meta.dev()),
            meta.ino(),
            meta.nlink()
        );
        println!(
            "Access: ({:04o}/{})  Uid: ({:>5}/{})   Gid: ({:>5}/{})",
            meta.mode() & 0o7777,
            mode_string(meta.mode()),
            meta.uid(),
            user_name(meta.uid()),
            meta.gid(),
            group_name(meta.gid())
        );
        println!("Access: {}", format_time_full(meta.atime(), meta.atime_nsec()));
        println!("Modify: {}", format_time_full(meta.mtime(), meta.mtime_nsec()));
        println!("Change: {}", format_time_full(meta.ctime(), meta.ctime_nsec()));
        if let Some((secs, nsec)) = birth_time(path, dereference) {
            println!(" Birth: {}", format_time_full(secs, nsec));
        }
    }
    if failed {
        std::process::exit(1);
    }
    Ok(())
}
