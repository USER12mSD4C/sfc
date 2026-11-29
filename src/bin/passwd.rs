use std::env;
use std::ffi::{CStr, CString};
use std::fs::{self, OpenOptions};
use std::io;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::io::AsRawFd;

const SHADOW_PATH: &str = "/etc/shadow";
const LOCK_PATH: &str = "/etc/shadow.lock";
const TMP_PATH: &str = "/etc/shadow.tmp";
const B64_ALPHABET: &[u8; 64] = b"./0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";

#[cfg(not(target_feature = "crt-static"))]
#[cfg_attr(target_env = "gnu", link(name = "crypt"))]
extern "C" {
    fn crypt(key: *const libc::c_char, salt: *const libc::c_char) -> *mut libc::c_char;
}

struct ShadowLock;

impl Drop for ShadowLock {
    fn drop(&mut self) {
        let _ = fs::remove_file(LOCK_PATH);
    }
}

fn acquire_lock() -> io::Result<ShadowLock> {
    for _ in 0..50 {
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(LOCK_PATH)
        {
            Ok(_) => return Ok(ShadowLock),
            Err(_) => std::thread::sleep(std::time::Duration::from_millis(100)),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::Other,
        "cannot lock /etc/shadow",
    ))
}

fn current_username() -> String {
    unsafe {
        let pw = libc::getpwuid(libc::getuid());
        if !pw.is_null() {
            if let Ok(name) = CStr::from_ptr((*pw).pw_name).to_str() {
                return name.to_string();
            }
        }
    }
    env::var("USER").unwrap_or_else(|_| "root".to_string())
}

fn user_exists(name: &str) -> bool {
    let c = match CString::new(name) {
        Ok(c) => c,
        Err(_) => return false,
    };
    unsafe { !libc::getpwnam(c.as_ptr()).is_null() }
}

fn write_all_fd(fd: libc::c_int, buf: &[u8]) -> io::Result<()> {
    let mut off = 0usize;
    while off < buf.len() {
        let n = unsafe {
            libc::write(
                fd,
                buf[off..].as_ptr() as *const libc::c_void,
                (buf.len() - off) as libc::size_t,
            )
        };
        if n < 0 {
            return Err(io::Error::last_os_error());
        }
        off += n as usize;
    }
    Ok(())
}

fn read_line_fd(fd: libc::c_int) -> io::Result<String> {
    let mut line = Vec::new();
    let mut c = [0u8; 1];
    loop {
        let n = unsafe { libc::read(fd, c.as_mut_ptr() as *mut libc::c_void, 1) };
        if n < 0 {
            return Err(io::Error::last_os_error());
        }
        if n == 0 || c[0] == b'\n' {
            break;
        }
        if c[0] != b'\r' {
            line.push(c[0]);
        }
    }
    String::from_utf8(line).map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "invalid utf8"))
}

fn read_secret(in_fd: libc::c_int, out_fd: libc::c_int, prompt: &str) -> io::Result<String> {
    write_all_fd(out_fd, prompt.as_bytes())?;
    let mut term: libc::termios = unsafe { std::mem::zeroed() };
    let has_term = unsafe { libc::tcgetattr(in_fd, &mut term) } == 0;
    if has_term {
        let mut no_echo = term;
        no_echo.c_lflag &= !libc::ECHO;
        unsafe { libc::tcsetattr(in_fd, libc::TCSAFLUSH, &no_echo) };
    }
    let res = read_line_fd(in_fd);
    if has_term {
        unsafe { libc::tcsetattr(in_fd, libc::TCSANOW, &term) };
    }
    write_all_fd(out_fd, b"\n")?;
    res
}

#[cfg(not(target_feature = "crt-static"))]
fn crypt_hash(password: &str, salt: &str) -> Option<String> {
    let key = CString::new(password).ok()?;
    let salt_c = CString::new(salt).ok()?;
    unsafe {
        let p = crypt(key.as_ptr(), salt_c.as_ptr());
        if p.is_null() {
            return None;
        }
        Some(CStr::from_ptr(p).to_str().ok()?.to_string())
    }
}

#[cfg(target_feature = "crt-static")]
fn crypt_hash(password: &str, salt: &str) -> Option<String> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    // Static builds cannot link glibc libcrypt.a reliably. Try python3 crypt,
    // then openssl passwd as a fallback (python3.13 removed crypt).
    let script = "import crypt,sys; print(crypt.crypt(sys.argv[1], sys.argv[2]))";
    if let Ok(out) = Command::new("python3")
        .arg("-c")
        .arg(script)
        .arg(password)
        .arg(salt)
        .stdin(Stdio::null())
        .output()
    {
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout)
                .trim_end_matches(&['\n', '\r'][..])
                .to_string();
            if !s.is_empty() && s != "*" {
                return Some(s);
            }
        }
    }
    let raw_salt = salt
        .strip_prefix("$6$")
        .unwrap_or(salt)
        .split('$')
        .next()
        .unwrap_or(salt);
    if let Ok(mut child) = Command::new("openssl")
        .args(["passwd", "-6", "-stdin", "-salt", raw_salt])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    {
        if let Some(mut sin) = child.stdin.take() {
            let _ = sin.write_all(password.as_bytes());
        }
        if let Ok(out) = child.wait_with_output() {
            if out.status.success() {
                let s = String::from_utf8_lossy(&out.stdout)
                    .trim_end_matches(&['\n', '\r'][..])
                    .to_string();
                if s.starts_with("$6$") {
                    return Some(s);
                }
            }
        }
    }
    None
}

fn generate_hash(password: &str) -> Option<String> {
    let mut raw = [0u8; 16];
    let n = unsafe { libc::getrandom(raw.as_mut_ptr() as *mut libc::c_void, raw.len(), 0) };
    if n != raw.len() as libc::ssize_t {
        return None;
    }
    let salt: String = raw
        .iter()
        .map(|b| B64_ALPHABET[(b & 63) as usize] as char)
        .collect();
    crypt_hash(password, &format!("$6${}", salt))
}

fn passwd_main() -> i32 {
    let args: Vec<String> = env::args().collect();
    let caller = current_username();
    let euid = unsafe { libc::geteuid() };
    let target = args.get(1).cloned().unwrap_or_else(|| caller.clone());

    if euid != 0 && target != caller {
        eprintln!("passwd: only root can change other users' passwords");
        return 1;
    }
    if !user_exists(&target) {
        eprintln!("passwd: unknown user {}", target);
        return 1;
    }

    let tty = OpenOptions::new().read(true).write(true).open("/dev/tty");
    let (in_fd, out_fd) = match &tty {
        Ok(f) => (f.as_raw_fd(), f.as_raw_fd()),
        Err(_) => (0, 1),
    };

    println!("Changing password for {}.", target);

    let shadow_content = fs::read_to_string(SHADOW_PATH).unwrap_or_default();
    let mut rows: Vec<Vec<String>> = shadow_content
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.split(':').map(|s| s.to_string()).collect())
        .collect();

    if euid != 0 {
        let stored = rows
            .iter()
            .find(|r| r.first().map(|s| s.as_str()) == Some(target.as_str()))
            .and_then(|r| r.get(1).cloned())
            .unwrap_or_default();
        if stored.is_empty() || stored.starts_with('!') || stored.starts_with('*') {
            eprintln!("passwd: account is locked");
            return 1;
        }
        let input = match read_secret(in_fd, out_fd, "Current password: ") {
            Ok(s) => s,
            Err(_) => {
                eprintln!("passwd: cannot read password");
                return 1;
            }
        };
        if crypt_hash(&input, &stored).as_deref() != Some(stored.as_str()) {
            eprintln!("passwd: incorrect password");
            return 1;
        }
    }

    let new1 = loop {
        let candidate = match read_secret(in_fd, out_fd, "New password: ") {
            Ok(s) => s,
            Err(_) => {
                eprintln!("passwd: cannot read password");
                return 1;
            }
        };
        if candidate.is_empty() {
            eprintln!("passwd: empty password rejected");
            continue;
        }
        break candidate;
    };

    let new2 = match read_secret(in_fd, out_fd, "Retype new password: ") {
        Ok(s) => s,
        Err(_) => {
            eprintln!("passwd: cannot read password");
            return 1;
        }
    };
    if new1 != new2 {
        eprintln!("passwd: passwords do not match");
        return 1;
    }

    let hash = match generate_hash(&new1) {
        Some(h) => h,
        None => {
            eprintln!("passwd: failed to hash password");
            return 1;
        }
    };

    let days = (std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
        / 86400)
        .to_string();

    let _lock = match acquire_lock() {
        Ok(l) => l,
        Err(e) => {
            eprintln!("passwd: {}", e);
            return 1;
        }
    };

    let mut found = false;
    for r in rows.iter_mut() {
        if r.first().map(|s| s.as_str()) == Some(target.as_str()) {
            while r.len() < 9 {
                r.push(String::new());
            }
            r[1] = hash.clone();
            r[2] = days.clone();
            found = true;
            break;
        }
    }
    if !found {
        rows.push(vec![
            target.clone(),
            hash,
            days,
            "0".to_string(),
            "99999".to_string(),
            "7".to_string(),
            String::new(),
            String::new(),
            String::new(),
        ]);
    }

    let new_content = rows
        .iter()
        .map(|r| r.join(":"))
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";

    let write_res = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(TMP_PATH)
        .and_then(|mut f| {
            f.set_permissions(fs::Permissions::from_mode(0o600))?;
            f.write_all(new_content.as_bytes())?;
            f.sync_all()
        });
    if let Err(e) = write_res {
        eprintln!("passwd: {}", e);
        return 1;
    }
    if let Err(e) = fs::rename(TMP_PATH, SHADOW_PATH) {
        eprintln!("passwd: {}", e);
        return 1;
    }

    println!("passwd: password changed successfully");
    0
}

fn main() {
    std::process::exit(passwd_main());
}
