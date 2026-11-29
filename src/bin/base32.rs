use std::env;
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::Path;

const VERSION: &str = "base32 (sfc coreutils) 1.6.0";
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

fn decode_map() -> [u8; 256] {
    let mut map = [0xffu8; 256];
    for (idx, &b) in CHARS.iter().enumerate() {
        map[b as usize] = idx as u8;
    }
    map
}

// Append the bytes that are fully determined by SYMS, returning the
// unconsumed low bits (which must be zero for a complete base32 block).
fn push_symbols(syms: &[u8], map: &[u8; 256], out: &mut Vec<u8>) -> u32 {
    let mut acc = 0u32;
    let mut bits = 0u32;
    for &b in syms {
        acc = (acc << 5) | map[b as usize] as u32;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1u32 << bits) - 1;
        }
    }
    acc
}

fn leftover_bits(syms: &[u8], map: &[u8; 256]) -> u32 {
    let mut acc = 0u32;
    let mut bits = 0u32;
    for &b in syms {
        acc = (acc << 5) | map[b as usize] as u32;
        bits = (bits + 5) % 8;
        acc &= (1u32 << bits) - 1;
    }
    acc
}

fn decode(data: &[u8], ignore_garbage: bool) -> (Vec<u8>, bool) {
    let map = decode_map();
    let mut sig = Vec::with_capacity(data.len());
    for &b in data {
        if b == b'\n' {
            continue;
        }
        if b == b'=' || map[b as usize] != 0xff {
            sig.push(b);
        } else if !ignore_garbage {
            sig.push(b);
        }
    }

    let mut out = Vec::new();
    let mut pos = 0usize;
    while pos < sig.len() {
        let n = std::cmp::min(8, sig.len() - pos);
        let chunk = &sig[pos..pos + n];

        let mut stop = None;
        for (idx, &b) in chunk.iter().enumerate() {
            if b == b'=' || map[b as usize] == 0xff {
                stop = Some(idx);
                break;
            }
        }

        match stop {
            Some(idx) if chunk[idx] != b'=' && map[chunk[idx] as usize] == 0xff => {
                push_symbols(&chunk[..idx], &map, &mut out);
                return (out, false);
            }
            Some(pad) => {
                if n != 8 {
                    return (out, false);
                }
                push_symbols(&chunk[..pad], &map, &mut out);
                let valid = matches!(pad, 2 | 4 | 5 | 7)
                    && chunk[pad..].iter().all(|&b| b == b'=')
                    && leftover_bits(&chunk[..pad], &map) == 0;
                if !valid {
                    return (out, false);
                }
            }
            None => {
                let leftover = push_symbols(chunk, &map, &mut out);
                // GNU emits the decoded prefix even when the final quantum is
                // incomplete, then reports "invalid input" with rc=1.
                if n != 8 && (!matches!(n, 2 | 4 | 5 | 7) || leftover != 0) {
                    return (out, false);
                }
            }
        }
        pos += n;
    }
    (out, true)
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
        let (decoded, valid) = decode(&buffer, ignore_garbage);
        // GNU writes any decoded prefix before reporting an error.
        stdout.write_all(&decoded)?;
        stdout.flush()?;
        if !valid {
            eprintln!("base32: invalid input");
            std::process::exit(1);
        }
    } else {
        let encoded = encode(&buffer);
        if wrap == 0 { stdout.write_all(&encoded)?; }
        else { let mut idx = 0; while idx < encoded.len() { let end = std::cmp::min(idx + wrap, encoded.len()); stdout.write_all(&encoded[idx..end])?; stdout.write_all(b"\n")?; idx += wrap; } }
    }
    Ok(())
}
