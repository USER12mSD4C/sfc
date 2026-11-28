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
    prefix: String,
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

fn parse_args() -> Result<Options, String> {
    let mut width: usize = 75;
    let mut collapse_spaces = false;
    let mut split_only = false;
    let mut tagged = false;
    let mut prefix = String::new();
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
        } else if arg == "-p" || arg == "--prefix" {
            prefix = args.next().ok_or("option requires an argument -- 'p'")?.to_string_lossy().into_owned();
        } else if let Some(val) = arg.strip_prefix("--prefix=") {
            prefix = val.to_string();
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
                    'p' => {
                        let r: String = chars.collect();
                        prefix = if r.is_empty() {
                            args.next().ok_or("option requires an argument -- 'p'")?.to_string_lossy().into_owned()
                        } else { r };
                    }
                    _ => return Err(format!("invalid option -- '{}'", c)),
                }
            }
        } else {
            files.push(PathBuf::from(arg_os));
        }
    }
    if width == 0 { width = 1; }
    Ok(Options { width, collapse_spaces, split_only, tagged, prefix, files })
}

struct Token {
    word: String,
    sep: String,
    width: usize,
    paren: bool,
    punct: bool,
    period: bool,
    final_word: bool,
}

fn is_punct(c: char) -> bool {
    c.is_ascii_punctuation() || (!c.is_ascii() && !c.is_alphanumeric() && !c.is_whitespace())
}

// Mimic GNU's classification of punctuation attached to a word.
fn word_flags(word: &str) -> (bool, bool, bool) {
    let first = word.chars().next().unwrap_or(' ');
    let paren = matches!(first, '(' | '[' | '\'' | '`' | '"');
    let last = word.chars().last().unwrap_or(' ');
    let punct = is_punct(last);
    let core = word.trim_end_matches(|c| matches!(c, ')' | ']' | '\'' | '"'));
    let period = core.chars().last().map_or(false, |c| matches!(c, '.' | '?' | '!'));
    (paren, punct, period)
}

// Split one input line into words with their preceding whitespace.
fn tokenize_line(line: &str) -> Vec<Token> {
    let mut result: Vec<Token> = Vec::new();
    let mut sep = String::new();
    let mut word = String::new();
    for c in line.chars() {
        if c.is_whitespace() {
            if !word.is_empty() {
                let width = advance_width(0, &word);
                let (paren, punct, period) = word_flags(&word);
                let sep_width = advance_width(0, &sep);
                result.push(Token {
                    word: std::mem::take(&mut word),
                    sep: std::mem::take(&mut sep),
                    width,
                    paren,
                    punct,
                    period,
                    final_word: period && sep_width > 1,
                });
            }
            sep.push(c);
        } else {
            word.push(c);
        }
    }
    if !word.is_empty() {
        let width = advance_width(0, &word);
        let (paren, punct, period) = word_flags(&word);
        let final_word = period && advance_width(0, &sep) > 1;
        result.push(Token {
            word,
            sep,
            width,
            paren,
            punct,
            period,
            final_word,
        });
    }
    result
}

// Cost of being D columns away from the goal; squared as in GNU fmt.
fn square_cost(d: i128) -> i128 {
    let d = d.saturating_mul(10);
    d.saturating_mul(d)
}

fn flush_paragraph<W: Write>(
    paragraph: &mut Vec<String>,
    out: &mut W,
    width: usize,
    collapse_spaces: bool,
    forced_prefix: Option<&str>,
) -> io::Result<()> {
    if paragraph.is_empty() { return Ok(()); }
    let mut tokens: Vec<Token> = Vec::new();
    for (i, text) in paragraph.iter().enumerate() {
        for (j, mut tok) in tokenize_line(text).into_iter().enumerate() {
            // Joining two input lines always uses one blank.
            if i > 0 && j == 0 || collapse_spaces && !(i == 0 && j == 0) {
                tok.sep = " ".to_string();
            }
            tokens.push(tok);
        }
    }
    paragraph.clear();
    if tokens.is_empty() { return Ok(()); }
    if let Some(last) = tokens.last_mut() {
        last.period = true;
        last.final_word = true;
    }

    let indent = match forced_prefix {
        Some(p) => format!("{}{}", p, tokens[0].sep),
        None => tokens[0].sep.clone(),
    };
    let indent_width = advance_width(0, &indent) as i128;
    let n = tokens.len();
    let limit = width as i128;
    // GNU fmt prefers lines about 93.5% of the maximum width, and uses
    // dynamic programming instead of a purely greedy break, so that
    // short final lines are avoided without wrapping other lines early.
    let goal = limit * 187 / 200;
    const INF: i128 = i128::MAX / 8;

    let mut best = vec![INF; n + 1];
    let mut next_break = vec![n; n + 1];
    let mut line_len = vec![limit; n + 1];
    best[n] = 0;

    for start in (0..n).rev() {
        let mut best_cost = INF;
        let mut len = indent_width + tokens[start].width as i128;
        let mut w = start;
        loop {
            w += 1;
            let mut cost = 0i128;
            if w < n {
                cost = cost.saturating_add(square_cost(goal - len));
                if next_break[w] != n {
                    cost = cost.saturating_add(square_cost(len - line_len[w]) / 2);
                }
            }
            cost = cost.saturating_add(best[w]);
            if cost < best_cost {
                best_cost = cost;
                next_break[start] = w;
                line_len[start] = len;
            }
            if w == n { break; }
            let after_sep = advance_width(len as usize, &tokens[w].sep) as i128;
            len = after_sep + tokens[w].width as i128;
            if len > limit { break; }
        }

        let mut base = 4900i128;
        if start > 0 {
            let prev = start - 1;
            if tokens[prev].period {
                if tokens[prev].final_word { base -= 2500; } else { base += 360000; }
            } else if tokens[prev].punct {
                base -= 1600;
            } else if start > 1 && tokens[start - 2].final_word {
                base += 40000 / (tokens[prev].width as i128 + 2);
            }
        }
        if tokens[start].paren {
            base -= 1600;
        } else if tokens[start].final_word {
            base += 22500 / (tokens[start].width as i128 + 2);
        }
        best[start] = best_cost.saturating_add(base);
    }

    let mut pos = 0;
    while pos < n {
        let end = next_break[pos];
        let mut rendered = indent.clone();
        rendered.push_str(&tokens[pos].word);
        for tok in &tokens[pos + 1..end] {
            rendered.push_str(&tok.sep);
            rendered.push_str(&tok.word);
        }
        out.write_all(rendered.as_bytes())?;
        out.write_all(b"\n")?;
        pos = end;
    }
    Ok(())
}

fn process<R: BufRead, W: Write>(
    mut reader: R,
    out: &mut W,
    width: usize,
    collapse_spaces: bool,
    split_only: bool,
    tagged: bool,
    prefix: &str,
) -> io::Result<()> {
    let mut paragraph: Vec<String> = Vec::new();
    let mut para_prefix: Option<String> = None;
    let mut para_indent: Option<String> = None;
    let mut line = String::new();

    loop {
        line.clear();
        let n = reader.read_line(&mut line)?;
        if n == 0 { break; }
        let mut content = line.as_str();
        if content.ends_with('\n') { content = &content[..content.len()-1]; }
        if content.ends_with('\r') { content = &content[..content.len()-1]; }

        if content.trim().is_empty() {
            flush_paragraph(&mut paragraph, out, width, collapse_spaces, para_prefix.as_deref())?;
            para_prefix = None;
            para_indent = None;
            out.write_all(b"\n")?;
        } else if prefix.is_empty() {
            if split_only || tagged {
                let mut one = vec![content.to_string()];
                flush_paragraph(&mut one, out, width, collapse_spaces, None)?;
            } else {
                paragraph.push(content.to_string());
            }
        } else if content.starts_with(prefix) {
            let rest = &content[prefix.len()..];
            let indent: String = rest.chars().take_while(|c| c.is_whitespace()).collect();
            let same_para = para_prefix.as_deref() == Some(prefix)
                && para_indent.as_deref() == Some(indent.as_str())
                && !split_only && !tagged;
            if !same_para {
                flush_paragraph(&mut paragraph, out, width, collapse_spaces, para_prefix.as_deref())?;
                paragraph.clear();
                para_prefix = Some(prefix.to_string());
                para_indent = Some(indent);
            }
            paragraph.push(rest.to_string());
        } else {
            // Without a matching prefix, each line starts its own paragraph.
            flush_paragraph(&mut paragraph, out, width, collapse_spaces, para_prefix.as_deref())?;
            paragraph.clear();
            para_prefix = None;
            para_indent = None;
            let mut one = vec![content.to_string()];
            flush_paragraph(&mut one, out, width, collapse_spaces, None)?;
        }
    }
    flush_paragraph(&mut paragraph, out, width, collapse_spaces, para_prefix.as_deref())?;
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
        if let Err(e) = process(io::stdin().lock(), &mut out, opts.width, opts.collapse_spaces, opts.split_only, opts.tagged, &opts.prefix) { eprintln!("fmt: {}", e); had_error = true; }
    } else {
        for path in &opts.files {
            if path.as_os_str() == "-" {
                if let Err(e) = process(io::stdin().lock(), &mut out, opts.width, opts.collapse_spaces, opts.split_only, opts.tagged, &opts.prefix) { eprintln!("fmt: -: {}", e); had_error = true; }
            } else {
                match File::open(path) {
                    Ok(f) => { if let Err(e) = process(BufReader::new(f), &mut out, opts.width, opts.collapse_spaces, opts.split_only, opts.tagged, &opts.prefix) { eprintln!("fmt: {}: {}", path.display(), e); had_error = true; } }
                    Err(e) => { eprintln!("fmt: {}: {}", path.display(), e); had_error = true; }
                }
            }
        }
    }
    if had_error { ExitCode::from(1) } else { ExitCode::from(0) }
}
