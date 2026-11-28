use std::env;
use std::fs::File;
use std::io::{self, Read};

const VERSION: &str = "sum (sfc coreutils) 1.6.0";
const HELP: &str = "Usage: sum [OPTION]... [FILE]...\nPrint checksum and block counts for each FILE.\n\n  -r              use BSD sum algorithm, use 1K blocks\n  -s, --sysv      use System V sum algorithm, use 512 bytes blocks\n      --help     display this help and exit\n      --version  output version information and exit\n\nWith no FILE, or when FILE is -, read standard input.";

fn bsd_checksum(data: &[u8]) -> (u16, usize) {
    let mut checksum: u16 = 0;
    for &b in data {
        checksum = (checksum >> 1) + ((checksum & 1) << 15);
        checksum = checksum.wrapping_add(b as u16);
    }
    let blocks = (data.len() + 1023) / 1024;
    (checksum, blocks)
}

fn sysv_checksum(data: &[u8]) -> (u16, usize) {
    let mut s: u32 = 0;
    for &b in data { s = s.wrapping_add(b as u32); }
    let r = (s & 0xffff) + (s >> 16);
    let checksum = ((r & 0xffff) + (r >> 16)) as u16;
    let blocks = (data.len() + 511) / 512;
    (checksum, blocks)
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut sysv = false;
    let mut files: Vec<String> = Vec::new();
    for arg in &args {
        match arg.as_str() {
            "--help" => { println!("{}", HELP); return; }
            "--version" => { println!("{}", VERSION); return; }
            "-r" => { sysv = false; }
            "-s" | "--sysv" => { sysv = true; }
            "--" => {}
            s if s.starts_with('-') && s != "-" => { eprintln!("sum: unrecognized option '{}'", s); std::process::exit(1); }
            _ => files.push(arg.clone()),
        }
    }
    let implicit_stdin = files.is_empty();
    if implicit_stdin { files.push("-".to_string()); }
    let mut failed = false;
    for arg in &files {
        let data = if arg == "-" {
            let mut b = Vec::new();
            if let Err(e) = io::stdin().read_to_end(&mut b) { eprintln!("sum: -: {}", e); failed = true; continue; }
            b
        } else {
            match File::open(arg) {
                Ok(mut f) => { let mut b = Vec::new(); if let Err(e) = f.read_to_end(&mut b) { eprintln!("sum: {}: {}", arg, e); failed = true; continue; } b }
                Err(e) => { eprintln!("sum: {}: {}", arg, e); failed = true; continue; }
            }
        };
        let (sumv, blocks) = if sysv { sysv_checksum(&data) } else { bsd_checksum(&data) };
        // GNU pads the BSD-format checksum and block count, but prints the
        // System V format without padding.
        let prefix = if sysv {
            format!("{} {}", sumv, blocks)
        } else {
            format!("{:05} {:>5}", sumv, blocks)
        };
        if implicit_stdin && arg == "-" {
            println!("{}", prefix);
        } else if arg == "-" {
            println!("{} -", prefix);
        } else {
            println!("{} {}", prefix, arg);
        }
    }
    if failed { std::process::exit(1); }
}
