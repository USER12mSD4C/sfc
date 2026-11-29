use std::env;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Write};

const PROGRAM: &str = "b2sum";
const VERSION: &str = "b2sum (sfc coreutils) 1.6.0";
const ALG: &str = "BLAKE2b";

const HELP_TEMPLATE: &str = r#"Usage: {argv0} [OPTION]... [FILE]...
Print or check BLAKE2b (512-bit) checksums.
Legacy interface to the cksum utility.

With no FILE, or when FILE is -, read standard input.

Mandatory arguments to long options are mandatory for short options too.
  -b, --binary
         read in binary mode
  -c, --check
         read checksums from the FILEs and check them
  -l, --length=BITS
         digest length in bits; must not exceed the max size
         and must be a multiple of 8 for blake2b;
         must be 224, 256, 384, or 512 for sha2 or sha3
      --tag
         create a BSD-style checksum
  -t, --text
         read in text mode (default)
  -z, --zero
         end each output line with NUL, not newline,
         and disable file name escaping

The following five options are useful only when verifying checksums:
      --ignore-missing
         don't fail or report status for missing files
      --quiet
         don't print OK for each successfully verified file
      --status
         don't output anything, status code shows success
      --strict
         exit non-zero for improperly formatted checksum lines
  -w, --warn
         warn about improperly formatted checksum lines
      --help
         display this help and exit
      --version
         output version information and exit

The sums are computed as described in RFC 7693.
When checking, the input should be a former output of this program.
The default mode is to print a line with: checksum, a space,
a character indicating input mode ('*' for binary, ' ' for text
or where binary is insignificant), and name for each FILE.

There is no difference between binary mode and text mode on GNU systems.

Report bugs to: bug-coreutils@gnu.org
Report Gentoo bugs to: https://bugs.gentoo.org/
GNU coreutils home page: <https://www.gnu.org/software/coreutils/>
General help using GNU software: <https://www.gnu.org/gethelp/>
Report any translation bugs to <https://translationproject.org/team/>
Full documentation <https://www.gnu.org/software/coreutils/b2sum>
or available locally via: info '(coreutils) b2sum invocation'
"#;

fn help_text(argv0: &str) -> String {
    let mut text = HELP_TEMPLATE.replace("{argv0}", argv0);
    let term = env::var("TERM").unwrap_or_default();
    if term.is_empty() || term == "dumb" {
        return text;
    }
    let base = "https://www.gnu.org/software/coreutils/manual/coreutils.html#";
    let doc = "https://www.gnu.org/software/coreutils/cksum#";
    let options = [
        ("  -b, --binary", format!("{base}cksum-b")),
        ("  -c, --check", format!("{base}cksum-c")),
        ("  -l, --length=BITS", format!("{base}cksum-l")),
        ("      --tag", format!("{base}cksum--tag")),
        ("  -t, --text", format!("{base}cksum-t")),
        ("  -z, --zero", format!("{base}cksum-z")),
        ("      --ignore-missing", format!("{base}cksum--ignore-missing")),
        ("      --quiet", format!("{base}cksum--quiet")),
        ("      --status", format!("{base}cksum--status")),
        ("      --strict", format!("{base}cksum--strict")),
        ("  -w, --warn", format!("{base}cksum-w")),
        ("      --help", format!("{doc}cksum--help")),
        ("      --version", format!("{doc}cksum--version")),
    ];
    for (label, url) in options {
        let indent = &label[..label.len() - label.trim_start().len()];
        let styled = format!(
            "\x1b]8;;{}\x1b\\\x1b[1m{}\x1b[0m\x1b]8;;\x1b\\",
            url,
            label.trim_start()
        );
        text = text.replace(&format!("{label}\n"), &format!("{indent}{styled}\n"));
    }
    text
}

const IV: [u64; 8] = [
    0x6a09e667f3bcc908,
    0xbb67ae8584caa73b,
    0x3c6ef372fe94f82b,
    0xa54ff53a5f1d36f1,
    0x510e527fade682d1,
    0x9b05688c2b3e6c1f,
    0x1f83d9abfb41bd6b,
    0x5be0cd19137e2179,
];

const SIGMA: [[usize; 16]; 10] = [
    [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
    [14, 10, 4, 8, 9, 15, 13, 6, 1, 12, 0, 2, 11, 7, 5, 3],
    [11, 8, 12, 0, 5, 2, 15, 13, 10, 14, 3, 6, 7, 1, 9, 4],
    [7, 9, 3, 1, 13, 12, 11, 14, 2, 6, 5, 10, 4, 0, 15, 8],
    [9, 0, 5, 7, 2, 4, 10, 15, 14, 1, 11, 12, 6, 8, 3, 13],
    [2, 12, 6, 10, 0, 11, 8, 3, 4, 13, 7, 5, 15, 14, 1, 9],
    [12, 5, 1, 15, 14, 13, 4, 10, 0, 7, 6, 3, 9, 2, 8, 11],
    [13, 11, 7, 14, 12, 1, 3, 9, 5, 0, 15, 4, 8, 6, 2, 10],
    [6, 15, 14, 9, 11, 3, 0, 8, 12, 2, 13, 7, 1, 4, 10, 5],
    [10, 2, 8, 4, 7, 6, 1, 5, 15, 11, 9, 14, 3, 12, 13, 0],
];

struct Blake2b {
    h: [u64; 8],
    buffer: [u8; 128],
    buflen: usize,
    /// Number of bytes already fed into the compression function.
    count: u128,
    outlen: usize,
}

impl Blake2b {
    fn new(outlen: usize) -> Self {
        let mut h = IV;
        h[0] ^= 0x0101_0000 ^ (outlen as u64);
        Blake2b {
            h,
            buffer: [0u8; 128],
            buflen: 0,
            count: 0,
            outlen,
        }
    }

    fn update(&mut self, mut data: &[u8]) {
        if self.buflen > 0 {
            let fill = 128 - self.buflen;
            if data.len() > fill {
                self.buffer[self.buflen..].copy_from_slice(&data[..fill]);
                self.count += 128;
                let block = self.buffer;
                self.compress(&block, false);
                self.buflen = 0;
                data = &data[fill..];
            } else {
                self.buffer[self.buflen..self.buflen + data.len()].copy_from_slice(data);
                self.buflen += data.len();
                return;
            }
        }

        // Keep the last 1..=128 bytes buffered: the final block is compressed
        // with the last-block flag set.
        while data.len() > 128 {
            let mut block = [0u8; 128];
            block.copy_from_slice(&data[..128]);
            self.count += 128;
            self.compress(&block, false);
            data = &data[128..];
        }
        if !data.is_empty() {
            self.buffer[..data.len()].copy_from_slice(data);
            self.buflen = data.len();
        }
    }

    fn finalize(mut self) -> Vec<u8> {
        self.count += self.buflen as u128;
        let mut block = self.buffer;
        for byte in &mut block[self.buflen..] {
            *byte = 0;
        }
        self.compress(&block, true);

        let mut out = Vec::with_capacity(64);
        for word in &self.h {
            out.extend_from_slice(&word.to_le_bytes());
        }
        out.truncate(self.outlen);
        out
    }

    fn compress(&mut self, block: &[u8; 128], last: bool) {
        let mut m = [0u64; 16];
        for (i, word) in m.iter_mut().enumerate() {
            let mut bytes = [0u8; 8];
            bytes.copy_from_slice(&block[i * 8..i * 8 + 8]);
            *word = u64::from_le_bytes(bytes);
        }

        let mut v = [0u64; 16];
        v[..8].copy_from_slice(&self.h);
        v[8..].copy_from_slice(&IV);
        v[12] ^= self.count as u64;
        v[13] ^= (self.count >> 64) as u64;
        if last {
            v[14] = !v[14];
        }

        for round in 0..12 {
            let sigma = &SIGMA[round % 10];
            g(&mut v, 0, 4, 8, 12, m[sigma[0]], m[sigma[1]]);
            g(&mut v, 1, 5, 9, 13, m[sigma[2]], m[sigma[3]]);
            g(&mut v, 2, 6, 10, 14, m[sigma[4]], m[sigma[5]]);
            g(&mut v, 3, 7, 11, 15, m[sigma[6]], m[sigma[7]]);
            g(&mut v, 0, 5, 10, 15, m[sigma[8]], m[sigma[9]]);
            g(&mut v, 1, 6, 11, 12, m[sigma[10]], m[sigma[11]]);
            g(&mut v, 2, 7, 8, 13, m[sigma[12]], m[sigma[13]]);
            g(&mut v, 3, 4, 9, 14, m[sigma[14]], m[sigma[15]]);
        }

        for i in 0..8 {
            self.h[i] ^= v[i] ^ v[i + 8];
        }
    }
}

fn g(v: &mut [u64; 16], a: usize, b: usize, c: usize, d: usize, x: u64, y: u64) {
    v[a] = v[a].wrapping_add(v[b]).wrapping_add(x);
    v[d] = (v[d] ^ v[a]).rotate_right(32);
    v[c] = v[c].wrapping_add(v[d]);
    v[b] = (v[b] ^ v[c]).rotate_right(24);
    v[a] = v[a].wrapping_add(v[b]).wrapping_add(y);
    v[d] = (v[d] ^ v[a]).rotate_right(16);
    v[c] = v[c].wrapping_add(v[d]);
    v[b] = (v[b] ^ v[c]).rotate_right(63);
}

fn hex_string(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        s.push(DIGITS[(b >> 4) as usize] as char);
        s.push(DIGITS[(b & 0xf) as usize] as char);
    }
    s
}

fn hash_reader<R: Read>(reader: &mut R, outlen: usize) -> io::Result<Vec<u8>> {
    let mut hasher = Blake2b::new(outlen);
    let mut buffer = [0u8; 16384];
    loop {
        let n = reader.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
    }
    Ok(hasher.finalize())
}

fn needs_escape(name: &str) -> bool {
    name.bytes()
        .any(|b| matches!(b, b'\\' | b'\n' | b'\r'))
}

fn escape_name(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for c in name.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ => out.push(c),
        }
    }
    out
}

fn unescape_name(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut chars = name.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('\\') => out.push('\\'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn alg_name(outlen: usize) -> String {
    if outlen == 64 {
        ALG.to_string()
    } else {
        format!("{ALG}-{}", outlen * 8)
    }
}

fn format_line(hash: &str, name: &str, binary: bool, tag: bool, outlen: usize, zero: bool) -> String {
    let escaped = !zero && needs_escape(name);
    let shown_name = if escaped {
        escape_name(name)
    } else {
        name.to_string()
    };
    let prefix = if escaped { "\\" } else { "" };
    if tag {
        format!("{prefix}{} ({shown_name}) = {hash}", alg_name(outlen))
    } else if binary {
        format!("{prefix}{hash} *{shown_name}")
    } else {
        format!("{prefix}{hash}  {shown_name}")
    }
}

fn emit_line(line: String, zero: bool) {
    let mut out = io::stdout().lock();
    let _ = out.write_all(line.as_bytes());
    let _ = out.write_all(if zero { b"\0" } else { b"\n" });
}

fn error_text(e: &io::Error) -> String {
    let text = e.to_string();
    match text.find(" (os error ") {
        Some(pos) => text[..pos].to_string(),
        None => text,
    }
}

/// GNU-style shell quoting used for file names in check mode diagnostics.
fn quote_name(name: &str) -> String {
    let bytes = name.as_bytes();
    let is_safe = |b: u8| {
        b.is_ascii_alphanumeric()
            || matches!(
                b,
                b'#' | b'%' | b'+' | b',' | b'-' | b'.' | b'/' | b'@' | b']' | b'_' | b'{' | b'}'
                    | b'~'
            )
    };
    if bytes.iter().all(|&b| is_safe(b)) {
        return name.to_string();
    }

    let printable = |b: u8| (0x20..=0x7e).contains(&b);
    let shell_meta = |b: u8| {
        matches!(
            b,
            b'!'
                | b'$'
                | b'&'
                | b'('
                | b')'
                | b'*'
                | b';'
                | b':'
                | b'<'
                | b'='
                | b'>'
                | b'?'
                | b'['
                | b'^'
                | b'`'
                | b'|'
        )
    };
    if bytes.contains(&b'\'')
        && !bytes.contains(&b'"')
        && !bytes.contains(&b'\\')
        && bytes.iter().all(|&b| printable(b) && !shell_meta(b))
    {
        return format!("\"{name}\"");
    }

    fn ansi_escape(b: u8) -> String {
        match b {
            7 => "\\a".to_string(),
            8 => "\\b".to_string(),
            9 => "\\t".to_string(),
            10 => "\\n".to_string(),
            11 => "\\v".to_string(),
            12 => "\\f".to_string(),
            13 => "\\r".to_string(),
            _ => format!("\\{:03o}", b),
        }
    }

    let mut out = String::from("'");
    let mut in_quote = true;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if printable(b) {
            if b == b'\'' {
                if !in_quote {
                    out.push('\'');
                    in_quote = true;
                }
                out.push_str("'\\''");
            } else {
                if !in_quote {
                    out.push('\'');
                    in_quote = true;
                }
                out.push(b as char);
            }
            i += 1;
        } else {
            if in_quote {
                out.push('\'');
                in_quote = false;
            }
            out.push_str("$'");
            while i < bytes.len() && !printable(bytes[i]) {
                out.push_str(&ansi_escape(bytes[i]));
                i += 1;
            }
            out.push('\'');
        }
    }
    if in_quote {
        out.push('\'');
    }
    out
}

fn is_hex(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_hexdigit())
}

fn parse_tag_alg(alg: &str) -> Option<usize> {
    if alg == ALG {
        return Some(64);
    }
    let suffix = alg.strip_prefix(&format!("{ALG}-"))?;
    let bits: usize = suffix.parse().ok()?;
    if bits == 0 || bits > 512 || bits % 8 != 0 {
        return None;
    }
    Some(bits / 8)
}

/// A checksum line: expected (lowercase) hex digest, target file and digest
/// length in bytes. `None` means the line is not a checksum line at all
/// (blank lines), while an empty name means it is improperly formatted.
struct CheckEntry {
    expected: String,
    name: String,
    outlen: usize,
}

enum ParsedLine {
    Blank,
    Malformed,
    Entry(CheckEntry),
}

fn parse_check_line(line: &str) -> ParsedLine {
    if line.is_empty() || line.bytes().all(|b| b.is_ascii_whitespace()) {
        return ParsedLine::Blank;
    }

    let mut escaped = false;
    let mut text = line;
    if let Some(rest) = text.strip_prefix('\\') {
        escaped = true;
        text = rest;
    }

    // BSD-style: BLAKE2b[-BITS] (name) = digest
    if let Some(open) = text.find(" (") {
        if let Some(close) = text[open + 2..].find(") = ") {
            let alg = &text[..open];
            let close = open + 2 + close;
            let name = &text[open + 2..close];
            let hash = text[close + 4..].trim();
            if let Some(outlen) = parse_tag_alg(alg) {
                if !name.is_empty() && hash.len() == outlen * 2 && is_hex(hash) {
                    let name = if escaped {
                        unescape_name(name)
                    } else {
                        name.to_string()
                    };
                    return ParsedLine::Entry(CheckEntry {
                        expected: hash.to_ascii_lowercase(),
                        name,
                        outlen,
                    });
                }
            }
            return ParsedLine::Malformed;
        }
    }

    // GNU-style: digest[ ]<space|*>(name) (one space is also accepted)
    let Some(first_ws) = text.find(|c: char| c == ' ' || c == '\t') else {
        return ParsedLine::Malformed;
    };
    let hash = &text[..first_ws];
    if hash.len() % 2 != 0 || hash.len() > 128 || !is_hex(hash) {
        return ParsedLine::Malformed;
    }
    let mut name = &text[first_ws + 1..];
    if name.starts_with(' ') || name.starts_with('*') {
        name = &name[1..];
    }
    if name.is_empty() {
        return ParsedLine::Malformed;
    }
    let name = if escaped {
        unescape_name(name)
    } else {
        name.to_string()
    };
    ParsedLine::Entry(CheckEntry {
        expected: hash.to_ascii_lowercase(),
        name,
        outlen: hash.len() / 2,
    })
}

#[derive(Default)]
struct CheckOptions {
    quiet: bool,
    status: bool,
    strict: bool,
    ignore_missing: bool,
    warn: bool,
}

fn check_reader<R: BufRead>(
    mut reader: R,
    source: &str,
    opts: &CheckOptions,
    failed: &mut bool,
) -> io::Result<()> {
    let shown_source = if source == "-" {
        "'standard input'".to_string()
    } else {
        quote_name(source)
    };

    let mut valid = 0usize;
    let mut malformed = 0usize;
    let mut unreadable = 0usize;
    let mut mismatched = 0usize;
    let mut verified = 0usize;

    let mut input = String::new();
    reader.read_to_string(&mut input)?;
    // The checker reads newline-delimited lines; an embedded NUL ends the
    // C string, so anything after it on that line is ignored.
    let lines: Vec<&str> = input
        .split('\n')
        .map(|line| line.split('\0').next().unwrap_or(""))
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
        .collect();

    for (index, line) in lines.iter().enumerate() {
        let entry = match parse_check_line(line) {
            ParsedLine::Blank => continue,
            ParsedLine::Malformed => {
                malformed += 1;
                if opts.warn && !opts.status {
                    eprintln!(
                        "{PROGRAM}: {shown_source}: {}: improperly formatted BLAKE2b checksum line",
                        index + 1
                    );
                }
                continue;
            }
            ParsedLine::Entry(entry) => entry,
        };

        // Reading checksums from stdin leaves no stream from which to also
        // read the file named "-".
        if entry.name == "-" && source == "-" {
            malformed += 1;
            if opts.warn && !opts.status {
                eprintln!(
                    "{PROGRAM}: {shown_source}: {}: improperly formatted BLAKE2b checksum line",
                    index + 1
                );
            }
            continue;
        }

        valid += 1;

        let shown_name = quote_name(&entry.name);
        let actual = if entry.name == "-" {
            match hash_reader(&mut io::stdin(), entry.outlen) {
                Ok(digest) => Some(hex_string(&digest)),
                Err(e) => {
                    eprintln!("{PROGRAM}: {shown_name}: {}", error_text(&e));
                    None
                }
            }
        } else {
            match File::open(&entry.name) {
                Ok(mut file) => match hash_reader(&mut file, entry.outlen) {
                    Ok(digest) => Some(hex_string(&digest)),
                    Err(e) => {
                        eprintln!("{PROGRAM}: {shown_name}: {}", error_text(&e));
                        None
                    }
                },
                Err(e) if opts.ignore_missing && e.kind() == io::ErrorKind::NotFound => continue,
                Err(e) => {
                    eprintln!("{PROGRAM}: {shown_name}: {}", error_text(&e));
                    None
                }
            }
        };

        match actual {
            Some(ref digest) if digest.eq_ignore_ascii_case(&entry.expected) => {
                verified += 1;
                if !opts.quiet && !opts.status {
                    println!("{shown_name}: OK");
                }
            }
            None => {
                unreadable += 1;
                *failed = true;
                if !opts.status {
                    println!("{shown_name}: FAILED open or read");
                }
            }
            _ => {
                mismatched += 1;
                *failed = true;
                if !opts.status {
                    println!("{shown_name}: FAILED");
                }
            }
        }
    }

    if valid == 0 {
        eprintln!(
            "{PROGRAM}: {shown_source}: no properly formatted checksum lines found"
        );
        *failed = true;
        return Ok(());
    }

    if opts.strict && malformed > 0 {
        *failed = true;
    }
    if !opts.status {
        if malformed > 0 {
            eprintln!(
                "{PROGRAM}: WARNING: {malformed} line{} improperly formatted",
                if malformed == 1 { " is" } else { "s are" }
            );
        }
        if unreadable > 0 {
            eprintln!(
                "{PROGRAM}: WARNING: {unreadable} listed file{} could not be read",
                if unreadable == 1 { "" } else { "s" }
            );
        }
        if mismatched > 0 {
            eprintln!(
                "{PROGRAM}: WARNING: {mismatched} computed checksum{} did NOT match",
                if mismatched == 1 { "" } else { "s" }
            );
        }
    }
    if opts.ignore_missing && verified == 0 {
        if !opts.status {
            eprintln!("{PROGRAM}: {shown_source}: no file was verified");
        }
        *failed = true;
    }
    Ok(())
}

fn parse_length(text: &str) -> Result<usize, Vec<String>> {
    let trimmed = text.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let digits = trimmed.strip_prefix('+').unwrap_or(trimmed);
    let invalid = || vec![format!("invalid length: '{text}'")];
    if digits.starts_with('-') {
        return Err(vec![format!(
            "invalid length: '{text}': Value too large for defined data type"
        )]);
    }
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(invalid());
    }
    let bits: u128 = digits.parse().map_err(|_| {
        vec![
            format!("invalid length: '{text}'"),
            "maximum digest length for 'BLAKE2b' is 512 bits".to_string(),
        ]
    })?;
    if bits > 512 {
        return Err(vec![
            format!("invalid length: '{text}'"),
            "maximum digest length for 'BLAKE2b' is 512 bits".to_string(),
        ]);
    }
    if bits % 8 != 0 {
        return Err(vec![
            format!("invalid length: '{text}'"),
            "length is not a multiple of 8".to_string(),
        ]);
    }
    Ok(if bits == 0 { 64 } else { (bits / 8) as usize })
}

const LONG_OPTIONS: [&str; 13] = [
    "binary",
    "check",
    "length",
    "tag",
    "text",
    "zero",
    "ignore-missing",
    "quiet",
    "status",
    "strict",
    "warn",
    "help",
    "version",
];

fn resolve_long(name: &str) -> Result<Option<&'static str>, Vec<&'static str>> {
    if let Some(&exact) = LONG_OPTIONS.iter().find(|&&opt| opt == name) {
        return Ok(Some(exact));
    }
    let matches: Vec<&'static str> = LONG_OPTIONS
        .iter()
        .copied()
        .filter(|opt| opt.starts_with(name))
        .collect();
    match matches.len() {
        0 => Ok(None),
        1 => Ok(Some(matches[0])),
        _ => Err(matches),
    }
}

fn usage_error(argv0: &str, message: &str) -> ! {
    eprintln!("{argv0}: {message}");
    eprintln!("Try '{argv0} --help' for more information.");
    std::process::exit(1);
}

fn plain_error(message: &str, argv0: &str) -> ! {
    eprintln!("{PROGRAM}: {message}");
    eprintln!("Try '{argv0} --help' for more information.");
    std::process::exit(1);
}

struct Options {
    check: bool,
    binary: bool,
    mode_option: bool,
    tag: bool,
    zero: bool,
    outlen: usize,
    check_opts: CheckOptions,
    files: Vec<String>,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            check: false,
            binary: false,
            mode_option: false,
            tag: false,
            zero: false,
            outlen: 64,
            check_opts: CheckOptions::default(),
            files: Vec::new(),
        }
    }
}

fn set_long_option(opts: &mut Options, name: &str, value: Option<&str>, argv0: &str) {
    if name != "length" && value.is_some() {
        usage_error(argv0, &format!("option '--{name}' doesn't allow an argument"));
    }
    match name {
        "binary" => {
            opts.binary = true;
            opts.mode_option = true;
        }
        "check" => opts.check = true,
        "length" => {
            let text = value.unwrap_or("");
            match parse_length(text) {
                Ok(len) => opts.outlen = len,
                Err(lines) => {
                    for line in lines {
                        eprintln!("{PROGRAM}: {line}");
                    }
                    std::process::exit(1);
                }
            }
        }
        "tag" => opts.tag = true,
        "text" => {
            opts.binary = false;
            opts.mode_option = true;
        }
        "zero" => opts.zero = true,
        "ignore-missing" => opts.check_opts.ignore_missing = true,
        "quiet" => opts.check_opts.quiet = true,
        "status" => opts.check_opts.status = true,
        "strict" => opts.check_opts.strict = true,
        "warn" => opts.check_opts.warn = true,
        _ => unreachable!(),
    }
}

fn parse_args(args: &[String], argv0: &str) -> Options {
    let mut opts = Options::default();
    let mut end_of_options = false;
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        i += 1;
        if end_of_options || arg == "-" || !arg.starts_with('-') || arg.is_empty() {
            opts.files.push(arg.clone());
            continue;
        }
        if arg == "--" {
            end_of_options = true;
            continue;
        }
        if let Some(long) = arg.strip_prefix("--") {
            let (name, value) = match long.split_once('=') {
                Some((name, value)) => (name, Some(value)),
                None => (long, None),
            };
            let name = match resolve_long(name) {
                Ok(Some(name)) => name,
                Ok(None) => usage_error(argv0, &format!("unrecognized option '--{name}'")),
                Err(possibilities) => usage_error(
                    argv0,
                    &format!(
                        "option '--{name}' is ambiguous; possibilities: {}",
                        possibilities
                            .iter()
                            .map(|p| format!("'--{p}'"))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                ),
            };
            if name == "help" {
                print!("{}", help_text(argv0));
                std::process::exit(0);
            }
            if name == "version" {
                println!("{VERSION}");
                std::process::exit(0);
            }
            let value = if name == "length" && value.is_none() {
                if i >= args.len() {
                    usage_error(argv0, "option '--length' requires an argument");
                }
                let next = &args[i];
                i += 1;
                Some(next.as_str())
            } else {
                value
            };
            set_long_option(&mut opts, name, value, argv0);
            continue;
        }

        let chars: Vec<char> = arg[1..].chars().collect();
        let mut pos = 0;
        while pos < chars.len() {
            let c = chars[pos];
            pos += 1;
            match c {
                'b' => {
                    opts.binary = true;
                    opts.mode_option = true;
                }
                't' => {
                    opts.binary = false;
                    opts.mode_option = true;
                }
                'c' => opts.check = true,
                'z' => opts.zero = true,
                'w' => opts.check_opts.warn = true,
                'l' => {
                    let text = if pos < chars.len() {
                        let rest: String = chars[pos..].iter().collect();
                        pos = chars.len();
                        rest
                    } else if i < args.len() {
                        let next = args[i].clone();
                        i += 1;
                        next
                    } else {
                        usage_error(argv0, "option requires an argument -- 'l'");
                    };
                    match parse_length(&text) {
                        Ok(len) => opts.outlen = len,
                        Err(lines) => {
                            for line in lines {
                                eprintln!("{PROGRAM}: {line}");
                            }
                            std::process::exit(1);
                        }
                    }
                }
                _ => usage_error(argv0, &format!("invalid option -- '{c}'")),
            }
        }
    }
    opts
}

fn validate_options(opts: &Options, argv0: &str) {
    if opts.check {
        if opts.mode_option {
            plain_error(
                "the --binary and --text options are meaningless when verifying checksums",
                argv0,
            );
        }
        if opts.tag {
            plain_error("the --tag option is meaningless when verifying checksums", argv0);
        }
        if opts.zero {
            plain_error(
                "the --zero option is not supported when verifying checksums",
                argv0,
            );
        }
    } else {
        let check_opts = &opts.check_opts;
        let meaningless = [
            ("ignore-missing", check_opts.ignore_missing),
            ("quiet", check_opts.quiet),
            ("status", check_opts.status),
            ("strict", check_opts.strict),
            ("warn", check_opts.warn),
        ];
        for (name, set) in meaningless {
            if set {
                plain_error(
                    &format!("the --{name} option is meaningful only when verifying checksums"),
                    argv0,
                );
            }
        }
    }
}

fn main() -> io::Result<()> {
    let mut all_args = env::args();
    let argv0 = all_args.next().unwrap_or_else(|| PROGRAM.to_string());
    let args: Vec<String> = all_args.collect();
    let opts = parse_args(&args, &argv0);
    validate_options(&opts, &argv0);

    let mut failed = false;

    if opts.check {
        if opts.files.is_empty() {
            check_reader(
                BufReader::new(io::stdin()),
                "-",
                &opts.check_opts,
                &mut failed,
            )?;
        } else {
            for name in &opts.files {
                if name == "-" {
                    check_reader(
                        BufReader::new(io::stdin()),
                        "-",
                        &opts.check_opts,
                        &mut failed,
                    )?;
                    continue;
                }
                match File::open(name) {
                    Ok(file) => {
                        check_reader(BufReader::new(file), name, &opts.check_opts, &mut failed)?
                    }
                    Err(e) => {
                        eprintln!("{PROGRAM}: {}: {}", quote_name(name), error_text(&e));
                        failed = true;
                    }
                }
            }
        }
    } else if opts.files.is_empty() {
        let digest = hash_reader(&mut io::stdin(), opts.outlen)?;
        emit_line(
            format_line(
                &hex_string(&digest),
                "-",
                opts.binary,
                opts.tag,
                opts.outlen,
                opts.zero,
            ),
            opts.zero,
        );
    } else {
        for name in &opts.files {
            if name == "-" {
                match hash_reader(&mut io::stdin(), opts.outlen) {
                    Ok(digest) => emit_line(
                        format_line(
                            &hex_string(&digest),
                            "-",
                            opts.binary,
                            opts.tag,
                            opts.outlen,
                            opts.zero,
                        ),
                        opts.zero,
                    ),
                    Err(e) => {
                        eprintln!("{PROGRAM}: -: {}", error_text(&e));
                        failed = true;
                    }
                }
                continue;
            }
            match File::open(name) {
                Ok(mut file) => match hash_reader(&mut file, opts.outlen) {
                    Ok(digest) => emit_line(
                        format_line(
                            &hex_string(&digest),
                            name,
                            opts.binary,
                            opts.tag,
                            opts.outlen,
                            opts.zero,
                        ),
                        opts.zero,
                    ),
                    Err(e) => {
                        eprintln!("{PROGRAM}: {name}: {}", error_text(&e));
                        failed = true;
                    }
                },
                Err(e) => {
                    eprintln!("{PROGRAM}: {name}: {}", error_text(&e));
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
