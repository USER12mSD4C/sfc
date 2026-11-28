use std::env;
use std::ffi::CString;
use std::os::unix::ffi::OsStrExt;
use std::process::ExitCode;

const VERSION: &str = "sync (sfc coreutils) 1.6.0";
const HELP: &str = "Usage: sync [OPTION] [FILE]...\n\
Synchronize cached writes to persistent storage\n\
\n\
If one or more files are specified, sync only them, or their containing file systems.\n\
\n\
  -d, --data             sync only file data, no unneeded metadata\n\
  -f, --file-system      sync the file systems that contain the files\n\
      --help     display this help and exit\n\
      --version  output version information and exit";

extern "C" {
    fn syncfs(fd: std::os::raw::c_int) -> std::os::raw::c_int;
    fn fdatasync(fd: std::os::raw::c_int) -> std::os::raw::c_int;
    fn fsync(fd: std::os::raw::c_int) -> std::os::raw::c_int;
}

fn main() -> ExitCode {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let mut data_only = false;
    let mut fs_mode = false;
    let mut files: Vec<std::ffi::OsString> = Vec::new();

    for arg in &args {
        let s = arg.to_string_lossy();
        match s.as_ref() {
            "--help" => { println!("{}", HELP); return ExitCode::SUCCESS; }
            "--version" => { println!("{}", VERSION); return ExitCode::SUCCESS; }
            "-d" | "--data" => data_only = true,
            "-f" | "--file-system" => fs_mode = true,
            "--" => {}
            _ if s.starts_with('-') && s.len() > 1 => {
                eprintln!("sync: unrecognized option '{}'", s);
                return ExitCode::from(1);
            }
            _ => files.push(arg.clone()),
        }
    }

    if files.is_empty() {
        unsafe { libc::sync(); }
        return ExitCode::SUCCESS;
    }

    let mut failed = false;
    for file in &files {
        let path = std::path::Path::new(file);
        let c_path = match CString::new(file.as_bytes()) {
            Ok(p) => p,
            Err(_) => { eprintln!("sync: {}: invalid path", path.display()); failed = true; continue; }
        };
        let fd = unsafe { libc::open(c_path.as_ptr(), libc::O_RDONLY) };
        if fd < 0 {
            // Try O_NONBLOCK for non-regular files
            let fd2 = unsafe { libc::open(c_path.as_ptr(), libc::O_RDONLY | libc::O_NONBLOCK) };
            if fd2 < 0 {
                eprintln!("sync: {}: {}", path.display(), std::io::Error::last_os_error());
                failed = true;
                continue;
            }
            let rc = if fs_mode { unsafe { syncfs(fd2) } } else if data_only { unsafe { fdatasync(fd2) } } else { unsafe { fsync(fd2) } };
            if rc < 0 { eprintln!("sync: {}: {}", path.display(), std::io::Error::last_os_error()); failed = true; }
            unsafe { libc::close(fd2); }
            continue;
        }
        let rc = if fs_mode { unsafe { syncfs(fd) } } else if data_only { unsafe { fdatasync(fd) } } else { unsafe { fsync(fd) } };
        if rc < 0 { eprintln!("sync: {}: {}", path.display(), std::io::Error::last_os_error()); failed = true; }
        unsafe { libc::close(fd); }
    }
    if failed { ExitCode::from(1) } else { ExitCode::SUCCESS }
}
