use std::collections::HashMap;
use std::env;
use std::fs::File;
use std::io::{self, BufRead, BufReader};
use std::path::Path;

fn main() -> io::Result<()> {
    let args: Vec<_> = env::args_os().collect();
    if args.len() < 3 {
        eprintln!("Usage: join <file1> <file2>");
        std::process::exit(1);
    }

    let file1 = BufReader::new(File::open(Path::new(&args[1]))?);
    let file2 = BufReader::new(File::open(Path::new(&args[2]))?);

    let mut map: HashMap<String, Vec<String>> = HashMap::new();

    for line in file1.lines() {
        let line = line?;
        let parts: Vec<String> = line.split_whitespace().map(|s| s.to_string()).collect();
        if let Some(key) = parts.first() {
            map.insert(key.clone(), parts[1..].to_vec());
        }
    }

    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());
    use io::Write;

    for line in file2.lines() {
        let line = line?;
        let parts: Vec<&str> = line.split_whitespace().collect();
        if let Some(&key) = parts.first() {
            if let Some(val1) = map.get(key) {
                // GNU default join: output is join field, then remaining fields of file1, then file2
                // separated by space. If a side has no remaining fields, no extra space.
                write!(out, "{}", key)?;
                for f in val1 {
                    write!(out, " {}", f)?;
                }
                for f in &parts[1..] {
                    write!(out, " {}", f)?;
                }
                writeln!(out)?;
            }
        }
    }
    Ok(())
}
