use std::env;
use std::ffi::OsString;
use std::io::{self, Write};
use std::os::unix::ffi::OsStrExt;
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

fn base_name(path: &[u8]) -> &[u8] {
    let mut end = path.len();
    while end > 0 && path[end - 1] == b'/' {
        end -= 1;
    }
    let trimmed = &path[..end];
    if trimmed.is_empty() {
        return if path.first() == Some(&b'/') { b"/" } else { b"" };
    }
    match trimmed.iter().rposition(|&c| c == b'/') {
        Some(idx) => &trimmed[idx + 1..],
        None => trimmed,
    }
}

fn remove_suffix<'a>(name: &'a [u8], suffix: &[u8]) -> &'a [u8] {
    if !suffix.is_empty() && name.len() > suffix.len() && name.ends_with(suffix) {
        &name[..name.len() - suffix.len()]
    } else {
        name
    }
}

fn print_name(name: &[u8], zero: bool) {
    let stdout = io::stdout();
    let mut out = stdout.lock();
    let _ = out.write_all(name);
    let _ = out.write_all(if zero { b"\0" } else { b"\n" });
}

fn joined(parts: &[&[u8]]) -> Vec<u8> {
    let mut out = Vec::new();
    for part in parts {
        out.extend_from_slice(part);
    }
    out
}

fn fail(message: &[u8]) -> ExitCode {
    let stderr = io::stderr();
    let mut err = stderr.lock();
    let _ = err.write_all(b"basename: ");
    let _ = err.write_all(message);
    let _ = err.write_all(b"\nTry 'basename --help' for more information.\n");
    ExitCode::from(1)
}

fn take_value(args: &[OsString], i: &mut usize) -> Option<Vec<u8>> {
    if *i < args.len() {
        let value = args[*i].as_bytes().to_vec();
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
        .any(|a| a.as_bytes() == b"--help")
    {
        print!("{HELP}");
        return ExitCode::SUCCESS;
    }
    if args
        .iter()
        .skip(1)
        .any(|a| a.as_bytes() == b"--version")
    {
        print!("{VERSION}");
        return ExitCode::SUCCESS;
    }

    let mut suffix: Option<Vec<u8>> = None;
    let mut multiple = false;
    let mut zero = false;
    let mut operands: Vec<OsString> = Vec::new();
    let mut only_operands = false;
    let mut i = 1;

    while i < args.len() {
        let current = args[i].clone();
        let bytes = current.as_bytes();
        i += 1;

        if only_operands {
            operands.push(current);
        } else if bytes == b"--" {
            only_operands = true;
        } else if bytes == b"-a" || bytes == b"--multiple" {
            multiple = true;
        } else if bytes == b"-z" || bytes == b"--zero" {
            zero = true;
        } else if let Some(value) = bytes.strip_prefix(b"--suffix=") {
            suffix = Some(value.to_vec());
        } else if bytes == b"--suffix" {
            match take_value(&args, &mut i) {
                Some(value) => suffix = Some(value),
                None => return fail(b"option '--suffix' requires an argument"),
            }
        } else if bytes.starts_with(b"--") {
            if let Some(eq) = bytes.iter().position(|&c| c == b'=') {
                let name = &bytes[..eq];
                if name == b"--multiple" || name == b"--zero" {
                    let message = joined(&[b"option '", name, b"' doesn't allow an argument"]);
                    return fail(&message);
                }
            }
            let message = joined(&[b"unrecognized option '", bytes, b"'"]);
            return fail(&message);
        } else if bytes.len() > 1 && bytes[0] == b'-' {
            // Short options may be bundled: -a, -sSUFFIX, -asSUFFIX, -sa.
            let cluster = &bytes[1..];
            let mut j = 0;
            while j < cluster.len() {
                match cluster[j] {
                    b'a' => {
                        multiple = true;
                        j += 1;
                    }
                    b'z' => {
                        zero = true;
                        j += 1;
                    }
                    b's' => {
                        let attached = &cluster[j + 1..];
                        let value = if attached.is_empty() {
                            match take_value(&args, &mut i) {
                                Some(value) => value,
                                None => return fail(b"option requires an argument -- 's'"),
                            }
                        } else {
                            attached.to_vec()
                        };
                        suffix = Some(value);
                        break;
                    }
                    other => {
                        let message = joined(&[b"invalid option -- '", &[other], b"'"]);
                        return fail(&message);
                    }
                }
            }
        } else {
            operands.push(current);
        }
    }

    if operands.is_empty() {
        return fail(b"missing operand");
    }

    // GNU treats -s/--suffix as implying --multiple when several NAMEs follow.
    let multiple = multiple || (suffix.is_some() && operands.len() > 1);

    if multiple {
        let empty: Vec<u8> = Vec::new();
        let suffix = suffix.as_deref().unwrap_or(&empty);
        for operand in &operands {
            let name = base_name(operand.as_bytes());
            print_name(remove_suffix(name, suffix), zero);
        }
        return ExitCode::SUCCESS;
    }

    if operands.len() > 2 {
        let message = joined(&[b"extra operand '", operands[2].as_bytes(), b"'"]);
        return fail(&message);
    }

    let empty: Vec<u8> = Vec::new();
    let positional = operands.get(1).map(|s| s.as_bytes());
    let suffix = suffix.as_deref().or(positional).unwrap_or(&empty);
    let name = base_name(operands[0].as_bytes());
    print_name(remove_suffix(name, suffix), zero);
    ExitCode::SUCCESS
}
