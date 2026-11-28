use std::env;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

struct Options {
    number_lines: bool,
    width: usize,
    omit_header: bool,
    header: Option<String>,
    files: Vec<PathBuf>,
}

fn parse_args() -> Result<Options, String> {
    let mut number_lines = false;
    let mut width: usize = 72;
    let mut omit_header = false;
    let mut header: Option<String> = None;
    let mut files: Vec<PathBuf> = Vec::new();
    let mut args = env::args_os().skip(1);

    while let Some(arg_os) = args.next() {
        let arg = arg_os.to_string_lossy().to_string();
        if arg == "--" {
            for a in args.by_ref() { files.push(PathBuf::from(a)); }
            break;
        } else if arg == "-n" || arg == "--number" {
            number_lines = true;
        } else if arg == "-t" || arg == "--omit-header" {
            omit_header = true;
        } else if arg == "-w" || arg == "--width" {
            let val = args.next().ok_or("option requires an argument -- 'w'")?;
            width = val.to_string_lossy().parse().map_err(|_| "invalid width")?;
        } else if let Some(rest) = arg.strip_prefix("-w") {
            if rest.is_empty() { return Err("option requires an argument -- 'w'".to_string()); }
            width = rest.parse().map_err(|_| "invalid width")?;
        } else if let Some(val) = arg.strip_prefix("--width=") {
            width = val.parse().map_err(|_| "invalid width")?;
        } else if arg == "-h" || arg == "--header" {
            let val = args.next().ok_or("option requires an argument -- 'h'")?;
            header = Some(val.to_string_lossy().to_string());
        } else if let Some(rest) = arg.strip_prefix("-h") {
            header = Some(if rest.is_empty() {
                args.next().ok_or("option requires an argument -- 'h'")?.to_string_lossy().to_string()
            } else { rest.to_string() });
        } else if let Some(val) = arg.strip_prefix("--header=") {
            header = Some(val.to_string());
        } else if arg == "--help" {
            print!("Usage: pr [OPTION]... [FILE]...\n");
            std::process::exit(0);
        } else if arg == "--version" {
            println!("pr (sfc coreutils) 1.6.0");
            std::process::exit(0);
        } else if arg.starts_with("--") {
            return Err(format!("unrecognized option '{}'", arg));
        } else if arg.starts_with('-') && arg.len() > 1 {
            let mut chars = arg[1..].chars().peekable();
            while let Some(c) = chars.next() {
                match c {
                    'n' => number_lines = true,
                    't' => omit_header = true,
                    'w' => {
                        let r: String = chars.collect();
                        let val = if r.is_empty() { args.next().ok_or("option requires an argument -- 'w'")?.to_string_lossy().to_string() } else { r };
                        width = val.parse().map_err(|_| "invalid width")?; break;
                    }
                    'h' => {
                        let r: String = chars.collect();
                        let val = if r.is_empty() { args.next().ok_or("option requires an argument -- 'h'")?.to_string_lossy().to_string() } else { r };
                        header = Some(val); break;
                    }
                    _ => return Err(format!("invalid option -- '{}'", c)),
                }
            }
        } else {
            files.push(PathBuf::from(arg_os));
        }
    }

    if files.is_empty() { files.push(PathBuf::from("-")); }
    Ok(Options { number_lines, width, omit_header, header, files })
}

fn format_timestamp(name: &str) -> String {
    // GNU uses the input file's modification time; fall back to now for stdin.
    let now = if name != "-" {
        std::fs::metadata(name)
            .and_then(|m| m.modified())
            .unwrap_or_else(|_| SystemTime::now())
    } else {
        SystemTime::now()
    }
    .duration_since(UNIX_EPOCH)
    .unwrap_or_default()
    .as_secs() as i64;
    // Civil date from days since epoch (algorithm from Howard Hinnant)
    let z = now.div_euclid(86400) + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u32;
    let yoe = (doe - doe/1460 + doe/36524 - doe/146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365*yoe + yoe/4 - yoe/100);
    let mp = (5*doy + 2) / 153;
    let d = doy - (153*mp + 2)/5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    // GNU uses local time for the header; apply the current timezone offset.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    let local = unsafe { libc::localtime_r(&now as *const i64 as *const libc::time_t, &mut tm) };
    let (year, m, d, hh, mm) = if local.is_null() {
        let day_secs = now.rem_euclid(86400);
        (
            year,
            m as i64,
            d as i64,
            day_secs / 3600,
            (day_secs % 3600) / 60,
        )
    } else {
        (
            (tm.tm_year + 1900) as i64,
            (tm.tm_mon + 1) as i64,
            tm.tm_mday as i64,
            tm.tm_hour as i64,
            tm.tm_min as i64,
        )
    };
    format!("{:04}-{:02}-{:02} {:02}:{:02}", year, m, d, hh, mm)
}

fn print_header<W: Write>(out: &mut W, header: &str, page: usize, ts: &str, width: usize) -> io::Result<()> {
    // GNU layout: timestamp at left, file name centered, "Page N" at right.
    writeln!(out)?;
    writeln!(out)?;
    let page_str = format!("Page {}", page);
    let used = ts.chars().count() + page_str.chars().count();
    let space = width.saturating_sub(used);
    let hlen = header.chars().count();
    let left_pad = space.saturating_sub(hlen) / 2;
    let right_pad = space.saturating_sub(hlen + left_pad);
    write!(out, "{}", ts)?;
    for _ in 0..left_pad { write!(out, " ")?; }
    write!(out, "{}", header)?;
    for _ in 0..right_pad { write!(out, " ")?; }
    writeln!(out, "{}", page_str)?;
    writeln!(out)?;
    writeln!(out)?;
    Ok(())
}

fn print_trailer<W: Write>(out: &mut W, lines_on_page: usize, page_len: usize) -> io::Result<()> {
    // pad to page length then form feed (except we let caller decide); GNU pads with blank lines to fill 66-line page
    for _ in lines_on_page..page_len {
        writeln!(out)?;
    }
    Ok(())
}

fn process_file<R: BufRead, W: Write>(mut reader: R, out: &mut W, opts: &Options, name: &str) -> io::Result<()> {
    let page_len: usize = 56; // body lines per page
    let header_name = opts.header.as_deref().unwrap_or(name);
    let ts = format_timestamp(name);
    let mut page: usize = 1;
    let mut line_on_page: usize = 0;
    let mut line_no: usize = 1;
    let mut at_page_start = true;

    let mut line_buf = String::new();
    loop {
        line_buf.clear();
        let n = reader.read_line(&mut line_buf)?;
        if n == 0 { break; }
        if line_buf.ends_with('\n') { line_buf.pop(); if line_buf.ends_with('\r') { line_buf.pop(); } }

        if at_page_start && !opts.omit_header {
            print_header(out, header_name, page, &ts, opts.width)?;
            at_page_start = false;
        }

        if opts.number_lines {
            // GNU pr -n uses width 5 + tab by default-ish; keep simple
            let numbered = format!("{:>5}\t{}", line_no, line_buf);
            writeln!(out, "{}", numbered)?;
        } else {
            writeln!(out, "{}", line_buf)?;
        }
        line_no += 1;
        line_on_page += 1;

        if line_on_page >= page_len {
            if !opts.omit_header {
                print_trailer(out, 0, 5)?; // trailer area: 5 blank lines
            }
            page += 1;
            line_on_page = 0;
            at_page_start = true;
        }
    }

    if !at_page_start && !opts.omit_header {
        // fill rest of page + trailer
        print_trailer(out, line_on_page, page_len)?;
        print_trailer(out, 0, 5)?;
    }

    Ok(())
}

fn main() -> ExitCode {
    let opts = match parse_args() {
        Ok(o) => o,
        Err(e) => { eprintln!("pr: {}", e); return ExitCode::from(1); }
    };
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());
    let mut had_error = false;

    for path in &opts.files {
        let name = if path.as_os_str() == "-" { "".to_string() } else { path.to_string_lossy().to_string() };
        let res = if path.as_os_str() == "-" {
            process_file(io::stdin().lock(), &mut out, &opts, &name)
        } else {
            match File::open(path) {
                Ok(f) => process_file(BufReader::new(f), &mut out, &opts, &name),
                Err(e) => { eprintln!("pr: {}: {}", path.display(), e); had_error = true; continue; }
            }
        };
        if let Err(e) = res { eprintln!("pr: {}: {}", name, e); had_error = true; }
    }

    if had_error { ExitCode::from(1) } else { ExitCode::from(0) }
}
