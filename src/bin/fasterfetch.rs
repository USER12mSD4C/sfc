use std::env;
use std::fs;
use std::io::{self, IsTerminal, Read, Write};
use std::path::Path;

const IMAGE_MAX_COLS: u32 = 28;
const IMAGE_MAX_ROWS: u32 = 14;
const BASE64_TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

enum ColorMode {
    Off,
    Basic,
    Ansi256,
    True,
}

struct Theme {
    reset: &'static str,
    title: &'static str,
    sep: &'static str,
    label: &'static str,
    art: &'static str,
}

fn load_ascii_art(id: &str, id_like: &str) -> Vec<String> {
    if let Some(path) = env::var_os("FASTERFETCH_ASCII_FILE") {
        if let Some(lines) = read_ascii_file(Path::new(&path)) {
            return lines;
        }
    }

    let mut names = Vec::new();

    if !id.is_empty() {
        names.push(id.to_string());
    }

    for tok in id_like.split_whitespace() {
        names.push(tok.to_string());
    }

    names.push("linux".to_string());

    let roots = ascii_roots();

    for name in &names {
        for root in &roots {
            let candidates = [
                format!("{}/{}.txt", root, name),
                format!("{}/{}", root, name),
            ];

            for c in &candidates {
                let p = Path::new(c);
                if p.is_file() {
                    if let Some(lines) = read_ascii_file(p) {
                        return lines;
                    }
                }
            }
        }
    }

    for root in &roots {
        let candidates = [format!("{}/ascii.txt", root), format!("{}/ascii", root)];

        for c in &candidates {
            let p = Path::new(c);
            if p.is_file() {
                if let Some(lines) = read_ascii_file(p) {
                    return lines;
                }
            }
        }
    }

    Vec::new()
}

fn ascii_roots() -> Vec<String> {
    let mut roots = Vec::new();

    if let Ok(xdg) = env::var("XDG_CONFIG_HOME") {
        if !xdg.is_empty() {
            roots.push(format!("{}/fasterfetch/ascii", xdg));
            roots.push(format!("{}/fasterfetch", xdg));
        }
    }

    if let Ok(home) = env::var("HOME") {
        roots.push(format!("{}/.config/fasterfetch/ascii", home));
        roots.push(format!("{}/.config/fasterfetch", home));
        roots.push(format!("{}/.local/share/fasterfetch/ascii", home));
    }

    roots.push("/etc/fasterfetch/ascii".to_string());
    roots.push("/usr/share/fasterfetch/ascii".to_string());
    roots.push("/usr/local/share/fasterfetch/ascii".to_string());

    roots
}

fn read_ascii_file(path: &Path) -> Option<Vec<String>> {
    let content = fs::read_to_string(path).ok()?;

    let mut lines: Vec<String> = content
        .lines()
        .map(|l| l.trim_end_matches('\r').replace('\t', "    "))
        .collect();

    while lines.last().map(|l| l.trim().is_empty()).unwrap_or(false) {
        lines.pop();
    }

    if lines.is_empty() {
        None
    } else {
        Some(lines)
    }
}

fn main() {
    let _ = run();
}

fn run() -> io::Result<()> {
    let args: Vec<String> = env::args().collect();

    let mode = color_mode();
    let theme = theme_for(mode);

    let (os_pretty, os_id, os_like) = get_os_info();
    let username = env::var("USER").unwrap_or_else(|_| "user".to_string());
    let hostname = read_trim("/proc/sys/kernel/hostname").unwrap_or_else(|| "nixos".to_string());
    let host = get_host();
    let kernel = read_trim("/proc/sys/kernel/osrelease").unwrap_or_else(|| "Unknown".to_string());
    let uptime = get_uptime();
    let packages = get_packages();
    let shell = get_shell();
    let wm = env::var("XDG_CURRENT_DESKTOP")
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| "Unknown".to_string());
    let cpu = get_cpu();
    let gpu = get_gpu();
    let (mem, swap) = get_mem_swap();

    let info = build_info(
        &theme, &username, &hostname, &os_pretty, &host, &kernel, &uptime, &packages, &shell, &wm,
        &cpu, &gpu, &mem, &swap,
    );

    let image_path = find_image_path(&args);
    let force_ascii = env::var_os("FASTERFETCH_FORCE_ASCII").is_some();
    let force_image = env::var_os("FASTERFETCH_FORCE_IMAGE").is_some();

    let mut out = io::BufWriter::new(io::stdout());

    if !force_ascii && (force_image || supports_kitty_graphics()) {
        if let Some(path) = image_path {
            if let Ok(data) = fs::read(&path) {
                if let Some((w, h)) = png_dimensions(&data) {
                    let (cols, rows) = fit_image_size(w, h);
                    write_kitty_image(&mut out, &data, cols, rows)?;

                    let col_jump = format!("\x1b[{}G", cols.saturating_add(3));
                    for line in &info {
                        writeln!(out, "{}{}", col_jump, line)?;
                    }

                    writeln!(out)?;
                    return out.flush();
                }
            }
        }
    }

    let art = load_ascii_art(&os_id, &os_like);
    write_ascii_layout(&mut out, &theme, &art, &info)?;
    out.flush()
}

fn build_info(
    theme: &Theme,
    username: &str,
    hostname: &str,
    os: &str,
    host: &str,
    kernel: &str,
    uptime: &str,
    packages: &str,
    shell: &str,
    wm: &str,
    cpu: &str,
    gpu: &str,
    mem: &str,
    swap: &str,
) -> Vec<String> {
    let mut lines = Vec::with_capacity(13);
    let sep_len = username.chars().count() + hostname.chars().count() + 1;

    lines.push(format!(
        "{}{}@{}{}",
        theme.title, username, hostname, theme.reset
    ));
    lines.push(format!(
        "{}{}{}",
        theme.sep,
        "-".repeat(sep_len),
        theme.reset
    ));
    lines.push(info_line(theme, "OS:", os));
    lines.push(info_line(theme, "Host:", host));
    lines.push(info_line(theme, "Kernel:", kernel));
    lines.push(info_line(theme, "Uptime:", uptime));
    lines.push(info_line(theme, "Pkgs:", packages));
    lines.push(info_line(theme, "Shell:", shell));
    lines.push(info_line(theme, "WM:", wm));
    lines.push(info_line(theme, "CPU:", cpu));
    lines.push(info_line(theme, "GPU:", gpu));
    lines.push(info_line(theme, "Memory:", mem));
    lines.push(info_line(theme, "Swap:", swap));

    lines
}

fn info_line(theme: &Theme, label: &str, value: &str) -> String {
    format!("{}{:<7}{} {}", theme.label, label, theme.reset, value)
}

fn color_mode() -> ColorMode {
    if env::var_os("NO_COLOR").is_some() {
        return ColorMode::Off;
    }

    let force_color = env::var_os("FORCE_COLOR").is_some();
    if !force_color && !io::stdout().is_terminal() {
        return ColorMode::Off;
    }

    if let Ok(v) = env::var("COLORTERM") {
        let v = v.to_ascii_lowercase();
        if v == "truecolor" || v == "24bit" {
            return ColorMode::True;
        }
    }

    let term_program = env::var("TERM_PROGRAM").unwrap_or_default();
    let term = env::var("TERM").unwrap_or_default();

    if term_program == "kitty"
        || term.contains("kitty")
        || term.contains("wezterm")
        || term_program == "WezTerm"
    {
        return ColorMode::True;
    }

    if term.contains("256") {
        return ColorMode::Ansi256;
    }

    if term == "dumb" {
        return ColorMode::Off;
    }

    ColorMode::Basic
}

fn theme_for(mode: ColorMode) -> Theme {
    match mode {
        ColorMode::True => Theme {
            reset: "\x1b[0m",
            title: "\x1b[1;38;2;166;227;161m",
            sep: "\x1b[38;2;108;112;134m",
            label: "\x1b[38;2;203;166;247m",
            art: "\x1b[38;2;137;180;250m",
        },
        ColorMode::Ansi256 => Theme {
            reset: "\x1b[0m",
            title: "\x1b[1;38;5;114m",
            sep: "\x1b[38;5;245m",
            label: "\x1b[38;5;141m",
            art: "\x1b[38;5;75m",
        },
        ColorMode::Basic => Theme {
            reset: "\x1b[0m",
            title: "\x1b[1;32m",
            sep: "\x1b[1;30m",
            label: "\x1b[1;35m",
            art: "\x1b[1;34m",
        },
        ColorMode::Off => Theme {
            reset: "",
            title: "",
            sep: "",
            label: "",
            art: "",
        },
    }
}

fn supports_kitty_graphics() -> bool {
    if !io::stdout().is_terminal() {
        return false;
    }

    if env::var_os("KITTY_WINDOW_ID").is_some() {
        return true;
    }

    let term = env::var("TERM").unwrap_or_default();
    let term_program = env::var("TERM_PROGRAM").unwrap_or_default();
    let terminal_emulator = env::var("TERMINAL_EMULATOR").unwrap_or_default();

    term.contains("kitty")
        || term.contains("wezterm")
        || term.contains("foot")
        || term_program == "kitty"
        || term_program == "WezTerm"
        || terminal_emulator == "WezTerm"
}

fn find_image_path(args: &[String]) -> Option<String> {
    if args.len() > 1 {
        let p = Path::new(&args[1]);
        if p.exists() {
            return Some(args[1].clone());
        }
        return None;
    }

    let home = env::var("HOME").unwrap_or_default();
    let candidates = [
        format!("{}/.config/fasterfetch/logo.png", home),
        format!("{}/.config/fasterfetch/logo.jpg", home),
        format!("{}/.config/fasterfetch/logo.jpeg", home),
    ];

    candidates.into_iter().find(|p| Path::new(p).exists())
}

#[inline]
fn png_dimensions(data: &[u8]) -> Option<(u32, u32)> {
    if data.len() >= 24
        && data[0] == 137
        && data[1] == 80
        && data[2] == 78
        && data[3] == 71
        && data[4] == 13
        && data[5] == 10
        && data[6] == 26
        && data[7] == 10
        && &data[12..16] == b"IHDR"
    {
        let w = u32::from_be_bytes([data[16], data[17], data[18], data[19]]);
        let h = u32::from_be_bytes([data[20], data[21], data[22], data[23]]);
        if w > 0 && h > 0 {
            return Some((w, h));
        }
    }

    None
}

#[inline]
fn fit_image_size(w: u32, h: u32) -> (u32, u32) {
    if w == 0 || h == 0 {
        return (IMAGE_MAX_COLS, IMAGE_MAX_ROWS + 1);
    }

    let aspect = w as f64 / h as f64;
    let mut cols = (IMAGE_MAX_ROWS as f64 * aspect * 2.0).floor() as u32;

    if cols == 0 {
        cols = 1;
    }

    if cols > IMAGE_MAX_COLS {
        cols = IMAGE_MAX_COLS;
    }

    let mut rows = (cols as f64 / (aspect * 2.0)).ceil() as u32;

    if rows == 0 {
        rows = 1;
    }

    if rows > IMAGE_MAX_ROWS {
        rows = IMAGE_MAX_ROWS;
    }

    (cols, rows + 1)
}

fn write_kitty_image(out: &mut impl Write, data: &[u8], cols: u32, rows: u32) -> io::Result<()> {
    for _ in 0..rows {
        writeln!(out)?;
    }

    write!(out, "\x1b[{}A", rows)?;

    let chunk_input = 3072usize;
    let total_chunks = (data.len() + chunk_input - 1) / chunk_input;

    if total_chunks == 0 {
        return Ok(());
    }

    let mut buf = [0u8; 4096];

    for (idx, chunk) in data.chunks(chunk_input).enumerate() {
        let n = base64_encode_block(chunk, &mut buf);

        if idx == 0 {
            write!(out, "\x1b_Ga=T,f=100,t=d,c={}", cols)?;
            if total_chunks > 1 {
                write!(out, ",m=1")?;
            }
            out.write_all(b";")?;
        } else {
            let m = if idx + 1 == total_chunks { 0 } else { 1 };
            write!(out, "\x1b_Gm={}", m)?;
            out.write_all(b";")?;
        }

        out.write_all(&buf[..n])?;
        out.write_all(b"\x1b\\")?;
    }

    write!(out, "\x1b[{}A", rows)?;
    Ok(())
}

#[inline]
fn base64_encode_block(input: &[u8], out: &mut [u8; 4096]) -> usize {
    let mut o = 0;
    let mut i = 0;

    while i + 3 <= input.len() {
        let b0 = input[i] as usize;
        let b1 = input[i + 1] as usize;
        let b2 = input[i + 2] as usize;

        out[o] = BASE64_TABLE[b0 >> 2];
        out[o + 1] = BASE64_TABLE[((b0 & 3) << 4) | (b1 >> 4)];
        out[o + 2] = BASE64_TABLE[((b1 & 15) << 2) | (b2 >> 6)];
        out[o + 3] = BASE64_TABLE[b2 & 63];

        o += 4;
        i += 3;
    }

    let rem = input.len() - i;

    if rem == 1 {
        let b0 = input[i] as usize;
        out[o] = BASE64_TABLE[b0 >> 2];
        out[o + 1] = BASE64_TABLE[(b0 & 3) << 4];
        out[o + 2] = b'=';
        out[o + 3] = b'=';
        o += 4;
    } else if rem == 2 {
        let b0 = input[i] as usize;
        let b1 = input[i + 1] as usize;
        out[o] = BASE64_TABLE[b0 >> 2];
        out[o + 1] = BASE64_TABLE[((b0 & 3) << 4) | (b1 >> 4)];
        out[o + 2] = BASE64_TABLE[(b1 & 15) << 2];
        out[o + 3] = b'=';
        o += 4;
    }

    o
}

fn write_ascii_layout(
    out: &mut impl Write,
    theme: &Theme,
    art: &[String],
    info: &[String],
) -> io::Result<()> {
    if art.is_empty() {
        for line in info {
            writeln!(out, "{}", line)?;
        }
        return Ok(());
    }

    let width = art.iter().map(|l| visible_len(l)).max().unwrap_or(0);
    let max = art.len().max(info.len());
    let colored = art.iter().any(|l| l.contains('\x1b'));

    for i in 0..max {
        let art_line = art.get(i).map(String::as_str).unwrap_or("");

        if colored {
            write!(out, "{}", art_line)?;
            out.write_all(b"\x1b[0m")?;
        } else {
            write!(out, "{}{}{}", theme.art, art_line, theme.reset)?;
        }

        let pad = width.saturating_sub(visible_len(art_line)) + 3;
        write!(out, "{:pad$}", "", pad = pad)?;

        if let Some(line) = info.get(i) {
            write!(out, "{}", line)?;
        }

        writeln!(out)?;
    }

    Ok(())
}

fn visible_len(s: &str) -> usize {
    let mut len = 0;
    let mut chars = s.chars();

    while let Some(c) = chars.next() {
        if c == '\x1b' {
            if let Some(next) = chars.next() {
                if next == '[' {
                    for ch in chars.by_ref() {
                        if ch.is_ascii_alphabetic() {
                            break;
                        }
                    }
                }
            }
        } else {
            len += 1;
        }
    }

    len
}

fn get_os_info() -> (String, String, String) {
    let content = fs::read_to_string("/etc/os-release").unwrap_or_default();

    let mut pretty = String::new();
    let mut id = String::new();
    let mut id_like = String::new();

    for line in content.lines() {
        if let Some(v) = line.strip_prefix("PRETTY_NAME=") {
            pretty = unquote(v);
        } else if let Some(v) = line.strip_prefix("ID=") {
            id = unquote(v).to_ascii_lowercase();
        } else if let Some(v) = line.strip_prefix("ID_LIKE=") {
            id_like = unquote(v).to_ascii_lowercase();
        }
    }

    if pretty.is_empty() {
        pretty = if id.is_empty() {
            "Linux".to_string()
        } else {
            id.clone()
        };
    }

    (pretty, id, id_like)
}

fn unquote(s: &str) -> String {
    s.trim_matches('"').trim_matches('\'').trim().to_string()
}

fn read_trim<P: AsRef<Path>>(path: P) -> Option<String> {
    fs::read(path).ok().and_then(|b| {
        let s = String::from_utf8_lossy(&b);
        let s = s.trim_matches('\0').trim();
        if s.is_empty() {
            None
        } else {
            Some(s.to_string())
        }
    })
}

fn get_uptime() -> String {
    fs::read_to_string("/proc/uptime")
        .ok()
        .and_then(|s| {
            let uptime_secs = s.split_whitespace().next()?.parse::<f64>().ok()? as u64;
            let days = uptime_secs / 86400;
            let hours = (uptime_secs % 86400) / 3600;
            let mins = (uptime_secs % 3600) / 60;

            if days > 0 {
                Some(format!("{}d {}h {}m", days, hours, mins))
            } else if hours > 0 {
                Some(format!("{}h {}m", hours, mins))
            } else {
                Some(format!("{}m", mins))
            }
        })
        .unwrap_or_else(|| "Unknown".to_string())
}

fn get_shell() -> String {
    let mut pid = std::process::id();

    for _ in 0..64 {
        if pid <= 1 {
            break;
        }

        if let Some(comm) = read_trim(format!("/proc/{}/comm", pid)) {
            let comm = comm.trim_start_matches('-').to_string();
            if is_known_shell(&comm) {
                return comm;
            }
        }

        match ppid_of(pid) {
            Some(p) => pid = p,
            None => break,
        }
    }

    if let Ok(shell) = env::var("SHELL") {
        if let Some(name) = Path::new(&shell).file_name() {
            return name.to_string_lossy().to_string();
        }
    }

    "unknown".to_string()
}

fn ppid_of(pid: u32) -> Option<u32> {
    let stat = fs::read_to_string(format!("/proc/{}/stat", pid)).ok()?;
    let r = stat.rfind(')')?;
    let mut fields = stat[r + 1..].split_whitespace();
    fields.next();
    fields.next()?.parse().ok()
}

fn is_known_shell(name: &str) -> bool {
    matches!(
        name,
        "sfsh"
            | "bash"
            | "zsh"
            | "fish"
            | "sh"
            | "dash"
            | "ksh"
            | "mksh"
            | "tcsh"
            | "csh"
            | "ash"
            | "nu"
            | "xonsh"
            | "elvish"
    )
}

fn get_cpu() -> String {
    fs::read_to_string("/proc/cpuinfo")
        .ok()
        .and_then(|content| {
            for line in content.lines() {
                if let Some((key, value)) = line.split_once(':') {
                    let key = key.trim();
                    if key == "model name"
                        || key == "Hardware"
                        || key == "cpu model"
                        || key == "Model"
                    {
                        let value = value.trim();
                        if !value.is_empty() {
                            return Some(value.to_string());
                        }
                    }
                }
            }
            None
        })
        .unwrap_or_else(|| "Generic CPU".to_string())
}

fn get_mem_swap() -> (String, String) {
    let content = fs::read_to_string("/proc/meminfo").unwrap_or_default();

    let mut mem_total = 0u64;
    let mut mem_avail = 0u64;
    let mut mem_free = 0u64;
    let mut buffers = 0u64;
    let mut cached = 0u64;
    let mut swap_total = 0u64;
    let mut swap_free = 0u64;

    for line in content.lines() {
        let mut parts = line.split_whitespace();
        let key = parts.next().unwrap_or("");
        let val = parts.next().unwrap_or("0").parse::<u64>().unwrap_or(0);

        match key {
            "MemTotal:" => mem_total = val,
            "MemAvailable:" => mem_avail = val,
            "MemFree:" => mem_free = val,
            "Buffers:" => buffers = val,
            "Cached:" => cached = val,
            "SwapTotal:" => swap_total = val,
            "SwapFree:" => swap_free = val,
            _ => {}
        }
    }

    if mem_avail == 0 {
        mem_avail = mem_free.saturating_add(buffers).saturating_add(cached);
    }

    let mem_used = mem_total.saturating_sub(mem_avail);
    let mem_str = format!(
        "{:.2} GiB / {:.2} GiB ({:.0}%)",
        mem_used as f64 / 1048576.0,
        mem_total as f64 / 1048576.0,
        if mem_total > 0 {
            (mem_used as f64 / mem_total as f64) * 100.0
        } else {
            0.0
        }
    );

    let swap_used = swap_total.saturating_sub(swap_free);
    let swap_str = format!(
        "{:.2} GiB / {:.2} GiB ({:.0}%)",
        swap_used as f64 / 1048576.0,
        swap_total as f64 / 1048576.0,
        if swap_total > 0 {
            (swap_used as f64 / swap_total as f64) * 100.0
        } else {
            0.0
        }
    );

    (mem_str, swap_str)
}

fn get_packages() -> String {
    let mut counts = Vec::new();

    let portage = count_portage();
    if portage > 0 {
        counts.push(format!("{} (portage)", portage));
    }

    let pacman = count_dirs("/var/lib/pacman/local");
    if pacman > 0 {
        counts.push(format!("{} (pacman)", pacman));
    }

    if let Ok(content) = fs::read_to_string("/var/lib/dpkg/status") {
        let count = content.matches("Status: install ok installed").count();
        if count > 0 {
            counts.push(format!("{} (dpkg)", count));
        }
    }

    if let Ok(content) = fs::read_to_string("/lib/apk/db/installed") {
        let count = content.lines().filter(|l| l.starts_with("P:")).count();
        if count > 0 {
            counts.push(format!("{} (apk)", count));
        }
    }

    let xbps = count_entries("/var/db/xbps");
    if xbps > 0 {
        counts.push(format!("{} (xbps)", xbps));
    }

    if let Some(count) = count_rpm() {
        if count > 0 {
            counts.push(format!("{} (rpm)", count));
        }
    }

    let nix_system = count_entries("/run/current-system/sw/bin");
    let mut nix_user = 0;

    if let Ok(home) = env::var("HOME") {
        let user_path = format!("{}/.nix-profile/bin", home);
        nix_user = count_entries(&user_path);
    }

    if nix_system > 0 || nix_user > 0 {
        if nix_user > 0 {
            counts.push(format!("{} (nix), {} (user)", nix_system, nix_user));
        } else {
            counts.push(format!("{} (nix)", nix_system));
        }
    }

    if counts.is_empty() {
        "Unknown".to_string()
    } else {
        counts.join(", ")
    }
}

fn count_dirs<P: AsRef<Path>>(path: P) -> usize {
    fs::read_dir(path)
        .map(|entries| {
            entries
                .filter_map(|e| e.ok())
                .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
                .count()
        })
        .unwrap_or(0)
}

fn count_entries<P: AsRef<Path>>(path: P) -> usize {
    fs::read_dir(path)
        .map(|entries| entries.filter_map(|e| e.ok()).count())
        .unwrap_or(0)
}

fn count_portage() -> usize {
    let mut total = 0;

    if let Ok(categories) = fs::read_dir("/var/db/pkg") {
        for category in categories.flatten() {
            if category.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                total += count_dirs(category.path());
            }
        }
    }

    total
}

fn count_rpm() -> Option<usize> {
    for path in ["/var/lib/rpm/Packages", "/usr/lib/sysimage/rpm/Packages"] {
        if let Some(n) = read_bdb_count(path) {
            return Some(n);
        }
    }

    if Path::new("/var/lib/rpm/rpmdb.sqlite").exists()
        || Path::new("/usr/lib/sysimage/rpm/rpmdb.sqlite").exists()
    {
        if let Ok(out) = std::process::Command::new("rpm")
            .args(["-qa", "--qf", "x\n"])
            .output()
        {
            if out.status.success() {
                let count = out.stdout.iter().filter(|&&b| b == b'x').count();
                if count > 0 {
                    return Some(count);
                }
            }
        }
    }

    None
}

fn read_bdb_count(path: &str) -> Option<usize> {
    let mut f = fs::File::open(path).ok()?;
    let mut hdr = [0u8; 32];

    f.read_exact(&mut hdr).ok()?;

    let n = u32::from_le_bytes([hdr[28], hdr[29], hdr[30], hdr[31]]);

    if n > 0 && n < 200_000 {
        Some(n as usize)
    } else {
        None
    }
}

fn get_gpu() -> String {
    if let Ok(entries) = fs::read_dir("/sys/bus/pci/devices") {
        for entry in entries.flatten() {
            let path = entry.path();
            let class_path = path.join("class");

            if let Ok(class_str) = fs::read_to_string(&class_path) {
                let class_trimmed = class_str.trim().trim_start_matches("0x");

                if class_trimmed.starts_with("03") {
                    let vendor_path = path.join("vendor");
                    let device_path = path.join("device");

                    if let (Ok(v_raw), Ok(d_raw)) = (
                        fs::read_to_string(&vendor_path),
                        fs::read_to_string(&device_path),
                    ) {
                        let vendor = v_raw.trim().trim_start_matches("0x").to_uppercase();
                        let device = d_raw.trim().trim_start_matches("0x").to_uppercase();

                        let vendor_name = match vendor.as_str() {
                            "1002" => "AMD Radeon",
                            "10DE" => "NVIDIA",
                            "8086" => "Intel",
                            _ => "Unknown GPU",
                        };

                        if vendor == "1002" {
                            match device.as_str() {
                                "67DF" => return "AMD Radeon RX 570 Series".to_string(),
                                "731F" => return "AMD Radeon RX 5700 Series".to_string(),
                                "743F" => return "AMD Radeon RX 6400/6500 XT".to_string(),
                                "73BF" => return "AMD Radeon RX 6800/6900 Series".to_string(),
                                "744C" => return "AMD Radeon RX 7900 Series".to_string(),
                                _ => return format!("{} (0x{})", vendor_name, device),
                            }
                        } else if vendor == "10DE" {
                            match device.as_str() {
                                "2204" => return "NVIDIA GeForce RTX 3090".to_string(),
                                "2484" => return "NVIDIA GeForce RTX 3070".to_string(),
                                "2684" => return "NVIDIA GeForce RTX 4090".to_string(),
                                "2784" => return "NVIDIA GeForce RTX 4080".to_string(),
                                _ => return format!("{} (0x{})", vendor_name, device),
                            }
                        } else {
                            return format!("{} (0x{})", vendor_name, device);
                        }
                    }
                }
            }
        }
    }

    if let Ok(entries) = fs::read_dir("/proc/driver/nvidia/gpus") {
        for entry in entries.flatten() {
            if let Ok(info) = fs::read_to_string(entry.path().join("information")) {
                for line in info.lines() {
                    if line.starts_with("Model:") {
                        return line["Model:".len()..].trim().to_string();
                    }
                }
            }
        }
    }

    "Unknown GPU".to_string()
}

fn get_host() -> String {
    let vendor = read_trim("/sys/class/dmi/id/sys_vendor")
        .or_else(|| read_trim("/sys/devices/virtual/dmi/id/sys_vendor"))
        .unwrap_or_default();

    let product = read_trim("/sys/class/dmi/id/product_name")
        .or_else(|| read_trim("/sys/devices/virtual/dmi/id/product_name"))
        .unwrap_or_default();

    let board = read_trim("/sys/class/dmi/id/board_name")
        .or_else(|| read_trim("/sys/devices/virtual/dmi/id/board_name"))
        .unwrap_or_default();

    if !vendor.is_empty() && !product.is_empty() {
        format!("{} {}", vendor, product)
    } else if !product.is_empty() {
        product
    } else if !board.is_empty() {
        board
    } else if let Some(model) = read_trim("/sys/firmware/devicetree/base/model") {
        model
    } else {
        "Generic PC".to_string()
    }
}
