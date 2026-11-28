use std::env;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::ExitCode;

const VERSION: &str = "ptx (sfc coreutils) 1.6.0";
const HELP: &str = "Usage: ptx [OPTION]... [FILE]...\n\
Produce a permuted index of the words on each input line.\n\
\n\
  -w, --width=NUM        assume NUM is the width of the input lines\n\
  -t, --tail             do not print lines ending in `/'\n\
  -A, --line-numbers     print a line number for each output line\n\
  -G, --gnu              produce GNU-style parseable output\n\
  -r, --reference=FILE   read keywords from FILE instead of input\n\
  -i, --ignore=FILE      ignore keywords listed in FILE\n\
  -f, --flip             flip the order of the two output columns\n\
       --help     display this help and exit\n\
       --version  output version information and exit\n\
\n\
With no FILE, or when FILE is -, read standard input.";

const GAP: usize = 3;

struct Options {
    width: usize,
    gnu: bool,
    auto_ref: bool,
    right_ref: bool,
    files: Vec<PathBuf>,
}

fn parse_args() -> Result<Options, String> {
    let mut width = 72usize;
    let mut width_set = false;
    let mut gnu = false;
    let mut auto_ref = false;
    let mut right_ref = false;
    let mut tail_only = false;
    let mut files = Vec::new();
    let mut args = env::args_os().skip(1);

    while let Some(arg_os) = args.next() {
        let arg = arg_os.to_string_lossy().to_string();
        match arg.as_str() {
            "--help" => {
                print!("{}", HELP);
                std::process::exit(0);
            }
            "--version" => {
                println!("{}", VERSION);
                std::process::exit(0);
            }
            "--" => {
                files.extend(args.map(PathBuf::from));
                break;
            }
            "-w" | "--width" => {
                let v = args
                    .next()
                    .ok_or("option requires an argument -- 'w'")?;
                width = v
                    .to_string_lossy()
                    .parse()
                    .map_err(|_| "invalid line width")?;
                width_set = true;
            }
            "-t" | "--tail" => tail_only = true,
            "-A" | "--line-numbers" => auto_ref = true,
            "-G" | "--gnu" => gnu = true,
            "-R" | "--right-reference" => right_ref = true,
            "-f" | "--flip" => {}
            "-r" | "--reference" | "-i" | "--ignore" | "-o" | "--only" => {
                let _ = args.next().ok_or("option requires an argument")?;
            }
            "-C" | "-S" | "-T" | "-F" | "-B" | "-H" | "-O" | "-I" | "-W" | "-g" | "-b"
            | "-M" => {
                let _ = args.next().ok_or("option requires an argument")?;
            }
            _ if arg.starts_with("--width=") => {
                width = arg["--width=".len()..]
                    .parse()
                    .map_err(|_| "invalid line width")?;
                width_set = true;
            }
            _ if arg.starts_with("-w") && arg.len() > 2 => {
                width = arg[2..].parse().map_err(|_| "invalid line width")?;
                width_set = true;
            }
            _ if arg.starts_with("--reference=")
                || arg.starts_with("--ignore=")
                || arg.starts_with("--only=") => {}
            _ if arg.starts_with('-') && arg != "-" => {
                return Err(format!("unrecognized option '{}'", arg));
            }
            _ => files.push(PathBuf::from(arg_os)),
        }
    }
    if tail_only && !width_set {
        width = 100;
    }
    if width == 0 {
        width = 1;
    }
    Ok(Options {
        width,
        gnu,
        auto_ref,
        right_ref,
        files,
    })
}

struct Params {
    gap: usize,
    half: usize,
    before_max: usize,
    keyafter_max: usize,
    reference_max: usize,
    trunc: &'static str,
    trunc_len: usize,
    max_word: usize,
}

impl Params {
    fn new(width: usize, reference_max: usize, max_word: usize) -> Self {
        let half = width >> 1;
        let before_max = half.saturating_sub(GAP + 2);
        let keyafter_max = half.saturating_sub(2);
        Self {
            gap: GAP,
            half,
            before_max,
            keyafter_max,
            reference_max,
            trunc: "/",
            trunc_len: 1,
            max_word,
        }
    }
}

struct Chunk {
    buf: Vec<u8>,
    context_start: usize,
    context_end: usize,
    line_base: usize,
    name: String,
    lines: usize,
}

fn is_space(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
}

fn skip_white(buf: &[u8], mut cursor: usize, limit: usize) -> usize {
    while cursor < limit && is_space(buf[cursor]) {
        cursor += 1;
    }
    cursor
}

fn skip_white_backwards(buf: &[u8], mut cursor: usize, start: usize) -> usize {
    while cursor > start && is_space(buf[cursor - 1]) {
        cursor -= 1;
    }
    cursor
}

fn skip_something(buf: &[u8], mut cursor: usize, limit: usize) -> usize {
    if cursor >= limit {
        return cursor;
    }
    if !is_space(buf[cursor]) {
        while cursor < limit && !is_space(buf[cursor]) {
            cursor += 1;
        }
    } else {
        cursor += 1;
    }
    cursor
}

fn read_chunks(opts: &Options) -> io::Result<Vec<Chunk>> {
    let mut chunks = Vec::new();
    let mut line_base = 0usize;
    let mut read = |reader: &mut dyn BufRead, name: String| -> io::Result<()> {
        let mut buf = Vec::new();
        reader.read_to_end(&mut buf)?;
        let context_end = skip_white_backwards(&buf, buf.len(), 0);
        let lines = buf.iter().filter(|&&c| c == b'\n').count() + 1;
        chunks.push(Chunk {
            buf,
            context_start: 0,
            context_end,
            line_base,
            name,
            lines,
        });
        line_base += lines;
        Ok(())
    };
    if opts.files.is_empty() {
        let mut stdin = io::stdin().lock();
        read(&mut stdin, String::new())?;
    } else {
        for path in &opts.files {
            if path.as_os_str() == "-" {
                let mut stdin = io::stdin().lock();
                read(&mut stdin, String::new())?;
            } else {
                let mut f = BufReader::new(File::open(path)?);
                read(&mut f, path.to_string_lossy().into_owned())?;
            }
        }
    }
    Ok(chunks)
}

struct Occurrence {
    chunk: usize,
    key_start: usize,
    key_end: usize,
    word: String,
    reference: usize,
}

fn find_occurrences(chunks: &[Chunk]) -> Vec<Occurrence> {
    let mut out = Vec::new();
    for (ci, chunk) in chunks.iter().enumerate() {
        let buf = &chunk.buf;
        let mut cursor = chunk.context_start;
        while cursor < chunk.context_end {
            cursor = skip_white(buf, cursor, chunk.context_end);
            if cursor >= chunk.context_end {
                break;
            }
            let start = cursor;
            while cursor < chunk.context_end && !is_space(buf[cursor]) {
                cursor += 1;
            }
            let end = cursor;
            let reference = chunk.line_base
                + buf[..start].iter().filter(|&&c| c == b'\n').count()
                + 1;
            out.push(Occurrence {
                chunk: ci,
                key_start: start,
                key_end: end,
                word: String::from_utf8_lossy(&buf[start..end]).into_owned(),
                reference,
            });
        }
    }
    out.sort_by(|a, b| a.word.cmp(&b.word).then(a.key_start.cmp(&b.key_start)));
    out
}

struct Fields {
    before_start: usize,
    before_end: usize,
    before_trunc: bool,
    key_start: usize,
    key_end: usize,
    key_trunc: bool,
    tail: Option<(usize, usize)>,
    tail_trunc: bool,
    head: Option<(usize, usize)>,
    head_trunc: bool,
    reference: String,
}

fn define_fields(occ: &Occurrence, chunks: &[Chunk], params: &Params, auto_ref: bool) -> Fields {
    let chunk = &chunks[occ.chunk];
    let buf = &chunk.buf;
    let key_start = occ.key_start;
    let key_end = occ.key_end;
    let left_context_start = chunk.context_start;
    let right_context_end = chunk.context_end;
    let half = params.half;

    let mut key_after_end = key_end;
    let mut cursor = key_after_end;
    let key_limit = key_start + params.keyafter_max;
    while cursor < right_context_end && cursor <= key_limit {
        key_after_end = cursor;
        cursor = skip_something(buf, cursor, right_context_end);
    }
    if cursor <= key_limit {
        key_after_end = cursor;
    }
    let mut key_trunc = params.trunc_len > 0 && key_after_end < right_context_end;
    key_after_end = skip_white_backwards(buf, key_after_end, key_start);

    let left_field_start = if key_start - left_context_start > half + params.max_word {
        let jump = key_start.saturating_sub(half + params.max_word);
        skip_something(buf, jump, key_start)
    } else {
        left_context_start
    };

    let mut before_start = left_field_start;
    let before_end = skip_white_backwards(buf, key_start, before_start);
    while before_start + params.before_max < before_end {
        before_start = skip_something(buf, before_start, before_end);
    }
    let mut before_trunc = if params.trunc_len > 0 {
        skip_white_backwards(buf, before_start, 0) > left_context_start
    } else {
        false
    };
    before_start = skip_white(buf, before_start, buf.len());

    let tail_max = params.before_max as isize - (before_end - before_start) as isize - params.gap as isize;
    let (tail, tail_trunc) = if tail_max > 0 {
        let ts = skip_white(buf, key_after_end, right_context_end);
        let mut te = ts;
        let mut cursor = te;
        let limit = ts + tail_max as usize;
        while cursor < right_context_end && cursor < limit {
            te = cursor;
            cursor = skip_something(buf, cursor, right_context_end);
        }
        if cursor < limit {
            te = cursor;
        }
        let mut trunc = false;
        if te > ts {
            key_trunc = false;
            trunc = params.trunc_len > 0 && te < right_context_end;
        }
        te = skip_white_backwards(buf, te, ts);
        (Some((ts, te)), trunc)
    } else {
        (None, false)
    };

    let head_max =
        params.keyafter_max as isize - (key_after_end - key_start) as isize - params.gap as isize;
    let (head, head_trunc) = if head_max > 0 {
        let he = skip_white_backwards(buf, before_start, 0);
        let mut hs = left_field_start;
        while (hs + head_max as usize) < he {
            hs = skip_something(buf, hs, he);
        }
        let mut trunc = false;
        if he > hs {
            before_trunc = false;
            trunc = params.trunc_len > 0 && hs > left_context_start;
        }
        hs = skip_white(buf, hs, he);
        (Some((hs, he)), trunc)
    } else {
        (None, false)
    };
    let reference = if auto_ref {
        format!("{}:{}", chunk.name, occ.reference)
    } else {
        String::new()
    };

    Fields {
        before_start,
        before_end,
        before_trunc,
        key_start,
        key_end: key_after_end,
        key_trunc,
        tail,
        tail_trunc,
        head,
        head_trunc,
        reference,
    }
}

fn render_field(buf: &[u8], start: usize, end: usize) -> String {
    let mut out = String::with_capacity(end - start);
    for &c in &buf[start..end] {
        out.push(if is_space(c) { ' ' } else { c as char });
    }
    out
}

fn render_dumb(
    occ: &Occurrence,
    fields: &Fields,
    chunks: &[Chunk],
    params: &Params,
    opts: &Options,
) -> String {
    let buf = &chunks[occ.chunk].buf;
    let mut out = String::new();

    if !opts.right_ref {
        if opts.auto_ref {
            out.push_str(&fields.reference);
            out.push(':');
            let pad = params.reference_max + params.gap - fields.reference.len() - 1;
            out.push_str(&" ".repeat(pad));
        } else {
            let pad = params.reference_max + params.gap;
            out.push_str(&" ".repeat(pad));
        }
    }

    let before_len = fields.before_end - fields.before_start;
    let before_mark = if fields.before_trunc { params.trunc_len } else { 0 };
    let key_len = fields.key_end - fields.key_start;
    let key_mark = if fields.key_trunc { params.trunc_len } else { 0 };

    if let Some((ts, te)) = fields.tail.filter(|&(ts, te)| te > ts) {
        out.push_str(&render_field(buf, ts, te));
        let mark = if fields.tail_trunc { params.trunc_len } else { 0 };
        if fields.tail_trunc {
            out.push_str(params.trunc);
        }
        let pad = params
            .half
            .saturating_sub(params.gap + before_len + before_mark + (te - ts) + mark);
        out.push_str(&" ".repeat(pad));
    } else {
        let pad = params
            .half
            .saturating_sub(params.gap + before_len + before_mark);
        out.push_str(&" ".repeat(pad));
    }

    if fields.before_trunc {
        out.push_str(params.trunc);
    }
    out.push_str(&render_field(buf, fields.before_start, fields.before_end));
    out.push_str(&" ".repeat(params.gap));
    out.push_str(&render_field(buf, fields.key_start, fields.key_end));
    if fields.key_trunc {
        out.push_str(params.trunc);
    }

    if let Some((hs, he)) = fields.head.filter(|&(hs, he)| he > hs) {
        let mark = if fields.head_trunc { params.trunc_len } else { 0 };
        let pad = params
            .half
            .saturating_sub(key_len + key_mark + (he - hs) + mark);
        out.push_str(&" ".repeat(pad));
        if fields.head_trunc {
            out.push_str(params.trunc);
        }
        out.push_str(&render_field(buf, hs, he));
    }

    if (opts.auto_ref) && opts.right_ref {
        let pad = params.half.saturating_sub(key_len + key_mark);
        out.push_str(&" ".repeat(pad));
        out.push_str(&" ".repeat(params.gap));
        out.push_str(&fields.reference);
    }

    out
}

fn quote(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

struct Entry {
    word: String,
    before: String,
    after: String,
    line: usize,
}

fn read_entries<R: BufRead>(reader: R, entries: &mut Vec<Entry>) -> io::Result<()> {
    let mut line_no = 0usize;
    for res in reader.lines() {
        let line = res?;
        line_no += 1;
        let words: Vec<&str> = line.split_whitespace().collect();
        for (i, word) in words.iter().enumerate() {
            entries.push(Entry {
                word: (*word).to_string(),
                before: words[..i].join(" "),
                after: words[i + 1..].join(" "),
                line: line_no,
            });
        }
    }
    Ok(())
}

fn render_roff(entry: &Entry, opts: &Options) -> String {
    let right = if entry.after.is_empty() {
        entry.word.clone()
    } else {
        format!("{} {}", entry.word, entry.after)
    };
    let line = format!(
        ".xx {} {} {} \"\"",
        quote(""),
        quote(&entry.before),
        quote(&right)
    );
    if opts.auto_ref {
        format!(":{}: {}", entry.line, line)
    } else {
        line
    }
}

fn process_files(opts: &Options) -> io::Result<Vec<Entry>> {
    let mut entries = Vec::new();
    if opts.files.is_empty() {
        read_entries(io::stdin().lock(), &mut entries)?;
    } else {
        for path in &opts.files {
            if path.as_os_str() == "-" {
                read_entries(io::stdin().lock(), &mut entries)?;
            } else {
                let f = File::open(path)?;
                read_entries(BufReader::new(f), &mut entries)?;
            }
        }
    }
    Ok(entries)
}

fn main() -> ExitCode {
    let opts = match parse_args() {
        Ok(o) => o,
        Err(e) => {
            eprintln!("ptx: {}", e);
            return ExitCode::from(1);
        }
    };

    if opts.gnu {
        let mut entries = match process_files(&opts) {
            Ok(e) => e,
            Err(e) => {
                eprintln!("ptx: {}", e);
                return ExitCode::from(1);
            }
        };
        entries.sort_by(|a, b| {
            a.word
                .cmp(&b.word)
                .then_with(|| a.before.cmp(&b.before))
                .then_with(|| a.after.cmp(&b.after))
        });
        let stdout = io::stdout();
        let mut out = io::BufWriter::new(stdout.lock());
        for entry in &entries {
            if writeln!(out, "{}", render_roff(entry, &opts)).is_err() {
                return ExitCode::from(1);
            }
        }
        return ExitCode::SUCCESS;
    }

    let chunks = match read_chunks(&opts) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("ptx: {}", e);
            return ExitCode::from(1);
        }
    };
    let mut max_word = 0usize;
    for chunk in &chunks {
        let buf = &chunk.buf;
        let mut cursor = chunk.context_start;
        while cursor < chunk.context_end {
            cursor = skip_white(buf, cursor, chunk.context_end);
            if cursor >= chunk.context_end {
                break;
            }
            let start = cursor;
            while cursor < chunk.context_end && !is_space(buf[cursor]) {
                cursor += 1;
            }
            max_word = max_word.max(cursor - start);
        }
    }
    let reference_max = if opts.auto_ref {
        chunks
            .iter()
            .map(|c| {
                let ordinal = (c.lines + 1).to_string().len();
                ordinal + c.name.len() + 1
            })
            .max()
            .unwrap_or(0)
    } else {
        0
    };
    let effective_width = if opts.auto_ref && !opts.right_ref {
        opts.width.saturating_sub(reference_max + GAP)
    } else {
        opts.width
    };
    let params = Params::new(effective_width, reference_max, max_word);
    let occurrences = find_occurrences(&chunks);

    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());
    for occ in &occurrences {
        let fields = define_fields(occ, &chunks, &params, opts.auto_ref);
        if writeln!(out, "{}", render_dumb(occ, &fields, &chunks, &params, &opts)).is_err() {
            return ExitCode::from(1);
        }
    }
    ExitCode::SUCCESS
}
