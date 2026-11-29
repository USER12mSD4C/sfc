use std::env;
use std::io::{self, Read, Write};

const HELP: &str = "Usage: tr [OPTION]... SET1 [SET2]\nTranslate, squeeze, and/or delete characters from standard input,\nwriting to standard output.\n\n  -c, -C, --complement\n                      use the complement of SET1\n  -d, --delete        delete characters in SET1, do not translate\n  -s, --squeeze-repeats\n                      replace each input sequence of a repeated character\n                      that is listed in SET1 with a single occurrence\n  -t, --truncate-set1 first truncate SET1 to length of SET2\n      --help          display this help and exit\n      --version       output version information and exit\n";
const VERSION: &str = "tr (sfc) 1.6.0\n";

fn char_class(name: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    match name {
        b"alpha" => { out.extend(b'A'..=b'Z'); out.extend(b'a'..=b'z'); }
        b"digit" => out.extend(b'0'..=b'9'),
        b"alnum" => { out.extend(b'0'..=b'9'); out.extend(b'A'..=b'Z'); out.extend(b'a'..=b'z'); }
        b"lower" => out.extend(b'a'..=b'z'),
        b"upper" => out.extend(b'A'..=b'Z'),
        b"space" => out.extend([0x09, 0x0a, 0x0b, 0x0c, 0x0d, 0x20]),
        b"blank" => out.extend([0x09, 0x20]),
        b"punct" => {
            out.extend(b'!'..=b'/');
            out.extend(b':'..=b'@');
            out.extend(b'['..=b'`');
            out.extend(b'{'..=b'~');
        }
        b"print" => out.extend(0x20..=0x7e),
        b"graph" => out.extend(0x21..=0x7e),
        b"cntrl" => { out.extend(0x00..=0x1f); out.push(0x7f); }
        b"xdigit" => { out.extend(b'0'..=b'9'); out.extend(b'A'..=b'F'); out.extend(b'a'..=b'f'); }
        _ => {}
    }
    out
}

// Parse one escape sequence starting at `i` (which points at '\\' or a raw
// character). Returns the byte value and the index after the sequence.
fn parse_char(arg: &[u8], i: usize) -> (u8, usize) {
    if arg[i] != b'\\' || i + 1 >= arg.len() {
        return (arg[i], i + 1);
    }
    match arg[i + 1] {
        b'n' => (b'\n', i + 2),
        b't' => (b'\t', i + 2),
        b'r' => (b'\r', i + 2),
        b'v' => (0x0b, i + 2),
        b'f' => (0x0c, i + 2),
        b'a' => (0x07, i + 2),
        b'b' => (0x08, i + 2),
        b'\\' => (b'\\', i + 2),
        // GNU tr reads \NNN as one to three octal digits, counting the digit
        // immediately after the backslash.  So \101 is 'A' but \0101 is
        // backspace (octal 010) followed by a literal '1'.
        b'0'..=b'7' => {
            let mut val = (arg[i + 1] - b'0') as u16;
            let mut j = i + 2;
            let mut count = 1;
            while j < arg.len() && count < 3 && (b'0'..=b'7').contains(&arg[j]) {
                val = val * 8 + (arg[j] - b'0') as u16;
                j += 1;
                count += 1;
            }
            (val as u8, j)
        }
        // GNU coreutils 9.11 does not implement \xHH: \x is just a literal x.
        c => (c, i + 2),
    }
}

struct ParsedSet {
    chars: Vec<u8>,
    // [char * count] with no explicit count: repeat to match the other set.
    repeat: Option<(u8, Option<usize>)>,
}

// One parsed element of a set.  `single` is present when the element denotes
// exactly one byte, which makes it usable as a range endpoint.
struct SetItem {
    expanded: Vec<u8>,
    single: Option<u8>,
    next: usize,
}

fn find_closing(arg: &[u8], start: usize, needle: &[u8]) -> Option<usize> {
    arg[start..].windows(needle.len()).position(|w| w == needle)
}

fn parse_item(arg: &[u8], i: usize) -> Result<SetItem, String> {
    // [=CHAR=] equivalence class.  In the C locale each character is its own
    // equivalence class, so this expands to the single character.
    if arg[i] == b'[' && i + 1 < arg.len() && arg[i + 1] == b'=' {
        if let Some(rel) = find_closing(arg, i + 2, b"=]") {
            let content = &arg[i + 2..i + 2 + rel];
            if !content.is_empty() {
                let (c, used) = parse_char(content, 0);
                if used == content.len() {
                    // GNU does not accept an equivalence class as a range
                    // endpoint; a following '-' is treated literally.
                    return Ok(SetItem {
                        expanded: vec![c],
                        single: None,
                        next: i + 2 + rel + 2,
                    });
                }
            }
        }
    }

    // [:name:] character class.  Unknown names are errors in GNU tr.
    if arg[i] == b'[' && i + 1 < arg.len() && arg[i + 1] == b':' {
        if let Some(rel) = find_closing(arg, i + 2, b":]") {
            let class = &arg[i + 2..i + 2 + rel];
            let chars = char_class(class);
            if chars.is_empty() {
                return Err(format!(
                    "invalid character class '{}'",
                    String::from_utf8_lossy(class)
                ));
            }
            return Ok(SetItem {
                expanded: chars,
                single: None,
                next: i + 2 + rel + 2,
            });
        }
    }

    if arg[i] == b'\\' && i + 1 < arg.len() {
        let (c, next) = parse_char(arg, i);
        return Ok(SetItem {
            expanded: vec![c],
            single: Some(c),
            next,
        });
    }

    Ok(SetItem {
        expanded: vec![arg[i]],
        single: Some(arg[i]),
        next: i + 1,
    })
}

fn parse_repeat_count(digits: &[u8]) -> Result<usize, String> {
    // GNU tr treats the repeat count as octal when it starts with '0'.
    let radix: u32 = if digits.first() == Some(&b'0') { 8 } else { 10 };
    let mut n: usize = 0;
    for &d in digits {
        let v = (d - b'0') as u32;
        if v >= radix {
            return Err("invalid repeat count".into());
        }
        n = n.saturating_mul(radix as usize).saturating_add(v as usize);
    }
    Ok(n)
}

fn parse_set(arg: &[u8], is_set1: bool) -> Result<ParsedSet, String> {
    let mut expanded = Vec::new();
    let mut repeat = None;
    let mut i = 0;
    while i < arg.len() {
        // [c*N] repeat notation is only allowed in SET2.
        if arg[i] == b'[' && i + 2 < arg.len() {
            let (c, after_c) = parse_char(arg, i + 1);
            if after_c < arg.len() && arg[after_c] == b'*' {
                let mut j = after_c + 1;
                while j < arg.len() && arg[j].is_ascii_digit() {
                    j += 1;
                }
                if j < arg.len() && arg[j] == b']' {
                    if is_set1 {
                        return Err("the [c*] repeat construct may not appear in string1".into());
                    }
                    let digits = &arg[after_c + 1..j];
                    let count = if digits.is_empty() {
                        None
                    } else {
                        Some(parse_repeat_count(digits)?)
                    };
                    repeat = Some((c, count));
                    i = j + 1;
                    continue;
                }
            }
        }

        let item = parse_item(arg, i)?;
        // Ranges may use escaped endpoints because they parse to a single
        // byte; multi-byte classes and equivalence classes are literal here.
        if let Some(start) = item.single {
            if item.next + 1 < arg.len() && arg[item.next] == b'-' {
                let end_item = parse_item(arg, item.next + 1)?;
                if let Some(end) = end_item.single {
                    if start > end {
                        return Err(format!(
                            "range-endpoints of '{}-{}' are in reverse collating sequence order",
                            start as char, end as char
                        ));
                    }
                    expanded.extend(start..=end);
                    i = end_item.next;
                    continue;
                }
            }
        }
        expanded.extend(item.expanded);
        i = item.next;
    }
    Ok(ParsedSet { chars: expanded, repeat })
}

fn expand_repeat(set: &mut ParsedSet, target_len: usize) {
    if let Some((c, count)) = set.repeat.take() {
        let n = count.unwrap_or_else(|| target_len.saturating_sub(set.chars.len()));
        for _ in 0..n { set.chars.push(c); }
    }
}

fn complement_set(set: &[u8]) -> Vec<u8> {
    let mut present = [false; 256];
    for &b in set { present[b as usize] = true; }
    (0..=255).filter(|&b| !present[b as usize]).map(|b| b as u8).collect()
}

fn bool_set(set: &[u8]) -> [bool; 256] {
    let mut table = [false; 256];
    for &b in set { table[b as usize] = true; }
    table
}

struct Flags {
    delete: bool,
    complement: bool,
    squeeze: bool,
    truncate: bool,
}

fn main() -> io::Result<()> {
    let args: Vec<_> = env::args_os().collect();
    let mut flags = Flags { delete: false, complement: false, squeeze: false, truncate: false };
    let mut raw_sets: Vec<Vec<u8>> = Vec::new();
    let mut end_of_opts = false;

    let mut parse_operand = |s: &std::ffi::OsStr| -> Result<(), String> {
        raw_sets.push(s.to_string_lossy().as_bytes().to_vec());
        Ok(())
    };

    let mut i = 1;
    while i < args.len() {
        let s = args[i].to_string_lossy().to_string();
        if !end_of_opts && s.starts_with('-') && s.len() > 1 {
            match s.as_ref() {
                "--" => end_of_opts = true,
                "--help" => { print!("{HELP}"); return Ok(()); }
                "--version" => { print!("{VERSION}"); return Ok(()); }
                "-c" | "-C" | "--complement" => flags.complement = true,
                "-d" | "--delete" => flags.delete = true,
                "-s" | "--squeeze-repeats" => flags.squeeze = true,
                "-t" | "--truncate-set1" => flags.truncate = true,
                _ if s.starts_with("--delete=") => {
                    flags.delete = true;
                    let _ = parse_operand(std::ffi::OsStr::new(&s["--delete=".len()..]));
                }
                _ if s.starts_with("--truncate-set1=") => {
                    flags.truncate = true;
                    let _ = parse_operand(std::ffi::OsStr::new(&s["--truncate-set1=".len()..]));
                }
                _ if s.starts_with('-') && s.len() > 2 => {
                    let mut valid = true;
                    for c in s[1..].chars() {
                        match c {
                            'c' | 'C' => flags.complement = true,
                            'd' => flags.delete = true,
                            's' => flags.squeeze = true,
                            't' => flags.truncate = true,
                            _ => { valid = false; break; }
                        }
                    }
                    if !valid {
                        eprintln!("tr: invalid option: {s}");
                        std::process::exit(1);
                    }
                }
                _ => { eprintln!("tr: invalid option: {s}"); std::process::exit(1); }
            }
        } else if let Err(e) = parse_operand(&args[i]) {
            eprintln!("tr: {}", e);
            std::process::exit(1);
        }
        i += 1;
    }

    // Operand validation mirroring GNU tr.
    if raw_sets.is_empty() {
        eprintln!("tr: missing operand\nTry '{} --help' for more information.", args[0].to_string_lossy());
        std::process::exit(1);
    }
    if raw_sets.len() > 2 {
        let extra = String::from_utf8_lossy(&raw_sets[2]);
        eprintln!("tr: extra operand '{}'\nTry '{} --help' for more information.", extra, args[0].to_string_lossy());
        std::process::exit(1);
    }
    if flags.delete && !flags.squeeze && raw_sets.len() != 1 {
        eprintln!("tr: extra operand '{}'\nOnly one string may be given when deleting without squeezing repeats.\nTry '{} --help' for more information.", String::from_utf8_lossy(&raw_sets[1]), args[0].to_string_lossy());
        std::process::exit(1);
    }
    if !flags.delete && !flags.squeeze && raw_sets.len() < 2 {
        eprintln!("tr: missing operand after '{}'\nTwo strings must be given when translating.\nTry '{} --help' for more information.", String::from_utf8_lossy(&raw_sets[0]), args[0].to_string_lossy());
        std::process::exit(1);
    }
    if flags.delete && flags.squeeze && raw_sets.len() < 2 {
        eprintln!("tr: missing operand after '{}'\nTwo strings must be given when both deleting and squeezing repeats.\nTry '{} --help' for more information.", String::from_utf8_lossy(&raw_sets[0]), args[0].to_string_lossy());
        std::process::exit(1);
    }

    let mut set1 = match parse_set(&raw_sets[0], true) {
        Ok(s) => s,
        Err(e) => { eprintln!("tr: {}", e); std::process::exit(1); }
    };
    let mut set2 = if raw_sets.len() > 1 {
        match parse_set(&raw_sets[1], false) {
            Ok(s) => s,
            Err(e) => { eprintln!("tr: {}", e); std::process::exit(1); }
        }
    } else {
        ParsedSet { chars: Vec::new(), repeat: None }
    };
    // Expand [c*] to match the length of the other set.
    let l1 = set1.chars.len();
    let l2 = set2.chars.len();
    expand_repeat(&mut set1, if set2.repeat.is_some() { l2 } else { l1.max(l2) });
    expand_repeat(&mut set2, l1);
    if flags.delete && flags.squeeze {
        expand_repeat(&mut set2, set1.chars.len());
    }

    let (delete_table, map, squeeze_table): (Option<[bool; 256]>, Option<[u8; 256]>, Option<[bool; 256]>) =
        if flags.delete {
            let del = if flags.complement { complement_set(&set1.chars) } else { set1.chars.clone() };
            let sq = if flags.squeeze {
                if set2.chars.is_empty() { Some(bool_set(&del)) } else { Some(bool_set(&set2.chars)) }
            } else { None };
            (Some(bool_set(&del)), None, sq)
        } else {
            let from = if flags.complement { complement_set(&set1.chars) } else { set1.chars.clone() };
            let to = if set2.chars.is_empty() { from.clone() } else { set2.chars.clone() };
            let mut table = [0u8; 256];
            for j in 0..256 { table[j] = j as u8; }
            let n = if flags.truncate { from.len().min(to.len()) } else { from.len() };
            for j in 0..n {
                let mapped = to.get(j).copied().unwrap_or_else(|| *to.last().unwrap_or(&from[j]));
                table[from[j] as usize] = mapped;
            }
            let sq = if flags.squeeze { Some(bool_set(&to)) } else { None };
            (None, Some(table), sq)
        };

    let stdin = io::stdin();
    let mut reader = stdin.lock();
    let mut stdout = io::stdout().lock();
    let mut buffer = [0u8; 16384];
    let mut prev: Option<u8> = None;

    loop {
        let n = reader.read(&mut buffer)?;
        if n == 0 { break; }
        let mut out = Vec::with_capacity(n);
        for &b in &buffer[..n] {
            let b = if let Some(del) = &delete_table {
                if del[b as usize] { continue; }
                b
            } else {
                map.as_ref().unwrap()[b as usize]
            };
            if let Some(sq) = &squeeze_table {
                if sq[b as usize] && prev == Some(b) { continue; }
            }
            out.push(b);
            prev = Some(b);
        }
        stdout.write_all(&out)?;
    }
    Ok(())
}
