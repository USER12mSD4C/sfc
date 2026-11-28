use crate::sfsh::ast::Command as AstCommand;
use crate::sfsh::exec::{execute_script, ExecResult};
use crate::sfsh::job::JobTable;
use crate::sfsh::vars::ShellVars;
use nix::sys::wait::{waitpid, WaitPidFlag, WaitStatus};
use nix::unistd::Pid;
use std::collections::HashMap;
use std::env;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::sync::{Mutex, OnceLock};

fn traps() -> &'static Mutex<HashMap<String, String>> {
    static TRAPS: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
    TRAPS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn shell_quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('\'');

    for c in s.chars() {
        if c == '\'' {
            out.push_str("'\\''");
        } else {
            out.push(c);
        }
    }

    out.push('\'');
    out
}

pub fn run_builtin(
    name: &str,
    args: &[String],
    vars: &mut ShellVars,
    aliases: &mut HashMap<String, String>,
    funcs: &mut HashMap<String, AstCommand>,
    jobs: &mut JobTable,
    shell_pgid: i32,
) -> Option<ExecResult> {
    match name {
        "cd" => Some(ExecResult::Value(builtin_cd(args, vars))),
        "exit" => Some(builtin_exit(args)),
        "export" => Some(ExecResult::Value(builtin_export(args, vars))),
        "unset" => Some(ExecResult::Value(builtin_unset(args, vars, aliases, funcs))),
        "alias" => Some(ExecResult::Value(builtin_alias(args, aliases))),
        "unalias" => Some(ExecResult::Value(builtin_unalias(args, aliases))),
        "source" | "." => Some(ExecResult::Value(builtin_source(
            args, vars, aliases, funcs, jobs, shell_pgid,
        ))),
        "eval" => Some(ExecResult::Value(builtin_eval(
            args, vars, aliases, funcs, jobs, shell_pgid,
        ))),
        "exec" => Some(ExecResult::Value(builtin_exec(args))),
        "set" => Some(ExecResult::Value(builtin_set(args, vars))),
        "shift" => Some(ExecResult::Value(builtin_shift(args, vars))),
        "read" => Some(ExecResult::Value(builtin_read(args, vars))),
        "local" => Some(ExecResult::Value(builtin_local(args, vars))),
        "test" | "[" => Some(ExecResult::Value(builtin_test(args))),
        "hash" => Some(ExecResult::Value(0)),
        "type" => Some(ExecResult::Value(builtin_type(args, &*aliases, &*funcs))),
        "umask" => Some(ExecResult::Value(builtin_umask(args))),
        "trap" => Some(ExecResult::Value(builtin_trap(args))),
        "wait" => Some(ExecResult::Value(builtin_wait(args, jobs))),
        "fg" => Some(ExecResult::Value(builtin_fg(args, jobs))),
        "bg" => Some(ExecResult::Value(builtin_bg(args, jobs))),
        "jobs" => Some(ExecResult::Value(builtin_jobs(jobs))),
        "disown" => Some(ExecResult::Value(builtin_disown(args, jobs))),
        "kill" => Some(ExecResult::Value(builtin_kill(args, jobs))),
        "return" => Some(ExecResult::Return(
            args.get(1)
                .and_then(|s| s.parse().ok())
                .unwrap_or(vars.last_status),
        )),
        "break" => Some(ExecResult::Break),
        "continue" => Some(ExecResult::Continue),
        ":" => Some(ExecResult::Value(0)),
        "echo" => Some(ExecResult::Value(builtin_echo(args))),
        "true" => Some(ExecResult::Value(0)),
        "false" => Some(ExecResult::Value(1)),
        "printf" => Some(ExecResult::Value(builtin_printf(args))),
        "pwd" => Some(ExecResult::Value(builtin_pwd())),
        "whoami" => Some(ExecResult::Value(builtin_whoami())),
        "command" => Some(ExecResult::Value(builtin_command(
            args, vars, aliases, funcs, jobs, shell_pgid,
        ))),
        "builtin" => {
            if args.len() < 2 || args[1] == "builtin" {
                Some(ExecResult::Value(0))
            } else if !is_shell_builtin(&args[1]) {
                eprintln!("sfsh: builtin: {}: not a shell builtin", args[1]);
                Some(ExecResult::Value(1))
            } else {
                run_builtin(&args[1], &args[1..], vars, aliases, funcs, jobs, shell_pgid)
            }
        }
        "readonly" => Some(ExecResult::Value(builtin_readonly(args, vars))),
        "times" => Some(ExecResult::Value(builtin_times())),
        "getopts" => Some(ExecResult::Value(builtin_getopts(args, vars))),
        "getopt" => Some(ExecResult::Value(builtin_getopt(args))),
        "declare" | "typeset" => Some(ExecResult::Value(builtin_declare(args, vars))),
        "shopt" => Some(ExecResult::Value(0)),
        "caller" => Some(ExecResult::Value(0)),
        "let" => Some(ExecResult::Value(builtin_let(args, vars))),
        "lem" => Some(ExecResult::Value(builtin_lem(args))),
        "pushd" => Some(ExecResult::Value(builtin_pushd(args, vars))),
        "popd" => Some(ExecResult::Value(builtin_popd(args, vars))),
        "dirs" => Some(ExecResult::Value(builtin_dirs(args, vars))),
        _ => None,
    }
}

fn builtin_cd(args: &[String], vars: &mut ShellVars) -> i32 {
    // POSIX allows option terminators before the directory. Scripts commonly
    // use `cd -- "$dir"` to protect paths beginning with a dash.
    let mut idx = 1;
    while args
        .get(idx)
        .map(|s| s == "--" || s == "-P" || s == "-L")
        .unwrap_or(false)
    {
        idx += 1;
    }
    let dest = args.get(idx).map(|s| s.as_str());
    let path = match dest {
        None | Some("~") => env::var("HOME").unwrap_or_default(),
        Some("-") => {
            let old = vars.get("OLDPWD").unwrap_or_default();
            if old.is_empty() {
                eprintln!("cd: OLDPWD not set");
                return 1;
            }
            println!("{}", old);
            old
        }
        Some(p) => p.to_string(),
    };
    let old = env::current_dir().ok();
    if let Err(e) = env::set_current_dir(&path) {
        eprintln!("cd: {}", e);
        return 1;
    }
    if let Some(old) = old {
        vars.set("OLDPWD", &old.to_string_lossy(), true);
    }
    if let Ok(new) = env::current_dir() {
        vars.set("PWD", &new.to_string_lossy(), true);
    }
    0
}

fn builtin_exit(args: &[String]) -> ExecResult {
    let code = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(0);
    ExecResult::Exit(code)
}

fn builtin_export(args: &[String], vars: &mut ShellVars) -> i32 {
    if args.len() == 1 {
        let mut keys: Vec<&String> = vars.exported.keys().collect();
        keys.sort();
        for k in keys {
            if let Some(v) = vars.exported.get(k) {
                println!("export {}={}", k, shell_quote(v));
            }
        }
        return 0;
    }
    for arg in &args[1..] {
        if let Some((k, v)) = arg.split_once('=') {
            vars.set(k, v, true);
        } else {
            vars.export(arg);
        }
    }
    0
}

fn builtin_unset(
    args: &[String],
    vars: &mut ShellVars,
    _aliases: &mut HashMap<String, String>,
    funcs: &mut HashMap<String, AstCommand>,
) -> i32 {
    let mut unset_funcs = false;
    let mut unset_vars = true;
    let mut targets: Vec<&str> = Vec::new();
    let mut opts_end = false;

    for arg in &args[1..] {
        if opts_end {
            targets.push(arg.as_str());
            continue;
        }

        match arg.as_str() {
            "--" => {
                opts_end = true;
            }
            "-f" => {
                unset_funcs = true;
                unset_vars = false;
            }
            "-v" => {
                unset_vars = true;
                unset_funcs = false;
            }
            _ if arg.starts_with('-') && arg.len() > 1 => {
                eprintln!("unset: invalid option: {}", arg);
                return 2;
            }
            _ => {
                targets.push(arg.as_str());
            }
        }
    }

    for t in targets {
        if unset_vars {
            vars.unset(t);
        }

        if unset_funcs {
            funcs.remove(t);
        }
    }

    0
}

fn builtin_alias(args: &[String], aliases: &mut HashMap<String, String>) -> i32 {
    if args.len() == 1 {
        let mut keys: Vec<&String> = aliases.keys().collect();
        keys.sort();

        for k in keys {
            if let Some(v) = aliases.get(k) {
                println!("alias {}={}", k, shell_quote(v));
            }
        }

        return 0;
    }

    let mut rc = 0;

    let mut i = 1;
    while i < args.len() {
        let arg = &args[i];

        if let Some((k, v)) = arg.split_once('=') {
            aliases.insert(k.to_string(), v.to_string());
            i += 1;
        } else if i + 1 < args.len() && args[i + 1].starts_with('=') {
            let v = &args[i + 1][1..];
            aliases.insert(arg.to_string(), v.to_string());
            i += 2;
        } else if let Some(v) = aliases.get(arg) {
            println!("alias {}={}", arg, shell_quote(v));
            i += 1;
        } else {
            eprintln!("alias: {}: not found", arg);
            rc = 1;
            i += 1;
        }
    }

    rc
}

fn builtin_unalias(args: &[String], aliases: &mut HashMap<String, String>) -> i32 {
    if args.get(1).map(|s| s == "-a").unwrap_or(false) {
        aliases.clear();
        return 0;
    }
    for arg in &args[1..] {
        aliases.remove(arg);
    }
    0
}

fn builtin_source(
    args: &[String],
    vars: &mut ShellVars,
    aliases: &mut HashMap<String, String>,
    funcs: &mut HashMap<String, AstCommand>,
    jobs: &mut JobTable,
    shell_pgid: i32,
) -> i32 {
    let file = match args.get(1) {
        Some(f) => f,
        None => {
            eprintln!("source: filename required");
            return 1;
        }
    };
    let content = match std::fs::read_to_string(file) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("source: {}: {}", file, e);
            return 1;
        }
    };
    execute_script(&content, vars, aliases, funcs, jobs, shell_pgid)
}

fn builtin_eval(
    args: &[String],
    vars: &mut ShellVars,
    aliases: &mut HashMap<String, String>,
    funcs: &mut HashMap<String, AstCommand>,
    jobs: &mut JobTable,
    shell_pgid: i32,
) -> i32 {
    if args.len() < 2 {
        return 0;
    }
    let line = args[1..].join(" ");
    execute_script(&line, vars, aliases, funcs, jobs, shell_pgid)
}

fn builtin_exec(args: &[String]) -> i32 {
    if args.len() < 2 {
        return 0;
    }
    use std::os::unix::process::CommandExt;
    let err = std::process::Command::new(&args[1]).args(&args[2..]).exec();
    eprintln!("exec: {}", err);
    1
}

fn builtin_set(args: &[String], vars: &mut ShellVars) -> i32 {
    if args.len() == 1 {
        let mut all: Vec<(&String, &String)> = Vec::new();
        for (k, v) in &vars.vars {
            all.push((k, v));
        }
        for (k, v) in &vars.exported {
            if !vars.vars.contains_key(k) {
                all.push((k, v));
            }
        }
        all.sort_by(|a, b| a.0.cmp(b.0));
        for (k, v) in all {
            println!("{}={}", k, v);
        }
        return 0;
    }
    let mut i = 1;
    let mut positional: Option<Vec<String>> = None;
    while i < args.len() {
        let arg = &args[i];
        if arg == "--" {
            positional = Some(args[i + 1..].to_vec());
            break;
        }
        if arg == "-" {
            positional = Some(args[i + 1..].to_vec());
            break;
        }
        if (arg.starts_with('-') || arg.starts_with('+')) && arg.len() > 1 {
            let enable = arg.starts_with('-');
            let bytes = arg.as_bytes();
            let mut j = 1;
            while j < bytes.len() {
                let c = bytes[j] as char;
                if c == 'o' {
                    let opt_name = if j + 1 < bytes.len() {
                        &arg[j + 1..]
                    } else {
                        i += 1;
                        if i < args.len() {
                            args[i].as_str()
                        } else {
                            ""
                        }
                    };
                    match opt_name {
                        "pipefail" => vars.set_opt('p', enable),
                        "errexit" => vars.set_opt('e', enable),
                        "nounset" => vars.set_opt('u', enable),
                        "xtrace" => vars.set_opt('x', enable),
                        "noglob" => vars.set_opt('f', enable),
                        "errtrace" => vars.set_opt('E', enable),
                        _ => {}
                    }
                    break;
                } else {
                    match c {
                        'e' => vars.set_opt('e', enable),
                        'u' => vars.set_opt('u', enable),
                        'x' => vars.set_opt('x', enable),
                        'f' => vars.set_opt('f', enable),
                        'E' => vars.set_opt('E', enable),
                        'p' => vars.set_opt('p', enable),
                        _ => {}
                    }
                }
                j += 1;
            }
        } else {
            positional = Some(args[i..].to_vec());
            break;
        }
        i += 1;
    }
    if let Some(p) = positional {
        vars.set_positional(p);
    }
    0
}

fn builtin_shift(args: &[String], vars: &mut ShellVars) -> i32 {
    let n = args
        .get(1)
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(1);
    if n > vars.positional.len() {
        eprintln!("shift: can't shift that many");
        return 1;
    }
    vars.positional = vars.positional[n..].to_vec();
    0
}

fn builtin_read(args: &[String], vars: &mut ShellVars) -> i32 {
    let mut names: Vec<String> = Vec::new();
    let mut raw = false;
    let mut prompt: Option<String> = None;
    let mut n_chars: Option<usize> = None;
    let mut i = 1;

    while i < args.len() {
        match args[i].as_str() {
            "-r" => raw = true,
            "-p" => {
                i += 1;
                prompt = args.get(i).cloned();
            }
            "-n" => {
                i += 1;
                n_chars = args.get(i).and_then(|s| s.parse().ok());
            }
            _ if args[i].starts_with("-p") => {
                prompt = Some(args[i][2..].to_string());
            }
            _ if args[i].starts_with("-n") => {
                n_chars = args[i][2..].parse().ok();
            }
            _ => {
                names.push(args[i].clone());
            }
        }

        i += 1;
    }

    if let Some(p) = &prompt {
        eprint!("{}", p);
        let _ = std::io::Write::flush(&mut std::io::stderr());
    }

    if names.is_empty() {
        names.push("REPLY".to_string());
    }

    let mut line = String::new();

    match std::io::stdin().read_line(&mut line) {
        Ok(0) => return 1,
        Ok(_) => {}
        Err(_) => return 1,
    }

    if line.ends_with('\n') {
        line.pop();
    }

    if !raw {
        let mut result = String::new();
        let mut chars = line.chars().peekable();

        while let Some(c) = chars.next() {
            if c == '\\' {
                if let Some(&next) = chars.peek() {
                    if next == '\n' {
                        chars.next();
                        let mut line2 = String::new();
                        if std::io::stdin().read_line(&mut line2).is_ok() {
                            result.push_str(&line2);
                        }
                        continue;
                    }
                }
            }
            result.push(c);
        }

        line = result;
    }

    if let Some(n) = n_chars {
        line = line.chars().take(n).collect();
    }

    let ifs = vars.get("IFS").unwrap_or_else(|| " \t\n".to_string());

    if names.len() == 1 {
        vars.set(&names[0], &line, false);
    } else {
        let fields: Vec<&str> = if ifs.is_empty() {
            vec![line.as_str()]
        } else {
            line.split(|c: char| ifs.contains(c))
                .filter(|s| !s.is_empty())
                .collect()
        };

        for (i, name) in names.iter().enumerate() {
            if i < names.len() - 1 {
                let val = fields.get(i).copied().unwrap_or("");
                vars.set(name, val, false);
            } else {
                let val = if i < fields.len() {
                    fields[i..].join(" ")
                } else {
                    String::new()
                };
                vars.set(name, &val, false);
            }
        }
    }

    0
}

fn builtin_local(args: &[String], vars: &mut ShellVars) -> i32 {
    if vars.func_depth == 0 {
        eprintln!("sfsh: local: can only be used in a function");
        return 1;
    }
    for arg in &args[1..] {
        if let Some((k, v)) = arg.split_once('=') {
            vars.local_set(k, v);
        } else {
            vars.local_set(arg, "");
        }
    }
    0
}

fn builtin_test(args: &[String]) -> i32 {
    let test_args: Vec<String> = if args.get(0).map(|s| s == "[").unwrap_or(false) {
        if args.last().map(|s| s == "]").unwrap_or(false) {
            args[1..args.len() - 1].to_vec()
        } else {
            eprintln!("[: missing ]");
            return 2;
        }
    } else {
        args[1..].to_vec()
    };
    if test_args.is_empty() {
        return 1;
    }
    test_expr(&test_args)
}

fn test_expr(args: &[String]) -> i32 {
    if args.is_empty() {
        return 1;
    }

    if args[0] == "!" {
        let r = test_expr(&args[1..]);
        return if r == 0 { 1 } else { 0 };
    }

    if args[0] == "(" {
        let mut depth = 1;
        let mut end = 1;

        while end < args.len() && depth > 0 {
            if args[end] == "(" {
                depth += 1;
            } else if args[end] == ")" {
                depth -= 1;
            }
            end += 1;
        }

        let r = test_expr(&args[1..end - 1]);

        if end < args.len() {
            if args[end] == "-a" {
                return if r == 0 && test_expr(&args[end + 1..]) == 0 {
                    0
                } else {
                    1
                };
            }

            if args[end] == "-o" {
                return if r == 0 || test_expr(&args[end + 1..]) == 0 {
                    0
                } else {
                    1
                };
            }
        }

        return r;
    }

    if args.len() == 1 {
        return if args[0].is_empty() { 1 } else { 0 };
    }

    if args.len() == 2 {
        use std::os::unix::fs::MetadataExt;

        let a = &args[1];

        let mode_of = |path: &str| -> Option<u32> {
            std::fs::metadata(path).ok().map(|m| m.permissions().mode())
        };

        match args[0].as_str() {
            "-z" => return if a.is_empty() { 0 } else { 1 },
            "-n" => return if a.is_empty() { 1 } else { 0 },
            "-e" => {
                return if std::path::Path::new(a).exists() {
                    0
                } else {
                    1
                }
            }
            "-f" => {
                return if std::path::Path::new(a).is_file() {
                    0
                } else {
                    1
                }
            }
            "-d" => {
                return if std::path::Path::new(a).is_dir() {
                    0
                } else {
                    1
                }
            }
            "-h" | "-L" => {
                return if std::fs::symlink_metadata(a)
                    .map(|m| m.file_type().is_symlink())
                    .unwrap_or(false)
                {
                    0
                } else {
                    1
                }
            }
            "-s" => {
                return if std::fs::metadata(a).map(|m| m.len() > 0).unwrap_or(false) {
                    0
                } else {
                    1
                }
            }
            "-r" => {
                return if mode_of(a).map(|m| (m & 0o444) != 0).unwrap_or(false) {
                    0
                } else {
                    1
                }
            }
            "-w" => {
                return if mode_of(a).map(|m| (m & 0o222) != 0).unwrap_or(false) {
                    0
                } else {
                    1
                }
            }
            "-x" => {
                return if mode_of(a).map(|m| (m & 0o111) != 0).unwrap_or(false) {
                    0
                } else {
                    1
                }
            }
            "-b" => {
                return if mode_of(a)
                    .map(|mode| (mode & libc::S_IFMT) == libc::S_IFBLK)
                    .unwrap_or(false)
                {
                    0
                } else {
                    1
                }
            }
            "-c" => {
                return if mode_of(a)
                    .map(|mode| (mode & libc::S_IFMT) == libc::S_IFCHR)
                    .unwrap_or(false)
                {
                    0
                } else {
                    1
                }
            }
            "-p" => {
                return if mode_of(a)
                    .map(|mode| (mode & libc::S_IFMT) == libc::S_IFIFO)
                    .unwrap_or(false)
                {
                    0
                } else {
                    1
                }
            }
            "-S" => {
                return if mode_of(a)
                    .map(|mode| (mode & libc::S_IFMT) == libc::S_IFSOCK)
                    .unwrap_or(false)
                {
                    0
                } else {
                    1
                }
            }
            "-u" => {
                return if mode_of(a)
                    .map(|mode| mode & libc::S_ISUID != 0)
                    .unwrap_or(false)
                {
                    0
                } else {
                    1
                }
            }
            "-g" => {
                return if mode_of(a)
                    .map(|mode| mode & libc::S_ISGID != 0)
                    .unwrap_or(false)
                {
                    0
                } else {
                    1
                }
            }
            "-k" => {
                return if mode_of(a)
                    .map(|mode| mode & libc::S_ISVTX != 0)
                    .unwrap_or(false)
                {
                    0
                } else {
                    1
                }
            }
            "-G" => {
                return if std::fs::metadata(a)
                    .ok()
                    .map(|m| m.gid() == unsafe { libc::getegid() })
                    .unwrap_or(false)
                {
                    0
                } else {
                    1
                }
            }
            "-O" => {
                return if std::fs::metadata(a)
                    .ok()
                    .map(|m| m.uid() == unsafe { libc::geteuid() })
                    .unwrap_or(false)
                {
                    0
                } else {
                    1
                }
            }
            "-N" => {
                return if std::fs::metadata(a)
                    .ok()
                    .map(|m| m.mtime() > m.atime())
                    .unwrap_or(false)
                {
                    0
                } else {
                    1
                }
            }
            "-t" => {
                return if a
                    .parse::<i32>()
                    .map(|fd| unsafe { libc::isatty(fd) != 0 })
                    .unwrap_or(false)
                {
                    0
                } else {
                    1
                }
            }
            _ => {
                eprintln!("test: unknown operator: {}", args[0]);
                return 2;
            }
        }
    }

    if args.len() == 3 {
        use std::os::unix::fs::MetadataExt;

        let mtime_of = |path: &str| -> Option<std::time::SystemTime> {
            std::fs::metadata(path).ok().and_then(|m| m.modified().ok())
        };

        let file_newer = |a: &str, b: &str| -> bool {
            match (mtime_of(a), mtime_of(b)) {
                (Some(ta), Some(tb)) => ta > tb,
                (Some(_), None) => true,
                (None, Some(_)) => false,
                (None, None) => false,
            }
        };

        let same_file = |a: &str, b: &str| -> bool {
            match (std::fs::metadata(a).ok(), std::fs::metadata(b).ok()) {
                (Some(ma), Some(mb)) => ma.dev() == mb.dev() && ma.ino() == mb.ino(),
                _ => false,
            }
        };

        let parse_int = |s: &str| -> Option<i64> { s.parse::<i64>().ok() };

        let (x, op, y) = (&args[0], &args[1], &args[2]);

        match op.as_str() {
            "=" | "==" => return if x == y { 0 } else { 1 },
            "!=" => return if x != y { 0 } else { 1 },
            "<" => return if x < y { 0 } else { 1 },
            ">" => return if x > y { 0 } else { 1 },
            "-nt" => return if file_newer(x, y) { 0 } else { 1 },
            "-ot" => return if file_newer(y, x) { 0 } else { 1 },
            "-ef" => return if same_file(x, y) { 0 } else { 1 },
            "-eq" => {
                return match (parse_int(x), parse_int(y)) {
                    (Some(a), Some(b)) if a == b => 0,
                    (Some(_), Some(_)) => 1,
                    _ => 2,
                }
            }
            "-ne" => {
                return match (parse_int(x), parse_int(y)) {
                    (Some(a), Some(b)) if a != b => 0,
                    (Some(_), Some(_)) => 1,
                    _ => 2,
                }
            }
            "-gt" => {
                return match (parse_int(x), parse_int(y)) {
                    (Some(a), Some(b)) if a > b => 0,
                    (Some(_), Some(_)) => 1,
                    _ => 2,
                }
            }
            "-ge" => {
                return match (parse_int(x), parse_int(y)) {
                    (Some(a), Some(b)) if a >= b => 0,
                    (Some(_), Some(_)) => 1,
                    _ => 2,
                }
            }
            "-lt" => {
                return match (parse_int(x), parse_int(y)) {
                    (Some(a), Some(b)) if a < b => 0,
                    (Some(_), Some(_)) => 1,
                    _ => 2,
                }
            }
            "-le" => {
                return match (parse_int(x), parse_int(y)) {
                    (Some(a), Some(b)) if a <= b => 0,
                    (Some(_), Some(_)) => 1,
                    _ => 2,
                }
            }
            _ => {}
        }
    }

    if args.len() >= 3 {
        if args[1] == "-a" {
            return if test_expr(&args[0..1]) == 0 && test_expr(&args[2..]) == 0 {
                0
            } else {
                1
            };
        }

        if args[1] == "-o" {
            return if test_expr(&args[0..1]) == 0 || test_expr(&args[2..]) == 0 {
                0
            } else {
                1
            };
        }
    }

    1
}

fn builtin_type(
    args: &[String],
    aliases: &HashMap<String, String>,
    funcs: &HashMap<String, AstCommand>,
) -> i32 {
    let mut rc = 0;

    for arg in &args[1..] {
        if let Some(alias) = aliases.get(arg) {
            println!("{} is an alias for {}", arg, alias);
        } else if funcs.contains_key(arg) {
            println!("{} is a shell function", arg);
        } else if is_shell_builtin(arg) {
            println!("{} is a shell builtin", arg);
        } else if let Ok(path) = which(arg) {
            println!("{} is {}", arg, path);
        } else {
            eprintln!("type: {}: not found", arg);
            rc = 1;
        }
    }

    rc
}

fn is_shell_builtin(name: &str) -> bool {
    matches!(
        name,
        "cd" | "exit"
            | "export"
            | "unset"
            | "alias"
            | "unalias"
            | "source"
            | "."
            | "eval"
            | "exec"
            | "builtin"
            | "set"
            | "shift"
            | "read"
            | "local"
            | "test"
            | "["
            | "hash"
            | "type"
            | "umask"
            | "trap"
            | "wait"
            | "fg"
            | "bg"
            | "jobs"
            | "disown"
            | "return"
            | "break"
            | "continue"
            | ":"
            | "echo"
            | "true"
            | "false"
            | "printf"
            | "pwd"
            | "command"
            | "readonly"
            | "times"
            | "getopts"
            | "getopt"
            | "lem"
            | "pushd"
            | "popd"
            | "dirs"
            | "declare"
            | "typeset"
            | "shopt"
            | "caller"
            | "let"
            | "kill"
    )
}

fn which(cmd: &str) -> Result<String, ()> {
    if cmd.contains('/') {
        let p = Path::new(cmd);
        if p.is_file() {
            return Ok(cmd.to_string());
        }
        return Err(());
    }
    if let Ok(path) = env::var("PATH") {
        for dir in env::split_paths(&path) {
            let p = dir.join(cmd);
            if p.is_file() {
                if let Ok(meta) = std::fs::metadata(&p) {
                    if meta.permissions().mode() & 0o111 != 0 {
                        return Ok(p.to_string_lossy().to_string());
                    }
                }
            }
        }
    }
    Err(())
}

fn builtin_umask(args: &[String]) -> i32 {
    if args.len() == 1 {
        let mask = unsafe { libc::umask(0) };
        unsafe {
            libc::umask(mask);
        }
        println!("{:04o}", mask);
        return 0;
    }
    if args[1] == "-S" {
        let mask = unsafe { libc::umask(0) };
        unsafe {
            libc::umask(mask);
        }
        let u = ((mask >> 6) & 0o7) ^ 0o7;
        let g = ((mask >> 3) & 0o7) ^ 0o7;
        let o = (mask & 0o7) ^ 0o7;
        let perm_str = |val: u32| -> String {
            let mut s = String::new();
            s.push(if val & 4 != 0 { 'r' } else { '-' });
            s.push(if val & 2 != 0 { 'w' } else { '-' });
            s.push(if val & 1 != 0 { 'x' } else { '-' });
            s
        };
        println!("u={},g={},o={}", perm_str(u), perm_str(g), perm_str(o));
        return 0;
    }
    let mode = if let Ok(m) = u32::from_str_radix(&args[1], 8) {
        m
    } else {
        eprintln!("umask: invalid mode");
        return 1;
    };
    unsafe {
        libc::umask(mode);
    }
    0
}

/// Canonical trap key for a delivered signal number.
pub fn trap_signal_name(sig: i32) -> String {
    signal_name(sig)
        .map(|s| s.to_string())
        .unwrap_or_else(|| sig.to_string())
}

fn builtin_trap(args: &[String]) -> i32 {
    if args.len() == 1 {
        let t = traps().lock().unwrap();
        let mut keys: Vec<&String> = t.keys().collect();
        keys.sort();
        for sig in keys {
            println!("trap -- '{}' {}", t.get(sig).unwrap(), sig);
        }
        return 0;
    }

    if args.len() == 2 && args[1] == "-" {
        let keys: Vec<String> = traps().lock().unwrap().keys().cloned().collect();
        for key in keys {
            traps().lock().unwrap().remove(&key);
            if let Some(n) = parse_signal_spec(&key) {
                crate::sfsh::signal::set_trap_signal(n, false);
            }
        }
        return 0;
    }

    let sig = args.last().unwrap().clone();
    let removing = args[1] == "-";

    if sig == "EXIT" || sig == "0" {
        if removing {
            traps().lock().unwrap().remove(&sig);
        } else {
            traps()
                .lock()
                .unwrap()
                .insert(sig, args[1..args.len() - 1].join(" "));
        }
        return 0;
    }

    let Some(num) = parse_signal_spec(&sig) else {
        eprintln!("sfsh: trap: {}: invalid signal", sig);
        return 1;
    };

    if removing {
        traps().lock().unwrap().remove(&sig);
        crate::sfsh::signal::set_trap_signal(num, false);
    } else {
        let cmd = args[1..args.len() - 1].join(" ");
        traps().lock().unwrap().insert(sig, cmd);
        crate::sfsh::signal::set_trap_signal(num, true);
    }
    0
}

fn status_from_wait(status: WaitStatus) -> i32 {
    match status {
        WaitStatus::Exited(_, code) => code,
        WaitStatus::Signaled(_, sig, _) => 128 + sig as i32,
        _ => 0,
    }
}

fn builtin_wait(args: &[String], jobs: &mut JobTable) -> i32 {
    if args.len() == 1 {
        jobs.poll();
        let mut last = jobs
            .jobs
            .values()
            .filter(|job| job.done)
            .map(|job| job.status)
            .last()
            .unwrap_or(0);

        // Also reap children that were not registered as interactive jobs.
        loop {
            match waitpid(None, Some(WaitPidFlag::WNOHANG)) {
                Ok(WaitStatus::StillAlive) => {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
                Ok(status) => last = status_from_wait(status),
                Err(nix::errno::Errno::EINTR) => continue,
                Err(_) => break,
            }
        }
        return last;
    }

    let spec = &args[1];
    if let Some(id) = spec.strip_prefix('%').and_then(|s| s.parse::<usize>().ok()) {
        jobs.poll();
        if let Some(job) = jobs.jobs.get(&id) {
            if job.done {
                let status = job.status;
                jobs.jobs.remove(&id);
                return status;
            }
            let pgid = job.pgid;
            loop {
                match waitpid(pgid, None) {
                    Ok(status @ WaitStatus::Exited(..))
                    | Ok(status @ WaitStatus::Signaled(..)) => {
                        let code = status_from_wait(status);
                        jobs.mark_done(id, code);
                        return code;
                    }
                    Ok(_) => continue,
                    Err(nix::errno::Errno::EINTR) => continue,
                    Err(_) => break,
                }
            }
        }
        return 0;
    }

    match spec.parse::<i32>() {
        Ok(pid) if pid > 0 => {
            // `jobs.poll()` may have already reaped this child; use its
            // recorded status in that case.
            let target = Pid::from_raw(pid);
            let done_job = jobs
                .jobs
                .iter()
                .find(|(_, job)| job.done && job.pids.contains(&target))
                .map(|(id, job)| (*id, job.status));
            if let Some((id, status)) = done_job {
                jobs.jobs.remove(&id);
                return status;
            }

            loop {
                match waitpid(target, None) {
                    Ok(status @ WaitStatus::Exited(..))
                    | Ok(status @ WaitStatus::Signaled(..)) => return status_from_wait(status),
                    Ok(_) => continue,
                    Err(nix::errno::Errno::EINTR) => continue,
                    Err(_) => break,
                }
            }
        }
        Ok(-1) => return builtin_wait(&[args[0].clone()], jobs),
        _ => {}
    }
    0
}

fn builtin_fg(args: &[String], jobs: &mut JobTable) -> i32 {
    let id = if args.len() == 1 {
        jobs.jobs.keys().copied().max().unwrap_or(0)
    } else {
        let spec = &args[1];
        if spec.starts_with('%') {
            spec[1..].parse().unwrap_or(0)
        } else {
            spec.parse().unwrap_or(0)
        }
    };
    let done_status = jobs
        .jobs
        .get(&id)
        .filter(|job| job.done)
        .map(|job| job.status);

    if let Some(status) = done_status {
        jobs.jobs.remove(&id);
        return status;
    }

    if let Some(job) = jobs.jobs.get(&id) {
        let pgid = job.pgid;
        jobs.current_pgid = Some(pgid);
        println!("{}", job.cmd);
        unsafe {
            libc::tcsetpgrp(0, pgid.as_raw());
        }
        nix::sys::signal::kill(pgid, nix::sys::signal::Signal::SIGCONT).ok();
        loop {
            match waitpid(pgid, Some(WaitPidFlag::WUNTRACED)) {
                Ok(WaitStatus::Exited(_, code)) => {
                    jobs.jobs.remove(&id);
                    unsafe {
                        libc::tcsetpgrp(0, libc::getpgrp());
                    }
                    return code;
                }
                Ok(WaitStatus::Signaled(_, sig, _)) => {
                    jobs.jobs.remove(&id);
                    unsafe {
                        libc::tcsetpgrp(0, libc::getpgrp());
                    }
                    return 128 + sig as i32;
                }
                Ok(WaitStatus::Stopped(_, _)) => {
                    if let Some(job) = jobs.jobs.get_mut(&id) {
                        job.stopped = true;
                    }
                    unsafe {
                        libc::tcsetpgrp(0, libc::getpgrp());
                    }
                    return 0;
                }
                Err(nix::errno::Errno::EINTR) => continue,
                Err(_) => break,
                _ => break,
            }
        }
        unsafe {
            libc::tcsetpgrp(0, libc::getpgrp());
        }
        0
    } else {
        eprintln!(
            "fg: {}: no such job",
            args.get(1).map(|s| s.as_str()).unwrap_or("current")
        );
        1
    }
}

fn builtin_bg(args: &[String], jobs: &mut JobTable) -> i32 {
    let id = if args.len() == 1 {
        jobs.jobs.keys().copied().max().unwrap_or(0)
    } else {
        let spec = &args[1];
        if spec.starts_with('%') {
            spec[1..].parse().unwrap_or(0)
        } else {
            spec.parse().unwrap_or(0)
        }
    };
    if jobs.background(id).is_some() {
        0
    } else {
        eprintln!("bg: no such job");
        1
    }
}

fn builtin_jobs(jobs: &mut JobTable) -> i32 {
    jobs.poll();
    jobs.reap();

    let mut ids: Vec<usize> = jobs.jobs.keys().copied().collect();
    ids.sort();

    for id in ids {
        if let Some(job) = jobs.jobs.get(&id) {
            let status = if job.stopped {
                "Stopped"
            } else if job.done {
                "Done"
            } else {
                "Running"
            };
            println!("[{}] {} {}", id, status, job.cmd);
        }
    }

    0
}

fn builtin_disown(args: &[String], jobs: &mut JobTable) -> i32 {
    if args.len() == 1 {
        if let Some(max_id) = jobs.jobs.keys().copied().max() {
            jobs.jobs.remove(&max_id);
        }
    } else if args[1] == "-a" {
        jobs.jobs.clear();
    } else {
        let spec = &args[1];
        let id = if spec.starts_with('%') {
            spec[1..].parse().unwrap_or(0)
        } else {
            spec.parse().unwrap_or(0)
        };
        jobs.jobs.remove(&id);
    }
    0
}

fn builtin_echo(args: &[String]) -> i32 {
    let mut stdout = std::io::stdout().lock();
    let mut iter = args.iter().skip(1).peekable();
    let mut newline = true;

    while let Some(first) = iter.peek() {
        if *first == "-n" {
            newline = false;
            iter.next();
        } else {
            break;
        }
    }

    while let Some(arg) = iter.next() {
        let _ = std::io::Write::write_all(&mut stdout, arg.as_bytes());

        if iter.peek().is_some() {
            let _ = std::io::Write::write_all(&mut stdout, b" ");
        }
    }

    if newline {
        let _ = std::io::Write::write_all(&mut stdout, b"\n");
    }

    let _ = std::io::Write::flush(&mut stdout);

    0
}

fn builtin_printf(args: &[String]) -> i32 {
    if args.len() < 2 {
        eprintln!("printf: usage: printf format [arguments...]");
        return 1;
    }
    let fmt = &args[1];
    let fmt_args = &args[2..];
    let mut arg_idx = 0;
    let mut output = String::new();

    loop {
        let mut consumed_arg = false;
        let mut chars = fmt.chars().peekable();
        while let Some(c) = chars.next() {
            if c == '%' {
                let mut spec = String::new();
                spec.push('%');
                while let Some(&next) = chars.peek() {
                    if next == '-' || next == '+' || next == ' ' || next == '#' || next == '0' {
                        spec.push(next);
                        chars.next();
                    } else {
                        break;
                    }
                }
                while let Some(&next) = chars.peek() {
                    if next.is_ascii_digit() {
                        spec.push(next);
                        chars.next();
                    } else {
                        break;
                    }
                }
                if chars.peek() == Some(&'.') {
                    spec.push('.');
                    chars.next();
                    while let Some(&next) = chars.peek() {
                        if next.is_ascii_digit() {
                            spec.push(next);
                            chars.next();
                        } else {
                            break;
                        }
                    }
                }
                match chars.next() {
                    Some('s') => {
                        let val = fmt_args.get(arg_idx).map(|s| s.as_str()).unwrap_or("");
                        output.push_str(val);
                        arg_idx += 1;
                        consumed_arg = true;
                    }
                    Some('d') | Some('i') => {
                        let val = fmt_args
                            .get(arg_idx)
                            .and_then(|s| s.parse::<i64>().ok())
                            .unwrap_or(0);
                        output.push_str(&val.to_string());
                        arg_idx += 1;
                        consumed_arg = true;
                    }
                    Some('x') => {
                        let val = fmt_args
                            .get(arg_idx)
                            .and_then(|s| s.parse::<i64>().ok())
                            .unwrap_or(0);
                        output.push_str(&format!("{:x}", val));
                        arg_idx += 1;
                        consumed_arg = true;
                    }
                    Some('X') => {
                        let val = fmt_args
                            .get(arg_idx)
                            .and_then(|s| s.parse::<i64>().ok())
                            .unwrap_or(0);
                        output.push_str(&format!("{:X}", val));
                        arg_idx += 1;
                        consumed_arg = true;
                    }
                    Some('o') => {
                        let val = fmt_args
                            .get(arg_idx)
                            .and_then(|s| s.parse::<i64>().ok())
                            .unwrap_or(0);
                        output.push_str(&format!("{:o}", val));
                        arg_idx += 1;
                        consumed_arg = true;
                    }
                    Some('c') => {
                        let val = fmt_args.get(arg_idx).map(|s| s.as_str()).unwrap_or("");
                        if let Some(c) = val.chars().next() {
                            output.push(c);
                        }
                        arg_idx += 1;
                        consumed_arg = true;
                    }
                    Some('%') => output.push('%'),
                    Some(c2) => {
                        output.push('%');
                        output.push(c2);
                    }
                    None => output.push('%'),
                }
            } else if c == '\\' {
                match chars.next() {
                    Some('n') => output.push('\n'),
                    Some('t') => output.push('\t'),
                    Some('r') => output.push('\r'),
                    Some('\\') => output.push('\\'),
                    Some('a') => output.push('\x07'),
                    Some('b') => output.push('\x08'),
                    Some('f') => output.push('\x0c'),
                    Some('v') => output.push('\x0b'),
                    Some('0') => output.push('\0'),
                    Some(x) if x.is_ascii_digit() => {
                        let mut oct = String::new();
                        oct.push(x);
                        for _ in 0..2 {
                            if let Some(&d) = chars.peek() {
                                if d.is_ascii_digit() {
                                    oct.push(d);
                                    chars.next();
                                }
                            }
                        }
                        if let Ok(n) = u8::from_str_radix(&oct, 8) {
                            output.push(n as char);
                        }
                    }
                    Some(x) => {
                        output.push('\\');
                        output.push(x);
                    }
                    None => output.push('\\'),
                }
            } else {
                output.push(c);
            }
        }
        if !consumed_arg || arg_idx >= fmt_args.len() {
            break;
        }
    }
    print!("{}", output);
    let _ = std::io::Write::flush(&mut std::io::stdout());
    0
}

fn builtin_whoami() -> i32 {
    unsafe {
        let uid = libc::geteuid();
        let pw = libc::getpwuid(uid);
        if !pw.is_null() {
            let name = std::ffi::CStr::from_ptr((*pw).pw_name);
            if let Ok(s) = name.to_str() {
                println!("{}", s);
                return 0;
            }
        }
    }
    if let Ok(user) = std::env::var("USER") {
        println!("{}", user);
        return 0;
    }
    eprintln!("whoami: cannot find name for user ID");
    1
}

fn builtin_pwd() -> i32 {
    match std::env::current_dir() {
        Ok(p) => {
            println!("{}", p.display());
            0
        }
        Err(e) => {
            eprintln!("pwd: {}", e);
            1
        }
    }
}

pub fn get_trap_command(sig: &str) -> Option<String> {
    traps().lock().unwrap().get(sig).cloned()
}

fn builtin_command(
    args: &[String],
    vars: &mut ShellVars,
    aliases: &mut HashMap<String, String>,
    funcs: &mut HashMap<String, AstCommand>,
    jobs: &mut JobTable,
    shell_pgid: i32,
) -> i32 {
    let mut i = 1;
    let mut verbose = false;
    let mut default_path = false;

    while i < args.len() {
        match args[i].as_str() {
            "-v" | "-V" => {
                verbose = true;
            }
            "-p" => {
                default_path = true;
            }
            "--" => {
                i += 1;
                break;
            }
            _ if args[i].starts_with('-') && args[i].len() > 1 => {
                eprintln!("command: invalid option: {}", args[i]);
                return 2;
            }
            _ => break,
        }

        i += 1;
    }

    let _ = default_path;

    if i >= args.len() {
        return 0;
    }

    if verbose {
        let mut rc = 0;

        for name in &args[i..] {
            if is_shell_builtin(name) {
                println!("{}", name);
            } else if let Ok(path) = which(name) {
                println!("{}", path);
            } else {
                rc = 1;
            }
        }

        return rc;
    }

    let cmd_name = &args[i];
    let cmd_args = &args[i..];

    if cmd_name != "command" && is_shell_builtin(cmd_name) {
        if let Some(result) =
            run_builtin(cmd_name, cmd_args, vars, aliases, funcs, jobs, shell_pgid)
        {
            return match result {
                ExecResult::Value(v) | ExecResult::Return(v) | ExecResult::Exit(v) => v,
                _ => 0,
            };
        }
    }

    match std::process::Command::new(cmd_name)
        .args(&cmd_args[1..])
        .status()
    {
        Ok(status) => status.code().unwrap_or(127),
        Err(e) => {
            eprintln!("command: {}: {}", cmd_name, e);
            127
        }
    }
}

fn builtin_readonly(args: &[String], vars: &mut ShellVars) -> i32 {
    if args.len() == 1 {
        let mut names: Vec<&String> = vars.readonly.iter().collect();
        names.sort();

        for name in names {
            let val = vars.get(name).unwrap_or_default();
            println!("readonly {}={}", name, shell_quote(&val));
        }

        return 0;
    }

    let mut rc = 0;

    for arg in &args[1..] {
        if let Some((k, v)) = arg.split_once('=') {
            if vars.is_readonly(k) {
                eprintln!("readonly: {}: is read only", k);
                rc = 1;
            } else {
                vars.set_force(k, v, false);
                vars.mark_readonly(k);
            }
        } else if !vars.is_readonly(arg) {
            vars.mark_readonly(arg);
        }
    }

    rc
}

fn builtin_times() -> i32 {
    unsafe {
        let mut tms: libc::tms = std::mem::zeroed();

        if libc::times(&mut tms) < 0 {
            eprintln!("times: {}", std::io::Error::last_os_error());
            return 1;
        }

        let tick = libc::sysconf(libc::_SC_CLK_TCK);
        let tick = if tick <= 0 { 100.0 } else { tick as f64 };

        fn fmt_ticks(t: libc::clock_t, tick: f64) -> String {
            let secs = t as f64 / tick;
            let mins = (secs / 60.0) as i64;
            let rem = secs - (mins as f64) * 60.0;

            format!("{}m{:.3}s", mins, rem)
        }

        println!(
            "{} {}",
            fmt_ticks(tms.tms_utime, tick),
            fmt_ticks(tms.tms_stime, tick)
        );

        println!(
            "{} {}",
            fmt_ticks(tms.tms_cutime, tick),
            fmt_ticks(tms.tms_cstime, tick)
        );
    }

    0
}

fn builtin_declare(args: &[String], vars: &mut ShellVars) -> i32 {
    let mut i = 1;
    let mut export = false;
    let mut readonly = false;
    while i < args.len() {
        let arg = &args[i];
        if arg == "--" {
            i += 1;
            break;
        }
        if arg.starts_with('-') && arg.len() > 1 {
            for c in arg[1..].chars() {
                match c {
                    'x' => export = true,
                    'r' => readonly = true,
                    'A' | 'a' | 'i' | 'l' | 'u' | 'p' | 'g' | 'n' => {}
                    _ => {}
                }
            }
            i += 1;
            continue;
        }
        if arg.starts_with('+') && arg.len() > 1 {
            i += 1;
            continue;
        }
        break;
    }
    for arg in &args[i..] {
        if let Some((k, v)) = arg.split_once('=') {
            vars.set(k, v, export);
            if readonly {
                vars.mark_readonly(k);
            }
        } else {
            if !arg.is_empty() {
                if vars.get(arg).is_none() {
                    vars.set(arg, "", export);
                }
                if readonly {
                    vars.mark_readonly(arg);
                }
            }
        }
    }
    0
}

fn builtin_let(args: &[String], vars: &mut ShellVars) -> i32 {
    if args.len() < 2 {
        return 1;
    }
    let expr = args[1..].join(" ");
    let val = crate::sfsh::expand::eval_arith(&expr, vars);
    let n: i64 = val.parse().unwrap_or(0);
    if n != 0 {
        0
    } else {
        1
    }
}

fn builtin_getopt(args: &[String]) -> i32 {
    let mut optstring = String::new();
    let mut longopts = String::new();
    let mut i = 1;
    while i < args.len() {
        if args[i] == "-o" {
            i += 1;
            if i < args.len() {
                optstring = args[i].clone();
            }
        } else if args[i] == "--long" {
            i += 1;
            if i < args.len() {
                longopts = args[i].clone();
            }
        } else if args[i] == "--" {
            i += 1;
            break;
        } else if args[i].starts_with("-o") && args[i].len() > 2 {
            optstring = args[i][2..].to_string();
        } else if args[i].starts_with("--long=") {
            longopts = args[i][7..].to_string();
        }
        i += 1;
    }

    let mut result = Vec::new();
    let mut params = Vec::new();

    let short_opts: Vec<(char, bool)> = {
        let mut v = Vec::new();
        let mut chars = optstring.chars().peekable();
        while let Some(c) = chars.next() {
            let has_arg = chars.peek() == Some(&':');
            if has_arg {
                chars.next();
            }
            v.push((c, has_arg));
        }
        v
    };

    let long_opts: Vec<(String, bool)> = longopts
        .split(',')
        .filter(|s| !s.is_empty())
        .map(|s| {
            if let Some(name) = s.strip_suffix(':') {
                (name.to_string(), true)
            } else {
                (s.to_string(), false)
            }
        })
        .collect();

    while i < args.len() {
        let arg = &args[i];
        if arg == "--" {
            result.push("--".to_string());
            i += 1;
            while i < args.len() {
                params.push(args[i].clone());
                i += 1;
            }
            break;
        }
        if arg.starts_with("--") {
            let name = &arg[2..];
            if let Some((_, has_arg)) = long_opts.iter().find(|(n, _)| n == name) {
                result.push(format!("--{}", name));
                if *has_arg {
                    i += 1;
                    if i < args.len() {
                        result.push(format!("'{}'", args[i].replace('\'', "'\\''")));
                    }
                }
            } else {
                eprintln!("getopt: unrecognized option '{}'", arg);
                return 1;
            }
        } else if arg.starts_with('-') && arg.len() > 1 {
            let mut chars = arg[1..].chars().peekable();
            while let Some(c) = chars.next() {
                if let Some((_, has_arg)) = short_opts.iter().find(|(o, _)| *o == c) {
                    result.push(format!("-{}", c));
                    if *has_arg {
                        let rest: String = chars.collect();
                        if !rest.is_empty() {
                            result.push(format!("'{}'", rest.replace('\'', "'\\''")));
                        } else {
                            i += 1;
                            if i < args.len() {
                                result.push(format!("'{}'", args[i].replace('\'', "'\\''")));
                            }
                        }
                        break;
                    }
                } else {
                    eprintln!("getopt: invalid option -- '{}'", c);
                    return 1;
                }
            }
        } else {
            params.push(arg.clone());
        }
        i += 1;
    }

    result.extend(
        params
            .iter()
            .map(|s| format!("'{}'", s.replace('\'', "'\\''"))),
    );
    println!("{}", result.join(" "));
    0
}

fn builtin_getopts(args: &[String], vars: &mut ShellVars) -> i32 {
    if args.len() < 3 {
        return 1;
    }

    let optstring = args[1].clone();
    let varname = args[2].clone();

    let params: Vec<String> = if args.len() > 3 {
        args[3..].to_vec()
    } else {
        vars.positional.clone()
    };

    let mut optind: usize = vars.get("OPTIND").and_then(|s| s.parse().ok()).unwrap_or(1);

    if optind < 1 {
        optind = 1;
    }

    let mut pos: usize = vars
        .get("__SFSH_OPTPOS")
        .and_then(|s| s.parse().ok())
        .unwrap_or(1);

    loop {
        let idx = optind.saturating_sub(1);

        if idx >= params.len() {
            vars.set(&varname, "?", false);
            vars.set("OPTIND", &optind.to_string(), false);
            vars.set("__SFSH_OPTPOS", "1", false);
            return 1;
        }

        let arg = params[idx].clone();

        if pos == 1 {
            if !arg.starts_with('-') || arg == "-" || arg == "--" {
                if arg == "--" {
                    optind += 1;
                    vars.set("OPTIND", &optind.to_string(), false);
                }

                vars.set(&varname, "?", false);
                vars.set("__SFSH_OPTPOS", "1", false);
                return 1;
            }

            if arg.len() <= 1 {
                vars.set(&varname, "?", false);
                vars.set("__SFSH_OPTPOS", "1", false);
                return 1;
            }
        }

        let chars: Vec<char> = arg.chars().collect();

        if pos >= chars.len() {
            optind += 1;
            pos = 1;
            continue;
        }

        let opt = chars[pos];
        let opt_str = opt.to_string();

        let opt_chars: Vec<char> = optstring.chars().collect();
        let mut found = false;
        let mut has_arg = false;

        for (idx2, c) in opt_chars.iter().enumerate() {
            if *c == opt {
                found = true;

                if idx2 + 1 < opt_chars.len() && opt_chars[idx2 + 1] == ':' {
                    has_arg = true;
                }

                break;
            }
        }

        if !found {
            vars.set(&varname, "?", false);

            if optstring.starts_with(':') {
                vars.set("OPTARG", &opt_str, false);
            } else {
                vars.unset("OPTARG");
            }

            if pos + 1 < chars.len() {
                pos += 1;
            } else {
                optind += 1;
                pos = 1;
            }

            vars.set("OPTIND", &optind.to_string(), false);
            vars.set("__SFSH_OPTPOS", &pos.to_string(), false);
            return 0;
        }

        if has_arg {
            let val: String;

            if pos + 1 < chars.len() {
                val = chars[pos + 1..].iter().collect();
                optind += 1;
                pos = 1;
            } else {
                optind += 1;
                pos = 1;

                let next_idx = optind.saturating_sub(1);

                if next_idx < params.len() {
                    val = params[next_idx].clone();
                    optind += 1;
                } else {
                    if optstring.starts_with(':') {
                        vars.set(&varname, ":", false);
                        vars.set("OPTARG", &opt_str, false);
                    } else {
                        vars.set(&varname, "?", false);
                        vars.unset("OPTARG");
                    }

                    vars.set("OPTIND", &optind.to_string(), false);
                    vars.set("__SFSH_OPTPOS", "1", false);
                    return 0;
                }
            }

            vars.set("OPTARG", &val, false);
        } else {
            vars.unset("OPTARG");

            if pos + 1 < chars.len() {
                pos += 1;
            } else {
                optind += 1;
                pos = 1;
            }
        }

        vars.set(&varname, &opt_str, false);
        vars.set("OPTIND", &optind.to_string(), false);
        vars.set("__SFSH_OPTPOS", &pos.to_string(), false);

        return 0;
    }
}

fn builtin_lem(args: &[String]) -> i32 {
    match crate::sfsh::lem::lem_main(&args[1..]) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("lem: {}", e);
            1
        }
    }
}

fn sync_dirstack(vars: &mut ShellVars) {
    vars.set("DIRSTACK", &vars.dir_stack.join(" "), false);
}

fn builtin_pushd(args: &[String], vars: &mut ShellVars) -> i32 {
    let mut no_cd = false;
    let mut dest: Option<String> = None;
    let mut i = 1;

    while i < args.len() {
        match args[i].as_str() {
            "-n" => {
                no_cd = true;
            }
            "--" => {
                i += 1;

                if i < args.len() {
                    dest = Some(args[i].clone());
                }

                break;
            }
            _ => {
                dest = Some(args[i].clone());
                break;
            }
        }

        i += 1;
    }

    if let Some(d) = dest {
        let d = if d == "-" {
            vars.get("OLDPWD").unwrap_or_default()
        } else {
            d
        };

        if d.is_empty() {
            eprintln!("pushd: OLDPWD not set");
            return 1;
        }

        if no_cd {
            vars.dir_stack.insert(0, d);
            sync_dirstack(vars);
            return 0;
        }

        let old = match env::current_dir() {
            Ok(p) => p,
            Err(e) => {
                eprintln!("pushd: {}", e);
                return 1;
            }
        };

        if let Err(e) = env::set_current_dir(&d) {
            eprintln!("pushd: {}: {}", d, e);
            return 1;
        }

        vars.dir_stack.insert(0, old.to_string_lossy().to_string());
        vars.set("OLDPWD", &old.to_string_lossy(), true);

        if let Ok(new) = env::current_dir() {
            vars.set("PWD", &new.to_string_lossy(), true);
        }

        sync_dirstack(vars);
        return 0;
    }

    if vars.dir_stack.is_empty() {
        eprintln!("pushd: directory stack empty");
        return 1;
    }

    let next = vars.dir_stack.remove(0);

    if no_cd {
        vars.dir_stack.insert(0, next);
        sync_dirstack(vars);
        return 0;
    }

    let old = match env::current_dir() {
        Ok(p) => p,
        Err(e) => {
            vars.dir_stack.insert(0, next);
            eprintln!("pushd: {}", e);
            return 1;
        }
    };

    if let Err(e) = env::set_current_dir(&next) {
        eprintln!("pushd: {}: {}", next, e);
        vars.dir_stack.insert(0, next);
        return 1;
    }

    vars.dir_stack.insert(0, old.to_string_lossy().to_string());
    vars.set("OLDPWD", &old.to_string_lossy(), true);

    if let Ok(new) = env::current_dir() {
        vars.set("PWD", &new.to_string_lossy(), true);
    }

    sync_dirstack(vars);
    0
}

fn builtin_popd(args: &[String], vars: &mut ShellVars) -> i32 {
    let mut no_cd = false;
    let mut i = 1;

    while i < args.len() {
        match args[i].as_str() {
            "-n" => {
                no_cd = true;
            }
            "--" => {
                break;
            }
            _ => {
                break;
            }
        }

        i += 1;
    }

    if vars.dir_stack.is_empty() {
        eprintln!("popd: directory stack empty");
        return 1;
    }

    let dest = vars.dir_stack.remove(0);

    if no_cd {
        sync_dirstack(vars);
        return 0;
    }

    let old = env::current_dir();

    if let Err(e) = env::set_current_dir(&dest) {
        eprintln!("popd: {}: {}", dest, e);
        vars.dir_stack.insert(0, dest);
        return 1;
    }

    if let Ok(old) = old {
        vars.set("OLDPWD", &old.to_string_lossy(), true);
    }

    if let Ok(new) = env::current_dir() {
        vars.set("PWD", &new.to_string_lossy(), true);
    }

    sync_dirstack(vars);
    0
}

fn builtin_kill(args: &[String], jobs: &mut JobTable) -> i32 {
    let mut signum: i32 = 15;
    let mut signal_specified = false;
    let mut list_mode = false;
    let mut i = 1;

    while i < args.len() {
        let arg = &args[i];

        if arg == "--" {
            i += 1;
            break;
        }

        if arg == "-l" || arg == "--list" {
            list_mode = true;
            i += 1;
            continue;
        }

        if arg == "-L" || arg == "--table" {
            for n in 1..=31 {
                if let Some(name) = signal_name(n) {
                    println!("{:2}) SIG{}", n, name);
                }
            }
            return 0;
        }

        if arg == "-n" {
            i += 1;

            if i >= args.len() {
                eprintln!("kill: -n: option requires an argument");
                return 2;
            }

            match args[i].parse::<i32>() {
                Ok(n) => {
                    signum = n;
                    signal_specified = true;
                }
                Err(_) => {
                    eprintln!("kill: invalid signal number: {}", args[i]);
                    return 2;
                }
            }

            i += 1;
            continue;
        }

        if arg == "-s" || arg == "--signal" {
            i += 1;

            if i >= args.len() {
                eprintln!("kill: {}: option requires an argument", arg);
                return 2;
            }

            match parse_signal_spec(&args[i]) {
                Some(n) => {
                    signum = n;
                    signal_specified = true;
                }
                None => {
                    eprintln!("kill: invalid signal specification: {}", args[i]);
                    return 2;
                }
            }

            i += 1;
            continue;
        }

        if let Some(spec) = arg.strip_prefix("--signal=") {
            match parse_signal_spec(spec) {
                Some(n) => {
                    signum = n;
                    signal_specified = true;
                }
                None => {
                    eprintln!("kill: invalid signal specification: {}", spec);
                    return 2;
                }
            }

            i += 1;
            continue;
        }

        if arg.starts_with("--") {
            eprintln!("kill: invalid option: {}", arg);
            return 2;
        }

        if arg.starts_with('-') && arg.len() > 1 {
            let spec = &arg[1..];

            if spec.chars().all(|c| c.is_ascii_digit()) {
                if signal_specified {
                    break;
                }

                signum = spec.parse().unwrap_or(15);
                signal_specified = true;
                i += 1;
                continue;
            }

            if let Some(n) = parse_signal_spec(spec) {
                signum = n;
                signal_specified = true;
                i += 1;
                continue;
            }

            eprintln!("kill: invalid option: {}", arg);
            return 2;
        }

        break;
    }

    if list_mode {
        let targets = &args[i..];

        if targets.is_empty() {
            let mut line = String::new();

            for n in 1..=31 {
                if let Some(name) = signal_name(n) {
                    if !line.is_empty() {
                        line.push(' ');
                    }

                    line.push_str(name);
                }
            }

            println!("{}", line);
            return 0;
        }

        let mut rc = 0;

        for t in targets {
            match parse_signal_spec(t) {
                Some(n) => {
                    if let Some(name) = signal_name(n) {
                        println!("{}", name);
                    } else {
                        println!("{}", n);
                    }
                }
                None => {
                    eprintln!("kill: invalid signal specification: {}", t);
                    rc = 1;
                }
            }
        }

        return rc;
    }

    let targets = &args[i..];

    if targets.is_empty() {
        eprintln!("kill: usage: kill [-s sigspec | -n signum | -sigspec] pid | jobspec ...");
        return 2;
    }

    let mut rc = 0;

    for target in targets {
        if target.starts_with('%') {
            let id = if target == "%" || target == "%%" || target == "%+" {
                jobs.jobs.keys().copied().max().unwrap_or(0)
            } else if target == "%-" {
                jobs.jobs.keys().copied().min().unwrap_or(0)
            } else {
                let spec = &target[1..];

                if let Ok(n) = spec.parse::<usize>() {
                    n
                } else {
                    jobs.jobs
                        .iter()
                        .find(|(_, job)| job.cmd.starts_with(spec))
                        .map(|(id, _)| *id)
                        .unwrap_or(0)
                }
            };

            match jobs.jobs.get(&id) {
                Some(job) => {
                    let pgid = Pid::from_raw(-job.pgid.as_raw());

                    if let Err(e) = send_signal(pgid, signum) {
                        eprintln!("kill: ({}) - {}", target, e);
                        rc = 1;
                    }
                }
                None => {
                    eprintln!("kill: {}: no such job", target);
                    rc = 1;
                }
            }

            continue;
        }

        let pid: i32 = match target.parse() {
            Ok(p) => p,
            Err(_) => {
                eprintln!("kill: {}: invalid pid", target);
                rc = 1;
                continue;
            }
        };

        if let Err(e) = send_signal(Pid::from_raw(pid), signum) {
            eprintln!("kill: ({}) - {}", target, e);
            rc = 1;
        }
    }

    rc
}

fn parse_signal_spec(s: &str) -> Option<i32> {
    if let Ok(n) = s.parse::<i32>() {
        return Some(n);
    }

    let upper = s.to_ascii_uppercase();
    let name = upper.strip_prefix("SIG").unwrap_or(&upper);

    signal_number(name)
}

fn signal_name(n: i32) -> Option<&'static str> {
    match n {
        1 => Some("HUP"),
        2 => Some("INT"),
        3 => Some("QUIT"),
        4 => Some("ILL"),
        5 => Some("TRAP"),
        6 => Some("ABRT"),
        7 => Some("BUS"),
        8 => Some("FPE"),
        9 => Some("KILL"),
        10 => Some("USR1"),
        11 => Some("SEGV"),
        12 => Some("USR2"),
        13 => Some("PIPE"),
        14 => Some("ALRM"),
        15 => Some("TERM"),
        16 => Some("STKFLT"),
        17 => Some("CHLD"),
        18 => Some("CONT"),
        19 => Some("STOP"),
        20 => Some("TSTP"),
        21 => Some("TTIN"),
        22 => Some("TTOU"),
        23 => Some("URG"),
        24 => Some("XCPU"),
        25 => Some("XFSZ"),
        26 => Some("VTALRM"),
        27 => Some("PROF"),
        28 => Some("WINCH"),
        29 => Some("IO"),
        30 => Some("PWR"),
        31 => Some("SYS"),
        _ => None,
    }
}

fn signal_number(name: &str) -> Option<i32> {
    match name {
        "HUP" => Some(1),
        "INT" => Some(2),
        "QUIT" => Some(3),
        "ILL" => Some(4),
        "TRAP" => Some(5),
        "ABRT" | "IOT" => Some(6),
        "BUS" => Some(7),
        "FPE" => Some(8),
        "KILL" => Some(9),
        "USR1" => Some(10),
        "SEGV" => Some(11),
        "USR2" => Some(12),
        "PIPE" => Some(13),
        "ALRM" => Some(14),
        "TERM" => Some(15),
        "STKFLT" => Some(16),
        "CHLD" | "CLD" => Some(17),
        "CONT" => Some(18),
        "STOP" => Some(19),
        "TSTP" => Some(20),
        "TTIN" => Some(21),
        "TTOU" => Some(22),
        "URG" => Some(23),
        "XCPU" => Some(24),
        "XFSZ" => Some(25),
        "VTALRM" => Some(26),
        "PROF" => Some(27),
        "WINCH" => Some(28),
        "IO" | "POLL" => Some(29),
        "PWR" => Some(30),
        "SYS" => Some(31),
        _ => None,
    }
}

fn signal_from_number(n: i32) -> Option<nix::sys::signal::Signal> {
    use nix::sys::signal::Signal;

    match n {
        1 => Some(Signal::SIGHUP),
        2 => Some(Signal::SIGINT),
        3 => Some(Signal::SIGQUIT),
        4 => Some(Signal::SIGILL),
        5 => Some(Signal::SIGTRAP),
        6 => Some(Signal::SIGABRT),
        7 => Some(Signal::SIGBUS),
        8 => Some(Signal::SIGFPE),
        9 => Some(Signal::SIGKILL),
        10 => Some(Signal::SIGUSR1),
        11 => Some(Signal::SIGSEGV),
        12 => Some(Signal::SIGUSR2),
        13 => Some(Signal::SIGPIPE),
        14 => Some(Signal::SIGALRM),
        15 => Some(Signal::SIGTERM),
        16 => Some(Signal::SIGSTKFLT),
        17 => Some(Signal::SIGCHLD),
        18 => Some(Signal::SIGCONT),
        19 => Some(Signal::SIGSTOP),
        20 => Some(Signal::SIGTSTP),
        21 => Some(Signal::SIGTTIN),
        22 => Some(Signal::SIGTTOU),
        23 => Some(Signal::SIGURG),
        24 => Some(Signal::SIGXCPU),
        25 => Some(Signal::SIGXFSZ),
        26 => Some(Signal::SIGVTALRM),
        27 => Some(Signal::SIGPROF),
        28 => Some(Signal::SIGWINCH),
        29 => Some(Signal::SIGIO),
        30 => Some(Signal::SIGPWR),
        31 => Some(Signal::SIGSYS),
        _ => None,
    }
}

fn send_signal(pid: Pid, signum: i32) -> Result<(), String> {
    if signum == 0 {
        return nix::sys::signal::kill(pid, None).map_err(|e| e.to_string());
    }

    let sig = signal_from_number(signum).ok_or_else(|| "invalid signal".to_string())?;

    nix::sys::signal::kill(pid, Some(sig)).map_err(|e| e.to_string())
}

fn builtin_dirs(args: &[String], vars: &mut ShellVars) -> i32 {
    if args.get(1).map(|s| s == "-c").unwrap_or(false) {
        vars.dir_stack.clear();
        sync_dirstack(vars);
        return 0;
    }

    let mut items = Vec::new();

    if let Ok(cur) = env::current_dir() {
        items.push(cur.to_string_lossy().to_string());
    }

    items.extend(vars.dir_stack.iter().cloned());

    println!("{}", items.join(" "));
    0
}
