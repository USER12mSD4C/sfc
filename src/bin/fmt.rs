use std::env;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::ExitCode;

struct Options {
    width: usize,
    collapse_spaces: bool,
    split_only: bool,
    tagged: bool,
    files: Vec<PathBuf>,
}

// Visual column after appending `s` at column `from`, with tab stops every 8 columns.
fn advance_width(from: usize, s: &str) -> usize {
    let mut col = from;
    for c in s.chars() {
        if c == '\t' {
            col = (col / 8 + 1) * 8;
        } else {
            col += 1;
        }
    }
    col
}

fn line_width(tokens: &[(String, String)], indent: &str) -> usize {
    let mut col = advance_width(0, indent);
    for (i, (word, sep)) in tokens.iter().enumerate() {
        if i > 0 {
            col = advance_width(col, sep);
        }
        col = advance_width(col, word);
    }
    col
}

fn parse_args() -> Result<Options, String> {
    let mut width: usize = 75;
    let mut collapse_spaces = false;
    let mut split_only = false;
    let mut tagged = false;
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
        } else if arg == "-u" || arg == "--uniform-spacing" {
            collapse_spaces = true;
        } else if arg == "-s" || arg == "--split-only" {
            split_only = true;
        } else if arg == "-t" || arg == "--tagged-paragraph" {
            tagged = true;
        } else if arg == "--help" {
            print!("Usage: fmt [-WIDTH] [OPTION]... [FILE]...\n");
            std::process::exit(0);
        } else if arg == "--version" {
            println!("fmt (sfc coreutils) 1.6.0");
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
                    'u' => collapse_spaces = true,
                    's' => split_only = true,
                    't' => tagged = true,
                    _ => return Err(format!("invalid option -- '{}'", c)),
                }
            }
        } else {
            files.push(PathBuf::from(arg_os));
        }
    }
    if width == 0 { width = 1; }
    Ok(Options { width, collapse_spaces, split_only, tagged, files })
}

// (word, whitespace before it, first word of an input line)
fn words_with_separators(line: &str) -> Vec<(String, String, bool)> {
    let mut result = Vec::new();
    let mut sep = String::new();
    let mut word = String::new();
    let mut line_start = true;
    for c in line.chars() {
        if c.is_whitespace() {
            if !word.is_empty() {
                result.push((std::mem::take(&mut word), std::mem::take(&mut sep), line_start));
                line_start = false;
            }
            sep.push(c);
        } else {
            word.push(c);
        }
    }
    if !word.is_empty() {
        result.push((word, sep, line_start));
    }
    result
}

fn process<R: BufRead, W: Write>(
    mut reader: R,
    out: &mut W,
    width: usize,
    collapse_spaces: bool,
    split_only: bool,
    tagged: bool,
) -> io::Result<()> {
    let mut paragraph: Vec<String> = Vec::new();
    let mut line = String::new();

    let flush_para = |paragraph: &mut Vec<String>, out: &mut W| -> io::Result<()> {
        if paragraph.is_empty() { return Ok(()); }
        let mut tokens: Vec<(String, String, bool)> = Vec::new();
        for (i, text) in paragraph.iter().enumerate() {
            for (word, sep, start) in words_with_separators(text) {
                // Joining two input lines always uses one blank.
                let sep = if i > 0 && start { " ".to_string() } else { sep };
                tokens.push((word, sep, start && i == 0));
            }
        }
        paragraph.clear();
        if tokens.is_empty() { return Ok(()); }

        let indent = tokens[0].1.clone();
        let indent_len = indent.chars().count();

        let mut lines: Vec<Vec<(String, String)>> = Vec::new();
        let mut cur: Vec<(String, String)> = Vec::new();
        let mut cur_len = indent_len;
        for (i, (word, sep, _)) in tokens.iter().enumerate() {
            let sep = if collapse_spaces { " ".to_string() } else { sep.clone() };
            if i == 0 {
                cur.push((word.clone(), String::new()));
                cur_len = advance_width(cur_len, word);
                continue;
            }
            let after_sep = advance_width(cur_len, &sep);
            let after_word = advance_width(after_sep, word);
            if after_word <= width {
                cur.push((word.clone(), sep));
                cur_len = after_word;
            } else {
                lines.push(std::mem::take(&mut cur));
                cur.push((word.clone(), String::new()));
                cur_len = advance_width(indent_len, word);
            }
        }
        lines.push(cur);

        // GNU fmt avoids a very short final line by moving one word from the
        // previous line when it fits.
        if lines.len() >= 2 {
            let last_idx = lines.len() - 1;
            let last_len = line_width(&lines[last_idx], &indent);
            if lines[last_idx].len() == 1
                && last_len < width / 2
                && lines[last_idx - 1].len() > 1
            {
                let moved = lines[last_idx - 1].pop().unwrap();
                let candidate = last_len + 1 + moved.0.chars().count();
                if candidate <= width {
                    let leading = lines[last_idx][0].1.clone();
                    lines[last_idx].insert(0, (moved.0, leading));
                    if lines[last_idx].len() > 1 {
                        lines[last_idx][1].1 = " ".to_string();
                    }
                } else {
                    lines[last_idx - 1].push(moved);
                }
            }
        }

        for line in lines {
            let mut rendered = indent.clone();
            for (word, sep) in line {
                rendered.push_str(&sep);
                rendered.push_str(&word);
            }
            out.write_all(rendered.as_bytes())?;
            out.write_all(b"\n")?;
        }
        Ok(())
    };

    loop {
        line.clear();
        let n = reader.read_line(&mut line)?;
        if n == 0 { break; }
        let mut content = line.as_str();
        if content.ends_with('\n') { content = &content[..content.len()-1]; }
        if content.ends_with('\r') { content = &content[..content.len()-1]; }

        if content.trim().is_empty() {
            flush_para(&mut paragraph, out)?;
            out.write_all(b"\n")?;
        } else if split_only || tagged {
            let mut one = vec![content.to_string()];
            flush_para(&mut one, out)?;
        } else {
            paragraph.push(content.to_string());
        }
    }
    flush_para(&mut paragraph, out)?;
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
        if let Err(e) = process(io::stdin().lock(), &mut out, opts.width, opts.collapse_spaces, opts.split_only, opts.tagged) { eprintln!("fmt: {}", e); had_error = true; }
    } else {
        for path in &opts.files {
            if path.as_os_str() == "-" {
                if let Err(e) = process(io::stdin().lock(), &mut out, opts.width, opts.collapse_spaces, opts.split_only, opts.tagged) { eprintln!("fmt: -: {}", e); had_error = true; }
            } else {
                match File::open(path) {
                    Ok(f) => { if let Err(e) = process(BufReader::new(f), &mut out, opts.width, opts.collapse_spaces, opts.split_only, opts.tagged) { eprintln!("fmt: {}: {}", path.display(), e); had_error = true; } }
                    Err(e) => { eprintln!("fmt: {}: {}", path.display(), e); had_error = true; }
                }
            }
        }
    }
    if had_error { ExitCode::from(1) } else { ExitCode::from(0) }
}
