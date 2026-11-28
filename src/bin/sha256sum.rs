use std::env;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Read};

const VERSION: &str = "sha256sum (sfc coreutils) 1.6.0";
const ALG: &str = "SHA256";
const HELP: &str = "Usage: sha256sum [OPTION]... [FILE]...\n\
Print SHA256 (256-bit) checksums.\n\
\n\
  -b, --binary      read in binary mode (no-op on this platform)\n\
  -c, --check       read checksums from the FILEs and check them\n\
      --tag         create a BSD-style checksum\n\
  -t, --text        read in text mode (default)\n\
      --help     display this help and exit\n\
      --version  output version information and exit\n\
\n\
With no FILE, or when FILE is -, read standard input.";

struct Sha256 {
    state: [u32; 8],
    buffer: [u8; 64],
    count: u64,
}

impl Sha256 {
    fn new() -> Self {
        Sha256 {
            state: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
                0x5be0cd19,
            ],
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
                // Копируем буфер на стек во избежание конфликта Borrow Checker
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
        let _ = buffer_len; // Подавляем предупреждение об unused_assignments
    }

    fn finalize(mut self) -> [u8; 32] {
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
            pad[pad_len + i] = (bit_len >> (56 - i * 8)) as u8;
        }

        self.update(&pad[..pad_len + 8]);

        let mut hash = [0u8; 32];
        for i in 0..8 {
            let bytes = self.state[i].to_be_bytes();
            hash[i * 4..i * 4 + 4].copy_from_slice(&bytes);
        }
        hash
    }

    fn compress(&mut self, block: &[u8; 64]) {
        const K: [u32; 64] = [
            0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
            0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
            0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
            0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
            0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
            0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
            0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
            0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
            0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
            0xc67178f2,
        ];

        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                block[i * 4],
                block[i * 4 + 1],
                block[i * 4 + 2],
                block[i * 4 + 3],
            ]);
        }

        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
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

        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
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

fn hex_string(bytes: &[u8; 32]) -> String {
    let mut s = String::with_capacity(64);
    for &b in bytes {
        s.push_str(&format!("{:02x}", b));
    }
    s
}

fn hash_reader<R: Read>(reader: &mut R) -> io::Result<String> {
    let mut hasher = Sha256::new();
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

fn check_reader<R: BufRead>(reader: R, source: &str, failed: &mut bool) -> io::Result<()> {
    let mut valid = 0usize;
    let mut malformed = 0usize;
    let mut unreadable = 0usize;

    for line_res in reader.lines() {
        let line = line_res?;
        let Some((expected, name, _escaped)) = parse_check_line(&line) else {
            malformed += 1;
            continue;
        };
        valid += 1;

        let actual = if name == "-" {
            match hash_reader(&mut io::stdin()) {
                Ok(digest) => Some(digest),
                Err(e) => {
                    eprintln!("sha256sum: -: {}", e);
                    None
                }
            }
        } else {
            match File::open(&name) {
                Ok(mut file) => match hash_reader(&mut file) {
                    Ok(digest) => Some(digest),
                    Err(e) => {
                        eprintln!("sha256sum: {}: {}", name, e);
                        None
                    }
                },
                Err(e) => {
                    eprintln!("sha256sum: {}: {}", name, e);
                    None
                }
            }
        };

        match actual {
            Some(ref digest) if digest.eq_ignore_ascii_case(&expected) => println!("{}: OK", name),
            None => {
                println!("{}: FAILED open or read", name);
                unreadable += 1;
                *failed = true;
            }
            _ => {
                println!("{}: FAILED", name);
                *failed = true;
            }
        }
    }

    if valid == 0 {
        let shown = if source == "standard input" {
            "'standard input'".to_string()
        } else {
            source.to_string()
        };
        eprintln!("sha256sum: {}: no properly formatted checksum lines found", shown);
        *failed = true;
    } else if malformed > 0 {
        eprintln!(
            "sha256sum: WARNING: {} line{} improperly formatted",
            malformed,
            if malformed == 1 { " is" } else { "s are" }
        );
        *failed = true;
    }
    if unreadable > 0 {
        eprintln!(
            "sha256sum: WARNING: {} listed file{} could not be read",
            unreadable,
            if unreadable == 1 { "" } else { "s" }
        );
    }
    Ok(())
}

fn main() -> io::Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut check = false;
    let mut binary = false;
    let mut tag = false;
    let mut files = Vec::new();
    let mut end_of_opts = false;

    for arg in args {
        if !end_of_opts && arg.starts_with('-') && arg.len() > 1 {
            match arg.as_str() {
                "--" => end_of_opts = true,
                "-c" | "--check" => check = true,
                "-b" | "--binary" => binary = true,
                "-t" | "--text" => binary = false,
                "--tag" => tag = true,
                _ if arg.starts_with('-')
                    && !arg.starts_with("--")
                    && arg[1..].chars().all(|c| matches!(c, 'b' | 'c' | 't')) =>
                {
                    for c in arg[1..].chars() {
                        match c {
                            'b' => binary = true,
                            'c' => check = true,
                            't' => binary = false,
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
                    eprintln!("sha256sum: unrecognized option '{}'", arg);
                    std::process::exit(1);
                }
            }
        } else {
            files.push(arg);
        }
    }

    let mut failed = false;

    if check {
        if files.is_empty() {
            check_reader(BufReader::new(io::stdin()), "standard input", &mut failed)?;
        } else {
            for name in &files {
                if name == "-" {
                    check_reader(BufReader::new(io::stdin()), "standard input", &mut failed)?;
                    continue;
                }
                match File::open(name) {
                    Ok(file) => check_reader(BufReader::new(file), name, &mut failed)?,
                    Err(e) => {
                        eprintln!("sha256sum: {}: {}", name, e);
                        failed = true;
                    }
                }
            }
        }
    } else if files.is_empty() {
        let digest = hash_reader(&mut io::stdin())?;
        println!("{}", format_line(&digest, "-", binary, tag));
    } else {
        for name in &files {
            if name == "-" {
                match hash_reader(&mut io::stdin()) {
                    Ok(digest) => println!("{}", format_line(&digest, "-", binary, tag)),
                    Err(e) => {
                        eprintln!("sha256sum: -: {}", e);
                        failed = true;
                    }
                }
                continue;
            }
            match File::open(name) {
                Ok(mut file) => match hash_reader(&mut file) {
                    Ok(digest) => println!("{}", format_line(&digest, name, binary, tag)),
                    Err(e) => {
                        eprintln!("sha256sum: {}: {}", name, e);
                        failed = true;
                    }
                },
                Err(e) => {
                    eprintln!("sha256sum: {}: {}", name, e);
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
