use std::env;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Read};

const PROGRAM: &str = "sha384sum";
const VERSION: &str = "sha384sum (sfc coreutils) 1.6.0";
const ALG: &str = "SHA384";
const HELP: &str = "Usage: sha384sum [OPTION]... [FILE]...\n\
Print SHA384 (384-bit) checksums.\n\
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

struct Sha384 {
    state: [u64; 8],
    buffer: [u8; 128],
    count: u128,
}

impl Sha384 {
    fn new() -> Self {
        Sha384 {
            state: [
                0xcbbb9d5dc1059ed8, 0x629a292a367cd507, 0x9159015a3070dd17, 0x152fecd8f70e5939,
                0x67332667ffc00b31, 0x8eb44a8768581511, 0xdb0c2e0d64f98fa7, 0x47b5481dbefa4fa4,
            ],
            buffer: [0; 128],
            count: 0,
        }
    }

    fn update(&mut self, data: &[u8]) {
        let mut input = data;
        let mut buffer_len = (self.count & 0x7f) as usize;
        self.count += input.len() as u128;

        if buffer_len > 0 {
            let fill = 128 - buffer_len;
            if input.len() >= fill {
                self.buffer[buffer_len..128].copy_from_slice(&input[..fill]);
                let block = self.buffer;
                self.compress(&block);
                input = &input[fill..];
                buffer_len = 0;
            } else {
                self.buffer[buffer_len..buffer_len + input.len()].copy_from_slice(input);
                return;
            }
        }

        while input.len() >= 128 {
            let mut block = [0u8; 128];
            block.copy_from_slice(&input[..128]);
            self.compress(&block);
            input = &input[128..];
        }

        if !input.is_empty() {
            self.buffer[..input.len()].copy_from_slice(input);
        }
        let _ = buffer_len;
    }

    fn finalize(mut self) -> [u8; 64] {
        let bit_len = self.count << 3;
        let buffer_len = (self.count & 0x7f) as usize;

        let mut pad = [0u8; 256];
        pad[0] = 0x80;
        let pad_len = if buffer_len < 112 {
            112 - buffer_len
        } else {
            240 - buffer_len
        };

        for i in 0..16 {
            pad[pad_len + i] = (bit_len >> (120 - i * 8)) as u8;
        }

        self.update(&pad[..pad_len + 16]);

        let mut hash = [0u8; 64];
        for i in 0..8 {
            let bytes = self.state[i].to_be_bytes();
            hash[i * 8..i * 8 + 8].copy_from_slice(&bytes);
        }
        hash
    }

    fn compress(&mut self, block: &[u8; 128]) {
        const K: [u64; 80] = [
            0x428a2f98d728ae22, 0x7137449123ef65cd, 0xb5c0fbcfec4d3b2f, 0xe9b5dba58189dbbc,
            0x3956c25bf348b538, 0x59f111f1b605d019, 0x923f82a4af194f9b, 0xab1c5ed5da6d8118,
            0xd807aa98a3030242, 0x12835b0145706fbe, 0x243185be4ee4b28c, 0x550c7dc3d5ffb4e2,
            0x72be5d74f27b896f, 0x80deb1fe3b1696b1, 0x9bdc06a725c71235, 0xc19bf174cf692694,
            0xe49b69c19ef14ad2, 0xefbe4786384f25e3, 0x0fc19dc68b8cd5b5, 0x240ca1cc77ac9c65,
            0x2de92c6f592b0275, 0x4a7484aa6ea6e483, 0x5cb0a9dcbd41fbd4, 0x76f988da831153b5,
            0x983e5152ee66dfab, 0xa831c66d2db43210, 0xb00327c898fb213f, 0xbf597fc7beef0ee4,
            0xc6e00bf33da88fc2, 0xd5a79147930aa725, 0x06ca6351e003826f, 0x142929670a0e6e70,
            0x27b70a8546d22ffc, 0x2e1b21385c26c926, 0x4d2c6dfc5ac42aed, 0x53380d139d95b3df,
            0x650a73548baf63de, 0x766a0abb3c77b2a8, 0x81c2c92e47edaee6, 0x92722c851482353b,
            0xa2bfe8a14cf10364, 0xa81a664bbc423001, 0xc24b8b70d0f89791, 0xc76c51a30654be30,
            0xd192e819d6ef5218, 0xd69906245565a910, 0xf40e35855771202a, 0x106aa07032bbd1b8,
            0x19a4c116b8d2d0c8, 0x1e376c085141ab53, 0x2748774cdf8eeb99, 0x34b0bcb5e19b48a8,
            0x391c0cb3c5c95a63, 0x4ed8aa4ae3418acb, 0x5b9cca4f7763e373, 0x682e6ff3d6b2b8a3,
            0x748f82ee5defb2fc, 0x78a5636f43172f60, 0x84c87814a1f0ab72, 0x8cc702081a6439ec,
            0x90befffa23631e28, 0xa4506cebde82bde9, 0xbef9a3f7b2c67915, 0xc67178f2e372532b,
            0xca273eceea26619c, 0xd186b8c721c0c207, 0xeada7dd6cde0eb1e, 0xf57d4f7fee6ed178,
            0x06f067aa72176fba, 0x0a637dc5a2c898a6, 0x113f9804bef90dae, 0x1b710b35131c471b,
            0x28db77f523047d84, 0x32caab7b40c72493, 0x3c9ebe0a15c9bebc, 0x431d67c49c100d4c,
            0x4cc5d4becb3e42b6, 0x597f299cfc657e2a, 0x5fcb6fab3ad6faec, 0x6c44198c4a475817,
        ];

        let mut w = [0u64; 80];
        for i in 0..16 {
            let mut bytes = [0u8; 8];
            bytes.copy_from_slice(&block[i * 8..i * 8 + 8]);
            w[i] = u64::from_be_bytes(bytes);
        }

        for i in 16..80 {
            let s0 = w[i - 15].rotate_right(1) ^ w[i - 15].rotate_right(8) ^ (w[i - 15] >> 7);
            let s1 = w[i - 2].rotate_right(19) ^ w[i - 2].rotate_right(61) ^ (w[i - 2] >> 6);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let mut a = self.state[0];
        let mut b = self.state[1];
        let mut c = self.state[2];
        let mut d = self.state[3];
        let mut e = self.state[4];
        let mut f = self.state[5];
        let mut g = self.state[6];
        let mut h = self.state[7];

        for i in 0..80 {
            let s1 = e.rotate_right(14) ^ e.rotate_right(18) ^ e.rotate_right(41);
            let ch = (e & f) ^ (!e & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(28) ^ a.rotate_right(34) ^ a.rotate_right(39);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        self.state[0] = self.state[0].wrapping_add(a);
        self.state[1] = self.state[1].wrapping_add(b);
        self.state[2] = self.state[2].wrapping_add(c);
        self.state[3] = self.state[3].wrapping_add(d);
        self.state[4] = self.state[4].wrapping_add(e);
        self.state[5] = self.state[5].wrapping_add(f);
        self.state[6] = self.state[6].wrapping_add(g);
        self.state[7] = self.state[7].wrapping_add(h);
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
    let mut hasher = Sha384::new();
    let mut buffer = [0u8; 16384];
    loop {
        let n = reader.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
    }
    Ok(hex_string(&hasher.finalize()[..48]))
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
