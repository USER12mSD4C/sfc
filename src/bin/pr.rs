use std::env;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

struct Options {
    number_lines: bool,
    width: usize,
    columns: usize,
    omit_header: bool,
    header: Option<String>,
    page_length: Option<usize>,
    double_space: bool,
    merge: bool,
    separator: Option<u8>,
    indent: usize,
    expand_tabs: bool,
    files: Vec<PathBuf>,
}

fn parse_margin(s: &str) -> Result<usize, String> {
    s.parse::<usize>()
        .map_err(|_| format!("'-o MARGIN' invalid line offset: '{s}'"))
}

fn parse_args() -> Result<Options, String> {
    let mut number_lines = false;
    let mut width: usize = 72;
    let mut columns = 1usize;
    let mut omit_header = false;
    let mut header: Option<String> = None;
    let mut page_length: Option<usize> = None;
    let mut double_space = false;
    let mut merge = false;
    let mut separator: Option<u8> = None;
    let mut indent: usize = 0;
    let mut expand_tabs = false;
    let mut files: Vec<PathBuf> = Vec::new();
    let mut args = env::args_os().skip(1);

    while let Some(arg_os) = args.next() {
        let arg = arg_os.to_string_lossy().to_string();
        if arg == "--" {
            for a in args.by_ref() { files.push(PathBuf::from(a)); }
            break;
        } else if let Some(val) = arg.strip_prefix("--columns=") {
            columns = val.parse::<usize>().map_err(|_| "invalid number of columns")?.max(1);
        } else if arg == "--columns" {
            let val = args.next().ok_or("option requires an argument -- 'columns'")?;
            columns = val.to_string_lossy().parse::<usize>().map_err(|_| "invalid number of columns")?.max(1);
        } else if arg.len() > 1 && arg.starts_with('-') && arg[1..].chars().all(|c| c.is_ascii_digit()) {
            columns = arg[1..].parse::<usize>().map_err(|_| "invalid number of columns")?.max(1);
        } else if arg == "-n" || arg == "--number" {
            number_lines = true;
        } else if arg == "-t" || arg == "--omit-header" {
            omit_header = true;
        } else if arg == "-o" || arg == "--indent" {
            let val = args.next().ok_or("option requires an argument -- 'o'")?;
            indent = parse_margin(&val.to_string_lossy())?;
        } else if let Some(rest) = arg.strip_prefix("-o") {
            if rest.is_empty() { return Err("option requires an argument -- 'o'".to_string()); }
            indent = parse_margin(rest)?;
        } else if let Some(val) = arg.strip_prefix("--indent=") {
            indent = parse_margin(val)?;
        } else if arg == "-e" || arg == "--expand-tabs" {
            expand_tabs = true;
        } else if arg == "-d" || arg == "--double-space" {
            double_space = true;
        } else if arg == "-m" || arg == "--merge" {
            merge = true;
        } else if arg == "-s" {
            separator = Some(b'\t');
        } else if let Some(rest) = arg.strip_prefix("-s") {
            separator = rest.as_bytes().first().copied();
        } else if arg == "--separator" {
            let val = args.next().ok_or("option requires an argument -- 'separator'")?;
            separator = val.to_string_lossy().as_bytes().first().copied();
        } else if let Some(val) = arg.strip_prefix("--separator=") {
            separator = val.as_bytes().first().copied();
        } else if arg == "-l" || arg == "--length" {
            let val = args.next().ok_or("option requires an argument -- 'l'")?;
            page_length = Some(val.to_string_lossy().parse().map_err(|_| "invalid page length")?);
        } else if let Some(rest) = arg.strip_prefix("-l") {
            if rest.is_empty() { return Err("option requires an argument -- 'l'".to_string()); }
            page_length = Some(rest.parse().map_err(|_| "invalid page length")?);
        } else if let Some(val) = arg.strip_prefix("--length=") {
            page_length = Some(val.parse().map_err(|_| "invalid page length")?);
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
                    'e' => expand_tabs = true,
                    'o' => {
                        let r: String = chars.collect();
                        let val = if r.is_empty() { args.next().ok_or("option requires an argument -- 'o'")?.to_string_lossy().to_string() } else { r };
                        indent = parse_margin(&val)?;
                        break;
                    }
                    'd' => double_space = true,
                    'm' => merge = true,
                    's' => {
                        let r: String = chars.collect();
                        separator = Some(r.as_bytes().first().copied().unwrap_or(b'\t'));
                        break;
                    }
                    'l' => {
                        let r: String = chars.collect();
                        let val = if r.is_empty() { args.next().ok_or("option requires an argument -- 'l'")?.to_string_lossy().to_string() } else { r };
                        page_length = Some(val.parse().map_err(|_| "invalid page length")?);
                        break;
                    }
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
    Ok(Options {
        number_lines,
        width,
        columns,
        omit_header: omit_header || page_length.map(|n| n <= 10).unwrap_or(false),
        header,
        page_length,
        double_space,
        merge,
        separator,
        indent,
        expand_tabs,
        files,
    })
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

fn expand_tabs(s: &str) -> String {
    let mut result = String::with_capacity(s.len());
    let mut col = 0usize;
    for ch in s.chars() {
        if ch == '\t' {
            let pad = 8 - (col % 8);
            for _ in 0..pad { result.push(' '); }
            col += pad;
        } else {
            result.push(ch);
            col += 1;
        }
    }
    result
}

fn write_line<W: Write>(out: &mut W, line: &str, opts: &Options) -> io::Result<()> {
    for _ in 0..opts.indent {
        out.write_all(b" ")?;
    }
    if opts.expand_tabs {
        out.write_all(expand_tabs(line).as_bytes())?;
    } else {
        out.write_all(line.as_bytes())?;
    }
    writeln!(out)
}

fn process_file<R: BufRead, W: Write>(mut reader: R, out: &mut W, opts: &Options, name: &str) -> io::Result<()> {
    let page_len = opts.page_length.unwrap_or(66);
    let body_capacity = page_len.saturating_sub(10).max(1);
    let header_name = opts.header.as_deref().unwrap_or(name);
    let ts = format_timestamp(name);
    let mut page: usize = 1;
    let mut line_on_page: usize = 0;
    let mut body_output_lines: usize = 0;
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
            write_line(out, &numbered, opts)?;
        } else {
            write_line(out, &line_buf, opts)?;
        }
        if opts.double_space {
            writeln!(out)?;
            body_output_lines += 2;
        } else {
            body_output_lines += 1;
        }
        line_no += 1;
        line_on_page += 1;

        if line_on_page >= body_capacity {
            if !opts.omit_header {
                print_trailer(out, 5 + body_output_lines, page_len)?;
            }
            page += 1;
            line_on_page = 0;
            body_output_lines = 0;
            at_page_start = true;
        }
    }

    if !at_page_start && !opts.omit_header {
        print_trailer(out, 5 + body_output_lines, page_len)?;
    }

    Ok(())
}

fn read_input_lines(path: &PathBuf) -> io::Result<Vec<String>> {
    let mut lines = Vec::new();
    if path.as_os_str() == "-" {
        for line in io::stdin().lock().lines() {
            lines.push(line?);
        }
    } else {
        for line in BufReader::new(File::open(path)?).lines() {
            lines.push(line?);
        }
    }
    Ok(lines)
}

fn process_columns<R: BufRead, W: Write>(
    reader: R,
    out: &mut W,
    opts: &Options,
    name: &str,
) -> io::Result<()> {
    let mut lines = Vec::new();
    for line in reader.lines() {
        lines.push(line?);
    }
    let page_len = opts.page_length.unwrap_or(66);
    let body_capacity = page_len.saturating_sub(10).max(1);
    let header_name = opts.header.as_deref().unwrap_or(name);
    let ts = format_timestamp(name);
    let per_page = body_capacity * opts.columns;
    let mut page = 1usize;
    let mut start = 0usize;

    loop {
        if !opts.omit_header {
            print_header(out, header_name, page, &ts, opts.width)?;
        }
        let end = (start + per_page).min(lines.len());
        let chunk = &lines[start..end];

        // GNU fills each column in turn, taking ceil(remaining / columns)
        // lines for the current column.
        let mut bounds = Vec::new();
        let mut consumed = 0usize;
        for col in 0..opts.columns {
            let remaining_cols = opts.columns - col;
            let take = (chunk.len() - consumed).div_ceil(remaining_cols);
            bounds.push((consumed, consumed + take));
            consumed += take;
        }
        let rows = bounds[0].1 - bounds[0].0;
        for row in 0..rows {
            let cells: Vec<String> = bounds
                .iter()
                .map(|&(from, _to)| {
                    let idx = from + row;
                    if idx < chunk.len() {
                        chunk[idx].clone()
                    } else {
                        String::new()
                    }
                })
                .collect();
            let present = bounds.iter().any(|&(from, to)| from + row < to);
            if present {
                write_merge_row(out, &cells, opts)?;
            }
        }
        if !opts.omit_header {
            print_trailer(out, 5 + rows.max(1), page_len)?;
        }
        start = end;
        if start >= lines.len() {
            break;
        }
        page += 1;
    }
    Ok(())
}

fn write_merge_row<W: Write>(out: &mut W, cells: &[String], opts: &Options) -> io::Result<()> {
    let mut col = 0usize;
    for _ in 0..opts.indent {
        out.write_all(b" ")?;
    }
    for (idx, cell) in cells.iter().enumerate() {
        let rendered = if opts.expand_tabs { expand_tabs(cell) } else { cell.clone() };
        out.write_all(rendered.as_bytes())?;
        col += rendered.chars().count();
        if idx + 1 < cells.len() {
            if let Some(s) = opts.separator {
                out.write_all(&[s])?;
                col += 1;
            } else {
                let target = (idx + 1) * opts.width / cells.len();
                while (col / 8 + 1) * 8 <= target {
                    out.write_all(b"\t")?;
                    col = (col / 8 + 1) * 8;
                }
                while col < target {
                    out.write_all(b" ")?;
                    col += 1;
                }
            }
        }
    }
    writeln!(out)
}

fn process_merge(opts: &Options, out: &mut impl Write) -> io::Result<()> {
    let inputs: Vec<Vec<String>> = opts
        .files
        .iter()
        .map(read_input_lines)
        .collect::<io::Result<Vec<_>>>()?;
    let rows = inputs.iter().map(|v| v.len()).max().unwrap_or(0);
    let page_len = opts.page_length.unwrap_or(66);
    let header_name = opts.header.as_deref().unwrap_or("");
    let ts = format_timestamp(&opts.files[0].to_string_lossy());
    let mut body_output_lines = 0usize;

    if !opts.omit_header {
        print_header(out, header_name, 1, &ts, opts.width)?;
    }
    for row in 0..rows {
        let cells: Vec<String> = inputs
            .iter()
            .map(|lines| lines.get(row).cloned().unwrap_or_default())
            .collect();
        write_merge_row(out, &cells, opts)?;
        if opts.double_space {
            writeln!(out)?;
            body_output_lines += 2;
        } else {
            body_output_lines += 1;
        }
    }
    if !opts.omit_header {
        print_trailer(out, 5 + body_output_lines, page_len)?;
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

    if opts.merge {
        if let Err(e) = process_merge(&opts, &mut out) {
            eprintln!("pr: {}", e);
            return ExitCode::from(1);
        }
        return ExitCode::from(0);
    }

    for path in &opts.files {
        let name = if path.as_os_str() == "-" { "".to_string() } else { path.to_string_lossy().to_string() };
        let process = |reader: Box<dyn BufRead>, out: &mut io::BufWriter<io::StdoutLock<'_>>, opts: &Options, name: &str| {
            if opts.columns > 1 {
                process_columns(reader, out, opts, name)
            } else {
                process_file(reader, out, opts, name)
            }
        };
        let res = if path.as_os_str() == "-" {
            process(Box::new(io::stdin().lock()), &mut out, &opts, &name)
        } else {
            match File::open(path) {
                Ok(f) => process(Box::new(BufReader::new(f)), &mut out, &opts, &name),
                Err(e) => { eprintln!("pr: {}: {}", path.display(), e); had_error = true; continue; }
            }
        };
        if let Err(e) = res { eprintln!("pr: {}: {}", name, e); had_error = true; }
    }

    if had_error { ExitCode::from(1) } else { ExitCode::from(0) }
}
