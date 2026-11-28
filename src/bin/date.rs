use std::env;
use std::ffi::CString;
use std::io::{self, Write};

const VERSION: &str = "date (sfc coreutils) 0.1.0";
const HELP: &str = "Usage: date [+FORMAT] [--help] [--version]\n\
Print the current date and time.\n\
\n\
  +FORMAT    control the output with strftime conversions\n\
      --help     display this help and exit\n\
      --version  output version information and exit";

// Формат GNU Date: "Wed Jul  8 17:41:00 CEST 2026"
const DEFAULT_FORMAT: &str = "%a %b %e %H:%M:%S %Z %Y";

fn format_time(fmt: &str) -> io::Result<Vec<u8>> {
    if fmt.is_empty() {
        return Ok(Vec::new());
    }
    let c_fmt = CString::new(fmt)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "format contains a NUL byte"))?;

    let mut t = 0;
    unsafe {
        libc::time(&mut t);
    }
    let mut tm = unsafe { std::mem::zeroed::<libc::tm>() };
    unsafe {
        libc::localtime_r(&t, &mut tm);
    }

    // strftime returns 0 both for errors and for a result that does not fit;
    // retry with a larger buffer until one of them is large enough.
    let mut size = std::cmp::max(128, fmt.len() * 4 + 32);
    loop {
        let mut buf = vec![0u8; size];
        let len = unsafe {
            libc::strftime(
                buf.as_mut_ptr() as *mut libc::c_char,
                buf.len(),
                c_fmt.as_ptr(),
                &tm,
            )
        };
        if len > 0 {
            buf.truncate(len);
            return Ok(buf);
        }
        if size >= 1 << 20 {
            return Err(io::Error::new(
                io::ErrorKind::Other,
                "date format produced no output",
            ));
        }
        size *= 2;
    }
}

fn main() -> io::Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();

    for arg in &args {
        if arg == "--help" {
            println!("{}", HELP);
            return Ok(());
        }
        if arg == "--version" {
            println!("{}", VERSION);
            return Ok(());
        }
    }

    let fmt = args
        .iter()
        .find(|arg| arg.starts_with('+'))
        .map(|arg| &arg[1..])
        .unwrap_or(DEFAULT_FORMAT);

    let output = format_time(fmt)?;
    let mut stdout = io::stdout().lock();
    stdout.write_all(&output)?;
    stdout.write_all(b"\n")?;
    Ok(())
}
