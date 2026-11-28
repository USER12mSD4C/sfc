use std::env;
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::Path;

const VERSION: &str = "base32 (sfc coreutils) 0.1.0";
const HELP: &str = "Usage: base32 [OPTION]... [FILE]\nBase32 encode or decode FILE, or standard input, to standard output.\n\n  -d, --decode          decode data\n  -i, --ignore-garbage  when decoding, ignore non-alphabet characters\n  -w, --wrap=COLS       wrap encoded lines after COLS character (default 76).\n                        Use 0 to disable line wrapping\n      --help     display this help and exit\n      --version  output version information and exit\n\nWith no FILE, or when FILE is -, read standard input.";

const CHARS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

fn encode(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < data.len() {
        let b0 = data[i];
        let b1 = if i + 1 < data.len() { data[i + 1] } else { 0 };
        let b2 = if i + 2 < data.len() { data[i + 2] } else { 0 };
        let b3 = if i + 3 < data.len() { data[i + 3] } else { 0 };
        let b4 = if i + 4 < data.len() { data[i + 4] } else { 0 };
        let c0 = b0 >> 3;
        let c1 = ((b0 & 7) << 2) | (b1 >> 6);
        let c2 = (b1 >> 1) & 31;
        let c3 = ((b1 & 1) << 4) | (b2 >> 4);
        let c4 = ((b2 & 15) << 1) | (b3 >> 7);
        let c5 = (b3 >> 2) & 31;
        let c6 = ((b3 & 3) << 3) | (b4 >> 5);
        let c7 = b4 & 31;
        out.push(CHARS[c0 as usize]);
        out.push(CHARS[c1 as usize]);
        out.push(if i + 1 < data.len() { CHARS[c2 as usize] } else { b'=' });
        out.push(if i + 1 < data.len() { CHARS[c3 as usize] } else { b'=' });
        out.push(if i + 2 < data.len() { CHARS[c4 as usize] } else { b'=' });
        out.push(if i + 3 < data.len() { CHARS[c5 as usize] } else { b'=' });
        out.push(if i + 3 < data.len() { CHARS[c6 as usize] } else { b'=' });
        out.push(if i + 4 < data.len() { CHARS[c7 as usize] } else { b'=' });
        i += 5;
    }
    out
}

fn decode(data: &[u8], ignore_garbage: bool) -> Option<Vec<u8>> {
    let mut map = [0xffu8; 256];
    for (idx, &b) in CHARS.iter().enumerate() {
        map[b as usize] = idx as u8;
        let lower = (b as char).to_ascii_lowercase() as u8;
        map[lower as usize] = idx as u8;
    }
    let mut clean = Vec::new();
    let mut saw_pad = false;
    for &b in data {
        if b.is_ascii_whitespace() { continue; }
        if b == b'=' { saw_pad = true; clean.push(b); continue; }
        if saw_pad { if ignore_garbage { continue; } return None; }
        if map[b as usize] == 0xff { if ignore_garbage { continue; } return None; }
        clean.push(b);
    }
    while clean.last() == Some(&b'=') { clean.pop(); }
    let mut out = Vec::new();
    let mut i = 0;
    while i < clean.len() {
        let v = |j: usize| -> u32 { if i + j < clean.len() { map[clean[i+j] as usize] as u32 } else { 0 } };
        let c0=v(0); let c1=v(1); let c2=v(2); let c3=v(3); let c4=v(4); let c5=v(5); let c6=v(6); let c7=v(7);
        out.push(((c0 << 3) | (c1 >> 2)) as u8);
        if i + 2 < clean.len() { out.push((((c1 & 3) << 6) | (c2 << 1) | (c3 >> 4)) as u8); }
        if i + 4 < clean.len() { out.push((((c3 & 15) << 4) | (c4 >> 1)) as u8); }
        if i + 5 < clean.len() { out.push((((c4 & 1) << 7) | (c5 << 2) | (c6 >> 3)) as u8); }
        if i + 7 < clean.len() { out.push((((c6 & 7) << 5) | c7) as u8); }
        i += 8;
    }
    Some(out)
}

fn main() -> io::Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut decode_mode = false;
    let mut ignore_garbage = false;
    let mut wrap: usize = 76;
    let mut file_path: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        let s = &args[i];
        if s == "--" { i += 1; if i < args.len() && file_path.is_none() { file_path = Some(args[i].clone()); } i += 1; continue; }
        if s == "--help" { println!("{}", HELP); return Ok(()); }
        if s == "--version" { println!("{}", VERSION); return Ok(()); }
        if s == "-d" || s == "--decode" { decode_mode = true; i += 1; continue; }
        if s == "-i" || s == "--ignore-garbage" { ignore_garbage = true; i += 1; continue; }
        if s == "-w" || s == "--wrap" {
            i += 1;
            if i >= args.len() { eprintln!("base32: option requires an argument -- 'w'"); std::process::exit(1); }
            wrap = args[i].parse().unwrap_or_else(|_| { eprintln!("base32: invalid wrap size: '{}'", args[i]); std::process::exit(1); });
            i += 1; continue;
        }
        if let Some(v) = s.strip_prefix("--wrap=") {
            wrap = v.parse().unwrap_or_else(|_| { eprintln!("base32: invalid wrap size: '{}'", v); std::process::exit(1); });
            i += 1; continue;
        }
        if s.starts_with("-w") && s.len() > 2 {
            wrap = s[2..].parse().unwrap_or_else(|_| { eprintln!("base32: invalid wrap size: '{}'", &s[2..]); std::process::exit(1); });
            i += 1; continue;
        }
        if s.starts_with('-') && s != "-" && s.len() > 1 {
            let mut recognized = true;
            for c in s[1..].chars() { match c { 'd' => decode_mode = true, 'i' => ignore_garbage = true, _ => { recognized = false; break; } } }
            if recognized { i += 1; continue; }
            eprintln!("base32: invalid option -- '{}'", s);
            std::process::exit(1);
        }
        if file_path.is_none() { file_path = Some(s.clone()); }
        i += 1;
    }

    let mut buffer = Vec::new();
    match file_path.as_deref() {
        Some("-") | None => { io::stdin().read_to_end(&mut buffer)?; }
        Some(path) => { File::open(Path::new(path))?.read_to_end(&mut buffer)?; }
    }

    let mut stdout = io::stdout().lock();
    if decode_mode {
        match decode(&buffer, ignore_garbage) {
            Some(decoded) => stdout.write_all(&decoded)?,
            None => { eprintln!("base32: invalid input"); std::process::exit(1); }
        }
    } else {
        let encoded = encode(&buffer);
        if wrap == 0 { stdout.write_all(&encoded)?; }
        else { let mut idx = 0; while idx < encoded.len() { let end = std::cmp::min(idx + wrap, encoded.len()); stdout.write_all(&encoded[idx..end])?; stdout.write_all(b"\n")?; idx += wrap; } }
    }
    Ok(())
}
