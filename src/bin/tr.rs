use std::env;
use std::io::{self, Read, Write};

const HELP: &str = "Usage: tr [OPTION]... SET1 [SET2]\nTranslate, squeeze, and/or delete characters from standard input,\nwriting to standard output.\n\n  -c, --complement    use the complement of SET1\n  -d, --delete        delete characters in SET1, do not translate\n  -s, --squeeze-repeats\n                      replace each input sequence of a repeated character\n                      that is listed in SET1 with a single occurrence\n  -t, --truncate-set1 first truncate SET1 to length of SET2\n      --help          display this help and exit\n      --version       output version information and exit\n";
const VERSION: &str = "tr (sfc) 0.1.0\n";

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn char_class(name: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    match name {
        b"alpha" => out.extend(b'a'..=b'z'),
        b"digit" => out.extend(b'0'..=b'9'),
        b"alnum" => {
            out.extend(b'0'..=b'9');
            out.extend(b'A'..=b'Z');
            out.extend(b'a'..=b'z');
        }
        b"lower" => out.extend(b'a'..=b'z'),
        b"upper" => out.extend(b'A'..=b'Z'),
        b"space" => out.extend([b' ', b'\t', b'\n', b'\r', 0x0b, 0x0c]),
        b"blank" => out.extend([b' ', b'\t']),
        b"punct" => {
            out.extend(b'!'..=b'/');
            out.extend(b':'..=b'@');
            out.extend(b'['..=b'`');
            out.extend(b'{'..=b'~');
        }
        b"print" => out.extend(0x20..=0x7e),
        b"graph" => out.extend(0x21..=0x7e),
        b"cntrl" => {
            out.extend(0x00..=0x1f);
            out.push(0x7f);
        }
        b"xdigit" => {
            out.extend(b'0'..=b'9');
            out.extend(b'A'..=b'F');
            out.extend(b'a'..=b'f');
        }
        _ => {}
    }
    out
}

fn parse_set(arg: &[u8]) -> Vec<u8> {
    let mut expanded = Vec::new();
    let mut i = 0;
    while i < arg.len() {
        // Backslash escapes.
        if arg[i] == b'\\' && i + 1 < arg.len() {
            match arg[i + 1] {
                b'n' => {
                    expanded.push(b'\n');
                    i += 2;
                    continue;
                }
                b't' => {
                    expanded.push(b'\t');
                    i += 2;
                    continue;
                }
                b'r' => {
                    expanded.push(b'\r');
                    i += 2;
                    continue;
                }
                b'v' => {
                    expanded.push(0x0b);
                    i += 2;
                    continue;
                }
                b'f' => {
                    expanded.push(0x0c);
                    i += 2;
                    continue;
                }
                b'a' => {
                    expanded.push(0x07);
                    i += 2;
                    continue;
                }
                b'b' => {
                    expanded.push(0x08);
                    i += 2;
                    continue;
                }
                b'\\' => {
                    expanded.push(b'\\');
                    i += 2;
                    continue;
                }
                b'0' => {
                    let mut val = 0u16;
                    let mut j = i + 2;
                    let mut count = 0;
                    while j < arg.len() && count < 3 && (b'0'..=b'7').contains(&arg[j]) {
                        val = val * 8 + (arg[j] - b'0') as u16;
                        j += 1;
                        count += 1;
                    }
                    expanded.push(if count > 0 { val as u8 } else { 0 });
                    i = if count > 0 { j } else { i + 2 };
                    continue;
                }
                b'x' => {
                    let mut val = 0u16;
                    let mut j = i + 2;
                    let mut count = 0;
                    while j < arg.len() && count < 2 {
                        if let Some(v) = hex_val(arg[j]) {
                            val = val * 16 + v as u16;
                            j += 1;
                            count += 1;
                        } else {
                            break;
                        }
                    }
                    if count > 0 {
                        expanded.push(val as u8);
                        i = j;
                    } else {
                        expanded.push(b'x');
                        i += 2;
                    }
                    continue;
                }
                c => {
                    expanded.push(c);
                    i += 2;
                    continue;
                }
            }
        }

        // Character classes [:name:].
        if arg[i] == b'[' && i + 1 < arg.len() && arg[i + 1] == b':' {
            if let Some(rel) = arg[i + 2..]
                .windows(2)
                .position(|w| w == b":]")
            {
                let class = &arg[i + 2..i + 2 + rel];
                let chars = char_class(class);
                if !chars.is_empty() {
                    expanded.extend(chars);
                    i += 2 + rel + 2;
                    continue;
                }
            }
        }

        // Ranges a-z, A-Z, 0-9 (and reversed ranges).
        if i + 2 < arg.len() && arg[i + 1] == b'-' {
            let start = arg[i];
            let end = arg[i + 2];
            if start <= end {
                expanded.extend(start..=end);
            } else {
                expanded.extend((end..=start).rev());
            }
            i += 3;
            continue;
        }

        expanded.push(arg[i]);
        i += 1;
    }
    expanded
}

fn complement_set(set: &[u8]) -> Vec<u8> {
    let mut present = [false; 256];
    for &b in set {
        present[b as usize] = true;
    }
    (0..=255)
        .filter(|&b| !present[b as usize])
        .map(|b| b as u8)
        .collect()
}

fn bool_set(set: &[u8]) -> [bool; 256] {
    let mut table = [false; 256];
    for &b in set {
        table[b as usize] = true;
    }
    table
}

fn main() -> io::Result<()> {
    let args: Vec<_> = env::args_os().collect();
    let mut delete = false;
    let mut complement = false;
    let mut squeeze = false;
    let mut truncate_set = false;
    let mut sets: Vec<Vec<u8>> = Vec::new();
    let mut end_of_opts = false;

    let mut i = 1;
    while i < args.len() {
        let s = args[i].to_string_lossy();
        if !end_of_opts && s.starts_with('-') && s.len() > 1 {
            match s.as_ref() {
                "--" => end_of_opts = true,
                "--help" => {
                    print!("{HELP}");
                    return Ok(());
                }
                "--version" => {
                    print!("{VERSION}");
                    return Ok(());
                }
                "-c" | "--complement" => complement = true,
                "-d" | "--delete" => delete = true,
                "-s" | "--squeeze-repeats" => squeeze = true,
                "-t" | "--truncate-set1" => truncate_set = true,
                _ if s.starts_with("--delete=") => {
                    delete = true;
                    sets.push(parse_set(s["--delete=".len()..].as_bytes()));
                }
                _ if s.starts_with("--truncate-set1=") => {
                    truncate_set = true;
                    sets.push(parse_set(s["--truncate-set1=".len()..].as_bytes()));
                }
                _ if s.starts_with('-') && s.len() > 2 => {
                    // Combined short options: -cds, -ds, etc.
                    let mut valid = true;
                    for c in s[1..].chars() {
                        match c {
                            'c' => complement = true,
                            'd' => delete = true,
                            's' => squeeze = true,
                            't' => truncate_set = true,
                            _ => {
                                valid = false;
                                break;
                            }
                        }
                    }
                    if !valid {
                        eprintln!("tr: invalid option: {s}");
                        std::process::exit(1);
                    }
                }
                _ => {
                    eprintln!("tr: invalid option: {s}");
                    std::process::exit(1);
                }
            }
        } else {
            sets.push(parse_set(s.as_bytes()));
        }
        i += 1;
    }

    if sets.is_empty() {
        eprintln!("Usage: tr [OPTION]... SET1 [SET2]");
        std::process::exit(1);
    }

    let set1 = sets.remove(0);
    let set2 = if sets.is_empty() {
        Vec::new()
    } else {
        sets.remove(0)
    };

    let (delete_table, map, squeeze_table): (Option<[bool; 256]>, Option<[u8; 256]>, Option<[bool; 256]>) =
        if delete {
            let del = if complement {
                complement_set(&set1)
            } else {
                set1.clone()
            };
            let sq = if squeeze && !set2.is_empty() {
                Some(bool_set(&set2))
            } else if squeeze {
                Some(bool_set(&set1))
            } else {
                None
            };
            (Some(bool_set(&del)), None, sq)
        } else {
            let from = if complement {
                complement_set(&set1)
            } else {
                set1.clone()
            };
            let to = if set2.is_empty() { from.clone() } else { set2.clone() };
            let mut table = [0u8; 256];
            for j in 0..256 {
                table[j] = j as u8;
            }
            let n = if truncate_set {
                from.len().min(to.len())
            } else {
                from.len()
            };
            for j in 0..n {
                let mapped = to.get(j).copied().unwrap_or_else(|| *to.last().unwrap_or(&from[j]));
                table[from[j] as usize] = mapped;
            }
            let sq = if squeeze { Some(bool_set(&to)) } else { None };
            (None, Some(table), sq)
        };

    let stdin = io::stdin();
    let mut reader = stdin.lock();
    let mut stdout = io::stdout().lock();
    let mut buffer = [0u8; 16384];
    let mut prev: Option<u8> = None;

    loop {
        let n = reader.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        let mut out = Vec::with_capacity(n);
        for &b in &buffer[..n] {
            let b = if let Some(del) = &delete_table {
                if del[b as usize] {
                    continue;
                }
                b
            } else {
                map.as_ref().unwrap()[b as usize]
            };
            if let Some(sq) = &squeeze_table {
                if sq[b as usize] && prev == Some(b) {
                    continue;
                }
            }
            out.push(b);
            prev = Some(b);
        }
        stdout.write_all(&out)?;
    }
    Ok(())
}
