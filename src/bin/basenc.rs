use std::env;
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::Path;

const VERSION: &str = "basenc (sfc coreutils) 0.1.0";
const HELP: &str = "Usage: basenc [OPTION]... [FILE]\n\
Encode or decode FILE (standard input by default) with the selected encoding.\n\
\n\
      --base64       encode with Base64 (the default)\n\
      --base64url    encode with URL-safe Base64\n\
      --base32       encode with Base32\n\
      --base32hex    encode with extended hex Base32\n\
      --base16       encode with Base16\n\
  -d, --decode       decode data\n\
      --help     display this help and exit\n\
      --version  output version information and exit";

#[derive(Clone, Copy)]
struct Encoding {
    name: &'static str,
    alphabet: &'static [u8],
    bits: u32,
    group: usize,
    pad: bool,
}

const BASE64: Encoding = Encoding {
    name: "base64",
    alphabet: b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/",
    bits: 6,
    group: 4,
    pad: true,
};
const BASE64URL: Encoding = Encoding {
    name: "base64url",
    alphabet: b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_",
    bits: 6,
    group: 4,
    pad: true,
};
const BASE32: Encoding = Encoding {
    name: "base32",
    alphabet: b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567",
    bits: 5,
    group: 8,
    pad: true,
};
const BASE32HEX: Encoding = Encoding {
    name: "base32hex",
    alphabet: b"0123456789ABCDEFGHIJKLMNOPQRSTUV",
    bits: 5,
    group: 8,
    pad: true,
};
const BASE16: Encoding = Encoding {
    name: "base16",
    alphabet: b"0123456789ABCDEF",
    bits: 4,
    group: 2,
    pad: false,
};

fn encoding_for(option: &str) -> Option<Encoding> {
    match option {
        "--base64" => Some(BASE64),
        "--base64url" => Some(BASE64URL),
        "--base32" => Some(BASE32),
        "--base32hex" => Some(BASE32HEX),
        "--base16" => Some(BASE16),
        _ => None,
    }
}

fn encode(data: &[u8], enc: &Encoding) -> Vec<u8> {
    let mask = (1u32 << enc.bits) - 1;
    let mut out = Vec::with_capacity((data.len() * 8 + enc.bits as usize - 1) / enc.bits as usize + 4);
    let mut acc = 0u32;
    let mut bits = 0u32;

    for &byte in data {
        acc = (acc << 8) | byte as u32;
        bits += 8;
        while bits >= enc.bits {
            bits -= enc.bits;
            out.push(enc.alphabet[((acc >> bits) & mask) as usize]);
        }
    }
    if bits > 0 {
        out.push(enc.alphabet[((acc << (enc.bits - bits)) & mask) as usize]);
    }
    if enc.pad {
        let rem = out.len() % enc.group;
        if rem != 0 {
            for _ in rem..enc.group {
                out.push(b'=');
            }
        }
    }
    out
}

fn decode(data: &[u8], enc: &Encoding) -> Option<Vec<u8>> {
    let mut map = [None; 256];
    for (idx, &ch) in enc.alphabet.iter().enumerate() {
        map[ch as usize] = Some(idx as u8);
    }
    if enc.name == "base16" {
        for ch in b'a'..=b'f' {
            map[ch as usize] = Some(ch - b'a' + 10);
        }
    }

    let mut acc = 0u32;
    let mut bits = 0u32;
    let mut out = Vec::new();
    let mut saw_pad = false;

    for &ch in data {
        if ch.is_ascii_whitespace() {
            continue;
        }
        if ch == b'=' {
            saw_pad = true;
            continue;
        }
        if saw_pad {
            return None;
        }
        let value = map[ch as usize]? as u32;
        acc = (acc << enc.bits) | value;
        bits += enc.bits;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Some(out)
}

fn main() -> io::Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut decode_mode = false;
    let mut enc = BASE64;
    let mut file_path: Option<String> = None;

    for arg in args {
        if let Some(found) = encoding_for(&arg) {
            enc = found;
        } else {
            match arg.as_str() {
                "-d" | "--decode" => decode_mode = true,
                "--help" => {
                    println!("{}", HELP);
                    return Ok(());
                }
                "--version" => {
                    println!("{}", VERSION);
                    return Ok(());
                }
                "-" => file_path = Some(arg),
                _ if arg.starts_with('-') => {
                    eprintln!("basenc: unrecognized option '{}'", arg);
                    std::process::exit(1);
                }
                _ => file_path = Some(arg),
            }
        }
    }

    let mut buffer = Vec::new();
    match file_path {
        Some(ref path) if path != "-" => {
            File::open(Path::new(path))?.read_to_end(&mut buffer)?;
        }
        _ => {
            io::stdin().read_to_end(&mut buffer)?;
        }
    }

    let mut stdout = io::stdout().lock();
    if decode_mode {
        match decode(&buffer, &enc) {
            Some(decoded) => stdout.write_all(&decoded)?,
            None => {
                eprintln!("basenc: invalid input");
                std::process::exit(1);
            }
        }
    } else {
        let encoded = encode(&buffer, &enc);
        for chunk in encoded.chunks(76) {
            stdout.write_all(chunk)?;
            stdout.write_all(b"\n")?;
        }
    }
    Ok(())
}
