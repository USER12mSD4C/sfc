use std::env;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::ExitCode;

struct Options {
    width: usize,
    files: Vec<PathBuf>,
}

fn parse_args() -> Result<Options, String> {
    let mut width: usize = 75;
    let mut files: Vec<PathBuf> = Vec::new();
    let mut args = env::args_os().skip(1);

    while let Some(arg_os) = args.next() {
        let arg = arg_os.to_string_lossy().to_string();
        if arg == "--" {
            for a in args.by_ref() { files.push(PathBuf::from(a)); }
            break;
        } else if arg == "-w" || arg == "--width" {
            let val = args.next().ok_or("option requires an argument -- 'w'")?;
            width = val.to_string_lossy().parse().map_err(|_| "invalid width")?;
        } else if let Some(rest) = arg.strip_prefix("-w") {
            if rest.is_empty() { return Err("option requires an argument -- 'w'".to_string()); }
            width = rest.parse().map_err(|_| "invalid width")?;
        } else if let Some(val) = arg.strip_prefix("--width=") {
            width = val.parse().map_err(|_| "invalid width")?;
        } else if arg == "--help" {
            print!("Usage: fmt [-WIDTH] [OPTION]... [FILE]...\n");
            std::process::exit(0);
        } else if arg == "--version" {
            println!("fmt (sfc coreutils) 0.1.0");
            std::process::exit(0);
        } else if arg.starts_with("--") {
            return Err(format!("unrecognized option '{}'", arg));
        } else if arg.starts_with('-') && arg.len() > 1 {
            // Allow -NNN shorthand
            let rest = &arg[1..];
            if rest.chars().all(|c| c.is_ascii_digit()) {
                width = rest.parse().map_err(|_| "invalid width")?;
                continue;
            }
            let mut chars = rest.chars();
            if let Some(c) = chars.next() {
                match c {
                    'w' => {
                        let r: String = chars.collect();
                        let val = if r.is_empty() { args.next().ok_or("option requires an argument -- 'w'")?.to_string_lossy().to_string() } else { r };
                        width = val.parse().map_err(|_| "invalid width")?;
                    }
                    _ => return Err(format!("invalid option -- '{}'", c)),
                }
            }
        } else {
            files.push(PathBuf::from(arg_os));
        }
    }
    if width == 0 { width = 1; }
    Ok(Options { width, files })
}

fn leading_indent(s: &str) -> &str {
    let end = s.char_indices().find(|&(_, c)| c != ' ' && c != '\t').map(|(i, _)| i).unwrap_or(s.len());
    &s[..end]
}

fn process<R: BufRead, W: Write>(mut reader: R, out: &mut W, width: usize) -> io::Result<()> {
    let mut paragraph: Vec<String> = Vec::new();
    let mut para_indent: String = String::new();
    let mut first_line_indent: String = String::new();
    let mut line = String::new();

    let flush_para = |paragraph: &mut Vec<String>, para_indent: &str, first_indent: &str, out: &mut W, width: usize| -> io::Result<()> {
        if paragraph.is_empty() { return Ok(()); }
        let words: Vec<&str> = paragraph.iter().flat_map(|l| l.split_whitespace()).collect();
        if words.is_empty() { paragraph.clear(); return Ok(()); }
        let mut cur = String::new();
        let mut cur_len: usize = 0;
        let mut is_first = true;
        let mut indent = first_indent.to_string();
        for word in &words {
            let wlen = word.chars().count();
            let ind_len = indent.chars().count();
            if cur.is_empty() {
                cur.push_str(&indent);
                cur.push_str(word);
                cur_len = ind_len + wlen;
            } else if cur_len + 1 + wlen <= width {
                cur.push(' ');
                cur.push_str(word);
                cur_len += 1 + wlen;
            } else {
                out.write_all(cur.as_bytes())?;
                out.write_all(b"\n")?;
                if is_first { indent = para_indent.to_string(); is_first = false; }
                cur.clear();
                cur.push_str(&indent);
                cur.push_str(word);
                cur_len = indent.chars().count() + wlen;
            }
        }
        if !cur.is_empty() {
            out.write_all(cur.as_bytes())?;
            out.write_all(b"\n")?;
        }
        paragraph.clear();
        Ok(())
    };

    loop {
        line.clear();
        let n = reader.read_line(&mut line)?;
        if n == 0 { break; }
        // normalize line ending
        let mut content = line.as_str();
        if content.ends_with('\n') { content = &content[..content.len()-1]; }
        if content.ends_with('\r') { content = &content[..content.len()-1]; }

        if content.trim().is_empty() {
            flush_para(&mut paragraph, &para_indent, &first_line_indent, out, width)?;
            out.write_all(b"\n")?;
            para_indent.clear();
            first_line_indent.clear();
        } else {
            if paragraph.is_empty() {
                first_line_indent = leading_indent(content).to_string();
                para_indent = first_line_indent.clone();
            }
            paragraph.push(content.to_string());
        }
    }
    flush_para(&mut paragraph, &para_indent, &first_line_indent, out, width)?;
    Ok(())
}

fn main() -> ExitCode {
    let opts = match parse_args() {
        Ok(o) => o,
        Err(e) => { eprintln!("fmt: {}", e); return ExitCode::from(1); }
    };
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());
    let mut had_error = false;
    if opts.files.is_empty() {
        if let Err(e) = process(io::stdin().lock(), &mut out, opts.width) { eprintln!("fmt: {}", e); had_error = true; }
    } else {
        for path in &opts.files {
            if path.as_os_str() == "-" {
                if let Err(e) = process(io::stdin().lock(), &mut out, opts.width) { eprintln!("fmt: -: {}", e); had_error = true; }
            } else {
                match File::open(path) {
                    Ok(f) => { if let Err(e) = process(BufReader::new(f), &mut out, opts.width) { eprintln!("fmt: {}: {}", path.display(), e); had_error = true; } }
                    Err(e) => { eprintln!("fmt: {}: {}", path.display(), e); had_error = true; }
                }
            }
        }
    }
    if had_error { ExitCode::from(1) } else { ExitCode::from(0) }
}
