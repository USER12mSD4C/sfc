use std::env;
use std::ffi::{CStr, CString};
use std::fs;
use std::io::{self, Write};

const CATEGORIES: [&str; 12] = [
    "LC_CTYPE",
    "LC_NUMERIC",
    "LC_TIME",
    "LC_COLLATE",
    "LC_MONETARY",
    "LC_MESSAGES",
    "LC_PAPER",
    "LC_NAME",
    "LC_ADDRESS",
    "LC_TELEPHONE",
    "LC_MEASUREMENT",
    "LC_IDENTIFICATION",
];

const KNOWN_LOCALES: [&str; 36] = [
    "C",
    "C.utf8",
    "POSIX",
    "en_US.utf8",
    "ru_RU.utf8",
    "af_ZA.utf8",
    "ar_EG.utf8",
    "bg_BG.utf8",
    "ca_ES.utf8",
    "cs_CZ.utf8",
    "da_DK.utf8",
    "de_DE.utf8",
    "el_GR.utf8",
    "en_GB.utf8",
    "es_ES.utf8",
    "et_EE.utf8",
    "fi_FI.utf8",
    "fr_FR.utf8",
    "ga_IE.utf8",
    "he_IL.utf8",
    "hi_IN.utf8",
    "hr_HR.utf8",
    "hu_HU.utf8",
    "it_IT.utf8",
    "ja_JP.utf8",
    "ko_KR.utf8",
    "lt_LT.utf8",
    "lv_LV.utf8",
    "nl_NL.utf8",
    "pl_PL.utf8",
    "pt_PT.utf8",
    "ro_RO.utf8",
    "sk_SK.utf8",
    "sl_SI.utf8",
    "sv_SE.utf8",
    "zh_CN.utf8",
];

fn langinfo(item: libc::nl_item) -> String {
    unsafe {
        let p = libc::nl_langinfo(item);
        if p.is_null() {
            String::new()
        } else {
            CStr::from_ptr(p).to_string_lossy().into_owned()
        }
    }
}

fn cstring(s: &str) -> CString {
    CString::new(s).unwrap_or_else(|_| CString::new("").unwrap())
}

fn locale_available(name: &str) -> bool {
    unsafe {
        let n = cstring(name);
        !libc::setlocale(libc::LC_ALL, n.as_ptr()).is_null()
    }
}

fn codeset() -> String {
    let cs = langinfo(14);
    if cs.is_empty() {
        "ANSI_X3.4-1968".to_string()
    } else {
        cs
    }
}

fn locale_value(category: &str, lang: &str) -> String {
    if let Ok(v) = env::var("LC_ALL") {
        if !v.is_empty() {
            return v;
        }
    }
    if let Ok(v) = env::var(category) {
        if !v.is_empty() {
            return v;
        }
    }
    if !lang.is_empty() {
        return lang.to_string();
    }
    "C".to_string()
}

fn print_all(out: &mut impl Write) -> io::Result<()> {
    let lang = env::var("LANG").unwrap_or_default();
    writeln!(out, "LANG={}", lang)?;
    for cat in CATEGORIES {
        writeln!(out, "{}=\"{}\"", cat, locale_value(cat, &lang))?;
    }
    let all = env::var("LC_ALL").unwrap_or_default();
    writeln!(out, "LC_ALL={}", all)
}

fn codepoint(s: &str) -> i64 {
    s.chars().next().map(|c| c as i64).unwrap_or(0)
}

fn q(value: impl std::fmt::Display, named: bool) -> String {
    if named { format!("\"{}\"", value) } else { format!("{}", value) }
}

fn print_keyword(category: &str, named: bool, out: &mut impl Write) -> io::Result<()> {
    macro_rules! emit {
        ($name:expr, $value:expr) => {
            if named {
                writeln!(out, "{}={}", $name, $value)?
            } else {
                writeln!(out, "{}", $value)?
            }
        };
    }
    match category {
        "LC_CTYPE" => {
            let classes = ["upper", "lower", "alpha", "digit", "xdigit", "space", "print", "graph", "blank", "cntrl", "punct", "alnum"]
                .iter().map(|c| q(c, named)).collect::<Vec<_>>().join(";");
            let maps = ["toupper", "tolower"].iter().map(|c| q(c, named)).collect::<Vec<_>>().join(";");
            emit!("ctype-class-names", classes);
            emit!("ctype-map-names", maps);
            emit!("ctype-width", "7");
            emit!("ctype-mb-cur-max", if codeset().to_ascii_uppercase().contains("UTF") { "6" } else { "1" });
            emit!("charmap", q(codeset(), named));
            emit!("ctype-class-offset", "72");
            emit!("ctype-map-offset", "84");
            emit!("ctype-indigits_mb-len", "1");
            for i in 0..10 {
                emit!(format!("ctype-indigits{}_mb", i), q(i, named));
            }
        }
        "LC_NUMERIC" => {
            let decimal = langinfo(65536);
            let thousands = langinfo(65537);
            let grouping = langinfo(65538);
            let grouping_value = grouping
                .as_bytes()
                .first()
                .map(|&b| if b == 127 { -1i64 } else { b as i64 })
                .unwrap_or(-1);
            emit!("decimal_point", q(decimal.clone(), named));
            emit!("thousands_sep", q(thousands.clone(), named));
            emit!("grouping", grouping_value.to_string());
            emit!("numeric-decimal-point-wc", codepoint(&decimal).to_string());
            emit!("numeric-thousands-sep-wc", codepoint(&thousands).to_string());
            emit!("numeric-codeset", q(codeset(), named));
        }
        "LC_TIME" => {
            let joined = |base: i32, count: i32| -> String {
                (0..count).map(|i| q(langinfo(base + i), named)).collect::<Vec<_>>().join(";")
            };
            emit!("abday", joined(131072, 7));
            emit!("day", joined(131079, 7));
            emit!("abmon", joined(131086, 12));
            emit!("mon", joined(131098, 12));
            emit!("am_pm", joined(327680 + 2, 2));
            emit!("d_t_fmt", langinfo(131112));
        }
        "LC_MONETARY" => {
            emit!("int_curr_symbol", q(langinfo(262144), named));
            emit!("currency_symbol", q(langinfo(262145), named));
        }
        "LC_MESSAGES" => {
            emit!("yesexpr", q(langinfo(327680), named));
            emit!("noexpr", q(langinfo(327681), named));
            emit!("yesstr", q(langinfo(327682), named));
            emit!("nostr", q(langinfo(327683), named));
            emit!("messages-codeset", q(codeset(), named));
        }
        _ => {}
    }
    Ok(())
}

fn list_charmaps(out: &mut impl Write) -> io::Result<()> {
    let dir = "/usr/share/i18n/charmaps";
    let mut names = Vec::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if let Some(stem) = name.strip_suffix(".gz").or_else(|| name.strip_suffix(".GNUmap")) {
                names.push(stem.to_string());
            }
        }
    }
    names.sort();
    for name in names {
        writeln!(out, "{}", name)?;
    }
    Ok(())
}

fn usage(program: &str) {
    eprintln!("Usage: {} [OPTION...] [NAME...]\nGet locale-specific information.", program);
}

fn emit(out: &[u8]) -> io::Result<()> {
    match io::stdout().write_all(out) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        Err(e) => Err(e),
    }
}

fn run() -> io::Result<i32> {
    let args: Vec<String> = env::args().collect();
    let program = args.first().map(String::as_str).unwrap_or("locale");
    let mut out: Vec<u8> = Vec::new();
    let mut mode = "all";
    let mut names: Vec<String> = Vec::new();
    let mut i = 1;
    while i < args.len() {
        let arg = &args[i];
        match arg.as_str() {
            "-a" | "--all-locales" => mode = "all-locales",
            "-m" | "--charmaps" => mode = "charmaps",
            "-k" | "--keywords" => mode = "keywords",
            "-v" | "--verbose" => mode = "verbose",
            "-h" | "--help" => {
                usage(program);
                emit(&out)?;
                return Ok(0);
            }
            "--version" => {
                writeln!(out, "locale (sfc coreutils) 1.6.0")?;
                emit(&out)?;
                return Ok(0);
            }
            "--" => {
                names.extend(args[i + 1..].iter().cloned());
                break;
            }
            _ if arg.starts_with('-') => {
                eprintln!("{}: unrecognized option '{}'", program, arg);
                usage(program);
                emit(&out)?;
                return Ok(1);
            }
            _ => names.push(arg.clone()),
        }
        i += 1;
    }

    let mut rc = 0;
    match mode {
        "all-locales" => {
            let mut seen = std::collections::HashSet::new();
            for name in KNOWN_LOCALES {
                if locale_available(name) && seen.insert(name) {
                    writeln!(out, "{}", name)?;
                }
            }
        }
        "charmaps" => list_charmaps(&mut out)?,
        "keywords" => {
            for name in &names {
                if CATEGORIES.contains(&name.as_str()) || name == "LC_ALL" {
                    print_keyword(name, true, &mut out)?;
                } else {
                    eprintln!("{}: unknown name \"{}\"", program, name);
                    rc = 1;
                }
            }
        }
        "verbose" => print_all(&mut out)?,
        _ => {
            if names.is_empty() {
                print_all(&mut out)?;
            } else {
                for name in &names {
                    match name.as_str() {
                        "charmap" => writeln!(out, "{}", codeset())?,
                        _ if CATEGORIES.contains(&name.as_str()) => {
                            print_keyword(name, false, &mut out)?;
                        }
                        _ => {
                            eprintln!("{}: unknown name \"{}\"", program, name);
                            rc = 1;
                        }
                    }
                }
            }
        }
    }
    emit(&out)?;
    Ok(rc)
}

fn main() {
    match run() {
        Ok(0) => {}
        Ok(rc) => std::process::exit(rc),
        Err(e) => {
            eprintln!("locale: {}", e);
            std::process::exit(1);
        }
    }
}
