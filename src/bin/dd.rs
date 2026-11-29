//! Self-written, std-only `dd` with GNU-compatible operand parsing,
//! conversions, flags, status levels and diagnostics.

use std::env;
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NumError {
    Invalid,
    Overflow,
}

/// Parse a GNU `dd` N/BYTES operand.  The bool is true when the suffix was
/// a bare `B`, which makes count/skip/seek count bytes instead of blocks.
fn parse_dd_num(raw: &str) -> Result<(u64, bool), NumError> {
    let s = raw.trim();
    let bytes = s.as_bytes();
    let mut i = 0;
    if bytes.first() == Some(&b'+') {
        i += 1;
    }
    let digits_start = i;
    let mut value = 0u64;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        let digit = u64::from(bytes[i] - b'0');
        value = value
            .checked_mul(10)
            .and_then(|v| v.checked_add(digit))
            .ok_or(NumError::Overflow)?;
        i += 1;
    }
    if i == digits_start {
        return Err(NumError::Invalid);
    }
    let (multiplier, byte_suffix) = suffix_multiplier(&s[i..])?;
    let value = value.checked_mul(multiplier).ok_or(NumError::Overflow)?;
    Ok((value, byte_suffix))
}

fn suffix_multiplier(suffix: &str) -> Result<(u64, bool), NumError> {
    if let Some(rest) = suffix.strip_prefix('x') {
        return suffix_multiplier(rest).map(|(m, _)| (m, false));
    }
    let pair = match suffix {
        "" => (1, false),
        "c" => (1, false),
        "w" => (2, false),
        "b" => (512, false),
        "B" => (1, true),
        "K" | "k" | "KiB" => (1 << 10, false),
        "KB" | "kB" => (1_000, false),
        "M" | "m" | "MiB" => (1 << 20, false),
        "MB" => (1_000_000, false),
        "G" | "g" | "GiB" => (1 << 30, false),
        "GB" => (1_000_000_000, false),
        "T" | "TiB" => (1 << 40, false),
        "TB" => (1_000_000_000_000, false),
        "P" | "PiB" => (1 << 50, false),
        "PB" => (1_000_000_000_000_000, false),
        "E" | "EiB" => (1 << 60, false),
        "EB" => (1_000_000_000_000_000_000, false),
        "Z" | "ZiB" | "ZB" | "Y" | "YiB" | "YB" | "R" | "RiB" | "RB" | "Q" | "QiB"
        | "QB" => (u64::MAX, false),
        _ => return Err(NumError::Invalid),
    };
    Ok(pair)
}

fn io_msg(e: &io::Error) -> String {
    let msg = e.to_string();
    match msg.rfind(" (os error ") {
        Some(i) if msg.ends_with(')') => msg[..i].to_string(),
        _ => msg,
    }
}

fn with_help(message: &str) -> i32 {
    eprintln!("dd: {message}");
    eprintln!("Try 'dd --help' for more information.");
    1
}

fn plain_error(message: &str) -> i32 {
    eprintln!("dd: {message}");
    1
}

fn invalid_number(raw: &str, err: NumError) -> i32 {
    match err {
        NumError::Invalid => plain_error(&format!("invalid number: '{raw}'")),
        NumError::Overflow => plain_error(&format!(
            "invalid number: '{raw}': Value too large for defined data type"
        )),
    }
}

#[derive(Default)]
struct Flags {
    fullblock: bool,
    count_bytes: bool,
    skip_bytes: bool,
    seek_bytes: bool,
    append: bool,
    directory: bool,
}

fn parse_flag_list(value: &str, output: bool) -> Result<Flags, i32> {
    let mut flags = Flags::default();
    for flag in value.split(',') {
        match flag {
            "append" => flags.append = true,
            "directory" => flags.directory = true,
            "fullblock" if !output => flags.fullblock = true,
            "count_bytes" => flags.count_bytes = true,
            "skip_bytes" => flags.skip_bytes = true,
            "seek_bytes" => flags.seek_bytes = true,
            "direct" | "dsync" | "sync" | "nonblock" | "noatime" | "nocache" | "noctty"
            | "nofollow" => {}
            _ => {
                let kind = if output { "output" } else { "input" };
                return Err(with_help(&format!("invalid {kind} flag: '{flag}'")));
            }
        }
    }
    Ok(flags)
}

#[derive(Default)]
struct Conv {
    sync: bool,
    swab: bool,
    ucase: bool,
    lcase: bool,
    sparse: bool,
    excl: bool,
    nocreat: bool,
    notrunc: bool,
    noerror: bool,
    fsync: bool,
    fdatasync: bool,
}

fn parse_conv_list(value: &str) -> Result<Conv, i32> {
    let mut conv = Conv::default();
    for name in value.split(',') {
        match name {
            "sync" => conv.sync = true,
            "swab" => conv.swab = true,
            "ucase" => conv.ucase = true,
            "lcase" => conv.lcase = true,
            "sparse" => conv.sparse = true,
            "excl" => conv.excl = true,
            "nocreat" => conv.nocreat = true,
            "notrunc" => conv.notrunc = true,
            "noerror" => conv.noerror = true,
            "fsync" => conv.fsync = true,
            "fdatasync" => conv.fdatasync = true,
            "ascii" | "ebcdic" | "ibm" | "block" | "unblock" => {}
            _ => return Err(with_help(&format!("invalid conversion: '{name}'"))),
        }
    }
    if conv.ucase && conv.lcase {
        return Err(plain_error("cannot combine lcase and ucase"));
    }
    Ok(conv)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Status {
    Progress,
    Noxfer,
    None,
}

fn parse_status(value: &str) -> Result<Status, i32> {
    let mut status = Status::Progress;
    for level in value.split(',') {
        status = match level {
            "none" => Status::None,
            "noxfer" => Status::Noxfer,
            "progress" => Status::Progress,
            _ => return Err(with_help(&format!("invalid status level: '{level}'"))),
        };
    }
    Ok(status)
}

enum Output {
    File(File),
    Stdout(io::Stdout),
}

impl Write for Output {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self {
            Output::File(f) => f.write(buf),
            Output::Stdout(s) => s.write(buf),
        }
    }

    fn write_all(&mut self, buf: &[u8]) -> io::Result<()> {
        match self {
            Output::File(f) => f.write_all(buf),
            Output::Stdout(s) => s.write_all(buf),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match self {
            Output::File(f) => f.flush(),
            Output::Stdout(s) => s.flush(),
        }
    }
}

impl Output {
    /// Advance the output position with `lseek` for regular files.  Returns
    /// false for stdout, where the caller must write explicit zero bytes.
    fn seek_forward(&mut self, amount: u64) -> io::Result<bool> {
        match self {
            Output::File(f) => {
                let delta = i64::try_from(amount).unwrap_or(i64::MAX);
                f.seek(SeekFrom::Current(delta))?;
                Ok(true)
            }
            Output::Stdout(_) => Ok(false),
        }
    }

    /// Extend a sparse output to its logical length without filling holes.
    fn grow_to(&mut self, len: u64) -> io::Result<()> {
        if let Output::File(f) = self {
            if f.metadata()?.len() < len {
                f.set_len(len)?;
            }
        }
        Ok(())
    }

    fn sync_all(&mut self) -> io::Result<()> {
        match self {
            Output::File(f) => f.sync_all(),
            Output::Stdout(s) => s.flush(),
        }
    }

    fn sync_data(&mut self) -> io::Result<()> {
        match self {
            Output::File(f) => f.sync_data(),
            Output::Stdout(s) => s.flush(),
        }
    }
}

fn skip_input<R: Read>(
    reader: &mut R,
    remaining: u64,
    label: &str,
    noerror: bool,
) -> Result<(), i32> {
    let mut buf = vec![0u8; 64 * 1024];
    let mut left = remaining;
    while left > 0 {
        let want = left.min(buf.len() as u64) as usize;
        match reader.read(&mut buf[..want]) {
            Ok(0) => break,
            Ok(n) => left -= n as u64,
            Err(_e) if noerror => break,
            Err(e) => {
                return Err(plain_error(&format!(
                    "error reading '{label}': {}",
                    io_msg(&e)
                )))
            }
        }
    }
    Ok(())
}

fn read_block<R: Read>(
    reader: &mut R,
    buf: &mut [u8],
    fullblock: bool,
    noerror: bool,
    sync: bool,
    label: &str,
) -> Result<usize, i32> {
    let mut filled = 0;
    while filled < buf.len() {
        match reader.read(&mut buf[filled..]) {
            Ok(0) => break,
            Ok(n) => filled += n,
            Err(_e) if noerror => {
                if sync {
                    buf.fill(0);
                    filled = buf.len();
                }
                break;
            }
            Err(e) => {
                return Err(plain_error(&format!(
                    "error reading '{label}': {}",
                    io_msg(&e)
                )))
            }
        }
        if !fullblock {
            break;
        }
    }
    Ok(filled)
}

fn apply_conv(data: &mut [u8], conv: &Conv) {
    if conv.ucase {
        for b in data.iter_mut() {
            *b = b.to_ascii_uppercase();
        }
    }
    if conv.lcase {
        for b in data.iter_mut() {
            *b = b.to_ascii_lowercase();
        }
    }
    if conv.swab {
        let mut i = 0;
        while i + 1 < data.len() {
            data.swap(i, i + 1);
            i += 2;
        }
    }
}

fn run_inner() -> Result<i32, i32> {
    let mut input_path: Option<String> = None;
    let mut output_path: Option<String> = None;
    let mut ibs: u64 = 512;
    let mut obs: u64 = 512;
    let mut count: Option<u64> = None;
    let mut count_in_bytes = false;
    let mut skip: u64 = 0;
    let mut skip_in_bytes = false;
    let mut seek: u64 = 0;
    let mut seek_in_bytes = false;
    let mut iflags = Flags::default();
    let mut oflags = Flags::default();
    let mut conv = Conv::default();
    let mut status = Status::Progress;

    for arg in env::args_os().skip(1) {
        let s = arg.to_string_lossy();
        let (key, value) = match s.split_once('=') {
            Some(pair) => pair,
            None => return Err(with_help(&format!("unrecognized operand '{s}'"))),
        };
        match key {
            "if" => input_path = Some(value.to_string()),
            "of" => output_path = Some(value.to_string()),
            "bs" | "ibs" | "obs" => {
                let (size, _) = parse_dd_num(value).map_err(|e| invalid_number(value, e))?;
                if size == 0 {
                    return Err(invalid_number(value, NumError::Invalid));
                }
                let size = usize::try_from(size).unwrap_or(usize::MAX);
                if key == "ibs" {
                    ibs = size as u64;
                } else if key == "obs" {
                    obs = size as u64;
                } else {
                    ibs = size as u64;
                    obs = size as u64;
                }
            }
            "count" => {
                let (value_num, byte_suffix) =
                    parse_dd_num(value).map_err(|e| invalid_number(value, e))?;
                count = Some(value_num);
                count_in_bytes = byte_suffix;
            }
            "skip" | "iseek" => {
                let (value_num, byte_suffix) =
                    parse_dd_num(value).map_err(|e| invalid_number(value, e))?;
                skip = value_num;
                skip_in_bytes = byte_suffix;
            }
            "seek" | "oseek" => {
                let (value_num, byte_suffix) =
                    parse_dd_num(value).map_err(|e| invalid_number(value, e))?;
                seek = value_num;
                seek_in_bytes = byte_suffix;
            }
            "iflag" => iflags = parse_flag_list(value, false)?,
            "oflag" => oflags = parse_flag_list(value, true)?,
            "conv" => conv = parse_conv_list(value)?,
            "status" => status = parse_status(value)?,
            _ => return Err(with_help(&format!("unrecognized operand '{s}'"))),
        }
    }

    let input_label = input_path.as_deref().unwrap_or("standard input");
    let output_label = output_path.as_deref().unwrap_or("standard output");

    if iflags.directory && input_path.is_none() {
        return Err(plain_error(
            "setting flags for 'standard input': Not a directory",
        ));
    }

    let mut reader: Box<dyn Read> = if let Some(ref path) = input_path {
        match File::open(Path::new(path)) {
            Ok(f) => {
                if iflags.directory && !f.metadata().map(|m| m.is_dir()).unwrap_or(false) {
                    return Err(plain_error(&format!(
                        "failed to open '{path}': Not a directory"
                    )));
                }
                Box::new(f)
            }
            Err(e) => {
                return Err(plain_error(&format!(
                    "failed to open '{path}': {}",
                    io_msg(&e)
                )))
            }
        }
    } else {
        Box::new(io::stdin())
    };

    if oflags.directory {
        match output_path.as_deref() {
            None => {
                return Err(plain_error(
                    "setting flags for 'standard output': Not a directory",
                ))
            }
            Some(path) => {
                return Err(plain_error(&format!(
                    "failed to open '{path}': Invalid argument"
                )))
            }
        }
    }

    let mut writer = if let Some(ref path) = output_path {
        let mut options = OpenOptions::new();
        options.write(true);
        if conv.excl {
            options.create_new(true);
        } else if !conv.nocreat {
            options.create(true);
        }
        if conv.notrunc || oflags.append {
            options.truncate(false);
        } else {
            options.truncate(true);
        }
        if oflags.append {
            options.append(true);
        }
        match options.open(Path::new(path)) {
            Ok(f) => Output::File(f),
            Err(e) => {
                return Err(plain_error(&format!(
                    "failed to open '{path}': {}",
                    io_msg(&e)
                )))
            }
        }
    } else {
        Output::Stdout(io::stdout())
    };

    let start = Instant::now();
    let input_skip = if skip_in_bytes || iflags.skip_bytes {
        skip
    } else {
        skip.saturating_mul(ibs)
    };
    if input_skip > 0 {
        skip_input(&mut reader, input_skip, input_label, conv.noerror)?;
    }

    let output_seek = if seek_in_bytes || oflags.seek_bytes {
        seek
    } else {
        seek.saturating_mul(obs)
    };
    let mut logical_pos = 0u64;
    if output_seek > 0 {
        if !writer
            .seek_forward(output_seek)
            .map_err(|e| write_error(output_label, &e))?
        {
            let zeros = vec![0u8; 64 * 1024];
            let mut left = output_seek;
            while left > 0 {
                let n = left.min(zeros.len() as u64) as usize;
                writer
                    .write_all(&zeros[..n])
                    .map_err(|e| write_error(output_label, &e))?;
                left -= n as u64;
            }
        }
        logical_pos = logical_pos.saturating_add(output_seek);
    }

    let mut buffer = vec![0u8; usize::try_from(ibs).unwrap_or(usize::MAX)];
    let mut blocks = 0u64;
    let mut full_blocks = 0u64;
    let mut partial_blocks = 0u64;
    let mut bytes = 0u64;
    let count_in_bytes = count_in_bytes || iflags.count_bytes;
    let byte_limit = if count_in_bytes { count } else { None };

    loop {
        if let Some(c) = count {
            if !count_in_bytes && blocks >= c {
                break;
            }
        }
        if let Some(limit) = byte_limit {
            if bytes >= limit {
                break;
            }
        }
        let want = match byte_limit {
            Some(limit) => buffer.len().min(usize::try_from(limit - bytes).unwrap_or(usize::MAX)),
            None => buffer.len(),
        };
        if want == 0 {
            break;
        }

        let filled = read_block(
            &mut reader,
            &mut buffer[..want],
            iflags.fullblock,
            conv.noerror,
            conv.sync,
            input_label,
        )?;
        if filled == 0 {
            break;
        }
        let original = filled;
        let mut block_len = filled;
        if conv.sync {
            buffer[filled..want].fill(0);
            block_len = want;
        }
        apply_conv(&mut buffer[..block_len], &conv);

        if conv.sparse && buffer[..block_len].iter().all(|b| *b == 0) {
            if !writer
                .seek_forward(block_len as u64)
                .map_err(|e| write_error(output_label, &e))?
            {
                writer
                    .write_all(&buffer[..block_len])
                    .map_err(|e| write_error(output_label, &e))?;
            }
        } else {
            writer
                .write_all(&buffer[..block_len])
                .map_err(|e| write_error(output_label, &e))?;
        }
        logical_pos = logical_pos.saturating_add(block_len as u64);

        if block_len == want {
            full_blocks += 1;
        } else {
            partial_blocks += 1;
        }
        blocks += 1;
        bytes = bytes.saturating_add(original as u64);
    }

    writer.grow_to(logical_pos).map_err(|e| write_error(output_label, &e))?;
    writer.flush().map_err(|e| write_error(output_label, &e))?;
    if conv.fdatasync {
        writer
            .sync_data()
            .map_err(|e| sync_error(output_label, &e))?;
    }
    if conv.fsync {
        writer
            .sync_all()
            .map_err(|e| sync_error(output_label, &e))?;
    }

    if status != Status::None {
        eprintln!("{full_blocks}+{partial_blocks} records in");
        eprintln!("{full_blocks}+{partial_blocks} records out");
        if status == Status::Progress {
            let secs = start.elapsed().as_secs_f64();
            eprintln!(
                "{} bytes copied, {:.4} s, {:.0} kB/s",
                bytes,
                secs,
                if secs > 0.0 {
                    bytes as f64 / secs / 1000.0
                } else {
                    0.0
                }
            );
        }
    }
    Ok(0)
}

fn write_error(label: &str, e: &io::Error) -> i32 {
    plain_error(&format!("error writing '{label}': {}", io_msg(e)))
}

fn sync_error(label: &str, e: &io::Error) -> i32 {
    plain_error(&format!("fsync failed for '{label}': {}", io_msg(e)))
}

fn run() -> i32 {
    match run_inner() {
        Ok(code) => code,
        Err(code) => code,
    }
}

fn main() {
    let code = run();
    if code != 0 {
        std::process::exit(code);
    }
}
