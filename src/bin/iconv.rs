use std::env;
use std::ffi::CString;
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::ptr;

const VERSION: &str = "iconv (sfc coreutils) 1.6.0\n";
const HELP: &str = "\
Usage: iconv [OPTION...] [FILE...]
Convert encoding of given files from one encoding to another.

 Input/Output format specification:
  -f, --from-code=NAME       encoding of original text
  -t, --to-code=NAME         encoding for output

 Information:
  -l, --list                 list the supported character sets

 Output control:
  -c                         omit invalid characters from output
  -o, --output=FILE          output file
  -s, --silent               suppress warnings

  -?, --help                 give this help list
      --usage                give a short usage message
  -V, --version              print program version

Mandatory or optional arguments to long options are also mandatory or optional
for any corresponding short options.

For bug reporting instructions, please see:
<https://www.gnu.org/software/libc/bugs.html>.
";
const USAGE: &str = "\
Usage: iconv [-c] [-f ENCODING] [-t ENCODING] [-o FILE] [--from-code=ENCODING]
            [--to-code=ENCODING] [--output=FILE] [--silent] [--list] [--help]
            [--usage] [--version] [FILE...]
";

struct Options {
    from: Option<String>,
    to: Option<String>,
    output: Option<PathBuf>,
    omit_invalid: bool,
    silent: bool,
    list: bool,
    files: Vec<PathBuf>,
}

fn usage_error(msg: &str) -> ! {
    eprintln!("iconv: {}", msg);
    eprintln!("Try `iconv --help' or `iconv --usage' for more information.");
    std::process::exit(1);
}

fn parse_args() -> Options {
    let mut opts = Options {
        from: None,
        to: None,
        output: None,
        omit_invalid: false,
        silent: false,
        list: false,
        files: Vec::new(),
    };
    let mut args = env::args_os().skip(1).peekable();
    while let Some(arg) = args.next() {
        let s = arg.to_string_lossy();
        if s == "--" {
            while let Some(a) = args.next() {
                opts.files.push(PathBuf::from(a));
            }
            break;
        } else if s == "-f" || s == "--from-code" {
            let v = args.next().unwrap_or_else(|| usage_error(&format!("option requires an argument -- '{}'", if s == "-f" { "f" } else { "from-code" })));
            opts.from = Some(v.to_string_lossy().into_owned());
        } else if let Some(v) = s.strip_prefix("--from-code=") {
            opts.from = Some(v.to_string());
        } else if s.starts_with("-f") && s.len() > 2 {
            opts.from = Some(s[2..].to_string());
        } else if s == "-t" || s == "--to-code" {
            let v = args.next().unwrap_or_else(|| usage_error(&format!("option requires an argument -- '{}'", if s == "-t" { "t" } else { "to-code" })));
            opts.to = Some(v.to_string_lossy().into_owned());
        } else if let Some(v) = s.strip_prefix("--to-code=") {
            opts.to = Some(v.to_string());
        } else if s.starts_with("-t") && s.len() > 2 {
            opts.to = Some(s[2..].to_string());
        } else if s == "-o" || s == "--output" {
            let v = args.next().unwrap_or_else(|| usage_error("option requires an argument -- 'o'"));
            opts.output = Some(PathBuf::from(v));
        } else if let Some(v) = s.strip_prefix("--output=") {
            opts.output = Some(PathBuf::from(v));
        } else if s.starts_with("-o") && s.len() > 2 {
            opts.output = Some(PathBuf::from(&s[2..]));
        } else if s == "-c" {
            opts.omit_invalid = true;
        } else if s == "-s" || s == "--silent" {
            opts.silent = true;
        } else if s == "-l" || s == "--list" {
            opts.list = true;
        } else if s == "--help" || s == "-?" {
            print!("{}", HELP);
            std::process::exit(0);
        } else if s == "--usage" {
            print!("{}", USAGE);
            std::process::exit(0);
        } else if s == "--version" || s == "-V" {
            print!("{}", VERSION);
            std::process::exit(0);
        } else if s.starts_with('-') && s != "-" {
            // Handle combined short options like -cs
            let bytes = s.as_bytes();
            let mut i = 1;
            let mut consumed = false;
            while i < bytes.len() {
                match bytes[i] {
                    b'c' => { opts.omit_invalid = true; i += 1; }
                    b's' => { opts.silent = true; i += 1; }
                    b'l' => { opts.list = true; i += 1; }
                    b'f' => {
                        if i + 1 < bytes.len() {
                            opts.from = Some(s[i + 1..].to_string());
                        } else {
                            let v = args.next().unwrap_or_else(|| usage_error("option requires an argument -- 'f'"));
                            opts.from = Some(v.to_string_lossy().into_owned());
                        }
                        consumed = true;
                        break;
                    }
                    b't' => {
                        if i + 1 < bytes.len() {
                            opts.to = Some(s[i + 1..].to_string());
                        } else {
                            let v = args.next().unwrap_or_else(|| usage_error("option requires an argument -- 't'"));
                            opts.to = Some(v.to_string_lossy().into_owned());
                        }
                        consumed = true;
                        break;
                    }
                    b'o' => {
                        if i + 1 < bytes.len() {
                            opts.output = Some(PathBuf::from(&s[i + 1..]));
                        } else {
                            let v = args.next().unwrap_or_else(|| usage_error("option requires an argument -- 'o'"));
                            opts.output = Some(PathBuf::from(v));
                        }
                        consumed = true;
                        break;
                    }
                    b'?' => { print!("{}", HELP); std::process::exit(0); }
                    _ => {
                        eprintln!("iconv: invalid option -- '{}'", bytes[i] as char);
                        eprintln!("Try `iconv --help' or `iconv --usage' for more information.");
                        std::process::exit(1);
                    }
                }
            }
            if consumed { }
        } else {
            opts.files.push(PathBuf::from(arg));
        }
    }
    opts
}

fn default_encoding() -> String {
    // GNU iconv with LC_ALL=C uses ANSI_X3.4-1968 (ASCII)
    // Check locale; simple heuristic: if LC_ALL/LANG indicates C/POSIX, ASCII.
    for key in ["LC_ALL", "LC_CTYPE", "LANG"] {
        if let Ok(v) = env::var(key) {
            if v.is_empty() { continue; }
            if v == "C" || v == "POSIX" {
                return "ANSI_X3.4-1968".to_string();
            }
            // If other locale, we could query nl_langinfo but easier to let iconv_open handle "".
            // However GNU iconv treats empty -f/-t as locale charset.
            return String::new(); // let iconv_open decide with ""
        }
    }
    "ANSI_X3.4-1968".to_string()
}

fn encoding_arg(s: &Option<String>) -> CString {
    let enc = match s {
        Some(v) if !v.is_empty() => v.clone(),
        Some(_) | None => {
            let d = default_encoding();
            d
        }
    };
    // iconv_open accepts "" as locale-dependent; but we resolved C/POSIX.
    CString::new(enc).unwrap_or_else(|_| CString::new("ANSI_X3.4-1968").unwrap())
}

fn report_conversion_error(which: &str, enc: &str) {
    eprintln!("iconv: conversion {} `{}' is not supported", which, enc);
    eprintln!("Try `iconv --help' or `iconv --usage' for more information.");
}

fn open_cd(from: &Option<String>, to: &Option<String>) -> Result<libc::iconv_t, i32> {
    let from_c = encoding_arg(from);
    let to_c = encoding_arg(to);
    let cd = unsafe { libc::iconv_open(to_c.as_ptr(), from_c.as_ptr()) };
    if cd as isize == -1 {
        let err = io::Error::last_os_error().raw_os_error().unwrap_or(libc::EINVAL);
        // Determine which one failed by trying each against a known-good encoding
        // (UTF-8). This matches GNU's message.
        let good = CString::new("UTF-8").unwrap();
        let to_bad = unsafe {
            let t = libc::iconv_open(good.as_ptr(), to_c.as_ptr());
            let bad = t as isize == -1;
            if !bad { libc::iconv_close(t); }
            bad
        };
        let from_bad = unsafe {
            let t = libc::iconv_open(from_c.as_ptr(), good.as_ptr());
            let bad = t as isize == -1;
            if !bad { libc::iconv_close(t); }
            bad
        };
        let from_disp = from.as_deref().unwrap_or("");
        let to_disp = to.as_deref().unwrap_or("");
        if from_bad {
            report_conversion_error("from", from_disp);
        } else if to_bad {
            report_conversion_error("to", to_disp);
        } else {
            // ambiguous; report from
            report_conversion_error("from", from_disp);
        }
        return Err(err);
    }
    Ok(cd)
}

fn write_all(out: &mut dyn Write, buf: &[u8]) -> io::Result<()> {
    out.write_all(buf)
}

fn convert_bytes(
    cd: libc::iconv_t,
    input: &[u8],
    out: &mut dyn Write,
    omit_invalid: bool,
    silent: bool,
    pos_base: &mut usize,
) -> Result<bool, i32> {
    let mut in_ptr = input.as_ptr() as *mut libc::c_char;
    let mut in_left = input.len() as libc::size_t;
    let mut out_buf = [0u8; 65536];
    let start_ptr = input.as_ptr() as usize;
    let mut omitted = false;

    while in_left > 0 {
        let mut out_ptr = out_buf.as_mut_ptr() as *mut libc::c_char;
        let mut out_left = out_buf.len() as libc::size_t;
        let ret = unsafe {
            libc::iconv(
                cd,
                &mut in_ptr as *mut *mut libc::c_char,
                &mut in_left as *mut libc::size_t,
                &mut out_ptr as *mut *mut libc::c_char,
                &mut out_left as *mut libc::size_t,
            )
        };
        let produced = out_buf.len() - out_left as usize;
        if produced > 0 {
            if write_all(out, &out_buf[..produced]).is_err() {
                return Err(libc::EIO);
            }
        }
        if ret != !0usize as libc::size_t {
            continue;
        }
        let err = io::Error::last_os_error().raw_os_error().unwrap_or(libc::EILSEQ);
        match err {
            libc::E2BIG => {
                // output buffer full, loop again
                continue;
            }
            libc::EILSEQ => {
                let pos = *pos_base + (in_ptr as usize - start_ptr);
                if !omit_invalid {
                    if !silent {
                        eprintln!("iconv: illegal input sequence at position {}", pos);
                    }
                    return Err(libc::EILSEQ);
                }
                omitted = true;
                if in_left > 0 {
                    in_ptr = unsafe { in_ptr.add(1) };
                    in_left -= 1;
                    unsafe {
                        let mut op = out_buf.as_mut_ptr() as *mut libc::c_char;
                        let mut ol = out_buf.len() as libc::size_t;
                        libc::iconv(cd, ptr::null_mut(), ptr::null_mut(), &mut op, &mut ol);
                    }
                }
                continue;
            }
            libc::EINVAL => {
                if !omit_invalid {
                    if !silent {
                        eprintln!("iconv: incomplete character or shift sequence at end of buffer");
                    }
                    return Err(libc::EINVAL);
                }
                omitted = true;
                break;
            }
            _ => return Err(err),
        }
    }
    *pos_base += input.len();
    Ok(omitted)
}

fn flush_cd(cd: libc::iconv_t, out: &mut dyn Write) -> io::Result<()> {
    let mut out_buf = [0u8; 4096];
    let mut out_ptr = out_buf.as_mut_ptr() as *mut libc::c_char;
    let mut out_left = out_buf.len() as libc::size_t;
    let ret = unsafe {
        libc::iconv(
            cd,
            ptr::null_mut(),
            ptr::null_mut(),
            &mut out_ptr,
            &mut out_left,
        )
    };
    let produced = out_buf.len() - out_left as usize;
    if produced > 0 {
        out.write_all(&out_buf[..produced])?;
    }
    if ret == !0usize as libc::size_t {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

fn list_encodings() {
    // Best-effort: enumerate gconv modules and common names
    let mut names: Vec<String> = Vec::new();
    let paths = ["/usr/lib/gconv/gconv-modules", "/usr/lib64/gconv/gconv-modules", "/usr/lib/gconv/gconv-modules.d"];
    for p in &paths {
        if let Ok(data) = std::fs::read_to_string(p) {
            for line in data.lines() {
                let line = line.trim();
                if line.is_empty() || line.starts_with('#') { continue; }
                // lines: alias NAME  or module FROM TO FILENAME COST
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.is_empty() { continue; }
                if parts[0] == "alias" && parts.len() >= 2 {
                    let n = parts[1].trim_end_matches('/');
                    if !n.is_empty() { names.push(format!("{}//", n)); }
                } else if parts[0] == "module" && parts.len() >= 3 {
                    let a = parts[1].trim_end_matches('/');
                    let b = parts[2].trim_end_matches('/');
                    if !a.is_empty() { names.push(format!("{}//", a)); }
                    if !b.is_empty() { names.push(format!("{}//", b)); }
                }
            }
        }
        // also gconv-modules.d directory
        if std::path::Path::new(p).is_dir() {
            if let Ok(entries) = std::fs::read_dir(p) {
                for e in entries.flatten() {
                    if let Ok(data) = std::fs::read_to_string(e.path()) {
                        for line in data.lines() {
                            let line = line.trim();
                            if line.is_empty() || line.starts_with('#') { continue; }
                            let parts: Vec<&str> = line.split_whitespace().collect();
                            if parts.is_empty() { continue; }
                            if parts[0] == "alias" && parts.len() >= 2 {
                                let n = parts[1].trim_end_matches('/');
                                if !n.is_empty() { names.push(format!("{}//", n)); }
                            } else if parts[0] == "module" && parts.len() >= 3 {
                                let a = parts[1].trim_end_matches('/');
                                let b = parts[2].trim_end_matches('/');
                                if !a.is_empty() { names.push(format!("{}//", a)); }
                                if !b.is_empty() { names.push(format!("{}//", b)); }
                            }
                        }
                    }
                }
            }
        }
    }
    // fallback: try common encodings
    if names.is_empty() {
        let common = ["UTF-8","ASCII","ANSI_X3.4-1968","ISO-8859-1","ISO-8859-15","UTF-16","UTF-16LE","UTF-16BE","UTF-32","UTF-32LE","UTF-32BE","CP1252","LATIN1","UCS-2","UCS-4"];
        for c in &common { names.push(format!("{}//", c)); }
    }
    names.sort();
    names.dedup();
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());
    for n in &names {
        let _ = writeln!(out, "{}", n);
    }
}

fn main() -> ExitCode {
    let opts = parse_args();
    if opts.list {
        list_encodings();
        return ExitCode::SUCCESS;
    }

    let cd = match open_cd(&opts.from, &opts.to) {
        Ok(cd) => cd,
        Err(_) => return ExitCode::from(1),
    };

    let mut out: Box<dyn Write> = if let Some(ref p) = opts.output {
        match File::create(p) {
            Ok(f) => Box::new(io::BufWriter::new(f)),
            Err(e) => {
                eprintln!("iconv: {}: {}", p.display(), e);
                unsafe { libc::iconv_close(cd); }
                return ExitCode::from(1);
            }
        }
    } else {
        Box::new(io::BufWriter::new(io::stdout().lock()))
    };

    let files: Vec<PathBuf> = if opts.files.is_empty() {
        vec![PathBuf::from("-")]
    } else {
        opts.files.clone()
    };

    let mut had_error = false;
    let mut last_pos: usize = 0;
    for path in &files {
        let read_res: io::Result<Vec<u8>> = if path.as_os_str() == "-" {
            let mut buf = Vec::new();
            io::stdin().lock().read_to_end(&mut buf).map(|_| buf)
        } else {
            std::fs::read(path)
        };
        let data = match read_res {
            Ok(d) => d,
            Err(e) => {
                eprintln!("iconv: {}: {}", path.display(), e);
                had_error = true;
                continue;
            }
        };
        let mut pos_base: usize = 0;
        match convert_bytes(cd, &data, &mut *out, opts.omit_invalid, opts.silent, &mut pos_base) {
            Ok(omitted) => { if omitted { had_error = true; } last_pos = pos_base; }
            Err(_) => {
                had_error = true;
                last_pos = pos_base;
                break;
            }
        }
    }

    if !had_error {
        if let Err(e) = flush_cd(cd, &mut *out) {
            let err = e.raw_os_error().unwrap_or(libc::EILSEQ);
            if err == libc::EILSEQ || err == libc::EINVAL {
                if !opts.omit_invalid {
                    if !opts.silent {
                        if err == libc::EINVAL {
                            eprintln!("iconv: incomplete character or shift sequence at end of buffer");
                        } else {
                            eprintln!("iconv: illegal input sequence at position {}", last_pos);
                        }
                    }
                    had_error = true;
                } else {
                    had_error = true;
                }
            } else {
                had_error = true;
            }
        }
    }
    let _ = out.flush();
    unsafe { libc::iconv_close(cd); }

    if had_error { ExitCode::from(1) } else { ExitCode::SUCCESS }
}
