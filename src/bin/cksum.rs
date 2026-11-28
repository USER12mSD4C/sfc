use std::env;
use std::fs::File;
use std::io::{self, Read};

fn crc32_posix(data: &[u8]) -> u32 {
    const POLY: u32 = 0x04C11DB7;
    let mut crc: u32 = 0;
    for &b in data {
        for i in 0..8 {
            let bit = ((b >> (7 - i)) & 1) as u32;
            let c = (crc >> 31) & 1;
            crc <<= 1;
            if c ^ bit != 0 {
                crc ^= POLY;
            }
        }
    }
    let mut len = data.len();
    while len > 0 {
        let b = (len & 0xff) as u8;
        for i in 0..8 {
            let bit = ((b >> (7 - i)) & 1) as u32;
            let c = (crc >> 31) & 1;
            crc <<= 1;
            if c ^ bit != 0 {
                crc ^= POLY;
            }
        }
        len >>= 8;
    }
    !crc
}

const VERSION: &str = "cksum (sfc coreutils) 0.1.0";
const HELP: &str = "Usage: cksum [FILE]...\n  or:  cksum [OPTION]\nPrint CRC checksum and byte counts of each FILE.\n\n      --help     display this help and exit\n      --version  output version information and exit\n\nWith no FILE, or when FILE is -, read standard input.";

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut files: Vec<String> = Vec::new();
    for arg in &args {
        match arg.as_str() {
            "--help" => { println!("{}", HELP); return; }
            "--version" => { println!("{}", VERSION); return; }
            "--" => {}
            s if s.starts_with('-') && s != "-" => { eprintln!("cksum: unrecognized option '{}'", s); std::process::exit(1); }
            _ => files.push(arg.clone()),
        }
    }
    if files.is_empty() { files.push("-".to_string()); }
    let mut failed = false;
    for arg in &files {
        let (crc, len, name): (u32, usize, Option<&str>) = if arg == "-" {
            let mut buffer = Vec::new();
            if let Err(e) = io::stdin().read_to_end(&mut buffer) { eprintln!("cksum: -: {}", e); failed = true; continue; }
            (crc32_posix(&buffer), buffer.len(), None)
        } else {
            match File::open(arg) {
                Ok(mut file) => {
                    let mut buffer = Vec::new();
                    if let Err(e) = file.read_to_end(&mut buffer) { eprintln!("cksum: {}: {}", arg, e); failed = true; continue; }
                    (crc32_posix(&buffer), buffer.len(), Some(arg.as_str()))
                }
                Err(e) => { eprintln!("cksum: {}: {}", arg, e); failed = true; continue; }
            }
        };
        match name {
            Some(n) => println!("{} {} {}", crc, len, n),
            None => println!("{} {}", crc, len),
        }
    }
    if failed { std::process::exit(1); }
}
