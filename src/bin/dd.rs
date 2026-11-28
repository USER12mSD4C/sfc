use std::env;
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::Path;
use std::time::Instant;

fn parse_size(s: &str) -> Option<u64> {
    let s = s.trim();
    let (num_str, multiplier) = if let Some(rest) = s.strip_suffix("KiB") {
        (rest, 1024u64)
    } else if let Some(rest) = s.strip_suffix("MiB") {
        (rest, 1024 * 1024)
    } else if let Some(rest) = s.strip_suffix("GiB") {
        (rest, 1024 * 1024 * 1024)
    } else if let Some(rest) = s.strip_suffix("KB") {
        (rest, 1000)
    } else if let Some(rest) = s.strip_suffix("MB") {
        (rest, 1_000_000)
    } else if let Some(rest) = s.strip_suffix("GB") {
        (rest, 1_000_000_000)
    } else if s.ends_with('K') || s.ends_with('k') {
        (&s[..s.len() - 1], 1024)
    } else if s.ends_with('M') || s.ends_with('m') {
        (&s[..s.len() - 1], 1024 * 1024)
    } else if s.ends_with('G') || s.ends_with('g') {
        (&s[..s.len() - 1], 1024 * 1024 * 1024)
    } else {
        (s, 1)
    };
    num_str.parse::<u64>().ok().and_then(|v| v.checked_mul(multiplier))
}

fn io_msg(e: &io::Error) -> String {
    let msg = e.to_string();
    match msg.rfind(" (os error ") {
        Some(i) if msg.ends_with(')') => msg[..i].to_string(),
        _ => msg,
    }
}

fn run() -> io::Result<i32> {
    let mut input_path: Option<String> = None;
    let mut output_path: Option<String> = None;
    let mut ibs: u64 = 512;
    let mut obs: u64 = 512;
    let mut count: Option<u64> = None;
    let mut skip: u64 = 0;
    let mut seek: u64 = 0;
    let mut status_none = false;
    let mut noxfer = false;
    let mut convs: Vec<String> = Vec::new();

    for arg in env::args_os().skip(1) {
        let s = arg.to_string_lossy();
        let (key, value) = match s.split_once('=') {
            Some(pair) => pair,
            None => {
                eprintln!("dd: unrecognized operand '{}'", s);
                return Ok(1);
            }
        };
        match key {
            "if" => input_path = Some(value.to_string()),
            "of" => output_path = Some(value.to_string()),
            "bs" => {
                let size = parse_size(value).unwrap_or(0);
                if size == 0 {
                    eprintln!("dd: invalid block size '{}'", value);
                    return Ok(1);
                }
                ibs = size;
                obs = size;
            }
            "ibs" | "obs" => {
                let size = parse_size(value).unwrap_or(0);
                if size == 0 {
                    eprintln!("dd: invalid block size '{}'", value);
                    return Ok(1);
                }
                if key == "ibs" {
                    ibs = size;
                } else {
                    obs = size;
                }
            }
            "count" => {
                count = Some(match parse_size(value) {
                    Some(v) => v,
                    None => {
                        eprintln!("dd: invalid number '{}'", value);
                        return Ok(1);
                    }
                });
            }
            "skip" => skip = parse_size(value).unwrap_or(0),
            "seek" => seek = parse_size(value).unwrap_or(0),
            "status" => match value {
                "none" => status_none = true,
                "noxfer" => noxfer = true,
                _ => {}
            },
            "conv" => {
                for c in value.split(',') {
                    convs.push(c.to_string());
                }
            }
            _ => {
                eprintln!("dd: unrecognized operand '{}'", s);
                return Ok(1);
            }
        }
    }

    let mut reader: Box<dyn Read> = if let Some(ref path) = input_path {
        match File::open(Path::new(path)) {
            Ok(f) => Box::new(f),
            Err(e) => {
                eprintln!("dd: failed to open '{}': {}", path, io_msg(&e));
                return Ok(1);
            }
        }
    } else {
        Box::new(io::stdin())
    };

    if convs.iter().any(|c| c == "ucase") && convs.iter().any(|c| c == "lcase") {
        eprintln!("dd: cannot combine lcase and ucase");
        return Ok(1);
    }
    let no_trunc = convs.iter().any(|c| c == "notrunc");
    let transform = convs.iter().any(|c| c == "ucase" || c == "lcase");
    let mut writer: Box<dyn Write> = if let Some(ref path) = output_path {
        match OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(!no_trunc)
            .open(Path::new(path))
        {
            Ok(f) => Box::new(f),
            Err(e) => {
                eprintln!("dd: failed to open '{}': {}", path, io_msg(&e));
                return Ok(1);
            }
        }
    } else {
        Box::new(io::stdout())
    };

    let start = Instant::now();
    if skip > 0 {
        let mut buf = vec![0u8; 64 * 1024];
        let mut remaining = skip.saturating_mul(ibs);
        while remaining > 0 {
            let n = remaining.min(buf.len() as u64) as usize;
            match reader.read(&mut buf[..n]) {
                Ok(0) | Err(_) => break,
                Ok(n) => remaining -= n as u64,
            }
        }
    }
    if seek > 0 {
        let zeros = vec![0u8; 64 * 1024];
        let mut remaining = seek.saturating_mul(obs);
        while remaining > 0 {
            let n = remaining.min(zeros.len() as u64) as usize;
            writer.write_all(&zeros[..n])?;
            remaining -= n as u64;
        }
    }

    let mut buffer = vec![0u8; ibs.min(usize::MAX as u64) as usize];
    let mut blocks = 0u64;
    let mut bytes = 0u64;
    loop {
        if count.map_or(false, |c| blocks >= c) {
            break;
        }
        let n = reader.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        if transform {
            let mut data = buffer[..n].to_vec();
            for conv in &convs {
                match conv.as_str() {
                    "ucase" => {
                        for b in &mut data {
                            *b = b.to_ascii_uppercase();
                        }
                    }
                    "lcase" => {
                        for b in &mut data {
                            *b = b.to_ascii_lowercase();
                        }
                    }
                    _ => {}
                }
            }
            writer.write_all(&data)?;
        } else {
            writer.write_all(&buffer[..n])?;
        }
        blocks += 1;
        bytes += n as u64;
    }
    writer.flush()?;

    if !status_none {
        eprintln!("{}+0 records in", blocks);
        eprintln!("{}+0 records out", blocks);
        if !noxfer {
            let secs = start.elapsed().as_secs_f64();
            eprintln!(
                "{} bytes copied, {:.4} s, {:.0} kB/s",
                bytes,
                secs,
                if secs > 0.0 { bytes as f64 / secs / 1000.0 } else { 0.0 }
            );
        }
    }
    Ok(0)
}

fn main() -> io::Result<()> {
    let code = run()?;
    if code != 0 {
        std::process::exit(code);
    }
    Ok(())
}
