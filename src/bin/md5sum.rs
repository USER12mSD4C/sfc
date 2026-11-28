use std::env;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Read};

const PROGRAM: &str = "md5sum";
const VERSION: &str = "md5sum (sfc coreutils) 1.6.0";
const ALG: &str = "MD5";
const HELP: &str = "Usage: md5sum [OPTION]... [FILE]...\n\
Print MD5 (128-bit) checksums.\n\
\n\
  -b, --binary      read in binary mode (no-op on this platform)\n\
  -c, --check       read checksums from the FILEs and check them\n\
      --tag         create a BSD-style checksum\n\
  -t, --text        read in text mode (default)\n\
  -z, --zero        end each output line with NUL, not newline\n\
      --ignore-missing  don't fail or report status for missing files\n\
  -q, --quiet       don't print OK for each successfully verified file\n\
      --status      don't output anything, status code shows success\n\
      --strict      exit non-zero for improperly formatted checksum lines\n\
      --help     display this help and exit\n\
      --version  output version information and exit\n\
\n\
With no FILE, or when FILE is -, read standard input.";

struct Md5 {
    state: [u32; 4],
    buffer: [u8; 64],
    count: u64,
}

impl Md5 {
    fn new() -> Self {
        Md5 {
            state: [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476],
            buffer: [0; 64],
            count: 0,
        }
    }

    fn update(&mut self, data: &[u8]) {
        let mut input = data;
        let mut buffer_len = (self.count & 0x3f) as usize;
        self.count += input.len() as u64;

        if buffer_len > 0 {
            let fill = 64 - buffer_len;
            if input.len() >= fill {
                self.buffer[buffer_len..64].copy_from_slice(&input[..fill]);
                let block = self.buffer;
                self.compress(&block);
                input = &input[fill..];
                buffer_len = 0;
            } else {
                self.buffer[buffer_len..buffer_len + input.len()].copy_from_slice(input);
                return;
            }
        }

        while input.len() >= 64 {
            let mut block = [0u8; 64];
            block.copy_from_slice(&input[..64]);
            self.compress(&block);
            input = &input[64..];
        }

        if !input.is_empty() {
            self.buffer[..input.len()].copy_from_slice(input);
        }
        let _ = buffer_len;
    }

    fn finalize(mut self) -> [u8; 16] {
        let bit_len = self.count << 3;
        let buffer_len = (self.count & 0x3f) as usize;

        let mut pad = [0u8; 128];
        pad[0] = 0x80;
        let pad_len = if buffer_len < 56 {
            56 - buffer_len
        } else {
            120 - buffer_len
        };

        for i in 0..8 {
            pad[pad_len + i] = (bit_len >> (i * 8)) as u8;
        }

        self.update(&pad[..pad_len + 8]);

        let mut hash = [0u8; 16];
        for i in 0..4 {
            let bytes = self.state[i].to_le_bytes();
            hash[i * 4..i * 4 + 4].copy_from_slice(&bytes);
        }
        hash
    }

    fn compress(&mut self, block: &[u8; 64]) {
        const K: [u32; 64] = [
            0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613,
            0xfd469501, 0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193,
            0xa679438e, 0x49b40821, 0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d,
            0x02441453, 0xd8a1e681, 0xe7d3fbc8, 0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed,
            0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a, 0xfffa3942, 0x8771f681, 0x6d9d6122,
            0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70, 0x289b7ec6, 0xeaa127fa,
            0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665, 0xf4292244,
            0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
            0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb,
            0xeb86d391,
        ];
        const S: [u32; 16] = [
            7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22,
        ];
        const S2: [u32; 16] = [
            5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20,
        ];
        const S3: [u32; 16] = [
            4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23,
        ];
        const S4: [u32; 16] = [
            6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
        ];

        let mut m = [0u32; 16];
        for i in 0..16 {
            m[i] = u32::from_le_bytes([
                block[i * 4],
                block[i * 4 + 1],
                block[i * 4 + 2],
                block[i * 4 + 3],
            ]);
        }

        let mut a = self.state[0];
        let mut b = self.state[1];
        let mut c = self.state[2];
        let mut d = self.state[3];

        for i in 0..64 {
            let (f, g, s) = match i / 16 {
                0 => ((b & c) | (!b & d), i, S[i % 16]),
                1 => ((d & b) | (!d & c), (5 * i + 1) % 16, S2[i % 16]),
                2 => (b ^ c ^ d, (3 * i + 5) % 16, S3[i % 16]),
                _ => (c ^ (b | !d), (7 * i) % 16, S4[i % 16]),
            };
            let sum = a
                .wrapping_add(f)
                .wrapping_add(K[i])
                .wrapping_add(m[g])
                .rotate_left(s);
            a = d;
            d = c;
            c = b;
            b = b.wrapping_add(sum);
        }

        self.state[0] = self.state[0].wrapping_add(a);
        self.state[1] = self.state[1].wrapping_add(b);
        self.state[2] = self.state[2].wrapping_add(c);
        self.state[3] = self.state[3].wrapping_add(d);
    }
}

fn hex_string(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        s.push_str(&format!("{:02x}", b));
    }
    s
}

fn hash_reader<R: Read>(reader: &mut R) -> io::Result<String> {
    let mut hasher = Md5::new();
    let mut buffer = [0u8; 16384];
    loop {
        let n = reader.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
    }
    Ok(hex_string(&hasher.finalize()))
}

fn format_line(hash: &str, name: &str, binary: bool, tag: bool) -> String {
    if tag {
        format!("{} ({}) = {}", ALG, name, hash)
    } else if binary {
        format!("{} *{}", hash, name)
    } else {
        format!("{}  {}", hash, name)
    }
}

fn parse_check_line(line: &str) -> Option<(String, String, bool)> {
    // Returns (hash, name, escaped)
    if line.is_empty() { return None; }
    let mut escaped = false;
    let mut l = line;
    if let Some(rest) = l.strip_prefix('\\') {
        escaped = true;
        l = rest;
    }
    // BSD/tag format: ALG (name) = HASH
    if let Some(open) = l.find(" (") {
        if let Some(close_eq) = l[open+2..].find(") = ") {
            let name = &l[open+2..open+2+close_eq];
            let hash = &l[open+2+close_eq+4..];
            let hash = hash.trim();
            if !hash.is_empty() && hash.bytes().all(|b| b.is_ascii_hexdigit()) && !name.is_empty() {
                let name = if escaped { unescape_filename(name) } else { name.to_string() };
                return Some((hash.to_ascii_lowercase(), name, escaped));
            }
        }
    }
    // GNU format: HASH  name or HASH *name
    let mut parts = l.splitn(2, char::is_whitespace);
    let hash = parts.next()?;
    let rest = parts.next()?;
    if !hash.bytes().all(|b| b.is_ascii_hexdigit()) { return None; }
    let name = if let Some(n) = rest.strip_prefix(" *") { n }
        else if let Some(n) = rest.strip_prefix(" ") { n }
        else if let Some(n) = rest.strip_prefix("*") { n }
        else { rest };
    if name.is_empty() { return None; }
    let name = if escaped { unescape_filename(name) } else { name.to_string() };
    Some((hash.to_ascii_lowercase(), name, escaped))
}

fn unescape_filename(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('\\') => out.push('\\'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some(other) => { out.push('\\'); out.push(other); }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

#[derive(Default)]
struct CheckOptions {
    quiet: bool,
    status: bool,
    zero: bool,
    ignore_missing: bool,
    strict: bool,
}

fn check_reader<R: BufRead>(
    mut reader: R,
    source: &str,
    failed: &mut bool,
    opts: &CheckOptions,
) -> io::Result<()> {
    let mut valid = 0usize;
    let mut malformed = 0usize;
    let mut unreadable = 0usize;
    let mut mismatched = 0usize;
    let mut verified = 0usize;

    let lines: Vec<String> = if opts.zero {
        let mut input = String::new();
        reader.read_to_string(&mut input)?;
        input
            .split('\0')
            .filter(|line| !line.is_empty())
            .map(str::to_owned)
            .collect()
    } else {
        let mut lines = Vec::new();
        for line_res in reader.lines() {
            lines.push(line_res?);
        }
        lines
    };

    for line in lines {
        let Some((expected, name, _escaped)) = parse_check_line(&line) else {
            malformed += 1;
            continue;
        };
        valid += 1;

        let actual = if name == "-" {
            match hash_reader(&mut io::stdin()) {
                Ok(digest) => Some(digest),
                Err(e) => {
                    eprintln!("{PROGRAM}: -: {}", error_text(&e));
                    None
                }
            }
        } else {
            match File::open(&name) {
                Ok(mut file) => match hash_reader(&mut file) {
                    Ok(digest) => Some(digest),
                    Err(e) => {
                        eprintln!("{PROGRAM}: {name}: {}", error_text(&e));
                        None
                    }
                },
                Err(e)
                    if opts.ignore_missing && e.kind() == io::ErrorKind::NotFound =>
                {
                    continue;
                }
                Err(e) => {
                    eprintln!("{PROGRAM}: {name}: {}", error_text(&e));
                    None
                }
            }
        };

        match actual {
            Some(ref digest) if digest.eq_ignore_ascii_case(&expected) => {
                verified += 1;
                if !opts.quiet && !opts.status {
                    println!("{name}: OK");
                }
            }
            None => {
                unreadable += 1;
                *failed = true;
                if !opts.status {
                    println!("{name}: FAILED open or read");
                }
            }
            _ => {
                mismatched += 1;
                *failed = true;
                if !opts.status {
                    println!("{name}: FAILED");
                }
            }
        }
    }

    let shown = if source == "standard input" {
        "'standard input'".to_string()
    } else {
        source.to_string()
    };

    if valid == 0 {
        eprintln!("{PROGRAM}: {shown}: no properly formatted checksum lines found");
        *failed = true;
    } else {
        if malformed > 0 {
            if !opts.status {
                eprintln!(
                    "{PROGRAM}: WARNING: {malformed} line{} improperly formatted",
                    if malformed == 1 { " is" } else { "s are" }
                );
            }
            if opts.strict {
                *failed = true;
            }
        }
        if !opts.status {
            if unreadable > 0 {
                eprintln!(
                    "{PROGRAM}: WARNING: {unreadable} listed file{} could not be read",
                    if unreadable == 1 { "" } else { "s" }
                );
            }
            if mismatched > 0 {
                eprintln!(
                    "{PROGRAM}: WARNING: {mismatched} computed checksum{} did NOT match",
                    if mismatched == 1 { "" } else { "es" }
                );
            }
        }
        if opts.ignore_missing && verified == 0 {
            if !opts.status {
                eprintln!("{PROGRAM}: {shown}: no file was verified");
            }
            *failed = true;
        }
    }
    Ok(())
}

fn emit_line(line: String, zero: bool) {
    if zero {
        print!("{line}\0");
    } else {
        println!("{line}");
    }
}

fn error_text(e: &io::Error) -> String {
    let text = e.to_string();
    match text.find(" (os error ") {
        Some(pos) => text[..pos].to_string(),
        None => text,
    }
}

fn main() -> io::Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut check = false;
    let mut binary = false;
    let mut tag = false;
    let mut zero = false;
    let mut opts = CheckOptions::default();
    let mut files = Vec::new();
    let mut end_of_opts = false;

    for arg in args {
        if !end_of_opts && arg.starts_with('-') && arg.len() > 1 {
            match arg.as_str() {
                "--" => end_of_opts = true,
                "-c" | "--check" => check = true,
                "-b" | "--binary" => binary = true,
                "-t" | "--text" => binary = false,
                "-q" | "--quiet" => opts.quiet = true,
                "--status" => opts.status = true,
                "-z" | "--zero" => {
                    zero = true;
                    opts.zero = true;
                }
                "--ignore-missing" => opts.ignore_missing = true,
                "--strict" => opts.strict = true,
                "--tag" => tag = true,
                _ if arg.starts_with('-')
                    && !arg.starts_with("--")
                    && arg[1..]
                        .chars()
                        .all(|c| matches!(c, 'b' | 'c' | 't' | 'q' | 'z')) =>
                {
                    for c in arg[1..].chars() {
                        match c {
                            'b' => binary = true,
                            'c' => check = true,
                            't' => binary = false,
                            'q' => opts.quiet = true,
                            'z' => {
                                zero = true;
                                opts.zero = true;
                            }
                            _ => unreachable!(),
                        }
                    }
                }
                "--help" => {
                    println!("{}", HELP);
                    return Ok(());
                }
                "--version" => {
                    println!("{}", VERSION);
                    return Ok(());
                }
                _ => {
                    eprintln!("{}: unrecognized option '{}'", PROGRAM, arg);
                    eprintln!("Try '{PROGRAM} --help' for more information.");
                    std::process::exit(1);
                }
            }
        } else {
            files.push(arg);
        }
    }

    if !check
        && (opts.quiet || opts.status || opts.ignore_missing || opts.strict)
    {
        let option = if opts.quiet {
            "--quiet"
        } else if opts.status {
            "--status"
        } else if opts.ignore_missing {
            "--ignore-missing"
        } else {
            "--strict"
        };
        eprintln!(
            "{PROGRAM}: the {option} option is meaningful only when verifying checksums"
        );
        eprintln!("Try '{PROGRAM} --help' for more information.");
        std::process::exit(1);
    }

    let mut failed = false;

    if check {
        if files.is_empty() {
            check_reader(
                BufReader::new(io::stdin()),
                "standard input",
                &mut failed,
                &opts,
            )?;
        } else {
            for name in &files {
                if name == "-" {
                    check_reader(
                        BufReader::new(io::stdin()),
                        "standard input",
                        &mut failed,
                        &opts,
                    )?;
                    continue;
                }
                match File::open(name) {
                    Ok(file) => check_reader(BufReader::new(file), name, &mut failed, &opts)?,
                    Err(e) => {
                        eprintln!("{PROGRAM}: {name}: {}", error_text(&e));
                        failed = true;
                    }
                }
            }
        }
    } else if files.is_empty() {
        let digest = hash_reader(&mut io::stdin())?;
        emit_line(format_line(&digest, "-", binary, tag), zero);
    } else {
        for name in &files {
            if name == "-" {
                match hash_reader(&mut io::stdin()) {
                    Ok(digest) => emit_line(format_line(&digest, "-", binary, tag), zero),
                    Err(e) => {
                        eprintln!("{PROGRAM}: -: {}", error_text(&e));
                        failed = true;
                    }
                }
                continue;
            }
            match File::open(name) {
                Ok(mut file) => match hash_reader(&mut file) {
                    Ok(digest) => emit_line(format_line(&digest, name, binary, tag), zero),
                    Err(e) => {
                        eprintln!("{PROGRAM}: {name}: {}", error_text(&e));
                        failed = true;
                    }
                },
                Err(e) => {
                    eprintln!("{PROGRAM}: {name}: {}", error_text(&e));
                    failed = true;
                }
            }
        }
    }

    if failed {
        std::process::exit(1);
    }
    Ok(())
}
