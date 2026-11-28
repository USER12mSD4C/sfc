use std::env;
use std::fs;
use std::io;
use std::time::{SystemTime, UNIX_EPOCH};

fn user_count() -> usize {
    unsafe {
        libc::setutxent();
        let mut count = 0;
        loop {
            let ut = libc::getutxent();
            if ut.is_null() {
                break;
            }
            if (*ut).ut_type as libc::c_int == libc::USER_PROCESS as libc::c_int {
                count += 1;
            }
        }
        libc::endutxent();
        count
    }
}

fn format_time(secs: libc::time_t, format: &[u8]) -> String {
    let mut tm = unsafe { std::mem::zeroed::<libc::tm>() };
    unsafe {
        libc::localtime_r(&secs, &mut tm);
    }
    let mut buf = [0u8; 32];
    let len = unsafe {
        libc::strftime(
            buf.as_mut_ptr() as *mut libc::c_char,
            buf.len(),
            format.as_ptr() as *const libc::c_char,
            &tm,
        )
    };
    if len == 0 {
        "00:00:00".to_string()
    } else {
        String::from_utf8_lossy(&buf[..len]).into_owned()
    }
}

fn current_time() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as libc::time_t;
    format_time(secs, b"%H:%M:%S\0")
}

fn boot_time() -> io::Result<String> {
    let stat = fs::read_to_string("/proc/stat")?;
    let btime: libc::time_t = stat
        .lines()
        .find_map(|line| {
            line.strip_prefix("btime ")
                .and_then(|value| value.trim().parse().ok())
        })
        .unwrap_or(0);
    Ok(format_time(btime, b"%Y-%m-%d %H:%M:%S\0"))
}

fn main() -> io::Result<()> {
    let since = env::args()
        .skip(1)
        .any(|arg| arg == "-s" || arg == "--since");
    if since {
        println!("{}", boot_time()?);
        return Ok(());
    }

    let uptime_text = fs::read_to_string("/proc/uptime")?;
    let uptime_secs: u64 = uptime_text
        .split_whitespace()
        .next()
        .and_then(|s| s.parse::<f64>().ok())
        .unwrap_or(0.0) as u64;

    let days = uptime_secs / 86_400;
    let hours = (uptime_secs % 86_400) / 3600;
    let minutes = (uptime_secs % 3600) / 60;
    let up = if days > 0 {
        format!("{days} days, {hours:02}:{minutes:02}")
    } else {
        format!("{hours:02}:{minutes:02}")
    };

    let loadavg = fs::read_to_string("/proc/loadavg").unwrap_or_default();
    let loads: Vec<&str> = loadavg.split_whitespace().take(3).collect();
    let load = if loads.len() == 3 {
        format!("{}, {}, {}", loads[0], loads[1], loads[2])
    } else {
        "0.00, 0.00, 0.00".to_string()
    };

    let users = user_count();
    let users = if users == 1 {
        "1 user".to_string()
    } else {
        format!("{users} users")
    };

    println!(
        " {} up {},  {},  load average: {}",
        current_time(),
        up,
        users,
        load
    );
    Ok(())
}
