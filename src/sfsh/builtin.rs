use crate::sfsh::ast::Command as AstCommand;
use crate::sfsh::exec::{enter_source, execute_command, execute_script, leave_source, ExecResult};
use crate::sfsh::job::JobTable;
use crate::sfsh::vars::ShellVars;
use nix::sys::wait::{waitpid, WaitPidFlag, WaitStatus};
use nix::unistd::Pid;
use std::collections::{HashMap, HashSet};
use std::env;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

fn traps() -> &'static Mutex<HashMap<String, String>> {
    static TRAPS: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
    TRAPS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Function frames that were active when the RETURN trap was registered.
/// Bash runs a RETURN trap on return from those functions even without
/// functrace, but not from functions entered after the trap was set.
fn return_trap_funcs() -> &'static Mutex<HashSet<String>> {
    static RETURN_FUNCS: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    RETURN_FUNCS.get_or_init(|| Mutex::new(HashSet::new()))
}

pub(crate) fn return_trap_registered_for(name: &str) -> bool {
    return_trap_funcs().lock().unwrap().contains(name)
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

fn disabled_builtins() -> &'static Mutex<HashSet<String>> {
    static DISABLED: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    DISABLED.get_or_init(|| Mutex::new(HashSet::new()))
}

/// The pid of the shell that owns the job table. Forged pipeline/subshell
/// children inherit a copy of the table but cannot wait for its jobs, so job
/// listing must not poll there.
static SHELL_PID: OnceLock<u32> = OnceLock::new();

pub fn init_shell_pid() {
    let _ = SHELL_PID.set(std::process::id());
}

fn is_job_table_owner() -> bool {
    SHELL_PID.get().copied().unwrap_or(std::process::id()) == std::process::id()
}

/// Registrations made through `complete` (best effort: only the names are
/// remembered, as the interactive line editor has its own completer).
fn completions() -> &'static Mutex<HashSet<String>> {
    static COMPLETIONS: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    COMPLETIONS.get_or_init(|| Mutex::new(HashSet::new()))
}

/// `enable -n` can turn a builtin off so that a command of the same name is
/// looked up in PATH instead.
pub fn is_builtin_enabled(name: &str) -> bool {
    !disabled_builtins().lock().unwrap().contains(name)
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
    if !is_builtin_enabled(name) {
        return None;
    }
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
        "shift" => Some(builtin_shift(args, vars)),
        "read" => Some(ExecResult::Value(builtin_read(args, vars))),
        "local" => Some(ExecResult::Value(builtin_local(args, vars))),
        "test" | "[" => Some(ExecResult::Value(builtin_test(args, vars))),
        "hash" => Some(ExecResult::Value(builtin_hash(args))),
        "enable" => Some(ExecResult::Value(builtin_enable(args))),
        "type" => Some(ExecResult::Value(builtin_type(args, vars, &*aliases, &*funcs))),
        "umask" => Some(ExecResult::Value(builtin_umask(args))),
        "trap" => Some(ExecResult::Value(builtin_trap(args, vars))),
        "wait" => Some(ExecResult::Value(builtin_wait(args, vars, jobs))),
        "fg" => Some(ExecResult::Value(builtin_fg(args, jobs))),
        "bg" => Some(ExecResult::Value(builtin_bg(args, jobs))),
        "jobs" => Some(ExecResult::Value(builtin_jobs(args, jobs))),
        "disown" => Some(ExecResult::Value(builtin_disown(args, jobs))),
        "kill" => Some(ExecResult::Value(builtin_kill(args, jobs))),
        "return" => Some(ExecResult::Return(
            args.get(1)
                .and_then(|s| s.parse().ok())
                .unwrap_or(vars.last_status),
        )),
        "break" => Some(ExecResult::Break(
            args.get(1).and_then(|s| s.parse().ok()).unwrap_or(1).max(1),
        )),
        "continue" => Some(ExecResult::Continue(
            args.get(1).and_then(|s| s.parse().ok()).unwrap_or(1).max(1),
        )),
        ":" => Some(ExecResult::Value(0)),
        "echo" => Some(ExecResult::Value(builtin_echo(args))),
        "true" => Some(ExecResult::Value(0)),
        "false" => Some(ExecResult::Value(1)),
        "printf" => Some(ExecResult::Value(builtin_printf(args, vars))),
        "pwd" => Some(ExecResult::Value(builtin_pwd(args, vars))),
        "whoami" => Some(ExecResult::Value(builtin_whoami())),
        "command" => Some(ExecResult::Value(builtin_command(
            args, vars, aliases, funcs, jobs, shell_pgid,
        ))),
        "builtin" => {
            if args.len() < 2 || args[1] == "builtin" {
                Some(ExecResult::Value(0))
            } else if !is_shell_builtin(&args[1]) || !is_builtin_enabled(&args[1]) {
                eprintln!("sfsh: builtin: {}: not a shell builtin", args[1]);
                Some(ExecResult::Value(1))
            } else {
                run_builtin(&args[1], &args[1..], vars, aliases, funcs, jobs, shell_pgid)
            }
        }
        "readonly" => Some(ExecResult::Value(builtin_readonly(args, vars, funcs))),
        "times" => Some(ExecResult::Value(builtin_times())),
        "getopts" => Some(ExecResult::Value(builtin_getopts(args, vars))),
        "getopt" => Some(ExecResult::Value(builtin_getopt(args))),
        "declare" | "typeset" => Some(ExecResult::Value(builtin_declare(args, vars, funcs))),
        "shopt" => Some(ExecResult::Value(builtin_shopt(args, vars))),
        "mapfile" | "readarray" => Some(ExecResult::Value(builtin_mapfile(
            args, vars, aliases, funcs, jobs, shell_pgid,
        ))),
        "time" => Some(ExecResult::Value(builtin_time(
            args, vars, aliases, funcs, jobs, shell_pgid,
        ))),
        "coproc" => Some(ExecResult::Value(builtin_coproc(args, vars))),
        "bind" => Some(ExecResult::Value(builtin_bind(args))),
        "caller" => Some(ExecResult::Value(builtin_caller(args, vars))),
        "ulimit" => Some(ExecResult::Value(builtin_ulimit(args))),
        "let" => Some(ExecResult::Value(builtin_let(args, vars))),
        "lem" => Some(ExecResult::Value(builtin_lem(args))),
        "pushd" => Some(ExecResult::Value(builtin_pushd(args, vars))),
        "popd" => Some(ExecResult::Value(builtin_popd(args, vars))),
        "dirs" => Some(ExecResult::Value(builtin_dirs(args, vars))),
        "compgen" => Some(ExecResult::Value(builtin_compgen(args, vars, aliases, funcs))),
        "complete" => Some(ExecResult::Value(builtin_complete(args))),
        "help" => Some(ExecResult::Value(builtin_help(args))),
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
    let old_logical = vars
        .get("PWD")
        .filter(|p| std::path::Path::new(p).is_absolute())
        .or_else(|| old.as_ref().map(|p| p.to_string_lossy().into_owned()))
        .unwrap_or_default();
    let physical_cd = args[1..idx].iter().any(|a| a == "-P");
    let mut path = path;
    if !std::path::Path::new(&path).is_dir() && vars.shopt("cdable_vars") {
        if let Some(value) = vars.get(&path) {
            if !value.is_empty() {
                path = value;
                println!("{}", path);
            }
        }
    }
    if let Err(e) = env::set_current_dir(&path) {
        eprintln!("cd: {}", e);
        return 1;
    }
    vars.set("OLDPWD", &old_logical, true);
    let new_physical = env::current_dir().ok();
    let new_pwd = if physical_cd {
        new_physical.as_ref().map(|p| p.to_string_lossy().into_owned())
    } else {
        let candidate = if dest == Some("-") {
            path.clone()
        } else if path.starts_with('/') {
            lexical_normalize(&path)
        } else {
            lexical_normalize(&format!("{}/{}", old_logical, path))
        };
        let same = std::fs::canonicalize(&candidate).ok()
            == new_physical.as_ref().and_then(|p| std::fs::canonicalize(p).ok());
        if same {
            Some(candidate)
        } else {
            new_physical.as_ref().map(|p| p.to_string_lossy().into_owned())
        }
    };
    if let Some(pwd) = new_pwd {
        vars.set("PWD", &pwd, true);
    }
    0
}

/// Lexically resolve `.` and `..` without following symlinks, for $PWD.
fn lexical_normalize(path: &str) -> String {
    let absolute = path.starts_with('/');
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => { parts.pop(); }
            _ => parts.push(part),
        }
    }
    let joined = format!("{}{}", if absolute { "/" } else { "" }, parts.join("/"));
    if joined.is_empty() { "/".to_string() } else { joined }
}

fn builtin_exit(args: &[String]) -> ExecResult {
    let code = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(0);
    ExecResult::Exit(code)
}

fn builtin_export(args: &[String], vars: &mut ShellVars) -> i32 {
    if args.len() == 1 || args.iter().any(|a| a == "-p") {
        let mut keys: Vec<&String> = vars
            .exported
            .keys()
            .chain(vars.exported_unset.iter())
            .collect();
        keys.sort();
        keys.dedup();
        for k in keys {
            if let Some(v) = vars.exported.get(k) {
                if args.len() == 1 {
                    println!("export {}={}", k, shell_quote(v));
                } else if vars.arrays.contains_key(k) || vars.assoc.contains_key(k) {
                    println!("{}", declare_repr(k, vars));
                } else {
                    println!("declare -x {}={}", k, declare_quote(v));
                }
            } else {
                println!("declare -x {}", k);
            }
        }
        return 0;
    }
    let mut unexport = false;
    let mut array_attr: Option<char> = None;
    let mut i = 1usize;

    while i < args.len() {
        let arg = &args[i];
        match arg.as_str() {
            "-n" => unexport = true,
            "-a" | "-A" => array_attr = arg.chars().nth(1),
            "-x" | "-f" | "-g" => {}
            "--" => {
                i += 1;
                break;
            }
            _ => break,
        }
        i += 1;
    }

    for arg in &args[i..] {
        if unexport {
            if let Some(v) = vars.exported.remove(arg) {
                vars.vars.insert(arg.clone(), v);
            }
            env::remove_var(arg);
            vars.var_attrs.entry(arg.clone()).or_default().retain(|c| c != 'x');
            continue;
        }

        if let Some((k, v)) = arg.split_once('=') {
            if v.starts_with('(') && v.ends_with(')') {
                export_array_value(k, v, array_attr == Some('A'), vars);
            } else if let Some(attr) = array_attr {
                export_array_value(k, &format!("({})", v), attr == 'A', vars);
            } else {
                vars.set(k, v, true);
                vars.add_attr(k, 'x');
            }
        } else if let Some(attr) = array_attr {
            if attr == 'A' {
                vars.assoc.entry(arg.clone()).or_default();
                vars.add_attr(arg, 'A');
            } else if !vars.arrays.contains_key(arg) {
                vars.set_array(arg, Vec::new());
                vars.add_attr(arg, 'a');
            }
            mark_exported(vars, arg);
        } else {
            vars.export(arg);
        }
    }
    0
}

/// Mark a variable exported without replacing an array value with a scalar.
fn mark_exported(vars: &mut ShellVars, name: &str) {
    vars.exported.insert(name.to_string(), String::new());
    vars.add_attr(name, 'x');
}

/// Create/export an array from the `(elem ...)` spelling used by
/// `export -a name=(...)` and `export name=(...)`.
fn export_array_value(name: &str, value: &str, assoc: bool, vars: &mut ShellVars) {
    let inner = &value[1..value.len() - 1];

    if assoc {
        vars.assoc.entry(name.to_string()).or_default();
        vars.add_attr(name, 'A');
        for elem in inner.split_whitespace() {
            if let Some(rest) = elem.strip_prefix('[') {
                if let Some((key, val)) = rest.split_once("]=") {
                    let val = val.trim_end_matches(')').trim_matches('"');
                    vars.set_assoc_elem(name, key, val);
                }
            }
        }
    } else {
        let vals: Vec<String> = inner.split_whitespace().map(str::to_string).collect();
        vars.set_array(name, vals);
        vars.add_attr(name, 'a');
    }

    mark_exported(vars, name);
}

fn builtin_unset(
    args: &[String],
    vars: &mut ShellVars,
    _aliases: &mut HashMap<String, String>,
    funcs: &mut HashMap<String, AstCommand>,
) -> i32 {
    let mut explicit_f = false;
    let mut explicit_v = false;
    let mut explicit_n = false;
    let mut targets: Vec<&str> = Vec::new();
    let mut opts_end = false;

    let mut set_flag = |c: char| {
        match c {
            'f' => explicit_f = true,
            'v' => explicit_v = true,
            'n' => explicit_n = true,
            _ => {}
        }
    };

    for arg in &args[1..] {
        if opts_end {
            targets.push(arg.as_str());
            continue;
        }

        match arg.as_str() {
            "--" => {
                opts_end = true;
            }
            "-f" | "-v" | "-n" => set_flag(arg.as_bytes()[1] as char),
            _ if arg.starts_with('-') && arg.len() > 1 => {
                for c in arg[1..].chars() {
                    if matches!(c, 'f' | 'v' | 'n') {
                        set_flag(c);
                    } else {
                        eprintln!("unset: -{}: invalid option", c);
                        eprintln!("unset: usage: unset [-f] [-v] [-n] [name ...]");
                        return 2;
                    }
                }
            }
            _ => {
                targets.push(arg.as_str());
            }
        }
    }

    if explicit_f && (explicit_v || explicit_n) {
        eprintln!("unset: cannot simultaneously unset a function and a variable");
        return 2;
    }

    let do_vars = !explicit_f && !explicit_n;
    let do_nameref = explicit_n;
    let do_funcs = explicit_f;

    for t in targets {
        if do_nameref {
            // A nameref subscript names a value, not another nameref variable.
            // Removing the nameref attribute of a non-nameref is a silent no-op.
            if !t.contains('[') && vars.namerefs.remove(t).is_some() {
                vars.remove_attr(t, 'n');
                if let Some(frame) = vars.local_attrs.last_mut() {
                    if let Some(attrs) = frame.get_mut(t) {
                        attrs.retain(|c| c != 'n');
                    }
                }
            }
            continue;
        }

        if do_vars {
            // `unset r` follows a nameref to its target, leaving the nameref
            // itself in place; `unset -n r` is the only way to remove it.
            let resolved = if let Some(name) =
                crate::sfsh::expand::nameref_target_name(t, vars)
            {
                name
            } else if let Some(start) = t.find('[') {
                // `unset "r[k]"` where `r` itself is a nameref to an array.
                if t.ends_with(']') {
                    match crate::sfsh::expand::nameref_target_name(&t[..start], vars) {
                        Some(base) => format!("{}{}", base, &t[start..]),
                        None => t.to_string(),
                    }
                } else {
                    t.to_string()
                }
            } else {
                t.to_string()
            };
            let target = resolved.as_str();
            let subscript = target.strip_suffix(']').and_then(|rest| {
                rest.rfind('[')
                    .map(|start| (&rest[..start], &rest[start + 1..]))
            });
            let base = subscript.map(|(base, _)| base).unwrap_or(target);
            if vars.is_readonly(base) {
                eprintln!("sfsh: unset: {}: cannot unset: readonly variable", base);
                return 1;
            }
            match subscript {
                Some((base, key)) => {
                    if vars.assoc.contains_key(base) {
                        if let Some(map) = vars.assoc.get_mut(base) {
                            map.remove(key);
                        }
                    } else {
                        let index_text = crate::sfsh::expand::eval_arith(key, vars);
                        if let Ok(index) = index_text.trim().parse::<usize>() {
                            vars.remove_array_elem(base, index);
                        } else {
                            vars.unset(base);
                        }
                    }
                }
                None => vars.unset(target),
            }
        }

        if do_funcs {
            if vars.readonly_funcs.contains(t) {
                eprintln!("sfsh: unset: {}: cannot unset: readonly function", t);
                return 1;
            }
            funcs.remove(t);
        }
    }

    0
}

fn builtin_alias(args: &[String], aliases: &mut HashMap<String, String>) -> i32 {
    let mut print_all = args.len() == 1;
    let mut i = 1;
    if args.get(1).map(|s| s.as_str()) == Some("-p") {
        print_all = true;
        i = 2;
    }

    if print_all && i >= args.len() {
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
    let old_pos = vars.positional.clone();
    if args.len() > 2 {
        vars.set_positional(args[2..].to_vec());
    }
    enter_source();
    let status = execute_script(&content, vars, aliases, funcs, jobs, shell_pgid);
    leave_source();
    if args.len() > 2 {
        vars.set_positional(old_pos);
    }
    status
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
    use std::os::unix::process::CommandExt;

    let mut i = 1usize;
    let mut argv0: Option<&str> = None;
    let mut login = false;

    while i < args.len() {
        let arg = args[i].as_str();
        if arg == "--" {
            i += 1;
            break;
        }
        match arg {
            "-a" | "-c" => {
                let value = match args.get(i + 1) {
                    Some(v) => v.as_str(),
                    None => {
                        eprintln!("exec: {}: option requires an argument", arg);
                        return 2;
                    }
                };
                if arg == "-a" {
                    argv0 = Some(value);
                }
                i += 2;
            }
            "-l" => {
                login = true;
                i += 1;
            }
            _ if arg.starts_with('-') && arg.len() > 1 => {
                eprintln!("exec: invalid option: {}", arg);
                return 2;
            }
            _ => break,
        }
    }

    let Some(cmd) = args.get(i) else {
        let _ = login;
        return 0;
    };
    let mut command = std::process::Command::new(cmd);
    command.args(&args[i + 1..]);
    if let Some(name) = argv0 {
        command.arg0(name);
    }
    let err = command.exec();
    eprintln!("exec: {}", err);
    1
}

/// Map a `set -o` option name to its single-letter flag.
pub(crate) fn set_option_char(name: &str) -> Option<char> {
    let opts = [
        ("allexport", 'a'),
        ("braceexpand", 'B'),
        ("emacs", 'E'),
        ("errexit", 'e'),
        ("errtrace", 'E'),
        ("functrace", 'T'),
        ("hashall", 'h'),
        ("histexpand", 'H'),
        ("history", 'H'),
        ("ignoreeof", 'i'),
        ("interactive-comments", 'I'),
        ("keyword", 'k'),
        ("monitor", 'm'),
        ("noclobber", 'C'),
        ("noexec", 'n'),
        ("noglob", 'f'),
        ("nolog", 'N'),
        ("notify", 'b'),
        ("nounset", 'u'),
        ("onecmd", 't'),
        ("physical", 'P'),
        ("pipefail", 'p'),
        ("posix", 'o'),
        ("privileged", 'p'),
        ("verbose", 'v'),
        ("vi", 'V'),
        ("xtrace", 'x'),
    ];
    opts.iter()
        .find(|(n, _)| *n == name)
        .map(|(_, c)| *c)
}

fn builtin_set(args: &[String], vars: &mut ShellVars) -> i32 {
    if args.len() == 2 && args[1] == "-o" {
        for name in [
            "allexport",
            "braceexpand",
            "emacs",
            "errexit",
            "errtrace",
            "functrace",
            "hashall",
            "histexpand",
            "history",
            "ignoreeof",
            "interactive-comments",
            "keyword",
            "monitor",
            "noclobber",
            "noexec",
            "noglob",
            "nolog",
            "notify",
            "nounset",
            "onecmd",
            "physical",
            "pipefail",
            "posix",
            "privileged",
            "verbose",
            "vi",
            "xtrace",
        ] {
            let on = set_option_char(name)
                .and_then(|c| vars.opts.get(&c).copied())
                .unwrap_or_else(|| {
                    matches!(name, "braceexpand" | "hashall" | "interactive-comments")
                });
            println!("{:<15}\t{}", name, if on { "on" } else { "off" });
        }
        return 0;
    }
    if args.len() == 2 && args[1] == "+o" {
        // `set +o` prints the reusable `set` form, one line per option.
        let names = [
            "allexport",
            "braceexpand",
            "emacs",
            "errexit",
            "errtrace",
            "functrace",
            "hashall",
            "histexpand",
            "history",
            "ignoreeof",
            "interactive-comments",
            "keyword",
            "monitor",
            "noclobber",
            "noexec",
            "noglob",
            "nolog",
            "notify",
            "nounset",
            "onecmd",
            "physical",
            "pipefail",
            "posix",
            "privileged",
            "verbose",
            "vi",
            "xtrace",
        ];
        for name in names {
            let on = set_option_char(name)
                .and_then(|c| vars.opts.get(&c).copied())
                .unwrap_or_else(|| {
                    matches!(name, "braceexpand" | "hashall" | "interactive-comments")
                });
            println!("set {}o {}", if on { '-' } else { '+' }, name);
        }
        return 0;
    }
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
                    if let Some(c) = set_option_char(opt_name) {
                        vars.set_opt(c, enable);
                        if c == 'n' {
                            vars.noexec = enable;
                            if enable {
                                // bash stops executing the entire command
                                // string once noexec takes effect, so a later
                                // `set +n` in the same input is never reached.
                                vars.noexec_stop = true;
                            } else {
                                vars.noexec_stop = false;
                            }
                        }
                    }
                    break;
                } else {
                    match c {
                        'e' => vars.set_opt('e', enable),
                        'n' => {
                            vars.set_opt('n', enable);
                            vars.noexec = enable;
                            vars.noexec_stop = enable;
                        }
                        'u' => vars.set_opt('u', enable),
                        'x' => vars.set_opt('x', enable),
                        'f' => vars.set_opt('f', enable),
                        'E' => vars.set_opt('E', enable),
                        'T' => vars.set_opt('T', enable),
                        'C' => vars.set_opt('C', enable),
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

fn builtin_shift(args: &[String], vars: &mut ShellVars) -> ExecResult {
    let raw = match args.len() {
        1 => "1",
        2 => args[1].as_str(),
        _ => {
            // bash treats an argument-count error in this special builtin as
            // fatal: the rest of the `-c` script is not executed.
            eprintln!("shift: too many arguments");
            return ExecResult::Exit(1);
        }
    };

    let digits = raw
        .strip_prefix('+')
        .or_else(|| raw.strip_prefix('-'))
        .unwrap_or(raw);
    if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
        eprintln!("shift: {}: numeric argument required", raw);
        return ExecResult::Value(2);
    }
    let Ok(count) = raw.parse::<i64>() else {
        eprintln!("shift: {}: numeric argument required", raw);
        return ExecResult::Value(2);
    };
    if count < 0 {
        eprintln!("shift: {}: shift count out of range", raw);
        return ExecResult::Value(1);
    }

    let count = count as usize;
    if count > vars.positional.len() {
        return ExecResult::Value(1);
    }
    vars.positional = vars.positional[count..].to_vec();
    ExecResult::Value(0)
}

fn read_byte_from_fd(fd: i32, byte: &mut [u8; 1]) -> std::io::Result<usize> {
    let n = unsafe { libc::read(fd, byte.as_mut_ptr() as *mut libc::c_void, 1) };
    if n < 0 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(n as usize)
    }
}

/// Read one byte, honouring `read -t`'s deadline. A pipe with no data
/// available before the deadline is reported as EOF (status 1).
fn read_byte_with_timeout(
    fd: i32,
    byte: &mut [u8; 1],
    deadline: Option<std::time::Instant>,
) -> std::io::Result<usize> {
    if let Some(end) = deadline {
        loop {
            let now = std::time::Instant::now();
            let remaining = match end.checked_duration_since(now) {
                Some(d) => d.as_millis().min(i32::MAX as u128) as i32,
                None => return Ok(0),
            };
            let mut pfd = libc::pollfd {
                fd,
                events: libc::POLLIN,
                revents: 0,
            };
            let rc = unsafe { libc::poll(&mut pfd, 1, remaining) };
            if rc < 0 {
                if std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
                    continue;
                }
                return Err(std::io::Error::last_os_error());
            }
            if rc == 0 {
                return Ok(0);
            }
            break;
        }
    }
    read_byte_from_fd(fd, byte)
}

/// Bash treats only space, tab and newline as IFS whitespace. Other IFS
/// characters are strong delimiters and can produce empty fields.
fn is_ifs_whitespace(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n')
}

fn is_read_identifier(name: &str) -> bool {
    let mut chars = name.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Split a `read` line the way bash splits on IFS. The bool in each input
/// entry says the character was quoted by a backslash, so it cannot act as a
/// delimiter. Returned spans are half-open character indices; callers keep
/// them so the last variable can receive the unparsed remainder verbatim.
fn split_read_fields(chars: &[(char, bool)], ifs: &str) -> Vec<(usize, usize)> {
    if ifs.is_empty() {
        return vec![(0, chars.len())];
    }
    let mut fields = Vec::new();
    let mut start: Option<usize> = None;
    let mut pending_ws: Option<usize> = None;
    let mut after_strong = false;
    let mut seen_content = false;
    for (i, &(c, quoted)) in chars.iter().enumerate() {
        let delimiter = !quoted && ifs.contains(c);
        if delimiter && is_ifs_whitespace(c) {
            if let Some(s) = start.take() {
                fields.push((s, i));
            }
            if pending_ws.is_none() {
                pending_ws = Some(i);
            }
        } else if delimiter {
            if let Some(s) = start.take() {
                fields.push((s, i));
            }
            pending_ws = None;
            if !seen_content || after_strong {
                fields.push((i, i));
            }
            after_strong = true;
        } else {
            pending_ws = None;
            if start.is_none() {
                start = Some(i);
            }
            seen_content = true;
            after_strong = false;
        }
    }
    if let Some(s) = start {
        fields.push((s, chars.len()));
    }
    fields
}

fn read_span_string(chars: &[(char, bool)], span: (usize, usize)) -> String {
    chars[span.0..span.1].iter().map(|&(c, _)| c).collect()
}

fn builtin_read(args: &[String], vars: &mut ShellVars) -> i32 {
    const USAGE: &str = "read: usage: read [-Eers] [-a array] [-d delim] [-i text] [-n nchars] [-N nchars] [-p prompt] [-t timeout] [-u fd] [name ...]";

    let mut names: Vec<String> = Vec::new();
    let mut raw = false;
    let mut prompt: Option<String> = None;
    let mut n_chars: Option<usize> = None;
    let mut exact_chars = false;
    let mut delimiter = '\n';
    let mut array_name: Option<String> = None;
    let mut fd: i32 = 0;
    let mut timeout: Option<std::time::Instant> = None;
    let mut timeout_zero = false;
    let mut i = 1usize;

    'options: while i < args.len() {
        let arg = &args[i];
        if arg == "--" {
            names.extend(args[i + 1..].iter().cloned());
            break;
        }
        if !arg.starts_with('-') || arg.len() < 2 {
            names.push(arg.clone());
            i += 1;
            continue;
        }

        // Options may be clustered: -ra, -n5, -d:, -u3, -t1, -rs, ...
        let body = &arg[1..];
        let mut pos = 0usize;
        while pos < body.len() {
            let c = body[pos..].chars().next().unwrap();
            let width = c.len_utf8();
            match c {
                'r' => raw = true,
                // Readline-related flags have no effect on non-terminal input.
                'e' | 'E' | 's' => {}
                'a' | 'i' | 'p' | 'n' | 'N' | 'd' | 'u' | 't' => {
                    let rest = &body[pos + width..];
                    let value = if rest.is_empty() {
                        i += 1;
                        args.get(i).cloned().unwrap_or_default()
                    } else {
                        rest.to_string()
                    };
                    match c {
                        'a' => array_name = Some(value),
                        'i' => {}
                        'p' => prompt = Some(value),
                        'n' | 'N' => {
                            exact_chars = c == 'N';
                            match value.parse::<usize>() {
                                Ok(n) => n_chars = Some(n),
                                Err(_) => {
                                    eprintln!("read: {}: invalid number", value);
                                    return 1;
                                }
                            }
                        }
                        'd' => delimiter = value.chars().next().unwrap_or('\0'),
                        'u' => {
                            match value.parse::<u32>() {
                                Ok(n) if n <= i32::MAX as u32 => fd = n as i32,
                                _ => {
                                    eprintln!("read: {}: invalid file descriptor specification", value);
                                    return 1;
                                }
                            }
                            if unsafe { libc::fcntl(fd, libc::F_GETFD) } < 0 {
                                let err = std::io::Error::last_os_error().to_string();
                                let reason = err.split(" (os error").next().unwrap_or(&err);
                                eprintln!("read: {}: invalid file descriptor: {}", fd, reason);
                                return 1;
                            }
                        }
                        't' => match value.parse::<f64>() {
                            Ok(seconds) if seconds.is_finite() && seconds >= 0.0 => {
                                if seconds == 0.0 {
                                    timeout_zero = true;
                                } else {
                                    let duration = std::time::Duration::from_secs_f64(seconds);
                                    timeout = std::time::Instant::now().checked_add(duration);
                                }
                            }
                            _ => {
                                eprintln!("read: {}: invalid timeout specification", value);
                                return 1;
                            }
                        },
                        _ => unreachable!(),
                    }
                    i += 1;
                    continue 'options;
                }
                _ => {
                    eprintln!("read: -{}: invalid option", c);
                    eprintln!("{}", USAGE);
                    return 2;
                }
            }
            pos += width;
        }
        i += 1;
    }

    if names.is_empty() {
        names.push("REPLY".to_string());
    }
    for name in names.iter().chain(array_name.iter()) {
        if !is_read_identifier(name) {
            eprintln!("read: `{}': not a valid identifier", name);
            return 1;
        }
    }

    if let Some(p) = &prompt {
        if unsafe { libc::isatty(fd) } != 0 {
            eprint!("{}", p);
            let _ = std::io::Write::flush(&mut std::io::stderr());
        }
    }

    // Each entry is (character, quoted-by-backslash). Resolving escapes while
    // scanning keeps escaped delimiters and IFS bytes from separating fields.
    let mut chars: Vec<(char, bool)> = Vec::new();
    let mut byte = [0u8; 1];
    let mut count = 0usize;
    let mut delim_found = false;
    let mut read_err = false;
    if !timeout_zero {
        loop {
            if exact_chars && n_chars.is_some_and(|max| count >= max) {
                break;
            }
            match read_byte_with_timeout(fd, &mut byte, timeout) {
                Ok(0) => break,
                Ok(_) => {
                    let b = byte[0];
                    if !exact_chars && (b as char) == delimiter {
                        delim_found = true;
                        break;
                    }
                    if !raw && b == b'\\' {
                        match read_byte_with_timeout(fd, &mut byte, timeout) {
                            Ok(0) => break,
                            Ok(_) => {
                                if byte[0] == b'\n' {
                                    // Backslash-newline continues on the next line.
                                    continue;
                                }
                                chars.push((byte[0] as char, true));
                                count += 1;
                            }
                            Err(_) => {
                                read_err = true;
                                break;
                            }
                        }
                    } else {
                        // With -r the backslash is retained and does not quote
                        // the following character for delimiters or IFS.
                        chars.push((b as char, false));
                        count += 1;
                    }
                }
                Err(_) => {
                    read_err = true;
                    break;
                }
            }
        }
    }
    let limit_reached = n_chars.is_some_and(|max| count >= max);
    let status = if timeout_zero {
        0
    } else if read_err {
        1
    } else if delim_found || limit_reached {
        0
    } else {
        1
    };
    if let Some(n) = n_chars {
        chars.truncate(n);
    }

    let ifs = vars.get("IFS").unwrap_or_else(|| " \t\n".to_string());
    // -N reads a fixed number of bytes and does not split into fields.
    let fields = if exact_chars {
        vec![(0, chars.len())]
    } else {
        split_read_fields(&chars, &ifs)
    };

    if let Some(ref arr) = array_name {
        let values = fields
            .iter()
            .map(|&span| read_span_string(&chars, span))
            .collect();
        vars.set_array(arr, values);
    }

    for (index, name) in names.iter().enumerate() {
        let value = if index + 1 < names.len() {
            fields
                .get(index)
                .map(|&span| read_span_string(&chars, span))
                .unwrap_or_default()
        } else if let Some(&(start, _)) = fields.get(index) {
            let mut end = chars.len();
            if !exact_chars {
                while end > start {
                    let (c, quoted) = chars[end - 1];
                    if !quoted && ifs.contains(c) && is_ifs_whitespace(c) {
                        end -= 1;
                    } else {
                        break;
                    }
                }
            }
            read_span_string(&chars, (start, end))
        } else {
            String::new()
        };
        vars.set(name, &value, false);
    }

    status
}

/// Follow nameref chains the same way array expansion does, so assignments
/// made by `mapfile` land in the referenced array.
fn resolve_mapfile_target(vars: &ShellVars, name: &str) -> String {
    let mut current = name.to_string();
    let mut seen: Vec<String> = Vec::new();
    while let Some(next) = vars.namerefs.get(&current).cloned() {
        if seen.contains(&next) {
            break;
        }
        seen.push(next.clone());
        current = next;
    }
    current
}

fn builtin_mapfile(
    args: &[String],
    vars: &mut ShellVars,
    aliases: &mut HashMap<String, String>,
    funcs: &mut HashMap<String, AstCommand>,
    jobs: &mut JobTable,
    shell_pgid: i32,
) -> i32 {
    let prog = args.first().map(String::as_str).unwrap_or("mapfile");
    let mut strip_trailing_delim = false;
    let mut delim = b'\n';
    let mut max: Option<usize> = None;
    let mut origin = 0usize;
    let mut skip = 0usize;
    let mut name = "MAPFILE".to_string();
    // Bash only invokes the callback when an explicit quantum was given.
    let mut quantum = 0usize;
    let mut callback: Option<String> = None;
    let mut input_fd: i32 = 0;
    let mut i = 1usize;

    while i < args.len() {
        let arg = args[i].as_str();
        if arg == "--" {
            i += 1;
            if i < args.len() {
                name = args[i].clone();
            }
            break;
        }
        if arg.starts_with('-') && arg.len() > 1 {
            let mut chars = arg[1..].chars().peekable();
            while let Some(c) = chars.next() {
                match c {
                    't' => strip_trailing_delim = true,
                    'd' | 'n' | 'O' | 's' | 'u' | 'C' | 'c' => {
                        let rest: String = chars.collect();
                        let value = if rest.is_empty() {
                            i += 1;
                            args.get(i).cloned().unwrap_or_default()
                        } else {
                            rest
                        };
                        match c {
                            'd' => {
                                // Bash uses NUL as the delimiter for `-d ''`.
                                delim = value.as_bytes().first().copied().unwrap_or(0);
                            }
                            'n' => match value.parse::<usize>() {
                                Ok(0) => max = None, // `-n 0` means unlimited.
                                Ok(n) => max = Some(n),
                                Err(_) => {
                                    eprintln!("{}: {}: invalid line count", prog, value);
                                    return 1;
                                }
                            },
                            'O' => match value.parse::<usize>() {
                                Ok(v) => origin = v,
                                Err(_) => {
                                    eprintln!("{}: {}: invalid array origin", prog, value);
                                    return 1;
                                }
                            },
                            's' => match value.parse::<usize>() {
                                Ok(v) => skip = v,
                                Err(_) => {
                                    eprintln!("{}: {}: invalid line count", prog, value);
                                    return 1;
                                }
                            },
                            'C' => callback = Some(value),
                            'c' => match value.parse::<usize>() {
                                Ok(v) if v > 0 => quantum = v,
                                _ => {
                                    eprintln!("{}: {}: invalid callback quantum", prog, value);
                                    return 1;
                                }
                            },
                            'u' => match value.parse::<i32>() {
                                Ok(v) if v >= 0 => input_fd = v,
                                _ => {
                                    eprintln!(
                                        "{}: {}: invalid file descriptor specification",
                                        prog, value
                                    );
                                    return 1;
                                }
                            },
                            _ => {}
                        }
                        break;
                    }
                    _ => {
                        eprintln!("{}: -{}: invalid option", prog, c);
                        eprintln!(
                            "{}: usage: {} [-d delim] [-n count] [-O origin] [-s count] [-t] [-u fd] [-C callback] [-c quantum] [array]",
                            prog, prog
                        );
                        return 2;
                    }
                }
            }
            i += 1;
            continue;
        }
        name = arg.to_string();
        break;
    }

    // Each call replaces the array from `origin` onward; elements before it
    // survive. With the default origin the whole array is cleared, even when
    // the input is empty.
    let target = resolve_mapfile_target(vars, &name);
    match vars.arrays.get_mut(&target) {
        Some(arr) => arr.truncate(origin),
        None => {
            vars.arrays.insert(target.clone(), Vec::new());
        }
    }

    let mut lines = Vec::new();
    // Duplicate the descriptor so closing the reader leaves the shell's fd open
    // (bash's `mapfile -u` does not consume the descriptor).
    let dup_fd = unsafe { libc::dup(input_fd) };
    if dup_fd < 0 {
        eprintln!(
            "{}: {}: invalid file descriptor: Bad file descriptor",
            prog, input_fd
        );
        return 1;
    }
    let mut reader = std::io::BufReader::new(unsafe {
        <std::fs::File as std::os::fd::FromRawFd>::from_raw_fd(dup_fd)
    });
    let mut skipped = 0usize;
    loop {
        let mut buf = Vec::new();
        let read = match std::io::BufRead::read_until(&mut reader, delim, &mut buf) {
            Ok(n) => n,
            Err(_) => break,
        };
        if read == 0 {
            break;
        }
        if skipped < skip {
            skipped += 1;
            continue;
        }
        let mut line = String::from_utf8_lossy(&buf).into_owned();
        // Bash drops NUL bytes when storing lines in shell variables, so
        // `-d ''` behaves like `-t` with respect to the delimiter.
        if strip_trailing_delim || delim == 0 {
            let delim_char = delim as char;
            if line.ends_with(delim_char) {
                line.pop();
            }
        }
        lines.push(line);
        if max.map(|m| lines.len() >= m).unwrap_or(false) {
            break;
        }
    }
    drop(reader);

    for (offset, line) in lines.into_iter().enumerate() {
        if let Some(ref cb) = callback {
            // Bash calls back with the index and text of the current line
            // before that line is appended to the array.
            if quantum > 0 && (offset + 1) % quantum == 0 {
                if let Some(func) = funcs.get(cb).cloned() {
                    let old_pos = vars.positional.clone();
                    vars.push_local();
                    vars.func_depth += 1;
                    vars.func_names.push(cb.clone());
                    vars.set_positional(vec![
                        (origin + offset).to_string(),
                        line.clone(),
                    ]);
                    let _ = execute_command(
                        &func, vars, aliases, funcs, jobs, shell_pgid, false, None,
                    );
                    vars.func_depth -= 1;
                    vars.func_names.pop();
                    vars.set_positional(old_pos);
                    vars.pop_local();
                }
            }
        }
        vars.set_array_elem(&target, origin + offset, &line);
    }
    0
}

const KNOWN_SHOPTS: &[(&str, bool)] = &[
    ("array_expand_once", false),
    ("assoc_expand_once", false),
    ("autocd", false),
    ("bash_source_fullpath", false),
    ("cdable_vars", false),
    ("cdspell", false),
    ("checkhash", false),
    ("checkjobs", false),
    ("checkwinsize", true),
    ("cmdhist", true),
    ("compat31", false),
    ("compat32", false),
    ("compat40", false),
    ("compat41", false),
    ("compat42", false),
    ("compat43", false),
    ("compat44", false),
    ("complete_fullquote", true),
    ("direxpand", false),
    ("dirspell", false),
    ("dotglob", false),
    ("execfail", false),
    ("expand_aliases", false),
    ("extdebug", false),
    ("extglob", false),
    ("extquote", true),
    ("failglob", false),
    ("force_fignore", true),
    ("globasciiranges", true),
    ("globskipdots", true),
    ("globstar", false),
    ("gnu_errfmt", false),
    ("histappend", false),
    ("histreedit", false),
    ("histverify", false),
    ("hostcomplete", true),
    ("huponexit", false),
    ("inherit_errexit", false),
    ("interactive_comments", true),
    ("lastpipe", false),
    ("lithist", false),
    ("localvar_inherit", false),
    ("localvar_unset", false),
    ("login_shell", false),
    ("mailwarn", false),
    ("no_empty_cmd_completion", false),
    ("nocaseglob", false),
    ("nocasematch", false),
    ("noexpand_translation", false),
    ("nullglob", false),
    ("patsub_replacement", true),
    ("progcomp", true),
    ("progcomp_alias", false),
    ("promptvars", true),
    ("restricted_shell", false),
    ("shift_verbose", false),
    ("sourcepath", true),
    ("varredir_close", false),
    ("xpg_echo", false),
];

pub(crate) fn shopt_default(name: &str) -> Option<bool> {
    KNOWN_SHOPTS.iter().find(|(n, _)| *n == name).map(|(_, v)| *v)
}

fn is_known_shopt(name: &str) -> bool {
    shopt_default(name).is_some()
}

fn builtin_shopt(args: &[String], vars: &mut ShellVars) -> i32 {
    let mut set: Option<bool> = None;
    let mut query = false;
    let mut print = false;
    let mut names: Vec<String> = Vec::new();
    let mut i = 1usize;

    while i < args.len() {
        match args[i].as_str() {
            "-s" => set = Some(true),
            "-u" => set = Some(false),
            "-q" => query = true,
            "-p" => print = true,
            "-o" => {}
            "--" => {
                names.extend(args[i + 1..].iter().cloned());
                break;
            }
            arg if arg.starts_with('-') && arg.len() > 1 => {
                eprintln!("shopt: invalid option: {}", arg);
                return 2;
            }
            arg => names.push(arg.to_string()),
        }
        i += 1;
    }

    if names.is_empty() {
        for (name, _) in KNOWN_SHOPTS {
            let enabled = vars.shopt(name);
            if print {
                println!("shopt -{} {}", if enabled { "s" } else { "u" }, name);
            } else {
                println!("{}\t{}", name, if enabled { "on" } else { "off" });
            }
        }
        return 0;
    }

    let mut rc = 0;
    for name in names {
        if let Some(value) = set {
            if !is_known_shopt(&name) {
                eprintln!("shopt: {}: invalid shell option name", name);
                rc = 1;
                continue;
            }
            vars.set_shopt(&name, value);
            continue;
        }
        if !is_known_shopt(&name) {
            if query {
                rc = 1;
                continue;
            }
            eprintln!("shopt: {}: invalid shell option name", name);
            rc = 1;
            continue;
        }
        let enabled = vars.shopt(&name);
        if print {
            println!("shopt -{} {}", if enabled { "s" } else { "u" }, name);
            if !enabled {
                rc = 1;
            }
        } else if query {
            if !enabled {
                rc = 1;
            }
        } else {
            println!("{}\t{}", name, if enabled { "on" } else { "off" });
        }
    }
    rc
}

fn builtin_time(
    args: &[String],
    vars: &mut ShellVars,
    aliases: &mut HashMap<String, String>,
    funcs: &mut HashMap<String, AstCommand>,
    jobs: &mut JobTable,
    shell_pgid: i32,
) -> i32 {
    let (start, cpu_start) = crate::sfsh::exec::time_start();
    let code = if args.len() > 1 {
        let command = args[1..].join(" ");
        execute_script(&command, vars, aliases, funcs, jobs, shell_pgid)
    } else {
        0
    };
    crate::sfsh::exec::print_time_report(start, cpu_start);
    code
}

/// Start a coprocess with two pipes and publish its descriptor numbers to the
/// shell. `NAME[0]` is the reader side (coprocess stdout), `NAME[1]` is the
/// writer side (coprocess stdin), and `NAME_PID` holds the child's pid.
/// An unnamed coprocess uses `COPROC`/`COPROC_PID`.
pub fn start_coproc(name: Option<&str>, command: &str, vars: &mut ShellVars) -> i32 {
    // pipe fds are [read, write]. The child reads from `to_child` and writes
    // to `from_child`; the parent keeps the opposite ends in the arrays.
    let mut to_child = [0i32; 2];
    let mut from_child = [0i32; 2];
    if unsafe { libc::pipe(to_child.as_mut_ptr()) } != 0 {
        eprintln!("sfsh: coproc: pipe: {}", std::io::Error::last_os_error());
        return 1;
    }
    if unsafe { libc::pipe(from_child.as_mut_ptr()) } != 0 {
        eprintln!("sfsh: coproc: pipe: {}", std::io::Error::last_os_error());
        unsafe {
            libc::close(to_child[0]);
            libc::close(to_child[1]);
        }
        return 1;
    }

    // Parent-only ends must not leak into the spawned shell: otherwise the
    // coprocess would never see EOF on its stdin, or the parent would never
    // see EOF when reading its stdout.
    unsafe {
        libc::fcntl(to_child[1], libc::F_SETFD, libc::FD_CLOEXEC);
        libc::fcntl(from_child[0], libc::F_SETFD, libc::FD_CLOEXEC);
    }

    let child_stdin = unsafe {
        <std::process::Stdio as std::os::fd::FromRawFd>::from_raw_fd(to_child[0])
    };
    let child_stdout = unsafe {
        <std::process::Stdio as std::os::fd::FromRawFd>::from_raw_fd(from_child[1])
    };

    let exe = match std::env::current_exe() {
        Ok(exe) => exe,
        Err(e) => {
            eprintln!("sfsh: coproc: {}", e);
            unsafe {
                libc::close(to_child[1]);
                libc::close(from_child[0]);
            }
            return 1;
        }
    };

    let child = std::process::Command::new(exe)
        .arg("-c")
        .arg(command)
        .stdin(child_stdin)
        .stdout(child_stdout)
        .spawn();

    let child = match child {
        Ok(child) => child,
        Err(e) => {
            eprintln!("sfsh: coproc: {}", e);
            unsafe {
                libc::close(to_child[1]);
                libc::close(from_child[0]);
            }
            return 1;
        }
    };

    let base = name.unwrap_or("COPROC");
    vars.set(&format!("{}_PID", base), &child.id().to_string(), false);
    vars.set_array(
        base,
        vec![from_child[0].to_string(), to_child[1].to_string()],
    );
    0
}
pub fn builtin_coproc(args: &[String], vars: &mut ShellVars) -> i32 {
    let mut parts: Vec<String> = args[1..].to_vec();
    if parts.first().map(|s| s.as_str()) == Some("{") {
        parts.remove(0);
    }
    if parts.last().map(|s| s.as_str()) == Some("}") {
        parts.pop();
    }
    parts.retain(|s| s != "{");

    let name = if parts.len() > 1 && !parts[0].contains('=') {
        Some(parts.remove(0))
    } else {
        None
    };
    let command = parts.join(" ");
    start_coproc(name.as_deref(), &command, vars)
}

fn builtin_local(args: &[String], vars: &mut ShellVars) -> i32 {
    if vars.func_depth == 0 {
        eprintln!("sfsh: local: can only be used in a function");
        return 1;
    }
    let mut i = 1usize;
    let mut attrs = String::new();
    let mut remove_attrs = String::new();
    let mut print = false;
    while i < args.len() {
        let arg = &args[i];
        if arg == "--" {
            i += 1;
            break;
        }
        if let Some(flags) = arg.strip_prefix('-') {
            for c in flags.chars() {
                if c == 'p' {
                    print = true;
                } else if matches!(
                    c,
                    'a' | 'A' | 'f' | 'g' | 'i' | 'I' | 'l' | 'n' | 'r' | 't' | 'u' | 'x'
                ) {
                    if !attrs.contains(c) {
                        attrs.push(c);
                    }
                } else {
                    eprintln!("local: -{}: invalid option", c);
                    eprintln!("local: usage: local [option] name[=value] ...");
                    return 2;
                }
            }
            i += 1;
            continue;
        }
        if let Some(flags) = arg.strip_prefix('+') {
            for c in flags.chars() {
                if !remove_attrs.contains(c) {
                    remove_attrs.push(c);
                }
            }
            i += 1;
            continue;
        }
        break;
    }

    if print {
        let frame = vars.local_stack.last().cloned().unwrap_or_default();
        let names: Vec<String> = if i < args.len() {
            args[i..].to_vec()
        } else {
            let mut keys: Vec<String> = frame.keys().cloned().collect();
            keys.sort();
            keys
        };
        for name in names {
            let declared = frame.contains_key(&name)
                || vars
                    .local_unset
                    .last()
                    .is_some_and(|names| names.contains(&name));
            if !declared {
                eprintln!("local: {}: not found", name);
                return 1;
            }
            println!("{}", declare_repr(&name, vars));
        }
        return 0;
    }

    for arg in &args[i..] {
        let has_assignment = arg.contains('=');
        let (name, mut value) = match arg.split_once('=') {
            Some((k, v)) => (k.to_string(), v.to_string()),
            None => (arg.clone(), String::new()),
        };

        for c in remove_attrs.chars() {
            vars.local_remove_attr(&name, c);
        }
        let local_readonly = vars.local_attrs.last().is_some_and(|frame| {
            frame
                .get(&name)
                .is_some_and(|attrs| attrs.contains('r'))
        });
        if local_readonly && (has_assignment || !vars.local_has(&name)) {
            eprintln!("local: {}: readonly variable", name);
            return 1;
        }
        for c in attrs.chars() {
            vars.local_add_attr(&name, c);
        }

        if attrs.contains('n') {
            vars.local_set(&name, &value);
            vars.namerefs.insert(name, value);
            continue;
        }
        if (attrs.contains('a') || attrs.contains('A'))
            && value.starts_with('(')
            && value.ends_with(')')
        {
            let inner = &value[1..value.len() - 1];
            let elems: Vec<String> = inner.split_whitespace().map(str::to_string).collect();
            vars.local_set(&name, "");
            if attrs.contains('A') {
                let map = vars.assoc.entry(name.clone()).or_default();
                for elem in elems {
                    if let Some(rest) = elem.strip_prefix('[') {
                        if let Some((key, val)) = rest.split_once("]=") {
                            map.insert(key.to_string(), val.trim_matches('"').to_string());
                        }
                    }
                }
            } else {
                vars.set_array(&name, elems);
            }
            continue;
        }

        if attrs.contains('i') {
            value = crate::sfsh::expand::eval_arith(&value, vars);
        } else if attrs.contains('u') {
            value = value.to_uppercase();
        } else if attrs.contains('l') {
            value = value.to_lowercase();
        }

        if has_assignment {
            vars.local_set(&name, &value);
        } else if !vars.local_has(&name) {
            // `local x` declares an unset local rather than an empty one;
            // an outer value must stay hidden until the frame is popped.
            vars.declare_local_unset(&name);
        }
    }
    0
}

fn builtin_test(args: &[String], vars: &ShellVars) -> i32 {
    let (label, test_args): (&str, Vec<String>) =
        if args.first().map(|s| s == "[").unwrap_or(false) {
            if args.last().map(|s| s == "]").unwrap_or(false) {
                ("[", args[1..args.len() - 1].to_vec())
            } else {
                eprintln!("[: missing ]");
                return 2;
            }
        } else {
            ("test", args[1..].to_vec())
        };
    if test_args.is_empty() {
        return 1;
    }
    test_expr(vars, &test_args, label)
}

/// Test whether a variable or an addressed array element is set. Shared by
/// `[ -v name ]` and `[[ -v name ]]` so both follow the same subscript rules.
pub(crate) fn test_var_is_set(vars: &ShellVars, name: &str) -> bool {
    if let Some((base, idx)) = name
        .find('[')
        .and_then(|start| name.ends_with(']').then(|| (&name[..start], &name[start + 1..name.len() - 1])))
    {
        if let Some(map) = vars.get_assoc(base) {
            // Bash does not treat `name[@]` as an element test for associative
            // arrays; only an explicit key is addressed.
            return idx != "@" && idx != "*" && map.contains_key(idx);
        }
        if idx == "@" || idx == "*" {
            return !vars.array_values(base).is_empty();
        }
        let n = {
            let mut copy = vars.clone();
            crate::sfsh::expand::eval_arith(idx, &mut copy)
                .parse::<usize>()
                .unwrap_or(usize::MAX)
        };
        return vars.get_array_elem(base, n).is_some();
    }
    if vars.get(name).is_some() {
        return true;
    }
    // A bare indexed-array name addresses element zero in bash.
    vars.get_array_elem(name, 0).is_some()
}

fn is_test_unary_op(s: &str) -> bool {
    matches!(
        s,
        "-a" | "-b" | "-c" | "-d" | "-e" | "-f" | "-g" | "-h" | "-k" | "-L" | "-N" | "-n"
            | "-O" | "-o" | "-p" | "-r" | "-R" | "-S" | "-s" | "-t" | "-u" | "-v" | "-w" | "-x"
            | "-z" | "-G"
    )
}

fn is_test_binary_op(s: &str) -> bool {
    matches!(
        s,
        "=" | "==" | "!=" | "<" | ">" | "-eq" | "-ne" | "-gt" | "-ge" | "-lt" | "-le" | "-nt"
            | "-ot" | "-ef"
    )
}

/// Index just past one `test` primary, so `!` can negate only its operand.
fn test_primary_end(args: &[String]) -> usize {
    if args.is_empty() {
        return 0;
    }
    if args[0] == "(" {
        let mut depth = 0i32;
        for (i, arg) in args.iter().enumerate() {
            if arg == "(" {
                depth += 1;
            } else if arg == ")" {
                depth -= 1;
                if depth == 0 {
                    return i + 1;
                }
            }
        }
        return args.len();
    }
    if args.len() >= 2 {
        if is_test_binary_op(&args[1]) {
            return 3;
        }
        if is_test_unary_op(&args[0]) {
            return 2;
        }
    }
    1
}

fn test_find_infix(args: &[String], op: &str) -> Option<usize> {
    let mut depth = 0i32;
    for (i, arg) in args.iter().enumerate() {
        match arg.as_str() {
            "(" => depth += 1,
            ")" => {
                if depth > 0 {
                    depth -= 1;
                }
            }
            // A leading -a/-o is a unary operator, not an infix conjunction.
            s if depth == 0 && s == op => {
                if i == 0 && args.len() > 1 && (op == "-a" || op == "-o") {
                    continue;
                }
                return Some(i);
            }
            _ => {}
        }
    }
    None
}

fn test_error(label: &str, detail: &str) -> i32 {
    eprintln!("{}: {}", label, detail);
    2
}

fn test_status(ok: bool) -> i32 {
    if ok { 0 } else { 1 }
}

fn test_combine(vars: &ShellVars, lhs: i32, tail: &[String], label: &str) -> i32 {
    if tail.len() < 2 {
        return test_error(label, "argument expected");
    }
    let rhs = test_expr(vars, &tail[1..], label);
    if lhs == 2 || rhs == 2 {
        return 2;
    }
    match tail[0].as_str() {
        "-a" => test_status(lhs == 0 && rhs == 0),
        "-o" => test_status(lhs == 0 || rhs == 0),
        _ => 1,
    }
}

/// `[` numeric operands are decimal integers; invalid ones are diagnosed with
/// the invoked command name and produce status 2.
fn test_numeric_compare(label: &str, op: &str, x: &str, y: &str) -> i32 {
    let lhs = match x.parse::<i64>() {
        Ok(v) => v,
        Err(_) => return test_error(label, &format!("{}: integer expected", x)),
    };
    let rhs = match y.parse::<i64>() {
        Ok(v) => v,
        Err(_) => return test_error(label, &format!("{}: integer expected", y)),
    };
    let ok = match op {
        "-eq" => lhs == rhs,
        "-ne" => lhs != rhs,
        "-gt" => lhs > rhs,
        "-ge" => lhs >= rhs,
        "-lt" => lhs < rhs,
        "-le" => lhs <= rhs,
        _ => false,
    };
    if ok { 0 } else { 1 }
}

fn test_expr(vars: &ShellVars, args: &[String], label: &str) -> i32 {
    if args.is_empty() {
        return 1;
    }

    // Bash binds `!` to the following primary, not to the whole -a/-o chain.
    if args[0] == "!" {
        if args.len() == 1 {
            return 0;
        }
        let end = test_primary_end(&args[1..]) + 1;
        let r = test_expr(vars, &args[1..end], label);
        let r = match r {
            0 => 1,
            1 => 0,
            other => other,
        };
        if end < args.len() {
            return test_combine(vars, r, &args[end..], label);
        }
        return r;
    }

    // -o binds more loosely than -a.
    if let Some(i) = test_find_infix(args, "-o") {
        if i == 0 || i + 1 >= args.len() {
            return test_error(label, "argument expected");
        }
        let lhs = test_expr(vars, &args[..i], label);
        let rhs = test_expr(vars, &args[i + 1..], label);
        if lhs == 2 || rhs == 2 {
            return 2;
        }
        return if lhs == 0 || rhs == 0 { 0 } else { 1 };
    }
    if let Some(i) = test_find_infix(args, "-a") {
        if i == 0 || i + 1 >= args.len() {
            return test_error(label, "argument expected");
        }
        let lhs = test_expr(vars, &args[..i], label);
        let rhs = test_expr(vars, &args[i + 1..], label);
        if lhs == 2 || rhs == 2 {
            return 2;
        }
        return if lhs == 0 && rhs == 0 { 0 } else { 1 };
    }

    if args[0] == "(" {
        let mut depth = 0i32;
        let mut close = None;
        for (i, arg) in args.iter().enumerate() {
            if arg == "(" {
                depth += 1;
            } else if arg == ")" {
                depth -= 1;
                if depth == 0 {
                    close = Some(i);
                    break;
                }
            }
        }
        let Some(close) = close else {
            return test_error(label, "`)' expected, found ]");
        };
        let inner = test_expr(vars, &args[1..close], label);
        if close + 1 < args.len() {
            return test_combine(vars, inner, &args[close + 1..], label);
        }
        return inner;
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
            "-v" => return if test_var_is_set(vars, a) { 0 } else { 1 },
            "-R" => {
                return if vars.namerefs.contains_key(a) { 0 } else { 1 }
            }
            "-o" => {
                return match set_option_char(a) {
                    Some('n') => test_status(vars.noexec),
                    Some(c) => test_status(vars.opts.get(&c).copied().unwrap_or(false)),
                    None => 1,
                }
            }
            "-a" | "-e" => {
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

        let (x, op, y) = (&args[0], &args[1], &args[2]);

        match op.as_str() {
            "=" | "==" => return if x == y { 0 } else { 1 },
            "!=" => return if x != y { 0 } else { 1 },
            "<" => return if x < y { 0 } else { 1 },
            ">" => return if x > y { 0 } else { 1 },
            "-nt" => return if file_newer(x, y) { 0 } else { 1 },
            "-ot" => return if file_newer(y, x) { 0 } else { 1 },
            "-ef" => return if same_file(x, y) { 0 } else { 1 },
            "-eq" | "-ne" | "-gt" | "-ge" | "-lt" | "-le" => {
                return test_numeric_compare(label, op, x, y)
            }
            _ => {}
        }
    }

    1
}

/// Reserved words that bash's `type`/`command` report as a separate "keyword"
/// command class, ahead of aliases, functions, builtins and PATH files.
fn is_shell_keyword(name: &str) -> bool {
    matches!(
        name,
        "if" | "then"
            | "elif"
            | "else"
            | "fi"
            | "for"
            | "while"
            | "until"
            | "do"
            | "done"
            | "case"
            | "esac"
            | "function"
            | "select"
            | "time"
            | "coproc"
            | "!"
            | "[["
            | "]]"
            | "{"
            | "}"
    )
}

fn builtin_type(
    args: &[String],
    vars: &ShellVars,
    aliases: &HashMap<String, String>,
    funcs: &HashMap<String, AstCommand>,
) -> i32 {
    let mut rc = 0;
    let all = args[1..].iter().any(|a| a == "-a");
    let terse = args[1..].iter().any(|a| a == "-t");
    // `-P` forces a PATH search, ignoring every other command class. `-p`
    // still resolves the class (so a builtin is a successful lookup) but prints
    // only a disk-file path. Both suppress the "not found" diagnostic.
    let path_only = args[1..].iter().any(|a| a == "-P");
    let path_print = args[1..].iter().any(|a| a == "-p");
    let quiet_lookup = path_only || path_print;
    let show_aliases = vars.shopt("expand_aliases") && !path_only;

    for arg in args[1..]
        .iter()
        .filter(|a| !matches!(a.as_str(), "-a" | "-t" | "-P" | "-p") && !a.starts_with('-'))
    {
        let mut found = false;
        if !path_only && is_shell_keyword(arg) {
            if !path_print {
                if terse {
                    println!("keyword");
                } else {
                    println!("{} is a shell keyword", arg);
                }
            }
            // A reserved word cannot also be executed as an alias, function,
            // builtin or file, even under `-a`.
            continue;
        }
        let alias = if !show_aliases { None } else { aliases.get(arg) };
        if let Some(alias) = alias {
            if !path_print {
                if terse {
                    println!("alias");
                } else {
                    println!("{} is an alias for {}", arg, alias);
                }
            }
            found = true;
            if !all {
                continue;
            }
        }
        let func = if path_only { None } else { funcs.get(arg) };
        if let Some(body) = func {
            if !path_print {
                if terse {
                    println!("function");
                } else {
                    println!("{} is a function", arg);
                    println!("{}", format_function(arg, body));
                }
            }
            found = true;
            if !all {
                continue;
            }
        }
        if !path_only && is_shell_builtin(arg) && is_builtin_enabled(arg) {
            if !path_print {
                if terse {
                    println!("builtin");
                } else {
                    println!("{} is a shell builtin", arg);
                }
            }
            found = true;
            if !all {
                continue;
            }
        }
        if let Some(path) = hashed_command(arg).or_else(|| which(arg).ok()) {
            if terse && !quiet_lookup {
                println!("file");
            } else if quiet_lookup {
                // `-p` reports success without a path when another class
                // matched; `-P` always prints the PATH file.
                if !found {
                    println!("{}", path);
                }
            } else if hashed_command(arg).is_some() {
                println!("{} is hashed ({})", arg, path);
            } else {
                println!("{} is {}", arg, path);
            }
            found = true;
        }
        if !found {
            if !terse && !quiet_lookup {
                eprintln!("type: {}: not found", arg);
            }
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
            | "bind"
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
            | "enable"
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
            | "mapfile"
            | "readarray"
            | "time"
            | "coproc"
            | "caller"
            | "ulimit"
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
        // Bash's symbolic umask omits denied permissions entirely.
        let perm_str = |val: u32| -> String {
            let mut s = String::new();
            if val & 4 != 0 {
                s.push('r');
            }
            if val & 2 != 0 {
                s.push('w');
            }
            if val & 1 != 0 {
                s.push('x');
            }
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

/// Signal names in `trap -p` output are printed with the SIG prefix, while
/// pseudo-signals such as ERR keep their plain names.
fn trap_display_name(key: &str) -> String {
    match key {
        "EXIT" | "ERR" | "DEBUG" | "RETURN" | "0" => key.to_string(),
        _ => parse_signal_spec(key)
            .and_then(signal_name)
            .map(|name| format!("SIG{}", name))
            .unwrap_or_else(|| key.to_string()),
    }
}

fn builtin_trap(args: &[String], vars: &ShellVars) -> i32 {
    if args.get(1).map(|s| s.as_str()) == Some("-p") {
        let t = traps().lock().unwrap();
        if args.len() == 2 {
            let mut keys: Vec<&String> = t.keys().collect();
            keys.sort();
            for sig in keys {
                println!(
                    "trap -- '{}' {}",
                    t.get(sig).unwrap(),
                    trap_display_name(sig)
                );
            }
        } else {
            for sig in &args[2..] {
                if let Some(cmd) = t.get(sig) {
                    println!("trap -- '{}' {}", cmd, trap_display_name(sig));
                }
            }
        }
        return 0;
    }
    if args.len() == 1 {
        let t = traps().lock().unwrap();
        let mut keys: Vec<&String> = t.keys().collect();
        keys.sort();
        for sig in keys {
            println!(
                "trap -- '{}' {}",
                t.get(sig).unwrap(),
                trap_display_name(sig)
            );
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
        return_trap_funcs().lock().unwrap().clear();
        return 0;
    }

    let sig = args.last().unwrap().clone();
    let removing = args[1] == "-";

    if sig == "EXIT" || sig == "0" || sig == "ERR" || sig == "DEBUG" || sig == "RETURN" {
        if removing {
            traps().lock().unwrap().remove(&sig);
            if sig == "RETURN" {
                return_trap_funcs().lock().unwrap().clear();
            }
        } else {
            let is_return = sig == "RETURN";
            traps()
                .lock()
                .unwrap()
                .insert(sig, args[1..args.len() - 1].join(" "));
            if is_return {
                // Remember the active call frames so returns from those
                // functions run the trap even without functrace.
                let mut frames = return_trap_funcs().lock().unwrap();
                frames.clear();
                for name in vars.func_names.iter().take(vars.func_depth) {
                    frames.insert(name.clone());
                }
            }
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

/// Wait for one child and report both its exit status and its pid, for
/// `wait -n` and `wait -p`.
fn wait_one_child(specs: &[String], jobs: &mut JobTable) -> (i32, Option<Pid>) {
    if is_job_table_owner() {
        jobs.poll();
    }

    if !specs.is_empty() {
        for spec in specs {
            if let Some(id) = spec.strip_prefix('%').and_then(|s| s.parse::<usize>().ok()) {
                let (done, pgid, pids) = match jobs.jobs.get(&id) {
                    Some(job) => (job.done, job.pgid, job.pids.clone()),
                    None => continue,
                };
                if done {
                    let status = jobs.jobs.get(&id).map(|job| job.status).unwrap_or(0);
                    jobs.jobs.remove(&id);
                    return (status, pids.first().copied());
                }
                loop {
                    match waitpid(pgid, None) {
                        Ok(status @ WaitStatus::Exited(..))
                        | Ok(status @ WaitStatus::Signaled(..)) => {
                            let code = status_from_wait(status);
                            let pid = pids.first().copied();
                            jobs.mark_done(id, code);
                            return (code, pid);
                        }
                        Err(nix::errno::Errno::EINTR) => continue,
                        Err(_) => break,
                        Ok(_) => continue,
                    }
                }
                continue;
            }

            if let Ok(raw) = spec.parse::<i32>() {
                if raw <= 0 {
                    continue;
                }
                let target = Pid::from_raw(raw);
                let done_job = jobs
                    .jobs
                    .iter()
                    .find(|(_, job)| job.done && job.pids.contains(&target))
                    .map(|(id, job)| (*id, job.status));
                if let Some((id, status)) = done_job {
                    jobs.jobs.remove(&id);
                    return (status, Some(target));
                }
                loop {
                    match waitpid(target, None) {
                        Ok(status @ WaitStatus::Exited(..))
                        | Ok(status @ WaitStatus::Signaled(..)) => {
                            let code = status_from_wait(status);
                            if let Some((id, _)) = jobs
                                .jobs
                                .iter()
                                .find(|(_, job)| job.pids.contains(&target))
                                .map(|(id, _)| (*id, ()))
                            {
                                jobs.jobs.remove(&id);
                            }
                            return (code, Some(target));
                        }
                        Err(nix::errno::Errno::EINTR) => continue,
                        Err(_) => break,
                        Ok(_) => continue,
                    }
                }
            }
        }
        return (127, None);
    }

    let mut done: Vec<(usize, Pid, i32)> = jobs
        .jobs
        .iter()
        .filter(|(_, job)| job.done)
        .map(|(id, job)| {
            (
                *id,
                job.pids.first().copied().unwrap_or(job.pgid),
                job.status,
            )
        })
        .collect();
    done.sort_by_key(|(id, _, _)| *id);
    if let Some((id, pid, status)) = done.into_iter().next() {
        jobs.jobs.remove(&id);
        return (status, Some(pid));
    }

    loop {
        match waitpid(None, None) {
            Ok(status @ WaitStatus::Exited(pid, _))
            | Ok(status @ WaitStatus::Signaled(pid, _, _)) => {
                let code = status_from_wait(status);
                if let Some((id, _)) = jobs
                    .jobs
                    .iter()
                    .find(|(_, job)| job.pids.contains(&pid))
                    .map(|(id, _)| (*id, ()))
                {
                    jobs.jobs.remove(&id);
                }
                return (code, Some(pid));
            }
            Err(nix::errno::Errno::EINTR) => continue,
            Err(_) => return (127, None),
            Ok(_) => continue,
        }
    }
}

fn builtin_wait(args: &[String], vars: &mut ShellVars, jobs: &mut JobTable) -> i32 {
    let mut next = false;
    let mut pid_var: Option<String> = None;
    let mut specs: Vec<String> = Vec::new();
    let mut i = 1usize;

    while i < args.len() {
        match args[i].as_str() {
            "-n" => next = true,
            "-f" | "-q" => {}
            "-p" => {
                i += 1;
                pid_var = args.get(i).cloned();
            }
            "--" => {
                specs.extend(args[i + 1..].iter().cloned());
                break;
            }
            arg if arg.starts_with("-p") && arg.len() > 2 => {
                pid_var = Some(arg[2..].to_string());
            }
            arg if arg == "-1" || !arg.starts_with('-') => specs.push(arg.to_string()),
            arg => {
                eprintln!("wait: invalid option: {}", arg);
                return 2;
            }
        }
        i += 1;
    }

    if next || pid_var.is_some() {
        let (status, pid) = wait_one_child(&specs, jobs);
        if let (Some(var), Some(p)) = (pid_var.as_ref(), pid) {
            vars.set(var, &p.as_raw().to_string(), false);
        }
        return status;
    }

    if specs.is_empty() {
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

    let spec = &specs[0];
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
        Ok(-1) => return builtin_wait(&[args[0].clone()], vars, jobs),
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

fn builtin_jobs(args: &[String], jobs: &mut JobTable) -> i32 {
    let mut pids_only = false;
    let mut long = false;
    for arg in &args[1..] {
        match arg.as_str() {
            "-p" => pids_only = true,
            "-l" => long = true,
            "-n" | "-r" => {}
            "--" => break,
            _ => {}
        }
    }

    // A pipeline/subshell inherits a copy of the job table but is not the
    // parent of those children; polling there would wrongly mark them done.
    if is_job_table_owner() {
        jobs.poll();
        jobs.reap();
    }

    let mut ids: Vec<usize> = jobs.jobs.keys().copied().collect();
    ids.sort();
    let current = ids.last().copied().unwrap_or(0);

    for id in ids {
        if let Some(job) = jobs.jobs.get(&id) {
            if pids_only {
                // Bash prints one pid (the process group leader) per job.
                if let Some(pid) = job.pids.first() {
                    println!("{}", pid.as_raw());
                }
                continue;
            }
            let status = if job.stopped {
                "Stopped"
            } else if job.done {
                "Done"
            } else {
                "Running"
            };
            let marker = if id == current { '+' } else { '-' };
            if long {
                println!(
                    "[{}]{} {} {:<27}{} &",
                    id,
                    marker,
                    job.pgid.as_raw(),
                    status,
                    job.cmd
                );
            } else {
                // Bash pads the state column so the command starts at a fixed
                // column (27 characters after the `[n]+` marker).
                println!("[{}]{}  {:<27}{} &", id, marker, status, job.cmd);
            }
        }
    }

    0
}

/// Minimal non-interactive `bind`: reporting is supported, but no line editing
/// or keymap mutation is performed.
fn builtin_bind(args: &[String]) -> i32 {
    let mut query: Option<String> = None;
    let mut print = false;
    let mut i = 1usize;

    while i < args.len() {
        match args[i].as_str() {
            "-q" => {
                i += 1;
                query = args.get(i).cloned();
            }
            "-p" | "-P" => print = true,
            "-m" | "-v" | "-x" => {
                i += 1;
            }
            "--" => break,
            arg if arg.starts_with('-') => {}
            arg => query = Some(arg.to_string()),
        }
        i += 1;
    }

    if print {
        // Bash starts its non-interactive listing with a blank line.
        println!();
        println!("\"\\C-g\": abort");
        println!("\"\\C-x\\C-g\": abort");
        println!("\"\\e\\C-g\": abort");
        println!("\"\\C-j\": accept-line");
        println!("\"\\C-m\": accept-line");
        return 0;
    }

    match query.as_deref() {
        Some("abort") => {
            println!("abort can be invoked via \"\\C-g\", \"\\C-x\\C-g\", \"\\e\\C-g\".");
            0
        }
        Some("accept-line") => {
            println!("accept-line can be invoked via \"\\C-j\", \"\\C-m\".");
            0
        }
        Some(name) => {
            println!("{} is not bound to any keys", name);
            0
        }
        None => 0,
    }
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

/// `compgen`: generate completion matches. Word lists (`-W`) are filtered by
/// the optional prefix; the other generators are best-effort.
fn builtin_compgen(
    args: &[String],
    vars: &ShellVars,
    aliases: &HashMap<String, String>,
    funcs: &HashMap<String, AstCommand>,
) -> i32 {
    let mut i = 1usize;
    let mut wordlist: Option<String> = None;
    let mut sources: Vec<char> = Vec::new();

    while i < args.len() {
        let arg = args[i].as_str();
        match arg {
            "--" => {
                i += 1;
                break;
            }
            "-W" => {
                wordlist = args.get(i + 1).cloned();
                i += 2;
            }
            "-a" | "-b" | "-c" | "-v" | "-f" => {
                sources.push(arg.as_bytes()[1] as char);
                i += 1;
            }
            _ if arg.starts_with('-') && arg.len() > 1 => {
                // Other bash generation options are accepted silently.
                i += 1;
            }
            _ => break,
        }
    }

    let prefix = args.get(i).cloned().unwrap_or_default();
    let mut candidates: Vec<String> = Vec::new();

    if let Some(words) = wordlist {
        candidates.extend(words.split_whitespace().map(|s| s.to_string()));
    }
    for source in sources {
        match source {
            'a' => candidates.extend(aliases.keys().cloned()),
            'v' => candidates.extend(vars.vars.keys().cloned()),
            'c' => {
                candidates.extend(funcs.keys().cloned());
                if let Ok(path) = env::var("PATH") {
                    for dir in env::split_paths(&path) {
                        if let Ok(entries) = fs::read_dir(dir) {
                            for entry in entries.flatten() {
                                if let Ok(meta) = entry.metadata() {
                                    if meta.is_file()
                                        && meta.permissions().mode() & 0o111 != 0
                                    {
                                        candidates.push(entry.file_name().to_string_lossy().into());
                                    }
                                }
                            }
                        }
                    }
                }
            }
            'f' => {
                if let Ok(entries) = fs::read_dir(".") {
                    for entry in entries.flatten() {
                        candidates.push(entry.file_name().to_string_lossy().into());
                    }
                }
            }
            // `-b` (readline bindings) has no equivalent here.
            _ => {}
        }
    }

    candidates.sort();
    candidates.dedup();
    for candidate in candidates {
        if candidate.starts_with(&prefix) {
            println!("{}", candidate);
        }
    }
    0
}

/// `complete`: registration is remembered by name only; bash-style query and
/// removal are supported.
fn builtin_complete(args: &[String]) -> i32 {
    let mut i = 1usize;
    let mut list = false;
    let mut remove = false;
    let mut names: Vec<String> = Vec::new();

    while i < args.len() {
        let arg = args[i].as_str();
        match arg {
            "-p" => list = true,
            "-r" => remove = true,
            "--" => {
                i += 1;
                while i < args.len() {
                    names.push(args[i].clone());
                    i += 1;
                }
                break;
            }
            _ if arg.starts_with('-') && arg.len() > 1 => {}
            _ => names.push(arg.to_string()),
        }
        i += 1;
    }

    let mut set = completions().lock().unwrap();
    if list {
        if names.is_empty() {
            let mut known: Vec<String> = set.iter().cloned().collect();
            known.sort();
            for name in known {
                println!("complete {}", name);
            }
            return 0;
        }
        return if names.iter().all(|n| set.contains(n)) { 0 } else { 1 };
    }

    for name in names {
        if remove {
            set.remove(&name);
        } else {
            set.insert(name);
        }
    }
    0
}

/// Short descriptions for the builtins users most often ask about. The first
/// line matches bash's `help <name>` output.
fn builtin_help(args: &[String]) -> i32 {
    let entries: &[(&str, &str)] = &[
        ("alias", "alias: alias [-p] [name[=value] ...]\n    Define or display aliases."),
        ("bg", "bg: bg [job_spec ...]\n    Move jobs to the background."),
        ("break", "break: break [n]\n    Exit from within a FOR, WHILE, or UNTIL loop."),
        ("builtin", "builtin: builtin [shell-builtin [arg ...]]\n    Execute shell builtins."),
        ("caller", "caller: caller [EXPR]\n    Return the context of the current subroutine call."),
        ("cd", "cd: cd [-L|[-P [-e]]] [-@] [dir]\n    Change the shell working directory."),
        ("command", "command: command [-pVv] command [arg ...]\n    Execute a command, suppressing shell function lookup."),
        ("compgen", "compgen: compgen [-abcdefgjksuv] [-o option] [-W wordlist] [word]\n    Display possible completions."),
        ("complete", "complete: complete [-abcdefgjksuv] [-pr] [-DEI] [-o option] [-A action] [-G globpat] [-W wordlist] [-F function] [-C command] [-X filterpat] [-P prefix] [-S suffix] [name ...]\n    Specify how arguments are completed."),
        ("continue", "continue: continue [n]\n    Resume the next iteration of a loop."),
        ("declare", "declare: declare [-aAfFgiIlnrtux] [name[=value] ...] or declare -p [-aAfFilnrtux] [name ...]\n    Set variable values and attributes."),
        ("dirs", "dirs: dirs [-clpv] [+N] [-N]\n    Display the directory stack."),
        ("echo", "echo: echo [-neE] [arg ...]\n    Write arguments to the standard output."),
        ("eval", "eval: eval [arg ...]\n    Execute arguments as a shell command."),
        ("exec", "exec: exec [-cl] [-a name] [command [arguments ...]]\n    Replace the shell with the given command."),
        ("exit", "exit: exit [n]\n    Exit the shell."),
        ("export", "export: export [-fn] [-p] [name[=value] ...]\n    Mark each name to be passed to child processes."),
        ("false", "false: false\n    Return an unsuccessful result."),
        ("fg", "fg: fg [job_spec]\n    Move job to the foreground."),
        ("getopts", "getopts: getopts optstring name [arg ...]\n    Parse option arguments."),
        ("hash", "hash: hash [-lr] [-p pathname] [-dt] [name ...]\n    Remember or display program locations."),
        ("help", "help: help [-dms] [pattern ...]\n    Display information about builtin commands."),
        ("jobs", "jobs: jobs [-lnprs] [jobspec ...] or jobs -x command [args]\n    List active jobs."),
        ("kill", "kill: kill [-s sigspec | -n signum | -sigspec] pid | jobspec ... or kill -l [sigspec]\n    Send a signal to a job."),
        ("local", "local: local [option] name[=value] ...\n    Define local variables."),
        ("mapfile", "mapfile: mapfile [-d delim] [-n count] [-O origin] [-s count] [-t] [-u fd] [-C callback] [-c quantum] [array]\n    Read lines from the standard input into an indexed array."),
        ("printf", "printf: printf [-v var] format [arguments]\n    Formatted output."),
        ("pwd", "pwd: pwd [-LP]\n    Print the absolute pathname of the current working directory."),
        ("read", "read: read [-ers] [-a array] [-d delim] [-n nchars] [-N nchars] [-p prompt] [-t timeout] [-u fd] [name ...]\n    Read a line from the standard input."),
        ("readonly", "readonly: readonly [-aAf] [-p] [name[=value] ...]\n    Mark variables as readonly."),
        ("return", "return: return [n]\n    Return from a shell function."),
        ("set", "set: set [-abefhkmnptuvxBCEHPT] [-o option-name] [-] [arg ...]\n    Set or unset shell options and positional parameters."),
        ("shift", "shift: shift [n]\n    Shift positional parameters."),
        ("shopt", "shopt: shopt [-pqsu] [-o] [optname ...]\n    Toggle the values of settings controlling optional shell behavior."),
        ("source", "source: source filename [arguments]\n    Execute commands from a file in the current shell."),
        ("test", "test: test [expr]\n    Evaluate a conditional expression."),
        ("times", "times: times\n    Print process time totals."),
        ("trap", "trap: trap [-lp] [[arg] signal_spec ...]\n    Trap signals and other events."),
        ("true", "true: true\n    Return a successful result."),
        ("type", "type: type [-afptP] name [name ...]\n    Display information about command type."),
        ("typeset", "typeset: typeset [-aAfFgiIlnrtux] [name[=value] ...]\n    Set variable values and attributes."),
        ("umask", "umask: umask [-p] [-S] [mode]\n    Display or set the file mode creation mask."),
        ("unalias", "unalias: unalias [-a] name [name ...]\n    Remove aliases."),
        ("unset", "unset: unset [-f] [-v] [-n] [name ...]\n    Remove values or functions."),
        ("wait", "wait: wait [-fn] [-p var] [id ...]\n    Wait for job completion."),
    ];

    if args.len() == 1 {
        println!("These shell commands are defined internally.  Type `help' to see this list.");
        return 0;
    }

    let mut rc = 0;
    for name in &args[1..] {
        match entries.iter().find(|(cmd, _)| *cmd == name.as_str()) {
            Some((_, text)) => println!("{}", text),
            None => {
                eprintln!("sfsh: help: no help topics match `{}'", name);
                rc = 1;
            }
        }
    }
    rc
}

fn builtin_echo(args: &[String]) -> i32 {
    let mut stdout = std::io::stdout().lock();
    let mut iter = args.iter().skip(1).peekable();
    let mut newline = true;
    let mut interpret_escapes = false;

    while let Some(arg) = iter.peek() {
        let bytes = arg.as_bytes();
        if bytes.len() >= 2 && bytes[0] == b'-' {
            let mut valid = true;
            let mut saw_flag = false;
            let mut n = newline;
            let mut e = interpret_escapes;
            for &b in &bytes[1..] {
                match b {
                    b'n' => {
                        n = false;
                        saw_flag = true;
                    }
                    b'e' => {
                        e = true;
                        saw_flag = true;
                    }
                    b'E' => {
                        e = false;
                        saw_flag = true;
                    }
                    _ => {
                        valid = false;
                        break;
                    }
                }
            }
            if valid && saw_flag {
                newline = n;
                interpret_escapes = e;
                iter.next();
                continue;
            }
        }
        break;
    }

    let mut first = true;
    let mut stop_output = false;
    while let Some(arg) = iter.next() {
        if !first {
            let _ = std::io::Write::write_all(&mut stdout, b" ");
        }
        first = false;
        if interpret_escapes {
            let mut buf = Vec::with_capacity(arg.len());
            if echo_unescape_bytes(arg.as_bytes(), &mut buf) {
                stop_output = true;
                let _ = std::io::Write::write_all(&mut stdout, &buf);
                break;
            }
            let _ = std::io::Write::write_all(&mut stdout, &buf);
        } else {
            let _ = std::io::Write::write_all(&mut stdout, arg.as_bytes());
        }
    }

    if newline && !stop_output {
        let _ = std::io::Write::write_all(&mut stdout, b"\n");
    }

    let _ = std::io::Write::flush(&mut stdout);

    0
}

/// Interpret backslash escapes for echo -e. Returns true if \c was encountered
/// and output should stop immediately (no trailing newline).
fn echo_unescape_bytes(input: &[u8], out: &mut Vec<u8>) -> bool {
    let mut i = 0;
    while i < input.len() {
        if input[i] == b'\\' && i + 1 < input.len() {
            i += 1;
            match input[i] {
                b'a' => out.push(0x07),
                b'b' => out.push(0x08),
                b'c' => return true,
                b'e' => out.push(0x1b),
                b'f' => out.push(0x0c),
                b'n' => out.push(b'\n'),
                b'r' => out.push(b'\r'),
                b't' => out.push(b'\t'),
                b'v' => out.push(0x0b),
                b'\\' => out.push(b'\\'),
                b'0' => {
                    // \0NNN: up to 3 octal digits after \0 (bash echo -e)
                    let mut val: u16 = 0;
                    let mut count = 0;
                    let mut j = i + 1;
                    while count < 3 && j < input.len() {
                        let d = input[j];
                        if (b'0'..=b'7').contains(&d) {
                            val = val * 8 + (d - b'0') as u16;
                            j += 1;
                            count += 1;
                        } else {
                            break;
                        }
                    }
                    out.push((val & 0xff) as u8);
                    i = j;
                    continue;
                }
                b'x' => {
                    let mut val: u8 = 0;
                    let mut count = 0;
                    let mut j = i + 1;
                    while count < 2 && j < input.len() {
                        let d = input[j];
                        let digit = match d {
                            b'0'..=b'9' => d - b'0',
                            b'a'..=b'f' => d - b'a' + 10,
                            b'A'..=b'F' => d - b'A' + 10,
                            _ => break,
                        };
                        val = val * 16 + digit;
                        j += 1;
                        count += 1;
                    }
                    if count > 0 {
                        out.push(val);
                        i = j;
                        continue;
                    } else {
                        out.push(b'\\');
                        out.push(b'x');
                    }
                }
                other => {
                    // Unknown escape: leave backslash and character intact
                    out.push(b'\\');
                    out.push(other);
                }
            }
            i += 1;
        } else {
            out.push(input[i]);
            i += 1;
        }
    }
    false
}

/// Bash's `printf '%(FORMAT)T'` converts an epoch value (or -1 for "now")
/// using strftime(3).
fn printf_format_time(format: &str, epoch: i64) -> String {
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    let value = epoch as libc::time_t;
    unsafe {
        libc::localtime_r(&value as *const libc::time_t, &mut tm as *mut libc::tm);
    }
    let Ok(cformat) = std::ffi::CString::new(format) else {
        return String::new();
    };
    let mut buf = [0i8; 512];
    let n = unsafe {
        libc::strftime(
            buf.as_mut_ptr(),
            buf.len(),
            cformat.as_ptr(),
            &tm as *const libc::tm,
        )
    };
    if n == 0 {
        String::new()
    } else {
        String::from_utf8_lossy(&buf[..n].iter().map(|b| *b as u8).collect::<Vec<_>>())
            .into_owned()
    }
}

/// Bash accepts `name` or `name[subscript]` as a `printf -v` target.
fn printf_valid_target(name: &str) -> bool {
    if let Some(start) = name.find('[') {
        if !name.ends_with(']') {
            return false;
        }
        let base = &name[..start];
        let subscript = &name[start + 1..name.len() - 1];
        return crate::sfsh::vars::is_var_name(base)
            && !subscript.is_empty()
            && !subscript.contains('[')
            && !subscript.contains(']')
            && subscript != "@"
            && subscript != "*";
    }
    crate::sfsh::vars::is_var_name(name)
}

fn builtin_printf(args: &[String], vars: &mut ShellVars) -> i32 {
    let mut idx = 1usize;
    if args.get(idx).map(|s| s.as_str()) == Some("--") {
        idx += 1;
    }
    let mut target: Option<String> = None;
    if args.get(idx).map(|s| s.as_str()) == Some("-v") {
        target = args.get(idx + 1).cloned();
        idx += 2;
        if args.get(idx).map(|s| s.as_str()) == Some("--") {
            idx += 1;
        }
    }
    if let Some(name) = &target {
        if !printf_valid_target(name) {
            eprintln!("printf: `{}': not a valid identifier", name);
            return 2;
        }
        let resolved = crate::sfsh::expand::nameref_target_name(name, vars)
            .unwrap_or_else(|| name.clone());
        let base = resolved.split('[').next().unwrap_or(&resolved);
        if vars.is_readonly(base) {
            eprintln!("{}: readonly variable", base);
            return 1;
        }
        // Array subscripts are arithmetic expressions.  bash rejects a
        // negative result instead of silently wrapping it to zero.
        if let Some(start) = resolved.find('[') {
            if resolved.ends_with(']') && !vars.assoc.contains_key(base) {
                let subscript = &resolved[start + 1..resolved.len() - 1];
                let evaluated = crate::sfsh::expand::eval_arith(subscript, vars);
                if evaluated.trim().parse::<usize>().is_err() {
                    eprintln!("{}: bad array subscript", name);
                    return 1;
                }
            }
        }
    }
    if idx >= args.len() {
        eprintln!("printf: usage: printf [-v var] format [arguments...]");
        return 1;
    }
    let fmt = &args[idx];
    let fmt_args = &args[idx + 1..];
    let mut arg_idx = 0;
    let mut output = String::new();
    let mut status = 0;

    'format_loop: loop {
        let start_idx = arg_idx;
        let mut chars = fmt.chars().peekable();
        while let Some(c) = chars.next() {
            if c == '%' {
                let mut raw_spec = String::from("%");
                let mut flags = PrintfFlags::default();
                // flags
                while let Some(&next) = chars.peek() {
                    match next {
                        '-' => {
                            flags.left = true;
                            raw_spec.push(next);
                            chars.next();
                        }
                        '+' => {
                            flags.plus = true;
                            raw_spec.push(next);
                            chars.next();
                        }
                        ' ' => {
                            flags.space = true;
                            raw_spec.push(next);
                            chars.next();
                        }
                        '#' => {
                            flags.alt = true;
                            raw_spec.push(next);
                            chars.next();
                        }
                        '0' => {
                            flags.zero = true;
                            raw_spec.push(next);
                            chars.next();
                        }
                        _ => break,
                    }
                }
                // width
                let mut width: Option<usize> = None;
                let mut width_buf = String::new();
                if chars.peek() == Some(&'*') {
                    chars.next();
                    let w = printf_int_arg(fmt_args.get(arg_idx).map(|s| s.as_str()), &mut status, vars);
                    // A negative star width means a positive width with left
                    // justification, matching bash's printf.
                    if w < 0 {
                        flags.left = true;
                        width = Some(w.unsigned_abs() as usize);
                    } else {
                        width = Some(w as usize);
                    }
                    arg_idx += 1;
                } else {
                    while let Some(&next) = chars.peek() {
                        if next.is_ascii_digit() {
                            width_buf.push(next);
                            raw_spec.push(next);
                            chars.next();
                        } else {
                            break;
                        }
                    }
                    if !width_buf.is_empty() {
                        width = width_buf.parse::<usize>().ok();
                    }
                }
                // precision
                let mut precision: Option<usize> = None;
                if chars.peek() == Some(&'.') {
                    raw_spec.push('.');
                    chars.next();
                    if chars.peek() == Some(&'*') {
                        chars.next();
                        let p = printf_int_arg(fmt_args.get(arg_idx).map(|s| s.as_str()), &mut status, vars);
                        // A negative precision is omitted, not zero.
                        precision = if p < 0 { None } else { Some(p as usize) };
                        arg_idx += 1;
                    } else {
                        let mut prec_buf = String::new();
                        while let Some(&next) = chars.peek() {
                            if next.is_ascii_digit() {
                                prec_buf.push(next);
                                raw_spec.push(next);
                                chars.next();
                            } else {
                                break;
                            }
                        }
                        precision = Some(prec_buf.parse::<usize>().unwrap_or(0));
                    }
                }

                match chars.next() {
                    Some('(') => {
                        let mut timefmt = String::new();
                        let mut closed = false;
                        while let Some(ch) = chars.next() {
                            if ch == ')' {
                                closed = true;
                                break;
                            }
                            timefmt.push(ch);
                        }
                        if !closed || chars.next() != Some('T') {
                            output.push_str("%(");
                            output.push_str(&timefmt);
                            continue;
                        }
                        let arg = fmt_args.get(arg_idx).map(|s| s.as_str());
                        let mut epoch = match arg {
                            Some(_) => printf_int_arg(arg, &mut status, vars),
                            None => (unsafe { libc::time(std::ptr::null_mut()) }) as i64,
                        };
                        // Only -1 and -2 denote the current time; other
                        // negative values are ordinary pre-epoch timestamps.
                        if epoch == -1 || epoch == -2 {
                            epoch = unsafe { libc::time(std::ptr::null_mut()) } as i64;
                        }
                        let formatted = printf_format_time(&timefmt, epoch);
                        output.push_str(&format_printf_string(
                            &formatted, &flags, width, precision,
                        ));
                        arg_idx += 1;
                    }
                    Some('s') => {
                        let val = fmt_args.get(arg_idx).map(|s| s.as_str()).unwrap_or("");
                        output.push_str(&format_printf_string(val, &flags, width, precision));
                        arg_idx += 1;
                    }
                    Some('d') | Some('i') => {
                        let arg = fmt_args.get(arg_idx).map(|s| s.as_str());
                        let val = printf_int_arg(arg, &mut status, vars);
                        output.push_str(&format_printf_int(val, 10, false, &flags, width, precision));
                        arg_idx += 1;
                    }
                    Some('u') => {
                        let arg = fmt_args.get(arg_idx).map(|s| s.as_str());
                        let val = printf_int_arg(arg, &mut status, vars);
                        output.push_str(&format_printf_uint(val as u64, 10, false, &flags, width, precision));
                        arg_idx += 1;
                    }
                    Some('x') => {
                        let arg = fmt_args.get(arg_idx).map(|s| s.as_str());
                        let val = printf_int_arg(arg, &mut status, vars);
                        output.push_str(&format_printf_uint(val as u64, 16, false, &flags, width, precision));
                        arg_idx += 1;
                    }
                    Some('X') => {
                        let arg = fmt_args.get(arg_idx).map(|s| s.as_str());
                        let val = printf_int_arg(arg, &mut status, vars);
                        output.push_str(&format_printf_uint(val as u64, 16, true, &flags, width, precision));
                        arg_idx += 1;
                    }
                    Some('o') => {
                        let arg = fmt_args.get(arg_idx).map(|s| s.as_str());
                        let val = printf_int_arg(arg, &mut status, vars);
                        output.push_str(&format_printf_uint(val as u64, 8, false, &flags, width, precision));
                        arg_idx += 1;
                    }
                    Some(spec @ ('f' | 'F' | 'e' | 'E' | 'g' | 'G')) => {
                        let arg = fmt_args.get(arg_idx).map(|s| s.as_str());
                        let (val, ok) = printf_parse_float(arg);
                        if arg.is_some() && !ok {
                            eprintln!("{} {}: invalid number", printf_diag_prefix(vars), arg.unwrap_or(""));
                            status = 1;
                        }
                        let upper = matches!(spec, 'F' | 'E' | 'G');
                        let text = match spec {
                            'f' | 'F' => format_printf_float(val, &flags, width, precision, upper),
                            'e' | 'E' => format_printf_exp(val, &flags, width, precision, upper),
                            _ => format_printf_g(val, &flags, width, precision, upper),
                        };
                        output.push_str(&text);
                        arg_idx += 1;
                    }
                    Some('c') => {
                        let val = fmt_args.get(arg_idx).map(|s| s.as_str()).unwrap_or("");
                        let ch = val.chars().next().map(|c| c.to_string()).unwrap_or_default();
                        output.push_str(&format_printf_string(&ch, &flags, width, None));
                        arg_idx += 1;
                    }
                    Some('b') => {
                        let val = fmt_args.get(arg_idx).map(|s| s.as_str()).unwrap_or("");
                        let (decoded, stop) = printf_interpret_escapes_with_stop(val);
                        output.push_str(&format_printf_string(&decoded, &flags, width, precision));
                        arg_idx += 1;
                        if stop {
                            break 'format_loop;
                        }
                    }
                    Some('q') => {
                        let val = fmt_args.get(arg_idx).map(|s| s.as_str()).unwrap_or("");
                        let quoted = printf_shell_quote(val);
                        output.push_str(&format_printf_string(&quoted, &flags, width, precision));
                        arg_idx += 1;
                    }
                    Some('%') => output.push('%'),
                    Some(c2) => {
                        // Bash prints unknown conversions literally, including parsed flags/width/precision.
                        output.push_str(&raw_spec);
                        output.push(c2);
                    }
                    None => output.push_str(&raw_spec),
                }
            } else if c == '\\' {
                match printf_decode_escape(&mut chars, PrintfEscapeMode::Format) {
                    Some(PrintfEscape::Text(text)) => output.push_str(&text),
                    Some(PrintfEscape::Stop) => break 'format_loop,
                    None => output.push('\\'),
                }
            } else {
                output.push(c);
            }
        }
        if arg_idx == start_idx || arg_idx >= fmt_args.len() {
            break;
        }
    }
    if let Some(name) = target {
        vars.set(&name, &decode_raw_byte_markers_to_string(&output), false);
    } else {
        write_raw_stdout(&output);
    }
    status
}

#[derive(Default, Clone, Copy)]
struct PrintfFlags {
    left: bool,
    plus: bool,
    space: bool,
    alt: bool,
    zero: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PrintfNumError {
    None,
    Invalid,
    InvalidOctal,
    InvalidHex,
    Range,
}

struct PrintfIntResult {
    value: i64,
    error: PrintfNumError,
}

/// Parse a printf numeric argument the way bash's `strtoimax` wrapper does:
/// leading whitespace is skipped, a numeric prefix is consumed, and trailing
/// junk is reported without discarding the value already parsed.
fn printf_parse_int_detail(arg: Option<&str>) -> PrintfIntResult {
    let Some(s) = arg else {
        return PrintfIntResult { value: 0, error: PrintfNumError::None };
    };
    let bytes = s.as_bytes();
    let mut pos = 0;
    while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
        pos += 1;
    }
    let rest = &s[pos..];
    if rest.is_empty() {
        return PrintfIntResult { value: 0, error: PrintfNumError::Invalid };
    }
    // Character constants such as 'A and "A denote their first character.
    if let Some(chars) = rest.strip_prefix('"').or_else(|| rest.strip_prefix('\'')) {
        let value = chars.chars().next().map(|c| c as i64).unwrap_or(0);
        let error = if chars.is_empty() { PrintfNumError::Invalid } else { PrintfNumError::None };
        return PrintfIntResult { value, error };
    }
    let (negative, body) = if let Some(r) = rest.strip_prefix('-') {
        (true, r)
    } else if let Some(r) = rest.strip_prefix('+') {
        (false, r)
    } else {
        (false, rest)
    };
    if body.is_empty() {
        return PrintfIntResult { value: 0, error: PrintfNumError::Invalid };
    }
    let (magnitude, error) = if let Some(hex) = body.strip_prefix("0x").or_else(|| body.strip_prefix("0X")) {
        let mut end = 0;
        while end < hex.len() && hex.as_bytes()[end].is_ascii_hexdigit() {
            end += 1;
        }
        if end == 0 {
            (0u128, PrintfNumError::InvalidHex)
        } else {
            let value = u128::from_str_radix(&hex[..end], 16).unwrap_or(u128::MAX);
            let error = if end < hex.len() { PrintfNumError::InvalidHex } else { PrintfNumError::None };
            (value, error)
        }
    } else if body.len() > 1 && body.starts_with('0') {
        let digits = &body[1..];
        let mut end = 0;
        while end < digits.len() && (b'0'..=b'7').contains(&digits.as_bytes()[end]) {
            end += 1;
        }
        if end == 0 {
            (0u128, PrintfNumError::InvalidOctal)
        } else {
            let value = u128::from_str_radix(&digits[..end], 8).unwrap_or(u128::MAX);
            let error = if end < digits.len() { PrintfNumError::InvalidOctal } else { PrintfNumError::None };
            (value, error)
        }
    } else {
        let mut end = 0;
        while end < body.len() && body.as_bytes()[end].is_ascii_digit() {
            end += 1;
        }
        if end == 0 {
            (0u128, PrintfNumError::Invalid)
        } else {
            let value = body[..end].parse::<u128>().unwrap_or(u128::MAX);
            let error = if end < body.len() { PrintfNumError::Invalid } else { PrintfNumError::None };
            (value, error)
        }
    };
    let limit = if negative { i64::MAX as u128 + 1 } else { i64::MAX as u128 };
    if magnitude > limit {
        return PrintfIntResult {
            value: if negative { i64::MIN } else { i64::MAX },
            error: PrintfNumError::Range,
        };
    }
    let value = if negative { -(magnitude as i128) as i64 } else { magnitude as i64 };
    PrintfIntResult { value, error }
}

fn printf_diag_prefix(vars: &ShellVars) -> String {
    let line = vars.get("LINENO").unwrap_or_else(|| "1".to_string());
    format!("sfsh: line {}: printf:", line)
}

fn printf_report_num(arg: &str, error: PrintfNumError, vars: &ShellVars) {
    let prefix = printf_diag_prefix(vars);
    match error {
        PrintfNumError::None => {}
        PrintfNumError::Invalid => eprintln!("{} {}: invalid number", prefix, arg),
        PrintfNumError::InvalidOctal => eprintln!("{} {}: invalid octal number", prefix, arg),
        PrintfNumError::InvalidHex => eprintln!("{} {}: invalid hex number", prefix, arg),
        PrintfNumError::Range => {
            eprintln!("{} {}: Numerical result out of range", prefix, arg)
        }
    }
}

fn printf_int_arg(arg: Option<&str>, status: &mut i32, vars: &ShellVars) -> i64 {
    let result = printf_parse_int_detail(arg);
    if let Some(s) = arg {
        if result.error != PrintfNumError::None {
            printf_report_num(s, result.error, vars);
            *status = 1;
        }
    }
    result.value
}

fn printf_parse_int(arg: Option<&str>) -> (i64, bool) {
    let result = printf_parse_int_detail(arg);
    (result.value, result.error == PrintfNumError::None)
}

fn printf_parse_float(arg: Option<&str>) -> (f64, bool) {
    let Some(s) = arg else { return (0.0, true) };
    let s = s.trim();
    if s.is_empty() {
        return (0.0, true);
    }
    if let Some(rest) = s.strip_prefix('"').or_else(|| s.strip_prefix('\'')) {
        return (rest.chars().next().map(|c| c as u32 as f64).unwrap_or(0.0), true);
    }
    if let Ok(f) = s.parse::<f64>() {
        return (f, true);
    }
    let (i, ok) = printf_parse_int(Some(s));
    (i as f64, ok)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PrintfEscapeMode {
    /// Escapes in the format operand: `\0NNN` uses three octal digits total.
    Format,
    /// Escapes in a `%b` argument: `\0NNN` uses three digits after the zero.
    PercentB,
    /// Escapes in `$'...'` and `${parameter@P}`.
    AnsiC,
}

enum PrintfEscape {
    Text(String),
    Stop,
}

/// Private-use characters carry raw bytes through the string-based expansion
/// pipeline without turning each byte into a Unicode code point.
const RAW_BYTE_MARKER_BASE: u32 = 0xF0000;

pub(crate) fn raw_byte_marker(byte: u8) -> char {
    char::from_u32(RAW_BYTE_MARKER_BASE + byte as u32).unwrap()
}

fn decode_raw_byte_markers_to_bytes(s: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    for c in s.chars() {
        let value = c as u32;
        if (RAW_BYTE_MARKER_BASE..RAW_BYTE_MARKER_BASE + 256).contains(&value) {
            out.push((value - RAW_BYTE_MARKER_BASE) as u8);
        } else {
            let mut buf = [0u8; 4];
            out.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
        }
    }
    out
}

pub(crate) fn decode_raw_byte_markers_to_string(s: &str) -> String {
    String::from_utf8_lossy(&decode_raw_byte_markers_to_bytes(s)).into_owned()
}

fn write_raw_stdout(s: &str) {
    let bytes = decode_raw_byte_markers_to_bytes(s);
    let mut stdout = std::io::stdout().lock();
    let _ = std::io::Write::write_all(&mut stdout, &bytes);
    let _ = std::io::Write::flush(&mut stdout);
}

/// Decode one backslash escape from `chars`.  `\c` requests that output stop;
/// all other escapes yield the text to append.
fn printf_decode_escape(
    chars: &mut std::iter::Peekable<std::str::Chars<'_>>,
    mode: PrintfEscapeMode,
) -> Option<PrintfEscape> {
    let c = chars.next()?;
    let text = match c {
        'n' => "\n".to_string(),
        't' => "\t".to_string(),
        'r' => "\r".to_string(),
        'a' => "\x07".to_string(),
        'b' => "\x08".to_string(),
        'e' | 'E' => "\x1b".to_string(),
        'f' => "\x0c".to_string(),
        'v' => "\x0b".to_string(),
        '\\' => "\\".to_string(),
        // Only ANSI-C quoting (and the format string) strips the backslash
        // before a quote; `%b` leaves `\'`/`\"` intact.
        '\'' if mode != PrintfEscapeMode::PercentB => "'".to_string(),
        '"' if mode != PrintfEscapeMode::PercentB => "\"".to_string(),
        // Only `%b` treats `\c` as an output-stopping escape; in the format
        // string the two characters remain literal.
        'c' if mode == PrintfEscapeMode::PercentB => return Some(PrintfEscape::Stop),
        'c' => "\\c".to_string(),
        '0' => {
            let extra = if mode == PrintfEscapeMode::PercentB { 3 } else { 2 };
            let mut value: u32 = 0;
            let mut count = 0;
            while count < extra {
                match chars.peek() {
                    Some(&d) if ('0'..='7').contains(&d) => {
                        value = value * 8 + (d as u32 - '0' as u32);
                        chars.next();
                        count += 1;
                    }
                    _ => break,
                }
            }
            raw_byte_marker((value & 0xff) as u8).to_string()
        }
        d @ '1'..='7' => {
            let mut value: u32 = d as u32 - '0' as u32;
            let mut count = 1;
            while count < 3 {
                match chars.peek() {
                    Some(&next) if ('0'..='7').contains(&next) => {
                        value = value * 8 + (next as u32 - '0' as u32);
                        chars.next();
                        count += 1;
                    }
                    _ => break,
                }
            }
            raw_byte_marker((value & 0xff) as u8).to_string()
        }
        'x' => {
            let mut value: u32 = 0;
            let mut digits = 0;
            while digits < 2 {
                match chars.peek().and_then(|d| d.to_digit(16)) {
                    Some(d) => {
                        value = value * 16 + d;
                        chars.next();
                        digits += 1;
                    }
                    None => break,
                }
            }
            if digits == 0 {
                "\\x".to_string()
            } else {
                raw_byte_marker(value as u8).to_string()
            }
        }
        u @ ('u' | 'U') => {
            let count = if u == 'u' { 4 } else { 8 };
            let mut digits = String::new();
            for _ in 0..count {
                match chars.peek().and_then(|d| d.to_digit(16)) {
                    Some(d) => {
                        digits.push(char::from_digit(d, 16).unwrap());
                        chars.next();
                    }
                    None => break,
                }
            }
            let value = u32::from_str_radix(&digits, 16).unwrap_or(0);
            // The C locale cannot represent code points above ASCII; bash
            // then keeps the escape itself with uppercased hex digits.
            if digits.is_empty() {
                format!("\\{}", u)
            } else if value <= 0x7f {
                char::from_u32(value).unwrap().to_string()
            } else {
                format!("\\{}{}", u, digits.to_ascii_uppercase())
            }
        }
        other => format!("\\{}", other),
    };
    Some(PrintfEscape::Text(text))
}

/// Decode all backslash escapes in `s`, stopping at `\c`.
fn printf_decode_escapes(s: &str, mode: PrintfEscapeMode) -> (String, bool) {
    let mut out = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match printf_decode_escape(&mut chars, mode) {
            Some(PrintfEscape::Text(text)) => out.push_str(&text),
            Some(PrintfEscape::Stop) => return (out, true),
            None => out.push('\\'),
        }
    }
    (out, false)
}

/// Interpret the backslash escapes accepted by printf's `%b` conversion.
/// Returns `(decoded, stopped)`; `stopped` means `\c` was encountered.
pub(crate) fn printf_interpret_escapes_with_stop(s: &str) -> (String, bool) {
    let (out, stop) = printf_decode_escapes(s, PrintfEscapeMode::PercentB);
    (decode_raw_byte_markers_to_string(&out), stop)
}

/// Interpret the backslash escapes accepted by printf's `%b` conversion.
pub(crate) fn printf_interpret_escapes(s: &str) -> String {
    let (out, _) = printf_decode_escapes(s, PrintfEscapeMode::AnsiC);
    decode_raw_byte_markers_to_string(&out)
}

fn prompt_effective_uid() -> Option<String> {
    fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("Uid:"))
                .and_then(|l| l.split_whitespace().nth(2))
                .map(|v| v.to_string())
        })
}

fn prompt_user() -> String {
    let uid = prompt_effective_uid();
    if let Some(ref uid) = uid {
        if let Ok(passwd) = fs::read_to_string("/etc/passwd") {
            for line in passwd.lines() {
                let fields: Vec<&str> = line.split(':').collect();
                if fields.len() > 2 && fields[2] == uid {
                    return fields[0].to_string();
                }
            }
        }
    }
    env::var("USER")
        .or_else(|_| env::var("LOGNAME"))
        .unwrap_or_else(|_| uid.unwrap_or_default())
}

fn prompt_hostname(full: bool) -> String {
    let host = fs::read_to_string("/etc/hostname")
        .map(|s| s.trim().to_string())
        .ok()
        .filter(|s| !s.is_empty())
        .or_else(|| env::var("HOSTNAME").ok())
        .unwrap_or_else(|| "localhost".to_string());
    if full {
        host
    } else {
        host.split('.').next().unwrap_or(&host).to_string()
    }
}

fn prompt_pwd(basename_only: bool) -> String {
    let path = env::current_dir()
        .ok()
        .map(|p| p.to_string_lossy().into_owned())
        .or_else(|| env::var("PWD").ok())
        .unwrap_or_default();
    if basename_only {
        return Path::new(&path)
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or(path);
    }
    let home = env::var("HOME").unwrap_or_default();
    let home = home.trim_end_matches('/');
    if !home.is_empty() {
        if path == home {
            return "~".to_string();
        }
        if let Some(rest) = path.strip_prefix(home) {
            if rest.starts_with('/') {
                return format!("~{rest}");
            }
        }
    }
    path
}

fn prompt_shell_name() -> String {
    env::args()
        .next()
        .and_then(|p| {
            Path::new(&p)
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
        })
        .unwrap_or_else(|| "sfsh".to_string())
}

fn prompt_version(full: bool) -> String {
    let version = env::var("BASH_VERSION").unwrap_or_else(|_| "5.3.15".to_string());
    if full {
        version
    } else {
        version.split('.').take(2).collect::<Vec<_>>().join(".")
    }
}

fn prompt_strftime(fmt: &str) -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    unsafe {
        libc::localtime_r(&now, &mut tm);
    }
    let Ok(cformat) = std::ffi::CString::new(fmt) else {
        return String::new();
    };
    let mut buf = [0i8; 512];
    let n = unsafe {
        libc::strftime(
            buf.as_mut_ptr(),
            buf.len(),
            cformat.as_ptr(),
            &tm as *const libc::tm,
        )
    };
    if n == 0 {
        String::new()
    } else {
        String::from_utf8_lossy(
            &buf[..n]
                .iter()
                .map(|b| *b as u8)
                .collect::<Vec<_>>(),
        )
        .into_owned()
    }
}

/// Interpret the prompt escapes used by `${parameter@P}`.
pub(crate) fn prompt_interpret_escapes(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars().peekable();
    let user = prompt_user();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('[') | Some(']') => {}
            Some('a') => out.push('\x07'),
            Some('e') | Some('E') => out.push('\x1b'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('\\') => out.push('\\'),
            Some('u') => out.push_str(&user),
            Some('h') => out.push_str(&prompt_hostname(false)),
            Some('H') => out.push_str(&prompt_hostname(true)),
            Some('w') => out.push_str(&prompt_pwd(false)),
            Some('W') => out.push_str(&prompt_pwd(true)),
            Some('s') => out.push_str(&prompt_shell_name()),
            Some('v') => out.push_str(&prompt_version(false)),
            Some('V') => out.push_str(&prompt_version(true)),
            Some('!') | Some('#') => {
                out.push_str(&env::var("HISTCMD").unwrap_or_else(|_| "1".to_string()))
            }
            Some('$') => out.push_str(if user == "root" { "#" } else { "$" }),
            Some('j') => out.push('0'),
            Some('l') => out.push_str("tty"),
            Some('d') => out.push_str(&prompt_strftime("%a %b %e")),
            Some('t') => out.push_str(&prompt_strftime("%H:%M:%S")),
            Some('T') => out.push_str(&prompt_strftime("%I:%M:%S %p")),
            Some('@') => out.push_str(&prompt_strftime("%I:%M %p")),
            Some('D') => {
                if chars.peek() == Some(&'{') {
                    chars.next();
                    let mut fmt = String::new();
                    while let Some(&ch) = chars.peek() {
                        chars.next();
                        if ch == '}' {
                            break;
                        }
                        fmt.push(ch);
                    }
                    out.push_str(&prompt_strftime(&fmt));
                } else {
                    out.push_str("\\D");
                }
            }
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    out
}

fn printf_shell_quote(s: &str) -> String {
    if s.is_empty() {
        return "''".to_string();
    }
    let bytes = s.as_bytes();
    // bash switches to $'...' when a byte cannot be represented directly in
    // the current (C/POSIX) locale: control bytes and high bytes.
    let needs_ansi = bytes.iter().any(|&b| !(0x20..0x7f).contains(&b));
    let mut out = String::new();
    if needs_ansi {
        out.push_str("$'");
        for &b in bytes {
            match b {
                b'\n' => out.push_str("\\n"),
                b'\t' => out.push_str("\\t"),
                b'\r' => out.push_str("\\r"),
                0x07 => out.push_str("\\a"),
                0x08 => out.push_str("\\b"),
                0x0c => out.push_str("\\f"),
                0x0b => out.push_str("\\v"),
                0x1b => out.push_str("\\E"),
                b'\\' => out.push_str("\\\\"),
                b'\'' => out.push_str("\\'"),
                0x20..=0x7e => out.push(b as char),
                _ => out.push_str(&format!("\\{:03o}", b)),
            }
        }
        out.push('\'');
        return out;
    }
    for &b in bytes {
        let c = b as char;
        if c.is_ascii_alphanumeric()
            || matches!(c, '_' | '-' | '.' | '/' | ':' | '@' | '%' | '+' | '=' | '#' | '~')
        {
            out.push(c);
        } else {
            out.push('\\');
            out.push(c);
        }
    }
    out
}

fn format_printf_string(val: &str, flags: &PrintfFlags, width: Option<usize>, precision: Option<usize>) -> String {
    let mut s = match precision {
        Some(p) => val.chars().take(p).collect::<String>(),
        None => val.to_string(),
    };
    let w = width.unwrap_or(0);
    if s.chars().count() < w {
        let pad = w - s.chars().count();
        let padding = " ".repeat(pad);
        if flags.left {
            s.push_str(&padding);
        } else {
            s = format!("{}{}", padding, s);
        }
    }
    s
}

fn format_printf_int(val: i64, base: u32, uppercase: bool, flags: &PrintfFlags, width: Option<usize>, precision: Option<usize>) -> String {
    let negative = val < 0;
    let abs = if negative { (-(val as i128)) as u64 } else { val as u64 };
    let mut body = format_uint_base(abs, base, uppercase);
    let prec = precision.unwrap_or(1);
    let prec = if precision.is_some() && prec == 0 && abs == 0 { 0 } else { prec };
    if body == "0" && precision.is_some() && prec == 0 {
        body.clear();
    }
    if body.len() < prec {
        body = format!("{}{}", "0".repeat(prec - body.len()), body);
    }
    let sign = if negative {
        "-"
    } else if flags.plus {
        "+"
    } else if flags.space {
        " "
    } else {
        ""
    };
    let prefix = "";
    apply_num_padding(&sign, prefix, &body, flags, width, precision.is_some())
}

fn format_printf_uint(val: u64, base: u32, uppercase: bool, flags: &PrintfFlags, width: Option<usize>, precision: Option<usize>) -> String {
    let mut body = format_uint_base(val, base, uppercase);
    let prec = precision.unwrap_or(1);
    let prec = if precision.is_some() && prec == 0 && val == 0 { 0 } else { prec };
    if body == "0" && precision.is_some() && prec == 0 {
        body.clear();
    }
    if body.len() < prec {
        body = format!("{}{}", "0".repeat(prec - body.len()), body);
    }
    let sign = "";
    let prefix = if flags.alt && val != 0 {
        match base {
            16 if uppercase => "0X",
            16 => "0x",
            8 => {
                if body.starts_with('0') { "" } else { "0" }
            }
            _ => "",
        }
    } else if flags.alt && base == 8 && precision.is_some() && prec == 0 {
        "0"
    } else {
        ""
    };
    apply_num_padding(sign, prefix, &body, flags, width, precision.is_some())
}

fn format_uint_base(mut val: u64, base: u32, uppercase: bool) -> String {
    if val == 0 {
        return "0".to_string();
    }
    let digits = if uppercase {
        b"0123456789ABCDEF"
    } else {
        b"0123456789abcdef"
    };
    let mut buf = Vec::new();
    while val > 0 {
        buf.push(digits[(val % base as u64) as usize] as char);
        val /= base as u64;
    }
    buf.iter().rev().collect()
}

fn apply_num_padding(sign: &str, prefix: &str, body: &str, flags: &PrintfFlags, width: Option<usize>, has_precision: bool) -> String {
    let mut content = format!("{}{}{}", sign, prefix, body);
    let w = width.unwrap_or(0);
    if content.len() >= w {
        return content;
    }
    let pad = w - content.len();
    if flags.left {
        content.push_str(&" ".repeat(pad));
        return content;
    }
    if flags.zero && !has_precision {
        // zero pad after sign/prefix
        let mut out = String::new();
        out.push_str(sign);
        out.push_str(prefix);
        out.push_str(&"0".repeat(pad));
        out.push_str(body);
        return out;
    }
    let mut out = String::new();
    out.push_str(&" ".repeat(pad));
    out.push_str(&content);
    out
}

fn format_printf_float(
    val: f64,
    flags: &PrintfFlags,
    width: Option<usize>,
    precision: Option<usize>,
    upper: bool,
) -> String {
    let prec = precision.unwrap_or(6);
    let (sign, body) = printf_float_body(val, prec, upper);
    let sign = printf_sign(sign, flags);
    pad_printf_number(&sign, "", &body, flags, width, val.is_finite())
}

fn printf_sign(negative: bool, flags: &PrintfFlags) -> String {
    if negative {
        "-".to_string()
    } else if flags.plus {
        "+".to_string()
    } else if flags.space {
        " ".to_string()
    } else {
        String::new()
    }
}

fn printf_float_body(val: f64, prec: usize, upper: bool) -> (bool, String) {
    let negative = val.is_sign_negative();
    let abs = val.abs();
    let body = if abs.is_finite() {
        format_float_fixed(abs, prec)
    } else if abs.is_nan() {
        if upper { "NAN".to_string() } else { "nan".to_string() }
    } else {
        if upper { "INF".to_string() } else { "inf".to_string() }
    };
    (negative, body)
}

fn format_float_fixed(abs: f64, prec: usize) -> String {
    // Rust's Display rounds half-away-from-zero in recent versions? We need C/GNU-style rounding.
    // Use manual formatting via format! which is acceptable; for most cases it matches.
    // Ensure decimal point present when prec == 0? printf %f with prec 0: no decimal unless #.
    format!("{:.*}", prec, abs)
}

fn pad_printf_number(
    sign: &str,
    prefix: &str,
    body: &str,
    flags: &PrintfFlags,
    width: Option<usize>,
    finite: bool,
) -> String {
    let mut content = format!("{}{}{}", sign, prefix, body);
    let w = width.unwrap_or(0);
    if content.len() < w {
        let pad = w - content.len();
        if flags.left {
            content.push_str(&" ".repeat(pad));
        } else if flags.zero && finite {
            let mut out = String::new();
            out.push_str(sign);
            out.push_str(prefix);
            out.push_str(&"0".repeat(pad));
            out.push_str(body);
            content = out;
        } else {
            content = format!("{}{}", " ".repeat(pad), content);
        }
    }
    content
}

fn format_printf_exp(
    val: f64,
    flags: &PrintfFlags,
    width: Option<usize>,
    precision: Option<usize>,
    upper: bool,
) -> String {
    let prec = precision.unwrap_or(6);
    let (negative, body) = printf_exp_body(val, prec, upper, flags.alt);
    let sign = printf_sign(negative, flags);
    pad_printf_number(&sign, "", &body, flags, width, val.is_finite())
}

fn printf_exp_body(val: f64, prec: usize, upper: bool, alt: bool) -> (bool, String) {
    let negative = val.is_sign_negative();
    let abs = val.abs();
    if !abs.is_finite() {
        let (neg, body) = printf_float_body(val, prec, upper);
        return (neg, body);
    }
    let e_char = if upper { 'E' } else { 'e' };
    let (mantissa, exp10) = split_exp(abs, prec);
    let mut body = format!("{:.*}", prec, mantissa);
    // format! gives correct rounding; but mantissa may round to 10.0
    let mut exp10 = exp10;
    if abs != 0.0 {
        // check rounding overflow
        let check = mantissa;
        let s = format!("{:.*}", prec, check);
        if let Ok(v) = s.parse::<f64>() {
            if v >= 10.0 {
                let v2 = v / 10.0;
                body = format!("{:.*}", prec, v2);
                exp10 += 1;
            }
        }
    }
    if prec == 0 && !alt && body.ends_with('.') {
        body.pop();
    }
    if prec == 0 && alt && !body.contains('.') {
        body.push('.');
    }
    let exp_sign = if exp10 >= 0 { '+' } else { '-' };
    let exp_abs = exp10.unsigned_abs();
    body.push(e_char);
    body.push(exp_sign);
    body.push_str(&format!("{:02}", exp_abs));
    (negative, body)
}

fn split_exp(abs: f64, prec: usize) -> (f64, i32) {
    if abs == 0.0 {
        return (0.0, 0);
    }
    let mut exp10 = abs.log10().floor() as i32;
    let mut mantissa = abs / 10f64.powi(exp10);
    // normalize
    if mantissa >= 10.0 {
        mantissa /= 10.0;
        exp10 += 1;
    } else if mantissa < 1.0 {
        mantissa *= 10.0;
        exp10 -= 1;
    }
    // rounding can push to 10, handled by caller
    let _ = prec;
    (mantissa, exp10)
}

fn format_printf_g(
    val: f64,
    flags: &PrintfFlags,
    width: Option<usize>,
    precision: Option<usize>,
    upper: bool,
) -> String {
    let mut prec = precision.unwrap_or(6);
    if prec == 0 {
        prec = 1;
    }
    let negative = val.is_sign_negative();
    let abs = val.abs();
    if !abs.is_finite() {
        let (_, body) = printf_float_body(val, prec, upper);
        let sign = printf_sign(negative, flags);
        return pad_printf_number(&sign, "", &body, flags, width, false);
    }
    let exp10 = if abs == 0.0 { 0 } else { abs.log10().floor() as i32 };
    let use_exp = exp10 < -4 || exp10 >= prec as i32;
    let mut body = if use_exp {
        let (_, b) = printf_exp_body(val, prec.saturating_sub(1), upper, flags.alt);
        b
    } else {
        // %g precision means number of significant digits
        let decimals = (prec as i32 - 1 - exp10).max(0) as usize;
        let mut b = format_float_fixed(abs, decimals);
        if !flags.alt {
            trim_trailing_g_zeros(&mut b);
        }
        b
    };
    if !flags.alt && use_exp {
        trim_trailing_g_exp_zeros(&mut body);
    }
    let sign = printf_sign(negative, flags);
    pad_printf_number(&sign, "", &body, flags, width, true)
}

fn trim_trailing_g_zeros(body: &mut String) {
    if !body.contains('.') {
        return;
    }
    while body.ends_with('0') {
        body.pop();
    }
    if body.ends_with('.') {
        body.pop();
    }
}

fn trim_trailing_g_exp_zeros(body: &mut String) {
    let Some(e_pos) = body.find('e').or_else(|| body.find('E')) else { return; };
    let mut mantissa = body[..e_pos].to_string();
    let exp = body[e_pos..].to_string();
    trim_trailing_g_zeros(&mut mantissa);
    body.clear();
    body.push_str(&mantissa);
    body.push_str(&exp);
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

fn builtin_pwd(args: &[String], vars: &ShellVars) -> i32 {
    let physical = args.iter().any(|a| a == "-P");
    let path = if physical {
        std::env::current_dir().ok()
    } else {
        // `-L` (and bare `pwd`) report the logical path from $PWD when it
        // still names the current directory.
        vars.get("PWD")
            .map(std::path::PathBuf::from)
            .filter(|p| p.is_absolute() && p.is_dir())
            .or_else(|| std::env::current_dir().ok())
    };
    match path {
        Some(p) => {
            println!("{}", p.display());
            0
        }
        None => {
            eprintln!("pwd: cannot determine current directory");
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
    let mut verbose_verbose = false;
    let mut default_path = false;

    while i < args.len() {
        match args[i].as_str() {
            "-v" | "-V" => {
                verbose = true;
                if args[i] == "-V" {
                    verbose_verbose = true;
                }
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
        // bash reports status 0 if at least one name was found; a missing name
        // still gets the `-V` diagnostic but does not alone fail the lookup.
        let mut found_any = false;

        for name in &args[i..] {
            if is_shell_keyword(name) {
                if verbose_verbose {
                    println!("{} is a shell keyword", name);
                } else {
                    println!("{}", name);
                }
                found_any = true;
                continue;
            }
            if verbose_verbose {
                if let Some(alias) = aliases.get(name) {
                    println!("{} is aliased to {}", name, shell_quote(alias));
                    found_any = true;
                } else if let Some(body) = funcs.get(name) {
                    println!("{} is a function", name);
                    println!("{}", format_function(name, body));
                    found_any = true;
                } else if is_shell_builtin(name) && is_builtin_enabled(name) {
                    println!("{} is a shell builtin", name);
                    found_any = true;
                } else if let Some(path) = hashed_command(name).or_else(|| which(name).ok()) {
                    println!("{} is {}", name, path);
                    found_any = true;
                } else {
                    eprintln!("command: {}: not found", name);
                }
            } else if let Some(alias) = aliases.get(name) {
                println!("alias {}={}", name, shell_quote(alias));
                found_any = true;
            } else if funcs.contains_key(name)
                || (is_shell_builtin(name) && is_builtin_enabled(name))
            {
                println!("{}", name);
                found_any = true;
            } else if let Some(path) = hashed_command(name).or_else(|| which(name).ok()) {
                println!("{}", path);
                found_any = true;
            }
        }

        return if found_any { 0 } else { 1 };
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

fn builtin_readonly(
    args: &[String],
    vars: &mut ShellVars,
    funcs: &HashMap<String, AstCommand>,
) -> i32 {
    if args.iter().any(|a| a == "-f") {
        let mut rc = 0;
        for arg in &args[1..] {
            if arg == "-f" || arg == "-p" {
                continue;
            }
            if !funcs.contains_key(arg) {
                eprintln!("readonly: {}: not a function", arg);
                rc = 1;
            } else {
                vars.readonly_funcs.insert(arg.clone());
            }
        }
        return rc;
    }
    if args.iter().any(|a| a == "-a" || a == "-A") {
        let mut decl = vec!["declare".to_string(), "-r".to_string()];
        decl.extend(args.iter().skip(1).cloned());
        return builtin_declare(&decl, vars, funcs);
    }
    if args.len() == 1 || args.iter().any(|a| a == "-p") {
        let mut names: Vec<&String> = vars.readonly.iter().collect();
        names.sort();

        for name in names {
            let val = vars.get(name).unwrap_or_default();
            if args.len() == 1 {
                println!("readonly {}={}", name, shell_quote(&val));
            } else {
                println!("declare -r {}={}", name, declare_quote(&val));
            }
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

fn builtin_names() -> Vec<&'static str> {
    const NAMES: &[&str] = &[
        ".", ":", "[", "alias", "bg", "bind", "break", "builtin", "caller", "cd", "command",
        "compgen", "complete", "compopt", "continue", "declare", "dirs", "disown", "echo",
        "enable", "eval", "exec", "exit", "export", "false", "fc", "fg", "getopts", "hash",
        "help", "history", "jobs", "kill", "let", "local", "logout", "mapfile", "popd",
        "printf", "pushd", "pwd", "read", "readarray", "readonly", "return", "set", "shift",
        "shopt", "source", "suspend", "test", "times", "trap", "true", "type", "typeset",
        "ulimit", "umask", "unalias", "unset", "wait",
    ];
    NAMES.to_vec()
}

fn builtin_enable(args: &[String]) -> i32 {
    let mut disable = false;
    let mut all = false;
    let mut names: Vec<&str> = Vec::new();
    for arg in &args[1..] {
        match arg.as_str() {
            "-n" => disable = true,
            "-a" | "-p" => all = true,
            "--" => {}
            _ if arg.starts_with('-') && arg.len() > 1 => {
                eprintln!("enable: invalid option: {}", arg);
                return 2;
            }
            _ => names.push(arg),
        }
    }

    if names.is_empty() {
        for name in builtin_names() {
            let off = disabled_builtins().lock().unwrap().contains(name);
            if all || !off {
                if off {
                    println!("enable -n {}", name);
                } else {
                    println!("enable {}", name);
                }
            }
        }
        return 0;
    }

    let mut rc = 0;
    for name in names {
        if !is_shell_builtin(name) {
            eprintln!("enable: {}: not a shell builtin", name);
            rc = 1;
            continue;
        }
        if disable {
            disabled_builtins().lock().unwrap().insert(name.to_string());
        } else {
            disabled_builtins().lock().unwrap().remove(name);
        }
    }
    rc
}

fn hash_table() -> &'static Mutex<HashMap<String, (String, u32)>> {
    static HASH: OnceLock<Mutex<HashMap<String, (String, u32)>>> = OnceLock::new();
    HASH.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Resolve a command name through the hash table (used by command lookup).
/// Entries installed with `hash -p` are honoured here; normal PATH lookups are
/// filled in by `which`.
pub(crate) fn hashed_command(name: &str) -> Option<String> {
    hash_table()
        .lock()
        .unwrap()
        .get(name)
        .map(|(path, _)| path.clone())
}

fn builtin_hash(args: &[String]) -> i32 {
    let mut rc = 0;
    let mut i = 1;
    let mut listing = args.len() == 1;
    while i < args.len() {
        match args[i].as_str() {
            "-r" => hash_table().lock().unwrap().clear(),
            "-p" => {
                i += 1;
                let path = args.get(i).cloned();
                i += 1;
                let name = args.get(i).cloned();
                if let (Some(path), Some(name)) = (path, name) {
                    hash_table()
                        .lock()
                        .unwrap()
                        .insert(name, (path, 0));
                } else {
                    eprintln!("hash: usage: hash [-lr] [-p pathname] [-dt] [name ...]");
                    return 2;
                }
            }
            "-d" => {
                i += 1;
                let name = args.get(i).cloned().unwrap_or_default();
                if hash_table().lock().unwrap().remove(&name).is_none() {
                    eprintln!("hash: {}: not found", name);
                    rc = 1;
                }
            }
            "-t" => {
                i += 1;
                let name = args.get(i).cloned().unwrap_or_default();
                match hash_table().lock().unwrap().get(&name).cloned() {
                    Some((path, _)) => {
                        if args.len() > i + 1 {
                            println!("{}\t{}", name, path);
                        } else {
                            println!("{}", path);
                        }
                    }
                    None => {
                        eprintln!("hash: {}: not found", name);
                        rc = 1;
                    }
                }
            }
            "-l" => {
                listing = true;
                for (idx, name) in hash_table().lock().unwrap().keys().enumerate() {
                    println!("{} {}", idx, name);
                }
            }
            "-v" => listing = true,
            name => match which(name) {
                Ok(path) => {
                    let mut table = hash_table().lock().unwrap();
                    let entry = table.entry(name.to_string()).or_insert((path, 0));
                    entry.1 += 1;
                }
                Err(_) => rc = 1,
            },
        }
        i += 1;
    }
    if listing {
        let table = hash_table().lock().unwrap();
        if table.is_empty() {
            println!("hash: hash table empty");
            return rc;
        }
        println!("hits\tcommand");
        let mut entries: Vec<_> = table.iter().collect();
        entries.sort_by(|a, b| a.0.cmp(b.0));
        for (_, (path, hits)) in entries {
            println!("{}\t{}", hits, path);
        }
    }
    rc
}

fn builtin_caller(args: &[String], vars: &ShellVars) -> i32 {
    if vars.func_depth == 0 {
        return 1;
    }
    if args.len() < 2 {
        // Without an explicit frame bash reports the top-level frame as
        // `1 NULL` and nested frames as `1 <source>`.
        if vars.func_depth == 1 {
            println!("1 NULL");
        } else {
            println!("1 {}", vars.argv0);
        }
        return 0;
    }
    let frame: usize = args[1].parse().unwrap_or(0);
    // `caller N` reports the caller of the Nth enclosing function. Top-level
    // frames are not functions and produce no output (and status 1), like bash.
    if vars.func_depth < 2 || frame >= vars.func_depth - 1 {
        return 1;
    }
    let name = &vars.func_names[vars.func_depth - 2 - frame];
    println!("1 {} {}", name, vars.argv0);
    0
}

fn builtin_ulimit(args: &[String]) -> i32 {
    let mut hard = false;
    let mut soft = false;
    let mut resource = libc::RLIMIT_NOFILE;
    let mut i = 1;
    while i < args.len() {
        let a = args[i].as_str();
        match a {
            "-H" => hard = true,
            "-S" => soft = true,
            "-a" => {
                fn rlim(resource: libc::__rlimit_resource_t, use_hard: bool) -> String {
                    let mut lim: libc::rlimit = unsafe { std::mem::zeroed() };
                    if unsafe { libc::getrlimit(resource, &mut lim) } != 0 {
                        return "0".to_string();
                    }
                    let value = if use_hard { lim.rlim_max } else { lim.rlim_cur };
                    if value == libc::RLIM_INFINITY {
                        "unlimited".to_string()
                    } else {
                        value.to_string()
                    }
                }
                println!(
                    "real-time non-blocking time  (microseconds, -R) {}",
                    rlim(libc::RLIMIT_RTTIME, hard)
                );
                println!("core file size              (blocks, -c) {}", rlim(libc::RLIMIT_CORE, hard));
                println!("data seg size               (kbytes, -d) {}", rlim(libc::RLIMIT_DATA, hard));
                println!("scheduling priority                 (-e) {}", rlim(libc::RLIMIT_NICE, hard));
                println!("file size                   (blocks, -f) {}", rlim(libc::RLIMIT_FSIZE, hard));
                println!("pending signals                     (-i) {}", rlim(libc::RLIMIT_SIGPENDING, hard));
                println!("max locked memory           (kbytes, -l) {}", rlim(libc::RLIMIT_MEMLOCK, hard));
                println!("max memory size             (kbytes, -m) {}", rlim(libc::RLIMIT_RSS, hard));
                println!("open files                          (-n) {}", rlim(libc::RLIMIT_NOFILE, hard));
                println!("pipe size                (512 bytes, -p) {}", "8");
                println!("POSIX message queues         (bytes, -q) {}", rlim(libc::RLIMIT_MSGQUEUE, hard));
                println!("real-time priority                  (-r) {}", rlim(libc::RLIMIT_RTPRIO, hard));
                println!("stack size                  (kbytes, -s) {}", rlim(libc::RLIMIT_STACK, hard));
                println!("cpu time                   (seconds, -t) {}", rlim(libc::RLIMIT_CPU, hard));
                println!("max user processes                  (-u) {}", rlim(libc::RLIMIT_NPROC, hard));
                println!("virtual memory              (kbytes, -v) {}", rlim(libc::RLIMIT_AS, hard));
                println!("file locks                          (-x) {}", rlim(libc::RLIMIT_LOCKS, hard));
                return 0;
            }
            "-n" => resource = libc::RLIMIT_NOFILE,
            "-c" => resource = libc::RLIMIT_CORE,
            "-d" => resource = libc::RLIMIT_DATA,
            "-f" => resource = libc::RLIMIT_FSIZE,
            "-s" => resource = libc::RLIMIT_STACK,
            "-v" => resource = libc::RLIMIT_AS,
            _ => {
                if let Ok(n) = a.parse::<u64>() {
                    unsafe {
                        let mut lim: libc::rlimit = std::mem::zeroed();
                        if libc::getrlimit(resource, &mut lim) != 0 {
                            return 1;
                        }
                        if hard || !soft {
                            lim.rlim_max = n as libc::rlim_t;
                        } else {
                            lim.rlim_cur = n as libc::rlim_t;
                        }
                        if libc::setrlimit(resource, &lim) != 0 {
                            return 1;
                        }
                    }
                    return 0;
                }
            }
        }
        i += 1;
    }
    unsafe {
        let mut lim: libc::rlimit = std::mem::zeroed();
        if libc::getrlimit(resource, &mut lim) != 0 {
            return 1;
        }
        let value = if hard { lim.rlim_max } else { lim.rlim_cur };
        if value == libc::RLIM_INFINITY {
            println!("unlimited");
        } else {
            println!("{}", value);
        }
    }
    0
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

fn declare_quote(s: &str) -> String {
    format!(
        "\"{}\"",
        s.replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('$', "\\$")
            .replace('`', "\\`")
    )
}

fn declare_repr(name: &str, vars: &ShellVars) -> String {
    let mut attrs = String::new();
    if vars.arrays.contains_key(name) {
        attrs.push('a');
    }
    if vars.assoc.contains_key(name) {
        attrs.push('A');
    }
    if vars.has_effective_attr(name, 'i') {
        attrs.push('i');
    }
    if vars.has_effective_attr(name, 'l') {
        attrs.push('l');
    }
    if vars.has_effective_attr(name, 'u') {
        attrs.push('u');
    }
    if vars.has_effective_attr(name, 'c') {
        attrs.push('c');
    }
    if vars.has_effective_attr(name, 't') {
        attrs.push('t');
    }
    if vars.namerefs.contains_key(name) {
        attrs.push('n');
    }
    if vars.is_readonly(name) {
        attrs.push('r');
    }
    if vars.is_exported(name) {
        attrs.push('x');
    }

    // A nameref's declared value is the name it points at, not the value of
    // its target (which may be unset).
    let value = if let Some(target) = vars.namerefs.get(name) {
        declare_quote(target)
    } else if let Some(map) = vars.get_assoc(name) {
        let keys = ShellVars::assoc_keys_ordered(map);
        let parts: Vec<String> = keys
            .iter()
            .map(|k| format!("[{}]={}", k, declare_quote(&map[k])))
            .collect();
        format!("({} )", parts.join(" "))
    } else if let Some(values) = vars.get_array(name) {
        let parts: Vec<String> = values
            .iter()
            .enumerate()
            .filter(|(_, v)| v.as_str() != crate::sfsh::vars::ARRAY_UNSET)
            .map(|(i, v)| format!("[{}]={}", i, declare_quote(v)))
            .collect();
        format!("({})", parts.join(" "))
    } else {
        declare_quote(&vars.get(name).unwrap_or_default())
    };

    if attrs.is_empty() {
        format!("declare -- {}={}", name, value)
    } else {
        format!("declare -{} {}={}", attrs, name, value)
    }
}

fn format_word(w: &crate::sfsh::ast::Word) -> String {
    use crate::sfsh::ast::WordPart;
    let mut out = String::new();
    for part in &w.0 {
        match part {
            WordPart::Lit(s) | WordPart::SQuote(s) => out.push_str(s),
            WordPart::DQuote(parts) => {
                out.push('"');
                for p in parts {
                    out.push_str(&format_word(&crate::sfsh::ast::Word(vec![p.clone()])));
                }
                out.push('"');
            }
            WordPart::Tilde(s) => {
                out.push('~');
                out.push_str(s);
            }
            WordPart::Param(name, _) => {
                out.push('$');
                if name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                    out.push_str(name);
                } else {
                    out.push('{');
                    out.push_str(name);
                    out.push('}');
                }
            }
            WordPart::Cmd(cmd) => {
                out.push_str("$(");
                out.push_str(cmd);
                out.push(')');
            }
            WordPart::Arith(expr) => {
                out.push_str("$((");
                out.push_str(expr);
                out.push_str("))");
            }
            WordPart::ProcSubIn(cmd) => {
                out.push_str("<(");
                out.push_str(cmd);
                out.push(')');
            }
            WordPart::ProcSubOut(cmd) => {
                out.push_str(">(");
                out.push_str(cmd);
                out.push(')');
            }
        }
    }
    out
}

/// Render a function definition in roughly the form used by `declare -f`.
/// The AST does not keep the original source text, so this is a best-effort
/// pretty printer rather than a byte-for-byte copy of the input.
fn format_function(name: &str, body: &AstCommand) -> String {
    use crate::sfsh::ast::Command;
    let body = match body {
        Command::Brace(inner) => inner.as_ref(),
        other => other,
    };
    let inner = format_command_source(body, 1);
    format!("{} () \n{{ \n{}\n}}", name, inner)
}

fn format_command_source(cmd: &AstCommand, depth: usize) -> String {
    use crate::sfsh::ast::{Assignment, Command};
    let pad = "    ".repeat(depth);
    match cmd {
        Command::Empty => String::new(),
        Command::Simple(assignments, words, _redirs) => {
            let mut parts: Vec<String> = assignments
                .iter()
                .map(|a| match a {
                    Assignment::Scalar(n, w) => format!("{}={}", n, format_word(w)),
                    Assignment::ScalarAppend(n, w) => format!("{}+={}", n, format_word(w)),
                    Assignment::Array(n, ws) => format!(
                        "{}=({})",
                        n,
                        ws.iter()
                            .map(format_word)
                            .collect::<Vec<_>>()
                            .join(" ")
                    ),
                    Assignment::ArrayAppend(n, ws) => format!(
                        "{}+=({})",
                        n,
                        ws.iter()
                            .map(format_word)
                            .collect::<Vec<_>>()
                            .join(" ")
                    ),
                })
                .collect();
            parts.extend(words.iter().map(format_word));
            format!("{}{}", pad, parts.join(" "))
        }
        Command::List(items) => {
            let mut out = String::new();
            for (i, (c, op)) in items.iter().enumerate() {
                if i > 0 {
                    out.push('\n');
                }
                out.push_str(&format_command_source(c, depth));
                match op.as_deref() {
                    Some(op @ ("&&" | "||" | "&")) => {
                        out.push(' ');
                        out.push_str(op);
                    }
                    _ => {}
                }
            }
            out
        }
        Command::Brace(body) => format!(
            "{}{{\n{}\n{}}}",
            pad,
            format_command_source(body, depth + 1),
            pad
        ),
        Command::Function(n, body) => format!("{}{}", pad, format_function(n, body)),
        Command::Subshell(body) => format!(
            "{}(\n{}\n{})",
            pad,
            format_command_source(body, depth + 1),
            pad
        ),
        Command::Pipeline(cmds) => {
            let parts: Vec<String> = cmds
                .iter()
                .map(|c| format_command_source(c, 0))
                .collect();
            format!("{}{}", pad, parts.join(" | "))
        }
        Command::Cond(_) => format!("{}[[ ... ]]", pad),
        Command::If(..) | Command::For(..) | Command::Select(..) | Command::CFor(..)
        | Command::While(..) | Command::Until(..) | Command::Case(..) | Command::Coproc(..)
        | Command::Redirect(..) | Command::Not(_) => {
            format!("{}# compound command", pad)
        }
    }
}

fn builtin_declare(args: &[String], vars: &mut ShellVars, funcs: &HashMap<String, AstCommand>) -> i32 {
    let mut i = 1usize;
    let mut enabled = true;
    let mut print = false;
    let mut list_funcs = false;
    let mut print_funcs = false;
    let mut attrs: Vec<char> = Vec::new();
    let mut remove_attrs: Vec<char> = Vec::new();

    while i < args.len() {
        let arg = &args[i];
        if arg == "--" {
            i += 1;
            break;
        }
        // A bare `-` is a name, not an option flag group.
        if arg == "-" {
            break;
        }
        if let Some(flags) = arg.strip_prefix('-') {
            enabled = true;
            for c in flags.chars() {
                match c {
                    'p' => print = true,
                    'F' => list_funcs = true,
                    'f' => print_funcs = true,
                    'g' => {}
                    other => {
                        if !attrs.contains(&other) {
                            attrs.push(other);
                        }
                    }
                }
            }
            i += 1;
            continue;
        }
        if let Some(flags) = arg.strip_prefix('+') {
            enabled = false;
            remove_attrs.extend(flags.chars());
            i += 1;
            continue;
        }
        break;
    }

    if list_funcs || print_funcs {
        let explicit = i < args.len();
        let names: Vec<String> = if explicit {
            args[i..].to_vec()
        } else {
            let mut keys: Vec<String> = funcs.keys().cloned().collect();
            keys.sort();
            keys
        };
        let mut rc = 0;
        for name in names {
            let Some(body) = funcs.get(&name) else {
                if !list_funcs || print_funcs {
                    eprintln!("declare: {}: not a function", name);
                }
                rc = 1;
                continue;
            };
            if print_funcs && !list_funcs {
                println!("{}", format_function(&name, body));
            } else if explicit {
                println!("{}", name);
            } else {
                let ro = if vars.readonly_funcs.contains(&name) { "r" } else { "" };
                println!("declare -f{} {}", ro, name);
            }
        }
        return rc;
    }

    if !enabled {
        for name in &args[i..] {
            for c in &remove_attrs {
                match c {
                    'x' => vars.unexport(name),
                    'r' => {
                        // Bash cannot remove readonly; keep the attribute.
                    }
                    _ => {}
                }
                let entry = vars.var_attrs.entry(name.clone()).or_default();
                entry.retain(|a| a != *c);
            }
        }
        return 0;
    }

    let targets: Vec<String> = if i >= args.len() {
        let mut names: Vec<String> = vars
            .vars
            .keys()
            .chain(vars.exported.keys())
            .chain(vars.exported_unset.iter())
            .chain(vars.arrays.keys())
            .chain(vars.namerefs.keys())
            .cloned()
            .collect();
        names.sort();
        names.dedup();
        names
    } else {
        args[i..].to_vec()
    };

    for arg in targets {
        let (name, mut value) = match arg.split_once('=') {
            Some((k, v)) => (k.to_string(), v.to_string()),
            None => (arg.clone(), String::new()),
        };

        if !print {
            if attrs.contains(&'n') {
                vars.namerefs.insert(name.clone(), value.clone());
            }
            for c in &attrs {
                match c {
                    'a' | 'A' | 'c' | 'i' | 'l' | 'u' | 'n' | 'r' | 't' | 'x' => {
                        vars.add_attr(&name, *c)
                    }
                    _ => {}
                }
            }
            if attrs.contains(&'i') {
                value = crate::sfsh::expand::eval_arith(&value, vars);
            }
            if attrs.contains(&'u') {
                value = value.to_uppercase();
            }
            if attrs.contains(&'l') {
                value = value.to_lowercase();
            }
            if attrs.contains(&'c') {
                value = crate::sfsh::vars::capitalize_value(&value);
            }
            if attrs.contains(&'a') || attrs.contains(&'A') {
                if attrs.contains(&'A') {
                    vars.assoc.entry(name.clone()).or_default();
                } else if !vars.arrays.contains_key(&name) {
                    vars.set_array(&name, Vec::new());
                }
                if value.starts_with('(') && value.ends_with(')') {
                    // `declare -a name=(elem ...)`, `declare -A m=([k]=v ...)`
                    let inner = &value[1..value.len() - 1];
                    if attrs.contains(&'A') {
                        for elem in inner.split_whitespace() {
                            if let Some(rest) = elem.strip_prefix('[') {
                                if let Some((key, val)) = rest.split_once("]=") {
                                    vars.set_assoc_elem(
                                        &name,
                                        key,
                                        val.trim_end_matches(')').trim_matches('"'),
                                    );
                                }
                            }
                        }
                    } else {
                        vars.set_array(&name, Vec::new());
                        let mut next_idx = 0usize;
                        for elem in inner.split_whitespace() {
                            if let Some(rest) = elem.strip_prefix('[') {
                                if let Some((idx_text, val)) = rest.split_once("]=") {
                                    let idx = crate::sfsh::expand::eval_arith(idx_text, vars)
                                        .trim()
                                        .parse::<usize>()
                                        .unwrap_or(next_idx);
                                    let val = val.trim_matches('"').trim_matches('\'');
                                    vars.set_array_elem(&name, idx, val);
                                    next_idx = idx + 1;
                                    continue;
                                }
                            }
                            let val = elem.trim_matches('"').trim_matches('\'');
                            vars.set_array_elem(&name, next_idx, val);
                            next_idx += 1;
                        }
                    }
                } else if !value.is_empty() {
                    if attrs.contains(&'A') {
                        vars.set_assoc_elem(&name, "0", &value);
                    } else {
                        vars.set_array_elem(&name, 0, &value);
                    }
                }
            } else if !attrs.contains(&'n') {
                // An attribute-only declaration does not create a value; bash
                // leaves the scalar unset while recording its attributes.
                if arg.contains('=') {
                    vars.set(&name, &value, attrs.contains(&'x'));
                }
                if attrs.contains(&'x') {
                    vars.export(&name);
                }
            }
            if attrs.contains(&'r') {
                vars.mark_readonly(&name);
            }
        }

        if print {
            // `-` is a special parameter for `$flags`, but `declare -p -`
            // reports it as an unknown declaration name in bash.
            if name == "-" {
                eprintln!("declare: {}: not found", name);
                return 1;
            }
            if vars.get(&name).is_none()
                && !vars.namerefs.contains_key(&name)
                && !vars.arrays.contains_key(&name)
                && !vars.assoc.contains_key(&name)
            {
                eprintln!("declare: {}: not found", name);
                return 1;
            }
            println!("{}", declare_repr(&name, vars));
        } else if i >= args.len() && !arg.contains('=') {
            // Query form with no assignment already printed above.
        }
    }

    0
}

fn builtin_let(args: &[String], vars: &mut ShellVars) -> i32 {
    if args.len() < 2 {
        return 1;
    }
    let mut result = 1;
    for expr in &args[1..] {
        let val = crate::sfsh::expand::eval_arith(expr, vars);
        let n: i64 = val.parse().unwrap_or(0);
        result = if n != 0 { 0 } else { 1 };
    }
    result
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

/// Bash accepts only shell identifiers as the `getopts` destination; array
/// subscripts and non-identifier strings are rejected with a diagnostic.
fn is_getopts_identifier(name: &str) -> bool {
    let bytes = name.as_bytes();
    if bytes.is_empty()
        || !(bytes[0].is_ascii_alphabetic() || bytes[0] == b'_')
    {
        return false;
    }
    bytes[1..]
        .iter()
        .all(|c| c.is_ascii_alphanumeric() || *c == b'_')
}

fn getopts_diagnostic(kind: &str, c: u8) -> Vec<u8> {
    let mut msg = format!("sfsh: {kind} -- ").into_bytes();
    msg.push(c);
    msg.push(b'\n');
    msg
}

/// Publish one `getopts` result and return its status. Parsing state is
/// recorded after the `OPTIND` assignment, which deliberately resets it.
#[allow(clippy::too_many_arguments)]
fn finish_getopts(
    vars: &mut ShellVars,
    varname: &str,
    name: String,
    optarg: Option<String>,
    optind: usize,
    pos: usize,
    status: i32,
    diagnostic: Option<Vec<u8>>,
) -> i32 {
    match optarg {
        Some(value) => vars.set("OPTARG", &value, false),
        None => vars.unset("OPTARG"),
    }
    vars.set(varname, &name, false);
    vars.set("OPTIND", &optind.to_string(), false);
    vars.getopts_pos = pos;
    vars.getopts_optind_written = Some(optind);
    if let Some(msg) = diagnostic {
        let _ = std::io::Write::write_all(&mut std::io::stderr(), &msg);
    }
    status
}

fn builtin_getopts(args: &[String], vars: &mut ShellVars) -> i32 {
    if args.len() < 3 {
        eprintln!("getopts: usage: getopts optstring name [arg ...]");
        return 2;
    }

    let optstring = args[1].clone();
    let varname = args[2].clone();
    if !is_getopts_identifier(&varname) {
        eprintln!("sfsh: getopts: `{varname}': not a valid identifier");
        return 1;
    }
    if vars.is_readonly(&varname) {
        eprintln!("sfsh: {varname}: readonly variable");
        return 2;
    }

    let params: Vec<String> = if args.len() > 3 {
        args[3..].to_vec()
    } else {
        vars.positional.clone()
    };

    let opt_bytes = optstring.as_bytes();
    let silent = opt_bytes.first() == Some(&b':');
    let mut optind = vars
        .get("OPTIND")
        .and_then(|s| s.trim().parse::<usize>().ok())
        .unwrap_or(1);
    if optind == 0 {
        optind = 1;
    }
    // An explicit OPTIND assignment restarts the current argument.
    if vars.getopts_optind_written != Some(optind) {
        vars.getopts_pos = 1;
    }
    let mut pos = vars.getopts_pos.max(1);

    if optind > params.len() + 1 {
        return finish_getopts(vars, &varname, "?".to_string(), None, params.len() + 1, 1, 1, None);
    }

    let result = loop {
        let idx = optind - 1;
        if idx >= params.len() {
            break ("?".to_string(), None, optind, 1, 1, None);
        }

        let arg = params[idx].as_bytes();
        if pos == 1 && (!arg.starts_with(b"-") || arg == b"-" || arg == b"--") {
            if arg == b"--" {
                optind += 1;
            }
            break ("?".to_string(), None, optind, 1, 1, None);
        }
        if pos >= arg.len() {
            optind += 1;
            pos = 1;
            continue;
        }

        // Option letters are bytes: in the C locale bash reports the first
        // byte of a multi-byte character as the offending option.
        let c = arg[pos];
        let opt_name = String::from_utf8_lossy(&[c]).into_owned();
        let mut found = false;
        let mut has_arg = false;
        for (i, &letter) in opt_bytes.iter().enumerate() {
            if letter == c && letter != b':' {
                found = true;
                has_arg = opt_bytes.get(i + 1) == Some(&b':');
                break;
            }
        }

        if !found {
            let (name, value, diagnostic) = if silent {
                ("?", Some(opt_name), None)
            } else {
                ("?", None, Some(getopts_diagnostic("illegal option", c)))
            };
            if pos + 1 < arg.len() {
                pos += 1;
            } else {
                optind += 1;
                pos = 1;
            }
            break (name.to_string(), value, optind, pos, 0, diagnostic);
        }

        if has_arg {
            if pos + 1 < arg.len() {
                let value = String::from_utf8_lossy(&arg[pos + 1..]).into_owned();
                optind += 1;
                pos = 1;
                break (opt_name, Some(value), optind, pos, 0, None);
            }

            optind += 1;
            pos = 1;
            if optind - 1 < params.len() {
                let value = params[optind - 1].clone();
                optind += 1;
                break (opt_name, Some(value), optind, pos, 0, None);
            }
            if silent {
                break (":".to_string(), Some(opt_name), optind, pos, 0, None);
            }
            break (
                "?".to_string(),
                None,
                optind,
                pos,
                0,
                Some(getopts_diagnostic("option requires an argument", c)),
            );
        }

        if pos + 1 < arg.len() {
            pos += 1;
        } else {
            optind += 1;
            pos = 1;
        }
        break (opt_name, None, optind, pos, 0, None);
    };

    let (name, value, optind, pos, status, diagnostic) = result;
    finish_getopts(
        vars, &varname, name, value, optind, pos, status, diagnostic,
    )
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

/// Combined directory stack: the current directory first, then `$DIRSTACK`.
fn dirstack_combined(vars: &ShellVars) -> Vec<String> {
    let mut items = Vec::with_capacity(vars.dir_stack.len() + 1);
    if let Ok(cur) = env::current_dir() {
        items.push(cur.to_string_lossy().into_owned());
    }
    items.extend(vars.dir_stack.iter().cloned());
    items
}

/// Handle `pushd +N`/`pushd -N` and `popd +N`/`popd -N` rotations.
fn dirstack_by_index(spec: &str, vars: &mut ShellVars, push: bool) -> i32 {
    let n = match spec[1..].parse::<usize>() {
        Ok(n) => n,
        Err(_) => return 1,
    };
    let combined = dirstack_combined(vars);
    if combined.is_empty() || n >= combined.len() {
        eprintln!("{}: {}: directory stack index out of range", if push { "pushd" } else { "popd" }, spec);
        return 1;
    }
    let idx = if spec.starts_with('+') {
        n
    } else {
        combined.len() - 1 - n
    };

    if push {
        let target = combined[idx].clone();
        let mut rotated = combined[idx + 1..].to_vec();
        rotated.extend(combined[..idx].iter().cloned());
        let old = env::current_dir().ok();
        if let Err(e) = env::set_current_dir(&target) {
            eprintln!("pushd: {}: {}", target, e);
            return 1;
        }
        if let Some(old) = old {
            vars.set("OLDPWD", &old.to_string_lossy(), true);
        }
        if let Ok(new) = env::current_dir() {
            vars.set("PWD", &new.to_string_lossy(), true);
        }
        vars.dir_stack = rotated;
        sync_dirstack(vars);
        let mut display = vec![target];
        display.extend(vars.dir_stack.iter().cloned());
        println!("{}", display.join(" "));
    } else {
        let target = if idx == 0 { combined.get(1).cloned() } else { None };
        let mut remaining = combined.clone();
        remaining.remove(idx);
        vars.dir_stack = remaining.into_iter().skip(1).collect();
        if let Some(target) = target {
            let old = env::current_dir().ok();
            if let Err(e) = env::set_current_dir(&target) {
                eprintln!("popd: {}: {}", target, e);
                return 1;
            }
            if let Some(old) = old {
                vars.set("OLDPWD", &old.to_string_lossy(), true);
            }
            if let Ok(new) = env::current_dir() {
                vars.set("PWD", &new.to_string_lossy(), true);
            }
        }
        sync_dirstack(vars);
        let mut display = vec![env::current_dir()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default()];
        display.extend(vars.dir_stack.iter().cloned());
        println!("{}", display.join(" "));
    }
    0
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
        if d.len() > 1
            && (d.starts_with('+') || d.starts_with('-'))
            && d[1..].chars().all(|c| c.is_ascii_digit())
        {
            return dirstack_by_index(&d, vars, true);
        }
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
            spec if spec.len() > 1
                && (spec.starts_with('+') || spec.starts_with('-'))
                && spec[1..].chars().all(|c| c.is_ascii_digit()) =>
            {
                return dirstack_by_index(spec, vars, false);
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
            print_signal_table();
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
            print_signal_table();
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

fn print_signal_table() {
    let mut line = String::new();
    let mut count = 0;
    for n in 1..=31 {
        if let Some(name) = signal_name(n) {
            if count == 5 {
                println!("{}", line);
                line.clear();
                count = 0;
            }
            if count > 0 {
                line.push('\t');
            }
            line.push_str(&format!("{:2}) SIG{}", n, name));
            count += 1;
        }
    }
    if !line.is_empty() {
        println!("{}", line);
    }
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
    let mut verbose = false;
    let mut clear = false;
    for arg in args.iter().skip(1) {
        match arg.as_str() {
            "-c" => clear = true,
            "-v" => verbose = true,
            "-p" => verbose = false,
            "-l" => {}
            "--" => {}
            _ => {}
        }
    }
    if clear {
        vars.dir_stack.clear();
        sync_dirstack(vars);
        return 0;
    }

    let mut items = Vec::new();
    if let Ok(cur) = env::current_dir() {
        items.push(cur.to_string_lossy().to_string());
    }
    items.extend(vars.dir_stack.iter().cloned());

    if verbose {
        for (idx, item) in items.iter().enumerate() {
            println!(" {:<2} {}", idx, item);
        }
    } else {
        println!("{}", items.join(" "));
    }
    0
}
