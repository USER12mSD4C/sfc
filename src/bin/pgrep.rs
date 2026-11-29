use std::env;
use std::ffi::CString;
use std::fs;

// POSIX ERE matcher used for `-x`, where the whole target must match.
struct Regex {
    raw: libc::regex_t,
}

impl Regex {
    fn new(pattern: &str) -> Result<Self, String> {
        let c_pattern = CString::new(pattern).map_err(|_| "Invalid regular expression".to_string())?;
        let mut raw = std::mem::MaybeUninit::<libc::regex_t>::zeroed();
        let rc = unsafe {
            libc::regcomp(
                raw.as_mut_ptr(),
                c_pattern.as_ptr(),
                libc::REG_EXTENDED,
            )
        };
        if rc != 0 {
            let mut buf = [0u8; 256];
            unsafe {
                libc::regerror(
                    rc,
                    raw.as_ptr(),
                    buf.as_mut_ptr() as *mut libc::c_char,
                    buf.len(),
                );
            }
            let mut msg = unsafe { std::ffi::CStr::from_ptr(buf.as_ptr() as *const libc::c_char) }
                .to_string_lossy()
                .into_owned();
            // glibc reports a bare trailing '[' as a generic error; GNU pgrep
            // names the offending bracket class instead.
            if msg == "Invalid regular expression" && pattern.contains('[') {
                msg = "Unmatched [, [^, [:, [., or [=".to_string();
            }
            return Err(msg);
        }
        Ok(Self {
            raw: unsafe { raw.assume_init() },
        })
    }

    // Returns the byte range of the leftmost-longest match.
    fn find(&self, text: &str) -> Option<(usize, usize)> {
        let c_text = CString::new(text).ok()?;
        let mut pmatch: [libc::regmatch_t; 1] = unsafe { std::mem::zeroed() };
        let rc = unsafe {
            libc::regexec(
                &self.raw,
                c_text.as_ptr(),
                1,
                pmatch.as_mut_ptr(),
                0,
            )
        };
        if rc != 0 {
            return None;
        }
        let start = pmatch[0].rm_so;
        let end = pmatch[0].rm_eo;
        if start < 0 || end < 0 {
            return None;
        }
        Some((start as usize, end as usize))
    }
}

impl Drop for Regex {
    fn drop(&mut self) {
        unsafe { libc::regfree(&mut self.raw) };
    }
}

fn set_pattern(slot: &mut Option<String>, arg: String) {
    if slot.is_none() {
        *slot = Some(arg);
    } else {
        eprintln!("pgrep: only one pattern can be provided");
        eprintln!("Try `pgrep --help' for more information.");
        std::process::exit(2);
    }
}

fn main() {
    // Match GNU behaviour when output is piped into a command like `head`.
    unsafe { libc::signal(libc::SIGPIPE, libc::SIG_DFL) };

    let args: Vec<String> = env::args().skip(1).collect();

    let mut match_full = false;
    let mut list_name = false;
    let mut invert = false;
    let mut exact = false;
    let mut pattern = None;
    let mut positional_only = false;

    for arg in args {
        if positional_only {
            set_pattern(&mut pattern, arg);
            continue;
        }

        match arg.as_str() {
            "--" => {
                positional_only = true;
                continue;
            }
            "--exact" => {
                exact = true;
                continue;
            }
            "--full" => {
                match_full = true;
                continue;
            }
            "--list-name" => {
                list_name = true;
                continue;
            }
            "--inverse" => {
                invert = true;
                continue;
            }
            _ => {}
        }

        if arg.starts_with('-') && arg.len() > 1 {
            for c in arg.chars().skip(1) {
                match c {
                    'f' => match_full = true,
                    'l' => list_name = true,
                    'v' => invert = true,
                    'x' => exact = true,
                    _ => {
                        eprintln!("pgrep: invalid option -- '{}'", c);
                        std::process::exit(2);
                    }
                }
            }
        } else {
            set_pattern(&mut pattern, arg);
        }
    }

    let pattern = match pattern {
        Some(p) => p,
        None => {
            eprintln!("Usage: pgrep [-flvx] <pattern>");
            std::process::exit(2);
        }
    };

    if !match_full && !invert && pattern.len() > 15 {
        eprintln!("pgrep: pattern that searches for process name longer than 15 characters will result in zero matches");
        eprintln!("Try `pgrep -f' option to match against the complete command line.");
    }

    // With `-x` the pattern is an ERE that has to cover the entire target,
    // just like GNU pgrep. Without it, retain the existing substring match.
    let exact_regex = if exact {
        match Regex::new(&pattern) {
            Ok(re) => Some(re),
            Err(msg) => {
                eprintln!("pgrep: regex error: {}", msg);
                std::process::exit(2);
            }
        }
    } else {
        None
    };

    let my_pid = unsafe { libc::getpid() };
    let mut matched_any = false;

    if let Ok(entries) = fs::read_dir("/proc") {
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name_str = name.to_string_lossy();
            if name_str.chars().all(|c| c.is_ascii_digit()) {
                let pid = name_str.parse::<i32>().unwrap_or(0);
                if pid == my_pid {
                    continue;
                }

                let comm = fs::read_to_string(entry.path().join("comm"))
                    .map(|s| s.trim().to_string())
                    .unwrap_or_default();

                let cmdline = fs::read_to_string(entry.path().join("cmdline"))
                    .map(|s| s.replace('\0', " ").trim().to_string())
                    .unwrap_or_default();

                let match_target = if match_full { &cmdline } else { &comm };

                let is_match = match &exact_regex {
                    Some(re) => re
                        .find(match_target)
                        .map_or(false, |(start, end)| start == 0 && end == match_target.len()),
                    None => match_target.contains(&pattern),
                };
                let should_print = if invert { !is_match } else { is_match };

                if should_print && !match_target.is_empty() {
                    matched_any = true;
                    if list_name {
                        println!("{} {}", pid, comm);
                    } else {
                        println!("{}", pid);
                    }
                }
            }
        }
    }

    if matched_any {
        std::process::exit(0);
    } else {
        std::process::exit(1);
    }
}
