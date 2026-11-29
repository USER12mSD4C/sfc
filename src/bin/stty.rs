use std::env;
use std::fs::File;
use std::io::{self, Write};
use std::os::fd::AsRawFd;
use std::process;

const VERSION: &str = "stty (sfc coreutils) 1.6.0";
const HELP: &str = "Usage: stty [-F DEVICE | --file=DEVICE] [SETTING]...\n\
  or:  stty [-F DEVICE | --file=DEVICE] [-a|--all]\n\
  or:  stty [-F DEVICE | --file=DEVICE] [-g|--save]\n\
Print or change terminal characteristics.\n\
\n\
  -a, --all          print all current settings in human-readable form\n\
  -g, --save         print all current settings in a stty-readable form\n\
  -F, --file=DEVICE  open and use DEVICE instead of standard input\n\
      --help         display this help and exit\n\
      --version      output version information and exit\n\
\n\
Settings include [-]echo, [-]icanon, [-]isig, [-]opost, sane, raw, cooked,\n\
cbreak, evenp, oddp, pass8, rows N, cols N, size, speed, min N, time N.\n";

struct Flag {
    name: &'static str,
    mask: libc::tcflag_t,
    group: u8, // 0 = iflag, 1 = oflag, 2 = cflag, 3 = lflag
    sane: bool,
}

const FLAGS: &[Flag] = &[
    Flag { name: "ignbrk", mask: libc::IGNBRK, group: 0, sane: false },
    Flag { name: "brkint", mask: libc::BRKINT, group: 0, sane: true },
    Flag { name: "ignpar", mask: libc::IGNPAR, group: 0, sane: false },
    Flag { name: "parmrk", mask: libc::PARMRK, group: 0, sane: false },
    Flag { name: "inpck", mask: libc::INPCK, group: 0, sane: false },
    Flag { name: "istrip", mask: libc::ISTRIP, group: 0, sane: false },
    Flag { name: "inlcr", mask: libc::INLCR, group: 0, sane: false },
    Flag { name: "igncr", mask: libc::IGNCR, group: 0, sane: false },
    Flag { name: "icrnl", mask: libc::ICRNL, group: 0, sane: true },
    Flag { name: "ixon", mask: libc::IXON, group: 0, sane: true },
    Flag { name: "ixoff", mask: libc::IXOFF, group: 0, sane: false },
    Flag { name: "iuclc", mask: libc::IUCLC, group: 0, sane: false },
    Flag { name: "ixany", mask: libc::IXANY, group: 0, sane: false },
    Flag { name: "imaxbel", mask: libc::IMAXBEL, group: 0, sane: true },
    Flag { name: "iutf8", mask: libc::IUTF8, group: 0, sane: false },
    Flag { name: "opost", mask: libc::OPOST, group: 1, sane: true },
    Flag { name: "olcuc", mask: libc::OLCUC, group: 1, sane: false },
    Flag { name: "ocrnl", mask: libc::OCRNL, group: 1, sane: false },
    Flag { name: "onlcr", mask: libc::ONLCR, group: 1, sane: true },
    Flag { name: "onocr", mask: libc::ONOCR, group: 1, sane: false },
    Flag { name: "onlret", mask: libc::ONLRET, group: 1, sane: false },
    Flag { name: "ofill", mask: libc::OFILL, group: 1, sane: false },
    Flag { name: "ofdel", mask: libc::OFDEL, group: 1, sane: false },
    Flag { name: "parenb", mask: libc::PARENB, group: 2, sane: false },
    Flag { name: "parodd", mask: libc::PARODD, group: 2, sane: false },
    Flag { name: "cmspar", mask: libc::CMSPAR, group: 2, sane: false },
    Flag { name: "hupcl", mask: libc::HUPCL, group: 2, sane: false },
    Flag { name: "cstopb", mask: libc::CSTOPB, group: 2, sane: false },
    Flag { name: "cread", mask: libc::CREAD, group: 2, sane: true },
    Flag { name: "clocal", mask: libc::CLOCAL, group: 2, sane: false },
    Flag { name: "crtscts", mask: libc::CRTSCTS, group: 2, sane: false },
    Flag { name: "isig", mask: libc::ISIG, group: 3, sane: true },
    Flag { name: "icanon", mask: libc::ICANON, group: 3, sane: true },
    Flag { name: "iexten", mask: libc::IEXTEN, group: 3, sane: true },
    Flag { name: "echo", mask: libc::ECHO, group: 3, sane: true },
    Flag { name: "echoe", mask: libc::ECHOE, group: 3, sane: true },
    Flag { name: "echok", mask: libc::ECHOK, group: 3, sane: true },
    Flag { name: "echonl", mask: libc::ECHONL, group: 3, sane: false },
    Flag { name: "noflsh", mask: libc::NOFLSH, group: 3, sane: false },
    Flag { name: "xcase", mask: libc::XCASE, group: 3, sane: false },
    Flag { name: "tostop", mask: libc::TOSTOP, group: 3, sane: false },
    Flag { name: "echoprt", mask: libc::ECHOPRT, group: 3, sane: false },
    Flag { name: "echoctl", mask: libc::ECHOCTL, group: 3, sane: true },
    Flag { name: "echoke", mask: libc::ECHOKE, group: 3, sane: true },
    Flag { name: "flusho", mask: libc::FLUSHO, group: 3, sane: false },
    Flag { name: "extproc", mask: libc::EXTPROC, group: 3, sane: false },
];

fn baud_from_termios(termios: &libc::termios) -> String {
    let speed = termios.c_cflag & libc::CBAUD;
    let table: &[(libc::tcflag_t, u32)] = &[
        (libc::B0, 0), (libc::B50, 50), (libc::B75, 75), (libc::B110, 110),
        (libc::B134, 134), (libc::B150, 150), (libc::B200, 200),
        (libc::B300, 300), (libc::B600, 600), (libc::B1200, 1200),
        (libc::B1800, 1800), (libc::B2400, 2400), (libc::B4800, 4800),
        (libc::B9600, 9600), (libc::B19200, 19200), (libc::B38400, 38400),
        (libc::B57600, 57600), (libc::B115200, 115200),
        (libc::B230400, 230400), (libc::B460800, 460800),
        (libc::B500000, 500000), (libc::B576000, 576000),
        (libc::B921600, 921600), (libc::B1000000, 1000000),
    ];
    table
        .iter()
        .find(|(constant, _)| *constant == speed)
        .map(|(_, value)| value.to_string())
        .unwrap_or_else(|| "0".to_string())
}

fn flag_value(termios: &libc::termios, flag: &Flag) -> libc::tcflag_t {
    match flag.group {
        0 => termios.c_iflag,
        1 => termios.c_oflag,
        2 => termios.c_cflag,
        _ => termios.c_lflag,
    }
}

fn control_char(value: libc::cc_t) -> String {
    if value == 0 {
        return "<undef>".to_string();
    }
    if value == 127 {
        return "^?".to_string();
    }
    if value < 32 {
        return format!("^{}", (value + b'@') as char);
    }
    if value == 255 {
        return "ff".to_string();
    }
    format!("{}", value as char)
}

fn print_all(termios: &libc::termios, fd: i32) {
    let mut ws: libc::winsize = unsafe { std::mem::zeroed() };
    let (rows, cols) = if unsafe { libc::ioctl(fd, libc::TIOCGWINSZ, &mut ws) } == 0 {
        (ws.ws_row, ws.ws_col)
    } else {
        (0, 0)
    };
    let mut line: libc::c_int = 0;
    if unsafe { libc::ioctl(fd, libc::TIOCGETD, &mut line) } != 0 {
        line = 0;
    }
    println!(
        "speed {} baud; rows {}; columns {}; line = {};",
        baud_from_termios(termios),
        rows,
        cols,
        line
    );
    let cc_names = [
        ("intr", libc::VINTR), ("quit", libc::VQUIT), ("erase", libc::VERASE),
        ("kill", libc::VKILL), ("eof", libc::VEOF), ("eol", libc::VEOL),
        ("eol2", libc::VEOL2), ("swtch", libc::VSWTC), ("start", libc::VSTART),
        ("stop", libc::VSTOP), ("susp", libc::VSUSP), ("rprnt", libc::VREPRINT),
        ("werase", libc::VWERASE), ("lnext", libc::VLNEXT),
        ("discard", libc::VDISCARD), ("min", libc::VMIN), ("time", libc::VTIME),
    ];
    let mut line_text = String::new();
    for (index, (name, slot)) in cc_names.iter().enumerate() {
        let value = termios.c_cc[*slot];
        let text = if *name == "min" || *name == "time" {
            value.to_string()
        } else {
            control_char(value)
        };
        line_text.push_str(&format!("{name} = {text}"));
        if index % 6 == 5 || index == cc_names.len() - 1 {
            println!("{line_text};");
            line_text.clear();
        } else {
            line_text.push_str("; ");
        }
    }
    for group in [2u8, 0, 1, 3] {
        let mut parts = Vec::new();
        for flag in FLAGS.iter().filter(|flag| flag.group == group) {
            let is_set = flag_value(termios, flag) & flag.mask != 0;
            parts.push(format!("{}{}", if is_set { "" } else { "-" }, flag.name));
        }
        if group == 2 {
            let bits = termios.c_cflag & libc::CSIZE;
            let cs = match bits {
                libc::CS5 => "cs5", libc::CS6 => "cs6", libc::CS7 => "cs7", _ => "cs8",
            };
            // Insert the character size where GNU prints it.
            if let Some(index) = parts.iter().position(|part| part == "-cmspar") {
                parts.insert(index + 1, cs.to_string());
            } else {
                parts.push(cs.to_string());
            }
        }
        if group == 1 {
            for (mask, name) in [
                (libc::NL0, "nl0"), (libc::CR0, "cr0"), (libc::TAB0, "tab0"),
                (libc::BS0, "bs0"), (libc::VT0, "vt0"), (libc::FF0, "ff0"),
            ] {
                if termios.c_oflag & mask == mask {
                    parts.push(name.to_string());
                }
            }
        }
        if group == 0 || group == 3 {
            let split_at = parts
                .iter()
                .position(|part| part == if group == 0 { "-ixoff" } else { "-echoprt" })
                .map(|index| index + 1)
                .unwrap_or(parts.len());
            println!("{}", parts[..split_at].join(" "));
            if split_at < parts.len() {
                println!("{}", parts[split_at..].join(" "));
            }
        } else {
            println!("{}", parts.join(" "));
        }
    }
}

fn print_default(termios: &libc::termios, fd: i32) {
    let mut line: libc::c_int = 0;
    if unsafe { libc::ioctl(fd, libc::TIOCGETD, &mut line) } != 0 {
        line = 0;
    }
    println!(
        "speed {} baud; line = {};",
        baud_from_termios(termios),
        line
    );
    let deviations: Vec<String> = FLAGS
        .iter()
        .filter(|flag| (flag_value(termios, flag) & flag.mask != 0) != flag.sane)
        .map(|flag| format!("{}{}", if flag.sane { "-" } else { "" }, flag.name))
        .collect();
    if !deviations.is_empty() {
        println!("{}", deviations.join(" "));
    }
}

fn print_saved(termios: &libc::termios) {
    let mut fields = vec![
        format!("{:x}", termios.c_iflag),
        format!("{:x}", termios.c_oflag),
        format!("{:x}", termios.c_cflag),
        format!("{:x}", termios.c_lflag),
    ];
    for value in termios.c_cc.iter() {
        fields.push(format!("{:x}", value));
    }
    println!("{}", fields.join(":"));
}

fn invalid(arg: &str) -> ! {
    eprintln!("stty: invalid argument '{arg}'");
    eprintln!("Try 'stty --help' for more information.");
    process::exit(1);
}

fn set_sane(termios: &mut libc::termios) {
    for flag in FLAGS {
        let ptr = match flag.group {
            0 => &mut termios.c_iflag,
            1 => &mut termios.c_oflag,
            2 => &mut termios.c_cflag,
            _ => &mut termios.c_lflag,
        };
        if flag.sane {
            *ptr |= flag.mask;
        } else {
            *ptr &= !flag.mask;
        }
    }
    termios.c_cflag = (termios.c_cflag & !libc::CSIZE) | libc::CS8;
    for (slot, value) in [
        (libc::VINTR, 3u8), (libc::VQUIT, 28), (libc::VERASE, 127),
        (libc::VKILL, 21), (libc::VEOF, 4), (libc::VEOL, 0),
        (libc::VEOL2, 0), (libc::VSTART, 17), (libc::VSTOP, 19),
        (libc::VSUSP, 26), (libc::VMIN, 1), (libc::VTIME, 0),
    ] {
        termios.c_cc[slot] = value;
    }
}

fn validate_settings(settings: &[String]) {
    for arg in settings {
        let name = arg.strip_prefix('-').unwrap_or(arg);
        let known = FLAGS.iter().any(|flag| flag.name == name)
            || matches!(
                name,
                "sane" | "raw" | "cooked" | "cbreak" | "evenp" | "oddp" | "pass8"
                    | "nl" | "size" | "speed" | "rows" | "cols" | "columns" | "min"
                    | "time" | "tabs" | "ek" | "crt" | "dec" | "parity" | "litout"
                    | "lcase" | "hup"
            )
            || name.starts_with("cs")
            || name.starts_with("ispeed")
            || name.starts_with("ospeed")
            || name.parse::<u32>().is_ok();
        if !known {
            invalid(arg);
        }
    }
}

fn apply_settings(termios: &mut libc::termios, settings: &[String], fd: i32) {
    let mut index = 0;
    while index < settings.len() {
        let arg = &settings[index];
        let (negated, name) = if let Some(rest) = arg.strip_prefix('-') {
            (true, rest)
        } else {
            (false, arg.as_str())
        };
        match name {
            "sane" => set_sane(termios),
            "raw" | "cooked" | "cbreak" | "evenp" | "oddp" | "pass8" | "nl" => {
                // All of these are combinations of flags; handle the common ones.
                if name == "raw" || negated && name == "cooked" {
                    set_sane(termios);
                    for flag in FLAGS {
                        let ptr = match flag.group {
                            0 => &mut termios.c_iflag,
                            1 => &mut termios.c_oflag,
                            2 => &mut termios.c_cflag,
                            _ => &mut termios.c_lflag,
                        };
                        if matches!(flag.name, "brkint" | "ignpar" | "parmrk" | "inpck" | "istrip"
                            | "inlcr" | "igncr" | "icrnl" | "ixon" | "ixoff" | "icanon"
                            | "opost" | "isig")
                        {
                            *ptr &= !flag.mask;
                        }
                    }
                    termios.c_cc[libc::VMIN] = 1;
                    termios.c_cc[libc::VTIME] = 0;
                } else if name == "cooked" || negated && name == "raw" {
                    set_sane(termios);
                } else if name == "cbreak" {
                    termios.c_lflag &= !libc::ICANON;
                } else if name == "evenp" || negated && name == "oddp" {
                    termios.c_cflag |= libc::PARENB;
                    termios.c_cflag &= !libc::PARODD;
                    termios.c_cflag = (termios.c_cflag & !libc::CSIZE) | libc::CS7;
                } else if name == "oddp" || negated && name == "evenp" {
                    termios.c_cflag |= libc::PARENB | libc::PARODD;
                    termios.c_cflag = (termios.c_cflag & !libc::CSIZE) | libc::CS7;
                } else if name == "pass8" {
                    termios.c_cflag &= !(libc::PARENB | libc::CSIZE);
                    termios.c_cflag |= libc::CS8;
                    termios.c_iflag &= !libc::ISTRIP;
                }
            }
            "rows" | "cols" | "columns" | "min" | "time" => {
                index += 1;
                let value = settings
                    .get(index)
                    .and_then(|value| value.parse::<libc::cc_t>().ok())
                    .unwrap_or_else(|| invalid(arg));
                match name {
                    "rows" | "cols" | "columns" => {
                        let mut ws: libc::winsize = unsafe { std::mem::zeroed() };
                        if unsafe { libc::ioctl(fd, libc::TIOCGWINSZ, &mut ws) } == 0 {
                            if name == "rows" {
                                ws.ws_row = value as u16;
                            } else {
                                ws.ws_col = value as u16;
                            }
                            unsafe {
                                libc::ioctl(fd, libc::TIOCSWINSZ, &ws);
                            }
                        }
                    }
                    "min" => termios.c_cc[libc::VMIN] = value,
                    _ => termios.c_cc[libc::VTIME] = value,
                }
            }
            "size" => {
                let mut ws: libc::winsize = unsafe { std::mem::zeroed() };
                if unsafe { libc::ioctl(fd, libc::TIOCGWINSZ, &mut ws) } == 0 {
                    println!("{} {}", ws.ws_row, ws.ws_col);
                }
                return;
            }
            "speed" => {
                println!("{}", baud_from_termios(termios));
                return;
            }
            _ => {
                let flag = FLAGS.iter().find(|flag| flag.name == name);
                match flag {
                    Some(flag) => {
                        let ptr = match flag.group {
                            0 => &mut termios.c_iflag,
                            1 => &mut termios.c_oflag,
                            2 => &mut termios.c_cflag,
                            _ => &mut termios.c_lflag,
                        };
                        if negated {
                            *ptr &= !flag.mask;
                        } else {
                            *ptr |= flag.mask;
                        }
                    }
                    None => invalid(arg),
                }
            }
        }
        index += 1;
    }
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut device: Option<String> = None;
    let mut settings = Vec::new();
    let mut all = false;
    let mut save = false;
    let mut index = 0;
    let mut stop_options = false;

    while index < args.len() {
        let arg = &args[index];
        if !stop_options && arg == "--" {
            stop_options = true;
            index += 1;
            continue;
        }
        if !stop_options && arg.starts_with('-') && arg.len() > 1 {
            match arg.as_str() {
                "-a" | "--all" => all = true,
                "-g" | "--save" => save = true,
                "--help" => {
                    print!("{HELP}");
                    return;
                }
                "--version" => {
                    println!("{VERSION}");
                    return;
                }
                "-F" | "--file" => {
                    index += 1;
                    device = args.get(index).cloned();
                }
                _ if arg.starts_with("--file=") => device = Some(arg[7..].to_string()),
                _ => settings.push(arg.clone()),
            }
        } else {
            settings.push(arg.clone());
        }
        index += 1;
    }

    if !all && !save && !settings.is_empty() {
        validate_settings(&settings);
    }

    let file: Box<dyn AsRawFd> = match &device {
        Some(path) => match File::open(path) {
            Ok(file) => Box::new(file),
            Err(error) => {
                eprintln!("stty: cannot open '{path}': {error}");
                process::exit(1);
            }
        },
        None => Box::new(io::stdin()),
    };
    let fd = file.as_raw_fd();
    let mut termios: libc::termios = unsafe { std::mem::zeroed() };
    if unsafe { libc::tcgetattr(fd, &mut termios) } != 0 {
        let name = device.clone().unwrap_or_else(|| "standard input".to_string());
        eprintln!("stty: '{name}': Inappropriate ioctl for device");
        process::exit(1);
    }

    if all {
        print_all(&termios, fd);
    } else if save {
        print_saved(&termios);
    } else if settings.is_empty() {
        print_default(&termios, fd);
    } else {
        apply_settings(&mut termios, &settings, fd);
        unsafe {
            libc::tcsetattr(fd, libc::TCSANOW, &termios);
        }
    }
    let _ = io::stdout().flush();
}
