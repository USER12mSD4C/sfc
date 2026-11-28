use std::env;
use std::ffi::OsString;
use std::io::{self, Write};
use std::process::ExitCode;

const HELP: &str = "\
Usage: basename NAME [SUFFIX]
  or:  basename OPTION... NAME...
Print NAME with any leading directory components removed.
If SUFFIX is supplied, also remove it.

  -a, --multiple        support multiple arguments and treat each as a NAME
  -s, --suffix=SUFFIX   remove SUFFIX (implies -a when multiple NAMEs follow)
  -z, --zero            end each output line with NUL, not newline
      --help        display this help and exit
      --version     output version information and exit
";
const VERSION: &str = "basename (sfc) 1.6.0\n";

fn base_name(path: &str) -> &str {
    let trimmed = path.trim_end_matches('/');
    if trimmed.is_empty() {
        return if path.starts_with('/') { "/" } else { "" };
    }
    trimmed.rsplit('/').next().unwrap_or(trimmed)
}

fn remove_suffix<'a>(name: &'a str, suffix: &str) -> &'a str {
    if suffix.is_empty() {
        name
    } else if name == suffix {
        ""
    } else if name.ends_with(suffix) {
        &name[..name.len() - suffix.len()]
    } else {
        name
    }
}

fn print_name(name: &str, zero: bool) {
    let stdout = io::stdout();
    let mut out = stdout.lock();
    let _ = out.write_all(name.as_bytes());
    let _ = out.write_all(if zero { b"\0" } else { b"\n" });
}

fn take_value(attached: &str, args: &[OsString], i: &mut usize) -> Option<String> {
    if !attached.is_empty() {
        return Some(attached.to_string());
    }
    if *i < args.len() {
        let value = args[*i].to_string_lossy().into_owned();
        *i += 1;
        Some(value)
    } else {
        None
    }
}

fn main() -> ExitCode {
    let args: Vec<OsString> = env::args_os().collect();
    if args
        .iter()
        .skip(1)
        .any(|a| a.to_string_lossy() == "--help")
    {
        print!("{HELP}");
        return ExitCode::SUCCESS;
    }
    if args
        .iter()
        .skip(1)
        .any(|a| a.to_string_lossy() == "--version")
    {
        print!("{VERSION}");
        return ExitCode::SUCCESS;
    }

    let mut suffix: Option<String> = None;
    let mut multiple = false;
    let mut zero = false;
    let mut operands: Vec<OsString> = Vec::new();
    let mut only_operands = false;
    let mut i = 1;

    while i < args.len() {
        let current = args[i].clone();
        let s = current.to_string_lossy().into_owned();
        i += 1;

        if only_operands {
            operands.push(current);
        } else if s == "--" {
            only_operands = true;
        } else if s == "-a" || s == "--multiple" {
            multiple = true;
        } else if s == "-z" || s == "--zero" {
            zero = true;
        } else if let Some(value) = s.strip_prefix("--suffix=") {
            suffix = Some(value.to_string());
        } else if s == "--suffix" {
            match take_value("", &args, &mut i) {
                Some(value) => suffix = Some(value),
                None => {
                    eprintln!("basename: option '{s}' requires an argument");
                    return ExitCode::from(1);
                }
            }
        } else if s.starts_with('-') && !s.starts_with("--") && s.len() > 1 {
            // Short options may be bundled: -a, -sSUFFIX, -asSUFFIX, -sa.
            let cluster = &s[1..];
            let mut chars = cluster.char_indices().peekable();
            while let Some((idx, flag)) = chars.next() {
                match flag {
                    'a' => multiple = true,
                    'z' => zero = true,
                    's' => {
                        let attached = &cluster[idx + flag.len_utf8()..];
                        let value = if attached.is_empty() {
                            match take_value("", &args, &mut i) {
                                Some(value) => value,
                                None => {
                                    eprintln!("basename: option '-s' requires an argument");
                                    return ExitCode::from(1);
                                }
                            }
                        } else {
                            attached.to_string()
                        };
                        suffix = Some(value);
                        break;
                    }
                    other => {
                        eprintln!("basename: invalid option: -{other}");
                        return ExitCode::from(1);
                    }
                }
            }
        } else if s.starts_with('-') && s.len() > 1 {
            eprintln!("basename: invalid option: {s}");
            return ExitCode::from(1);
        } else {
            operands.push(current);
        }
    }

    if operands.is_empty() {
        eprintln!("basename: missing operand");
        return ExitCode::from(1);
    }

    // GNU treats -s/--suffix as implying --multiple when several NAMEs follow.
    let multiple = multiple || (suffix.is_some() && operands.len() > 1);

    if multiple {
        let suffix = suffix.unwrap_or_default();
        for operand in &operands {
            let name = operand.to_string_lossy();
            print_name(remove_suffix(base_name(&name), &suffix), zero);
        }
        return ExitCode::SUCCESS;
    }

    if operands.len() > 2 {
        eprintln!(
            "basename: extra operand '{}'",
            operands[2].to_string_lossy()
        );
        return ExitCode::from(1);
    }

    let name = operands[0].to_string_lossy();
    let suffix = suffix
        .or_else(|| operands.get(1).map(|s| s.to_string_lossy().into_owned()))
        .unwrap_or_default();
    print_name(remove_suffix(base_name(&name), &suffix), zero);
    ExitCode::SUCCESS
}
