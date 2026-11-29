use crate::sfsh::ast::{CaseSep, Command as AstCommand, Redirect, Word, WordPart};
use crate::sfsh::builtin::{run_builtin, start_coproc, test_var_is_set};
use crate::sfsh::expand::{
    expand_assignment, expand_part_text, expand_word, match_glob_with, ESCAPED_AMP,
};
use crate::sfsh::job::JobTable;
use crate::sfsh::vars::ShellVars;
use nix::errno::Errno;
use nix::sys::wait::{waitpid, WaitPidFlag, WaitStatus};
use nix::unistd::{fork, getpgrp, ForkResult, Pid};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::ffi::CString;
use std::fs::{File, OpenOptions};
use std::io::Read;
use std::os::unix::io::{FromRawFd, IntoRawFd, RawFd};
use std::os::unix::process::CommandExt;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExecResult {
    Value(i32),
    Return(i32),
    Break(usize),
    Continue(usize),
    Exit(i32),
}

fn is_interactive() -> bool {
    unsafe { libc::isatty(libc::STDIN_FILENO) != 0 }
}

/// Keeps `loop_depth` balanced even when a loop exits via `return`/`exit`.
struct LoopDepthGuard(*mut ShellVars);

impl LoopDepthGuard {
    fn enter(vars: &mut ShellVars) -> Self {
        vars.loop_depth += 1;
        Self(vars as *mut ShellVars)
    }
}

impl Drop for LoopDepthGuard {
    fn drop(&mut self) {
        unsafe {
            (*self.0).loop_depth -= 1;
        }
    }
}

thread_local! {
static PROCSUB_SCOPES: RefCell<Vec<Vec<(RawFd, Pid)>>> = RefCell::new(Vec::new());
}

fn procsub_scope_start() {
    PROCSUB_SCOPES.with(|s| s.borrow_mut().push(Vec::new()));
}

fn procsub_scope_end(blocking: bool) {
    let entries = PROCSUB_SCOPES.with(|s| s.borrow_mut().pop().unwrap_or_default());
    for (fd, pid) in entries {
        unsafe {
            libc::close(fd);
        }
        if blocking {
            let _ = wait_nointr(pid, None, || {});
        } else {
            let _ = wait_nointr(pid, Some(WaitPidFlag::WNOHANG), || {});
        }
    }
}

fn procsub_register(fd: RawFd, pid: Pid) {
    PROCSUB_SCOPES.with(|s| {
        let mut b = s.borrow_mut();
        if b.is_empty() {
            b.push(Vec::new());
        }
        if let Some(v) = b.last_mut() {
            v.push((fd, pid));
        }
    });
}

pub fn spawn_procsub(
    cmd: &str,
    is_in: bool,
    vars: &mut ShellVars,
    aliases: &HashMap<String, String>,
    funcs: &HashMap<String, AstCommand>,
) -> String {
    let mut fds = [0i32; 2];
    unsafe {
        libc::pipe(fds.as_mut_ptr());
    }
    let shell_pgid = getpgrp().as_raw();
    match unsafe { fork() } {
        Ok(ForkResult::Child) => {
            unsafe {
                if is_in {
                    libc::close(fds[0]);
                    libc::dup2(fds[1], 1);
                    libc::close(fds[1]);
                } else {
                    libc::close(fds[1]);
                    libc::dup2(fds[0], 0);
                    libc::close(fds[0]);
                }
                libc::setpgid(0, 0);
            }
            let mut child_aliases = aliases.clone();
            let mut child_funcs = funcs.clone();
            let mut child_jobs = JobTable::new();
            let code = execute_script(
                cmd,
                vars,
                &mut child_aliases,
                &mut child_funcs,
                &mut child_jobs,
                shell_pgid,
            );
            let _ = std::io::Write::flush(&mut std::io::stdout());
            shell_exit(code);
        }
        Ok(ForkResult::Parent { child }) => {
            let fd = if is_in {
                unsafe {
                    libc::close(fds[1]);
                }
                fds[0]
            } else {
                unsafe {
                    libc::close(fds[0]);
                }
                fds[1]
            };
            procsub_register(fd, child);
            format!("/dev/fd/{}", fd)
        }
        Err(_) => "/dev/null".to_string(),
    }
}

pub fn shell_exit(code: i32) -> ! {
    let _ = std::io::Write::flush(&mut std::io::stdout());
    let _ = std::io::Write::flush(&mut std::io::stderr());
    std::process::exit(code);
}

static EXIT_TRAP_DONE: AtomicBool = AtomicBool::new(false);
static ERR_TRAP_RUNNING: AtomicBool = AtomicBool::new(false);
static DEBUG_TRAP_RUNNING: AtomicBool = AtomicBool::new(false);
static RETURN_TRAP_RUNNING: AtomicBool = AtomicBool::new(false);
/// Nesting depth of `source`/`.` calls. A `return` in a sourced file unwinds
/// that file but must not be reported as an error like a top-level `return`.
static SOURCE_DEPTH: AtomicUsize = AtomicUsize::new(0);

pub fn enter_source() {
    SOURCE_DEPTH.fetch_add(1, Ordering::SeqCst);
}

pub fn leave_source() {
    SOURCE_DEPTH.fetch_sub(1, Ordering::SeqCst);
}

fn in_source() -> bool {
    SOURCE_DEPTH.load(Ordering::SeqCst) > 0
}

/// Run a DEBUG or RETURN trap, guarding against re-entry from the trap body.
fn run_hook_trap(
    name: &str,
    func_name: Option<&str>,
    guard: &AtomicBool,
    vars: &mut ShellVars,
    aliases: &mut HashMap<String, String>,
    funcs: &mut HashMap<String, AstCommand>,
    jobs: &mut JobTable,
    shell_pgid: i32,
) {
    let Some(cmd) = crate::sfsh::builtin::get_trap_command(name) else {
        return;
    };
    // A RETURN trap only runs on function return when functrace is set, or
    // when it was registered while this function was active. DEBUG traps are
    // unaffected by either condition.
    if name == "RETURN" {
        let functrace = vars.opts.get(&'T').copied().unwrap_or(false);
        let registered_in_func = func_name
            .map(crate::sfsh::builtin::return_trap_registered_for)
            .unwrap_or(false);
        if !functrace && !registered_in_func {
            return;
        }
    }
    if guard.swap(true, Ordering::SeqCst) {
        return;
    }
    let saved_status = vars.last_status;
    let saved_in_trap = vars.in_trap_body;
    vars.in_trap_body = true;
    let _ = execute_script(&cmd, vars, aliases, funcs, jobs, shell_pgid);
    vars.in_trap_body = saved_in_trap;
    vars.last_status = saved_status;
    guard.store(false, Ordering::SeqCst);
}

/// Run an ERR trap for a failed simple command, unless bash would suppress it.
fn maybe_run_err_trap(
    status: i32,
    vars: &mut ShellVars,
    aliases: &mut HashMap<String, String>,
    funcs: &mut HashMap<String, AstCommand>,
    jobs: &mut JobTable,
    shell_pgid: i32,
) {
    if status == 0 || vars.suppress_err || EXIT_TRAP_DONE.load(Ordering::SeqCst) {
        return;
    }
    // Without `errtrace` an ERR trap is not inherited by functions; it only
    // fires for the failed function call in the caller.
    if vars.func_depth > 0 && !vars.opts.get(&'E').copied().unwrap_or(false) {
        return;
    }
    let Some(cmd) = crate::sfsh::builtin::get_trap_command("ERR") else {
        return;
    };
    if ERR_TRAP_RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }
    let saved_status = vars.last_status;
    let saved_in_trap = vars.in_trap_body;
    vars.last_status = status;
    vars.in_trap_body = true;
    let _ = execute_script(&cmd, vars, aliases, funcs, jobs, shell_pgid);
    vars.in_trap_body = saved_in_trap;
    vars.last_status = saved_status;
    ERR_TRAP_RUNNING.store(false, Ordering::SeqCst);
}

/// Run an EXIT trap once per shell process (forked children get their own flag).
pub fn run_exit_trap_once(
    vars: &mut ShellVars,
    aliases: &mut HashMap<String, String>,
    funcs: &mut HashMap<String, AstCommand>,
    jobs: &mut JobTable,
    shell_pgid: i32,
) {
    if EXIT_TRAP_DONE.swap(true, Ordering::SeqCst) {
        return;
    }
    if let Some(cmd) = crate::sfsh::builtin::get_trap_command("EXIT") {
        let saved_in_trap = vars.in_trap_body;
        vars.in_trap_body = true;
        let _ = execute_script(&cmd, vars, aliases, funcs, jobs, shell_pgid);
        vars.in_trap_body = saved_in_trap;
    }
}

/// Deliver signals caught by the self-pipe handler to their registered traps.
/// `$?` is preserved across the trap, as in POSIX shells.
pub fn run_pending_traps(
    vars: &mut ShellVars,
    aliases: &mut HashMap<String, String>,
    funcs: &mut HashMap<String, AstCommand>,
    jobs: &mut JobTable,
    shell_pgid: i32,
) {
    if !crate::sfsh::signal::has_pending_traps() {
        return;
    }
    let saved_status = vars.last_status;
    let saved_in_trap = vars.in_trap_body;
    vars.in_trap_body = true;
    for sig in crate::sfsh::signal::take_pending_traps() {
        let name = crate::sfsh::builtin::trap_signal_name(sig);
        if let Some(cmd) = crate::sfsh::builtin::get_trap_command(&name) {
            let _ = execute_script(&cmd, vars, aliases, funcs, jobs, shell_pgid);
        }
    }
    vars.in_trap_body = saved_in_trap;
    vars.last_status = saved_status;
}

/// Wait for `pid`, retrying when a trapped signal interrupts the wait.
///
/// `on_interrupt` is called before each attempt so traps caught just before
/// entering `waitpid` are delivered too, and again after an EINTR. This keeps
/// a trapped signal from turning a foreground wait into a panic or leaving
/// the trap pending until long after the child has exited.
fn wait_nointr<F>(
    pid: Pid,
    flags: Option<WaitPidFlag>,
    mut on_interrupt: F,
) -> Result<WaitStatus, Errno>
where
    F: FnMut(),
{
    loop {
        on_interrupt();
        match waitpid(pid, flags) {
            Err(Errno::EINTR) => continue,
            result => return result,
        }
    }
}

struct SavedFd {
    target: RawFd,
    saved: RawFd,
}

fn save_fds(redirs: &[Redirect]) -> Vec<SavedFd> {
    let mut saved = Vec::new();
    let mut targets = HashSet::new();
    for redir in redirs {
        let mut to_save: Vec<RawFd> = Vec::new();
        match redir {
            Redirect::HereString(fd, _) => to_save.push(fd.unwrap_or(0) as RawFd),
            Redirect::OutErr(_) | Redirect::OutErrAppend(_) => {
                to_save.push(1);
                to_save.push(2);
            }
            Redirect::In(fd, _) => to_save.push(fd.unwrap_or(0) as RawFd),
            Redirect::Out(fd, _) | Redirect::Clobber(fd, _) => {
                to_save.push(fd.unwrap_or(1) as RawFd)
            }
            Redirect::Append(fd, _) => to_save.push(fd.unwrap_or(1) as RawFd),
            Redirect::Here(fd, _, _, _, _) => to_save.push(fd.unwrap_or(0) as RawFd),
            Redirect::DupIn(fd, _) => to_save.push(fd.unwrap_or(0) as RawFd),
            Redirect::DupOut(fd, _) => to_save.push(fd.unwrap_or(1) as RawFd),
            Redirect::ReadWrite(fd, _) => to_save.push(fd.unwrap_or(0) as RawFd),
        }
        for target in to_save {
            if targets.insert(target) {
                unsafe {
                    let duped = libc::dup(target);
                    if duped >= 0 {
                        saved.push(SavedFd {
                            target,
                            saved: duped,
                        });
                    }
                }
            }
        }
    }
    saved
}

fn restore_fds(saved: &[SavedFd]) {
    for s in saved {
        unsafe {
            libc::dup2(s.saved, s.target);
            libc::close(s.saved);
        }
    }
}

/// Index (within a `${...}` body) at which the replacement text begins.
/// The body includes the operator slash, an optional second slash for `//`,
/// an optional `#`/`%` anchor and the pattern up to the next separator slash.
fn replacement_start(body: &[char]) -> Option<usize> {
    let op = body.iter().position(|&c| c == '/')? + 1;
    let mut i = op;
    if body.get(i) == Some(&'/') {
        i += 1;
    }
    if matches!(body.get(i), Some('#') | Some('%')) {
        i += 1;
    }
    let mut nested = 0usize;
    let mut bracket = false;
    while i < body.len() {
        match body[i] {
            '\\' => i += 2,
            '$' if body.get(i + 1) == Some(&'{') => {
                nested += 1;
                i += 2;
            }
            '}' if nested > 0 => {
                nested -= 1;
                i += 1;
            }
            '[' if nested == 0 => {
                bracket = true;
                i += 1;
            }
            ']' if nested == 0 && bracket => {
                bracket = false;
                i += 1;
            }
            '/' if nested == 0 && !bracket => return Some(i + 1),
            _ => i += 1,
        }
    }
    None
}

/// Replace `\&` in the replacement part of `${var/pat/repl}` with a marker
/// that survives the lexer's escape handling, so `expand.rs` can distinguish
/// it from an unescaped `&` (which stands for the matched text).
fn protect_replacement_amps(body: &[char]) -> String {
    let Some(start) = replacement_start(body) else {
        return body.iter().collect();
    };
    let mut out: String = body[..start].iter().collect();
    let mut i = start;
    while i < body.len() {
        if body[i] == '\\' && body.get(i + 1) == Some(&'&') {
            out.push(ESCAPED_AMP);
            i += 2;
        } else {
            out.push(body[i]);
            i += 1;
        }
    }
    out
}

/// Walk script text and protect escaped ampersands inside parameter
/// substitution replacements before the lexer sees them.
fn protect_param_replacement_amps(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    let mut in_single = false;
    let mut in_double = false;
    while i < chars.len() {
        let c = chars[i];
        if c == '\'' && !in_double {
            in_single = !in_single;
        } else if c == '"' && !in_single {
            in_double = !in_double;
        } else if !in_single && c == '$' && chars.get(i + 1) == Some(&'{') {
            // An escaped `\${...}` is literal text, not a substitution.
            let mut backslashes = 0;
            let mut k = i;
            while k > 0 && chars[k - 1] == '\\' {
                backslashes += 1;
                k -= 1;
            }
            if backslashes % 2 == 0 {
                let mut depth = 1usize;
                let mut j = i + 2;
                while j < chars.len() && depth > 0 {
                    if chars[j] == '$' && chars.get(j + 1) == Some(&'{') {
                        depth += 1;
                        j += 2;
                        continue;
                    }
                    if chars[j] == '}' {
                        depth -= 1;
                    }
                    j += 1;
                }
                if depth == 0 {
                    out.push_str("${");
                    out.push_str(&protect_replacement_amps(&chars[i + 2..j - 1]));
                    out.push('}');
                    i = j;
                    continue;
                }
            }
        }
        out.push(c);
        i += 1;
    }
    out
}

fn has_extglob_pattern(line: &str) -> bool {
    let bytes = line.as_bytes();
    let mut quote = None;
    let mut escaped = false;
    let mut cond_depth = 0usize;
    let mut i = 0usize;
    while i < bytes.len() {
        let c = bytes[i];
        if escaped {
            escaped = false;
            i += 1;
            continue;
        }
        if c == b'\\' {
            escaped = true;
            i += 1;
            continue;
        }
        if let Some(q) = quote {
            if c == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        if c == b'\'' || c == b'"' {
            quote = Some(c);
            i += 1;
            continue;
        }
        if c == b'[' && bytes.get(i + 1) == Some(&b'[') {
            cond_depth += 1;
            i += 2;
            continue;
        }
        if c == b']' && bytes.get(i + 1) == Some(&b']') && cond_depth > 0 {
            cond_depth -= 1;
            i += 2;
            continue;
        }
        if cond_depth == 0
            && matches!(c, b'@' | b'!' | b'+' | b'?' | b'*')
            && bytes.get(i + 1) == Some(&b'(')
        {
            return true;
        }
        i += 1;
    }
    false
}

fn escape_disabled_extglob_in_params(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'$' && bytes.get(i + 1) == Some(&b'{') {
            let start = i;
            let mut depth = 0usize;
            let mut end = bytes.len();
            let mut j = i + 1;
            while j < bytes.len() {
                match bytes[j] {
                    b'{' => depth += 1,
                    b'}' => {
                        depth -= 1;
                        if depth == 0 {
                            end = j + 1;
                            break;
                        }
                    }
                    _ => {}
                }
                j += 1;
            }
            let body = &input[start..end];
            let escaped = body
                .replace("+(", "\\+(")
                .replace("@(", "\\@(")
                .replace("!(", "\\!(")
                .replace("?(", "\\?(")
                .replace("*(", "\\*(");
            out.push_str(&escaped);
            i = end;
            continue;
        }
        let ch = input[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn extglob_for_parse(input: &str, vars: &ShellVars) -> bool {
    let mut enabled = vars.shopt_opts.get("extglob").copied().unwrap_or(false);
    for line in input.lines() {
        if has_extglob_pattern(line) {
            return enabled;
        }
        let trimmed = line.trim();
        if trimmed.contains("shopt -s extglob") || trimmed.contains("shopt --set extglob") {
            enabled = true;
        } else if trimmed.contains("shopt -u extglob") || trimmed.contains("shopt --unset extglob")
        {
            enabled = false;
        }
    }
    enabled
}

pub fn execute_script(
    input: &str,
    vars: &mut ShellVars,
    aliases: &mut HashMap<String, String>,
    funcs: &mut HashMap<String, AstCommand>,
    jobs: &mut JobTable,
    shell_pgid: i32,
) -> i32 {
    let extglob = extglob_for_parse(input, vars);
    let protected = protect_param_replacement_amps(input);
    let source = if extglob {
        protected
    } else {
        escape_disabled_extglob_in_params(&protected)
    };
    let tokens = crate::sfsh::lexer::lex_with_extglob(&source, extglob);
    let mut parser = crate::sfsh::parser::Parser::new(tokens);
    let ast = parser.parse();

    if let Some(err) = parser.error() {
        if std::env::var_os("SFSH_DEBUG").is_some() {
            if let Ok(mut f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open("/tmp/sfsh-parse-error.log")
            {
                use std::io::Write;
                let _ = writeln!(f, "ERROR {}", err);
                let _ = writeln!(f, "INPUT {}", input);
            }
        }
        eprintln!("sfsh: syntax error: {}", err);
        return 2;
    }

    let result = execute_command(&ast, vars, aliases, funcs, jobs, shell_pgid, false, None);
    run_pending_traps(vars, aliases, funcs, jobs, shell_pgid);
    if vars.nounset_error {
        vars.nounset_error = false;
        run_exit_trap_once(vars, aliases, funcs, jobs, shell_pgid);
        shell_exit(127);
    }
    if vars.bad_subst_error {
        vars.bad_subst_error = false;
        run_exit_trap_once(vars, aliases, funcs, jobs, shell_pgid);
        shell_exit(1);
    }
    if vars.glob_error {
        vars.glob_error = false;
        run_exit_trap_once(vars, aliases, funcs, jobs, shell_pgid);
        shell_exit(1);
    }
    if vars.arith_error {
        vars.arith_error = false;
        vars.arith_div_zero = None;
        vars.arith_exponent_error = None;
        vars.arith_base_error = None;
        run_exit_trap_once(vars, aliases, funcs, jobs, shell_pgid);
        shell_exit(1);
    }

    match result {
        ExecResult::Value(v) | ExecResult::Return(v) => v,
        ExecResult::Exit(v) => {
            // An EXIT trap sees the status passed to `exit` as `$?`.
            vars.last_status = v;
            run_exit_trap_once(vars, aliases, funcs, jobs, shell_pgid);
            shell_exit(v)
        }
        ExecResult::Break(_) => {
            eprintln!("sfsh: break: only meaningful in a loop");
            1
        }
        ExecResult::Continue(_) => {
            eprintln!("sfsh: continue: only meaningful in a loop");
            1
        }
    }
}

pub fn execute_script_capture(
    input: &str,
    vars: &mut ShellVars,
    aliases: &HashMap<String, String>,
    funcs: &HashMap<String, AstCommand>,
) -> Result<String, String> {
    let shell_pgid = getpgrp().as_raw();
    let mut fds = [0i32; 2];
    unsafe {
        libc::pipe(fds.as_mut_ptr());
    }
    match unsafe { fork() } {
        Ok(ForkResult::Child) => {
            unsafe {
                libc::close(fds[0]);
                libc::dup2(fds[1], 1);
                libc::close(fds[1]);
                libc::setpgid(0, 0);
            }

            let mut child_aliases = aliases.clone();
            let mut child_funcs = funcs.clone();
            let mut child_jobs = JobTable::new();
            procsub_scope_start();
            let special = crate::sfsh::expand::read_cmd_substitution(
                input,
                vars,
                &child_aliases,
                &child_funcs,
            );
            procsub_scope_end(true);
            if let Some(contents) = special {
                print!("{}", contents);
                shell_exit(0);
            }
            let code = execute_script(
                input,
                vars,
                &mut child_aliases,
                &mut child_funcs,
                &mut child_jobs,
                shell_pgid,
            );
            let _ = std::io::Write::flush(&mut std::io::stdout());
            shell_exit(code);
        }
        Ok(ForkResult::Parent { child }) => {
            unsafe {
                libc::close(fds[1]);
            }
            let mut output = String::new();
            let mut file = unsafe { File::from_raw_fd(fds[0]) };
            file.read_to_string(&mut output).ok();
            if output.contains('\0') {
                let line = vars.get("LINENO").unwrap_or_else(|| "1".to_string());
                eprintln!(
                    "sfsh: line {line}: warning: command substitution: ignored null byte in input"
                );
                output.retain(|c| c != '\0');
            }
            let status = wait_nointr(child, None, || {})
                .map(extract_status)
                .unwrap_or(1);
            // The child's variable state is private; hand only the command
            // substitution's exit status back to the parent.
            vars.last_cmdsub_status = Some(status);
            Ok(output)
        }
        Err(e) => Err(e.to_string()),
    }
}

pub fn execute_command(
    cmd: &AstCommand,
    vars: &mut ShellVars,
    aliases: &mut HashMap<String, String>,
    funcs: &mut HashMap<String, AstCommand>,
    jobs: &mut JobTable,
    shell_pgid: i32,
    background: bool,
    pgid: Option<Pid>,
) -> ExecResult {
    if let AstCommand::Simple(assignments, words, redirs) = cmd {
        if has_time_prefix(words) {
            let inner = AstCommand::Simple(
                assignments.clone(),
                words[1..].to_vec(),
                redirs.clone(),
            );
            return execute_timed_command(&inner, vars, aliases, funcs, jobs, shell_pgid);
        }
    }
    match cmd {
        AstCommand::Empty => ExecResult::Value(0),
        AstCommand::Simple(assignments, words, redirs) => execute_simple_scoped(
            assignments,
            words,
            redirs,
            vars,
            aliases,
            funcs,
            jobs,
            shell_pgid,
            background,
            pgid,
        ),
        AstCommand::Pipeline(cmds) => {
            execute_pipeline(cmds, vars, aliases, funcs, jobs, shell_pgid, background)
        }
        AstCommand::List(list) => execute_list(list, vars, aliases, funcs, jobs, shell_pgid),
        AstCommand::If(cond, then_, else_) => {
            let old_e = vars.opts.get(&'e').copied().unwrap_or(false);
            let old_suppress = vars.suppress_err;
            vars.set_opt('e', false);
            vars.suppress_err = true;
            let st =
                match execute_command(cond, vars, aliases, funcs, jobs, shell_pgid, false, None) {
                    ExecResult::Value(v) => v,
                    ExecResult::Return(v) => return ExecResult::Return(v),
                    ExecResult::Exit(v) => return ExecResult::Exit(v),
                    other => return other,
                };
            vars.set_opt('e', old_e);
            vars.suppress_err = old_suppress;
            vars.last_status = st;
            if st == 0 {
                execute_command(then_, vars, aliases, funcs, jobs, shell_pgid, false, None)
            } else if let Some(e) = else_ {
                execute_command(e, vars, aliases, funcs, jobs, shell_pgid, false, None)
            } else {
                ExecResult::Value(0)
            }
        }
        AstCommand::For(var, words, body) => {
            let mut last = 0;
            let mut expanded: Vec<String> = Vec::new();
            for w in words {
                expanded.extend(expand_word(w, vars, aliases, funcs));
            }
            let items: Vec<String> = if expanded.is_empty() {
                vars.positional.clone()
            } else {
                expanded
            };
            let _loop_guard = LoopDepthGuard::enter(vars);
            for val in items {
                if vars.noexec_stop {
                    break;
                }
                vars.set(var, &val, false);
                match execute_command(body, vars, aliases, funcs, jobs, shell_pgid, false, None) {
                    ExecResult::Break(n) if n <= 1 => break,
                    ExecResult::Break(n) => return ExecResult::Break(n - 1),
                    ExecResult::Continue(n) if n <= 1 => continue,
                    ExecResult::Continue(n) => return ExecResult::Continue(n - 1),
                    ExecResult::Return(v) => return ExecResult::Return(v),
                    ExecResult::Exit(v) => return ExecResult::Exit(v),
                    ExecResult::Value(v) => last = v,
                }
            }
            ExecResult::Value(last)
        }
        AstCommand::Select(var, words, body) => {
            let mut expanded: Vec<String> = Vec::new();
            for w in words {
                expanded.extend(expand_word(w, vars, aliases, funcs));
            }
            let items: Vec<String> = if expanded.is_empty() {
                vars.positional.clone()
            } else {
                expanded
            };
            let mut last = 0;
            let mut line = String::new();
            let _loop_guard = LoopDepthGuard::enter(vars);
            loop {
                if vars.noexec_stop {
                    break;
                }
                for (i, item) in items.iter().enumerate() {
                    eprintln!("{}) {}", i + 1, item);
                }
                let ps3 = vars.get("PS3").unwrap_or_else(|| "#? ".to_string());
                eprint!("{}", ps3);
                let _ = std::io::Write::flush(&mut std::io::stderr());
                line.clear();
                use std::io::BufRead;
                let read = std::io::stdin().lock().read_line(&mut line).unwrap_or(0);
                if read == 0 {
                    // Bash terminates the prompt with a newline on stdout when
                    // `select` runs out of input.
                    println!();
                    return ExecResult::Value(1);
                }
                let choice = line.trim();
                if choice.is_empty() {
                    continue;
                }
                let idx: usize = match choice.parse::<usize>() {
                    Ok(n) if n >= 1 && n <= items.len() => n - 1,
                    _ => continue,
                };
                vars.set(var, &items[idx], false);
                match execute_command(body, vars, aliases, funcs, jobs, shell_pgid, false, None) {
                    ExecResult::Break(n) if n <= 1 => break,
                    ExecResult::Break(n) => return ExecResult::Break(n - 1),
                    ExecResult::Continue(n) if n <= 1 => continue,
                    ExecResult::Continue(n) => return ExecResult::Continue(n - 1),
                    ExecResult::Return(v) => return ExecResult::Return(v),
                    ExecResult::Exit(v) => return ExecResult::Exit(v),
                    ExecResult::Value(v) => last = v,
                }
            }
            ExecResult::Value(last)
        }
        AstCommand::CFor(init, cond, step, body) => {
            // Like `while`, the loop's status is the status of the last body
            // command, or zero if no body command ran (including when the
            // loop exits via `break`/`continue`). The arithmetic header
            // expressions only control iteration; their values are not the
            // loop's exit status.
            let mut last = 0;
            if let Some(expr) = init {
                let _ = crate::sfsh::expand::eval_arith(expr, vars);
            }
            let _loop_guard = LoopDepthGuard::enter(vars);
            loop {
                if vars.noexec_stop {
                    break;
                }
                if let Some(expr) = cond {
                    let value = crate::sfsh::expand::eval_arith(expr, vars);
                    let n: i64 = value.parse().unwrap_or(0);
                    if n == 0 {
                        break;
                    }
                }
                let mut continue_loop = false;
                match execute_command(body, vars, aliases, funcs, jobs, shell_pgid, false, None) {
                    // `break` and `continue` are successful commands: when
                    // they end an iteration, the loop's status is zero even
                    // if earlier body commands in this iteration failed.
                    ExecResult::Break(n) if n <= 1 => {
                        last = 0;
                        break;
                    }
                    ExecResult::Break(n) => return ExecResult::Break(n - 1),
                    ExecResult::Continue(n) if n <= 1 => {
                        last = 0;
                        continue_loop = true;
                    }
                    ExecResult::Continue(n) => return ExecResult::Continue(n - 1),
                    ExecResult::Return(v) => return ExecResult::Return(v),
                    ExecResult::Exit(v) => return ExecResult::Exit(v),
                    ExecResult::Value(v) => {
                        last = v;
                        vars.last_status = v;
                    }
                }
                if let Some(expr) = step {
                    let _ = crate::sfsh::expand::eval_arith(expr, vars);
                }
                if continue_loop {
                    continue;
                }
            }
            vars.last_status = last;
            ExecResult::Value(last)
        }
        AstCommand::Coproc(name, body) => {
            let command = coproc_command_text(body, vars);
            ExecResult::Value(start_coproc(name.as_deref(), &command, vars))
        }
        AstCommand::While(cond, body) => {
            let mut last = 0;
            let _loop_guard = LoopDepthGuard::enter(vars);
            loop {
                if vars.noexec_stop {
                    break;
                }
                let old_e = vars.opts.get(&'e').copied().unwrap_or(false);
                let old_suppress = vars.suppress_err;
                vars.set_opt('e', false);
                vars.suppress_err = true;
                let st = match execute_command(
                    cond, vars, aliases, funcs, jobs, shell_pgid, false, None,
                ) {
                    ExecResult::Value(v) => v,
                    ExecResult::Return(v) => return ExecResult::Return(v),
                    ExecResult::Exit(v) => return ExecResult::Exit(v),
                    other => return other,
                };
                vars.set_opt('e', old_e);
                vars.suppress_err = old_suppress;
                vars.last_status = st;
                if st != 0 {
                    break;
                }
                match execute_command(body, vars, aliases, funcs, jobs, shell_pgid, false, None) {
                    ExecResult::Break(n) if n <= 1 => break,
                    ExecResult::Break(n) => return ExecResult::Break(n - 1),
                    ExecResult::Continue(n) if n <= 1 => continue,
                    ExecResult::Continue(n) => return ExecResult::Continue(n - 1),
                    ExecResult::Return(v) => return ExecResult::Return(v),
                    ExecResult::Exit(v) => return ExecResult::Exit(v),
                    ExecResult::Value(v) => last = v,
                }
            }
            ExecResult::Value(last)
        }
        AstCommand::Until(cond, body) => {
            let mut last = 0;
            let _loop_guard = LoopDepthGuard::enter(vars);
            loop {
                if vars.noexec_stop {
                    break;
                }
                let old_e = vars.opts.get(&'e').copied().unwrap_or(false);
                let old_suppress = vars.suppress_err;
                vars.set_opt('e', false);
                vars.suppress_err = true;
                let st = match execute_command(
                    cond, vars, aliases, funcs, jobs, shell_pgid, false, None,
                ) {
                    ExecResult::Value(v) => v,
                    ExecResult::Return(v) => return ExecResult::Return(v),
                    ExecResult::Exit(v) => return ExecResult::Exit(v),
                    other => return other,
                };
                vars.set_opt('e', old_e);
                vars.suppress_err = old_suppress;
                vars.last_status = st;
                if st == 0 {
                    break;
                }
                match execute_command(body, vars, aliases, funcs, jobs, shell_pgid, false, None) {
                    ExecResult::Break(n) if n <= 1 => break,
                    ExecResult::Break(n) => return ExecResult::Break(n - 1),
                    ExecResult::Continue(n) if n <= 1 => continue,
                    ExecResult::Continue(n) => return ExecResult::Continue(n - 1),
                    ExecResult::Return(v) => return ExecResult::Return(v),
                    ExecResult::Exit(v) => return ExecResult::Exit(v),
                    ExecResult::Value(v) => last = v,
                }
            }
            ExecResult::Value(last)
        }
        AstCommand::Case(word, arms) => {
            let val = expand_assignment(word, vars, aliases, funcs);
            let mut last = 0;
            let mut force_next = false;

            for (pats, cmd, sep) in arms {
                if vars.noexec_stop {
                    break;
                }
                let mut run = force_next;
                force_next = false;

                if !run {
                    for pat in pats {
                        let p = expand_assignment(pat, vars, aliases, funcs);
                        if match_glob_with(&p, &val, vars.shopt("nocasematch")) {
                            run = true;
                            break;
                        }
                    }
                }

                if !run {
                    continue;
                }

                match execute_command(cmd, vars, aliases, funcs, jobs, shell_pgid, false, None) {
                    ExecResult::Value(v) => last = v,
                    ExecResult::Return(v) => return ExecResult::Return(v),
                    ExecResult::Exit(v) => return ExecResult::Exit(v),
                    other => return other,
                }

                match sep {
                    CaseSep::Break => return ExecResult::Value(last),
                    CaseSep::Fallthrough => force_next = true,
                    CaseSep::TestNext => {}
                }
            }

            ExecResult::Value(last)
        }
        AstCommand::Function(name, body) => {
            funcs.insert(name.clone(), *body.clone());
            ExecResult::Value(0)
        }
        AstCommand::Subshell(body) => match unsafe { fork() } {
            Ok(ForkResult::Child) => {
                let code = match execute_command(
                    body, vars, aliases, funcs, jobs, shell_pgid, false, pgid,
                ) {
                    ExecResult::Value(v) | ExecResult::Return(v) | ExecResult::Exit(v) => v,
                    _ => 0,
                };
                if let Some(trap_cmd) = crate::sfsh::builtin::get_trap_command("EXIT") {
                    let _ = execute_script(&trap_cmd, vars, aliases, funcs, jobs, shell_pgid);
                }
                shell_exit(code);
            }
            Ok(ForkResult::Parent { child }) => {
                if background {
                    let id = jobs.add(
                        Pid::from_raw(child.as_raw()),
                        vec![child],
                        "subshell".to_string(),
                    );
                    if is_interactive() {
                        println!("[{}] {}", id, child.as_raw());
                    }
                    vars.last_bg_pid = child.as_raw() as u32;
                    ExecResult::Value(0)
                } else {
                    let status = wait_nointr(child, None, || {
                        run_pending_traps(vars, aliases, funcs, jobs, shell_pgid);
                    });
                    ExecResult::Value(match status {
                        Ok(status) => extract_status(status),
                        Err(e) => {
                            eprintln!("waitpid: {}", e);
                            1
                        }
                    })
                }
            }
            Err(_) => ExecResult::Value(1),
        },
        AstCommand::Brace(body) => {
            execute_command(body, vars, aliases, funcs, jobs, shell_pgid, false, None)
        }
        AstCommand::Not(body) => {
            match execute_command(
                body, vars, aliases, funcs, jobs, shell_pgid, background, pgid,
            ) {
                ExecResult::Value(0) => ExecResult::Value(1),
                ExecResult::Value(_) => ExecResult::Value(0),
                other => other,
            }
        }
        AstCommand::Cond(expr) => {
            procsub_scope_start();
            let ok = eval_cond(expr, vars, aliases, funcs);
            procsub_scope_end(true);
            ExecResult::Value(if ok { 0 } else { 1 })
        }
        AstCommand::Redirect(body, redirs) => {
            let saved = save_fds(redirs);
            let result = if apply_redirects(redirs, vars, aliases, funcs) {
                execute_command(
                    body, vars, aliases, funcs, jobs, shell_pgid, background, pgid,
                )
            } else {
                ExecResult::Value(1)
            };
            restore_fds(&saved);
            result
        }
    }
}

/// Render the simple commands of a `coproc` body back into a command line so
/// they can be executed by the spawned coprocess shell.
fn coproc_command_text(cmd: &AstCommand, vars: &ShellVars) -> String {
    fn word_text(word: &Word, vars: &ShellVars) -> String {
        word.0
            .iter()
            .map(|part| match part {
                WordPart::Lit(s) | WordPart::SQuote(s) => s.clone(),
                WordPart::Param(name, _) => vars.get(name).unwrap_or_default(),
                WordPart::DQuote(parts) => parts
                    .iter()
                    .map(|p| match p {
                        WordPart::Lit(s) | WordPart::SQuote(s) => s.clone(),
                        WordPart::Param(name, _) => vars.get(name).unwrap_or_default(),
                        _ => String::new(),
                    })
                    .collect(),
                _ => String::new(),
            })
            .collect()
    }
    match cmd {
        AstCommand::Simple(_, words, _) => words
            .iter()
            .map(|w| word_text(w, vars))
            .collect::<Vec<_>>()
            .join(" "),
        AstCommand::Brace(body) | AstCommand::Subshell(body) => coproc_command_text(body, vars),
        AstCommand::List(items) => items
            .iter()
            .map(|(cmd, sep)| {
                let text = coproc_command_text(cmd, vars);
                match sep.as_deref() {
                    Some(s) => format!("{} {}", text, s),
                    None => text,
                }
            })
            .collect::<Vec<_>>()
            .join(" "),
        AstCommand::Pipeline(cmds) => cmds
            .iter()
            .map(|cmd| coproc_command_text(cmd, vars))
            .collect::<Vec<_>>()
            .join(" | "),
        _ => String::new(),
    }
}

/// `time` is a reserved word in bash, not an ordinary builtin: it times a
/// whole simple command or pipeline and writes its report to the shell's
/// stderr, independently of the timed command's redirections.
fn has_time_prefix(words: &[Word]) -> bool {
    match words.first() {
        Some(word) if word.0.len() == 1 => {
            matches!(&word.0[0], WordPart::Lit(s) if s == "time")
        }
        _ => false,
    }
}

fn cpu_ticks() -> (i64, i64) {
    let mut tms: libc::tms = unsafe { std::mem::zeroed() };
    if unsafe { libc::times(&mut tms) } < 0 {
        return (0, 0);
    }
    (
        tms.tms_utime as i64 + tms.tms_cutime as i64,
        tms.tms_stime as i64 + tms.tms_cstime as i64,
    )
}

pub(crate) fn time_start() -> (Instant, (i64, i64)) {
    (Instant::now(), cpu_ticks())
}

fn format_time(seconds: f64) -> String {
    format!("{}m{:.3}s", (seconds / 60.0) as u64, seconds % 60.0)
}

pub(crate) fn print_time_report(start: Instant, cpu_start: (i64, i64)) {
    let real = start.elapsed().as_secs_f64();
    let (user_ticks, sys_ticks) = cpu_ticks();
    let hz = unsafe { libc::sysconf(libc::_SC_CLK_TCK) }.max(1) as f64;
    let user = user_ticks.saturating_sub(cpu_start.0) as f64 / hz;
    let sys = sys_ticks.saturating_sub(cpu_start.1) as f64 / hz;
    eprintln!(
        "\nreal\t{}\nuser\t{}\nsys\t{}",
        format_time(real),
        format_time(user),
        format_time(sys)
    );
}

fn execute_timed_command(
    inner: &AstCommand,
    vars: &mut ShellVars,
    aliases: &mut HashMap<String, String>,
    funcs: &mut HashMap<String, AstCommand>,
    jobs: &mut JobTable,
    shell_pgid: i32,
) -> ExecResult {
    let (start, cpu_start) = time_start();
    let result = execute_command(inner, vars, aliases, funcs, jobs, shell_pgid, false, None);
    print_time_report(start, cpu_start);
    result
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
            | "bind"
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
            | "compgen"
            | "complete"
            | "help"
    )
}

fn execute_simple_scoped(
    assignments: &[crate::sfsh::ast::Assignment],
    words: &[Word],
    redirs: &[Redirect],
    vars: &mut ShellVars,
    aliases: &mut HashMap<String, String>,
    funcs: &mut HashMap<String, AstCommand>,
    jobs: &mut JobTable,
    shell_pgid: i32,
    background: bool,
    pgid: Option<Pid>,
) -> ExecResult {
    // `$BASH_COMMAND` is the unexpanded source of the command being run. It
    // must be in place before the DEBUG trap and before word expansion so a
    // double-quoted trap argument sees the same text. Trap bodies keep the
    // command that triggered them, so do not overwrite it while one runs.
    if !vars.in_trap_body {
        vars.bash_command = crate::sfsh::ast::simple_command_source(assignments, words, redirs);
    }
    run_hook_trap(
        "DEBUG",
        None,
        &DEBUG_TRAP_RUNNING,
        vars,
        aliases,
        funcs,
        jobs,
        shell_pgid,
    );
    procsub_scope_start();
    let result = execute_simple_inner(
        assignments,
        words,
        redirs,
        vars,
        aliases,
        funcs,
        jobs,
        shell_pgid,
        background,
        pgid,
    );
    procsub_scope_end(!background);
    let status = match &result {
        ExecResult::Value(v) | ExecResult::Return(v) | ExecResult::Exit(v) => *v,
        _ => 0,
    };
    maybe_run_err_trap(status, vars, aliases, funcs, jobs, shell_pgid);
    result
}

fn apply_var_attrs(name: &str, mut value: String, vars: &mut ShellVars) -> String {
    if vars.has_attr(name, 'i') {
        value = crate::sfsh::expand::eval_arith(&value, vars);
    }
    if vars.has_attr(name, 'u') {
        value = value.to_uppercase();
    }
    if vars.has_attr(name, 'l') {
        value = value.to_lowercase();
    }
    if vars.has_attr(name, 'c') {
        value = crate::sfsh::vars::capitalize_value(&value);
    }
    value
}

/// Detect a `set +n` (or `set +o noexec`) command before expansion. It is the
/// only command allowed to run while `noexec` is active.
fn is_noexec_disable(words: &[Word]) -> bool {
    let mut args = Vec::new();
    for w in words {
        if w.0.len() != 1 {
            return false;
        }
        match &w.0[0] {
            WordPart::Lit(s) | WordPart::SQuote(s) => args.push(s.as_str()),
            _ => return false,
        }
    }
    if args.first().copied() != Some("set") {
        return false;
    }
    let rest = &args[1..];
    rest.iter().any(|a| *a == "+n")
        || (rest.iter().any(|a| *a == "+o")
            && rest.iter().any(|a| *a == "noexec"))
}

fn expand_array_assignment(
    words: &[crate::sfsh::ast::Word],
    vars: &mut ShellVars,
    aliases: &HashMap<String, String>,
    funcs: &HashMap<String, AstCommand>,
) -> (Vec<String>, Vec<(String, String)>) {
    let mut values = Vec::new();
    let mut indexed = Vec::new();
    for word in words {
        let value = expand_assignment(word, vars, aliases, funcs);
        if let Some(rest) = value.strip_prefix('[') {
            if let Some((index, elem)) = rest.split_once("]=") {
                indexed.push((index.to_string(), elem.to_string()));
                continue;
            }
        }
        values.push(value);
    }
    (values, indexed)
}

fn expand_assignment_name(
    name: &str,
    vars: &mut ShellVars,
    aliases: &HashMap<String, String>,
    funcs: &HashMap<String, AstCommand>,
) -> String {
    if !name.contains('$') && !name.contains('`') {
        return name.to_string();
    }
    let word = Word(crate::sfsh::lexer::parse_word_parts(name));
    expand_assignment(&word, vars, aliases, funcs)
}

fn apply_assignment(
    assign: &crate::sfsh::ast::Assignment,
    vars: &mut ShellVars,
    aliases: &HashMap<String, String>,
    funcs: &HashMap<String, AstCommand>,
) -> Option<(String, String)> {
    use crate::sfsh::ast::Assignment;
    match assign {
        Assignment::Scalar(name, word) => {
            let name = expand_assignment_name(name, vars, aliases, funcs);
            let value = expand_assignment(word, vars, aliases, funcs);
            let applied = apply_var_attrs(&name, value, vars);
            Some((name, applied))
        }
        Assignment::ScalarAppend(name, word) => {
            let name = expand_assignment_name(name, vars, aliases, funcs);
            let extra = expand_assignment(word, vars, aliases, funcs);
            let mut value = vars.get(&name).unwrap_or_default();
            value.push_str(&extra);
            let applied = apply_var_attrs(&name, value, vars);
            Some((name, applied))
        }
        Assignment::Array(name, words) => {
            let (vals, indexed) = expand_array_assignment(words, vars, aliases, funcs);
            vars.set_array(name, vals);
            for (index, elem) in indexed {
                vars.set(&format!("{}[{}]", name, index), &elem, false);
            }
            None
        }
        Assignment::ArrayAppend(name, words) => {
            let (extra, indexed) = expand_array_assignment(words, vars, aliases, funcs);
            let mut vals = vars.get_array(name).cloned().unwrap_or_default();
            vals.extend(extra);
            vars.set_array(name, vals);
            for (index, elem) in indexed {
                vars.set(&format!("{}[{}]", name, index), &elem, false);
            }
            None
        }
    }
}

/// Run a shell builtin or function in the current process (after applying
/// redirections and temporary assignments).
fn execute_builtin_or_func(
    first: &str,
    args: &[String],
    assignment_values: &[(String, String)],
    redirs: &[Redirect],
    vars: &mut ShellVars,
    aliases: &mut HashMap<String, String>,
    funcs: &mut HashMap<String, AstCommand>,
    jobs: &mut JobTable,
    shell_pgid: i32,
) -> ExecResult {
    let is_func = funcs.contains_key(first);
    let saved = save_fds(redirs);
    if !apply_redirects(redirs, vars, aliases, funcs) {
        restore_fds(&saved);
        return ExecResult::Value(1);
    }

    let mut saved_assignments: Vec<(String, Option<String>)> = Vec::new();
    for (name, val) in assignment_values {
        saved_assignments.push((name.clone(), vars.get(name)));
        vars.set(name, val, false);
    }

    let result = if is_func {
        let func = funcs.get(first).cloned().unwrap();
        vars.push_local();
        vars.func_depth += 1;
        vars.func_loop_bases.push(vars.loop_depth);
        vars.func_names.push(first.to_string());
        let old_pos = vars.positional.clone();
        vars.set_positional(args[1..].to_vec());
        if vars.opts.get(&'T').copied().unwrap_or(false) {
            // With functrace, bash fires DEBUG for the function call itself
            // (already done in execute_simple_scoped) and again just before
            // the first command in the function body.
            run_hook_trap(
                "DEBUG",
                None,
                &DEBUG_TRAP_RUNNING,
                vars,
                aliases,
                funcs,
                jobs,
                shell_pgid,
            );
        }
        let result = execute_command(&func, vars, aliases, funcs, jobs, shell_pgid, false, None);
        run_hook_trap(
            "RETURN",
            Some(first),
            &RETURN_TRAP_RUNNING,
            vars,
            aliases,
            funcs,
            jobs,
            shell_pgid,
        );
        vars.func_depth -= 1;
        vars.func_loop_bases.pop();
        vars.func_names.pop();
        vars.set_positional(old_pos);
        vars.pop_local();
        match result {
            ExecResult::Return(v) => ExecResult::Value(v),
            other => other,
        }
    } else {
        run_builtin(first, args, vars, aliases, funcs, jobs, shell_pgid)
            .unwrap_or(ExecResult::Value(0))
    };

    let _ = std::io::Write::flush(&mut std::io::stdout());
    let _ = std::io::Write::flush(&mut std::io::stderr());

    if first == "exec" && args.len() < 2 {
        for s in &saved {
            unsafe {
                libc::close(s.saved);
            }
        }
        return result;
    }

    for (name, old) in saved_assignments.into_iter().rev() {
        match old {
            Some(v) => vars.set(&name, &v, false),
            None => vars.unset(&name),
        }
    }
    restore_fds(&saved);
    result
}

fn execute_simple_inner(
    assignments: &[crate::sfsh::ast::Assignment],
    words: &[Word],
    redirs: &[Redirect],
    vars: &mut ShellVars,
    aliases: &mut HashMap<String, String>,
    funcs: &mut HashMap<String, AstCommand>,
    jobs: &mut JobTable,
    shell_pgid: i32,
    background: bool,
    pgid: Option<Pid>,
) -> ExecResult {
    if vars.noexec && !is_noexec_disable(words) {
        // `set -n` parses commands but never evaluates their words or runs
        // them. `set +n` is the one command that can clear the flag.
        return ExecResult::Value(0);
    }

    if words.is_empty() {
        let saved = save_fds(redirs);
        if !apply_redirects(redirs, vars, aliases, funcs) {
            restore_fds(&saved);
            return ExecResult::Value(1);
        }
        let mut failed = false;
        // Bash gives an assignment-only command the status of the last
        // command substitution performed while expanding it; a plain
        // assignment resets the status to zero.
        vars.last_cmdsub_status = None;
        for assign in assignments {
            if let Some((name, val)) = apply_assignment(assign, vars, aliases, funcs) {
                let base = name.split('[').next().unwrap_or(&name);
                if vars.is_readonly(base) {
                    eprintln!("sfsh: {}: readonly variable", base);
                    failed = true;
                } else {
                    vars.set(&name, &val, false);
                }
            }
        }
        let cmdsub_status = vars.last_cmdsub_status.take();
        restore_fds(&saved);
        // A non-interactive shell aborts when an assignment hits a readonly variable.
        return if failed || vars.arith_error {
            ExecResult::Exit(1)
        } else {
            ExecResult::Value(cmdsub_status.unwrap_or(0))
        };
    }

    let mut expanded: Vec<String> = Vec::new();
    for w in words {
        expanded.extend(expand_word(w, vars, aliases, funcs));
    }
    if vars.nounset_error {
        return ExecResult::Exit(127);
    }
    if vars.bad_subst_error {
        vars.bad_subst_error = false;
        return ExecResult::Exit(1);
    }
    if vars.glob_error {
        return ExecResult::Value(1);
    }
    if vars.arith_error {
        return ExecResult::Exit(1);
    }

    let mut assignment_values: Vec<(String, String)> = Vec::new();
    let mut assignment_failed = false;
    for assign in assignments {
        if let Some((name, val)) = apply_assignment(assign, vars, aliases, funcs) {
            let base = name.split('[').next().unwrap_or(&name);
            if vars.is_readonly(base) {
                eprintln!("sfsh: {}: readonly variable", base);
                assignment_failed = true;
            } else {
                assignment_values.push((name, val));
            }
        }
    }

    if expanded.is_empty() {
        let saved = save_fds(redirs);
        if !apply_redirects(redirs, vars, aliases, funcs) {
            restore_fds(&saved);
            return ExecResult::Value(1);
        }
        restore_fds(&saved);
        return if assignment_failed {
            ExecResult::Exit(1)
        } else {
            ExecResult::Value(0)
        };
    }

    let mut args = expanded;
    if args.len() == 1 && args[0].starts_with("((") && args[0].ends_with("))") {
        let expr = &args[0][2..args[0].len() - 2];
        let val = crate::sfsh::expand::eval_arith(expr, vars);
        if vars.arith_error {
            // A syntax error in `((...))` gives status 1 but does not abort
            // the shell (unlike an invalid `$((...))` substitution).
            vars.arith_error = false;
        vars.arith_div_zero = None;
        vars.arith_exponent_error = None;
        vars.arith_base_error = None;
            return ExecResult::Value(1);
        }
        let n: i64 = val.parse().unwrap_or(0);
        return ExecResult::Value(if n != 0 { 0 } else { 1 });
    }

    if !args.is_empty() && args[0] == "--" {
        args.remove(0);

        if args.is_empty() {
            let saved = save_fds(redirs);
            let ok = apply_redirects(redirs, vars, aliases, funcs);
            restore_fds(&saved);

            return ExecResult::Value(if ok { 0 } else { 1 });
        }
    }

    let mut first = args[0].clone();

    // Bash only expands aliases when the `expand_aliases` shopt is on (off by
    // default for `bash -c` and scripts).
    if let Some(alias_val) = aliases.get(&first).filter(|_| vars.shopt("expand_aliases")) {
        let mut alias_words: Vec<String> = alias_val
            .split_whitespace()
            .map(|s| s.to_string())
            .collect();

        if !alias_words.is_empty() {
            first = alias_words.remove(0);
            args = std::iter::once(first.clone())
                .chain(alias_words)
                .chain(args.into_iter().skip(1))
                .collect();
        }
    }

    if !args.is_empty() && args[0] == "--" {
        args.remove(0);

        if args.is_empty() {
            let saved = save_fds(redirs);
            let ok = apply_redirects(redirs, vars, aliases, funcs);
            restore_fds(&saved);

            return ExecResult::Value(if ok { 0 } else { 1 });
        }

        first = args[0].clone();
    }

    if vars.opts.get(&'x').copied().unwrap_or(false) {
        let mut trace: Vec<String> = assignment_values
            .iter()
            .map(|(name, val)| format!("{}={}", name, val))
            .collect();
        trace.extend(args.iter().cloned());
        eprintln!("+ {}", trace.join(" "));
    }

    let is_builtin = is_shell_builtin(&first)
        && crate::sfsh::builtin::is_builtin_enabled(&first);
    let is_func = funcs.contains_key(&first);

    if is_builtin || is_func {
        if background {
            return match unsafe { fork() } {
                Ok(ForkResult::Child) => {
                    unsafe {
                        libc::signal(libc::SIGINT, libc::SIG_DFL);
                        libc::signal(libc::SIGQUIT, libc::SIG_DFL);
                    }
                    let result = execute_builtin_or_func(
                        &first,
                        &args,
                        &assignment_values,
                        redirs,
                        vars,
                        aliases,
                        funcs,
                        jobs,
                        shell_pgid,
                    );
                    let code = match result {
                        ExecResult::Value(v) | ExecResult::Return(v) | ExecResult::Exit(v) => v,
                        _ => 0,
                    };
                    if let Some(trap_cmd) = crate::sfsh::builtin::get_trap_command("EXIT") {
                        let _ = execute_script(&trap_cmd, vars, aliases, funcs, jobs, shell_pgid);
                    }
                    shell_exit(code);
                }
                Ok(ForkResult::Parent { child }) => {
                    let id = jobs.add(Pid::from_raw(child.as_raw()), vec![child], args.join(" "));
                    if is_interactive() {
                        println!("[{}] {}", id, child.as_raw());
                    }
                    vars.last_bg_pid = child.as_raw() as u32;
                    ExecResult::Value(0)
                }
                Err(_) => ExecResult::Value(1),
            };
        }
        return execute_builtin_or_func(
            &first,
            &args,
            &assignment_values,
            redirs,
            vars,
            aliases,
            funcs,
            jobs,
            shell_pgid,
        );
    }

    match unsafe { fork() } {
        Ok(ForkResult::Child) => {
            let my_pgid = pgid.unwrap_or(Pid::from_raw(0));
            unsafe {
                libc::setpgid(0, my_pgid.as_raw());
            }

            if !apply_redirects(redirs, vars, aliases, funcs) {
                shell_exit(1);
            }

            unsafe {
                libc::signal(libc::SIGINT, libc::SIG_DFL);
                libc::signal(libc::SIGQUIT, libc::SIG_DFL);
            }

            let err = {
                let resolved = crate::sfsh::builtin::hashed_command(&first).unwrap_or(first.clone());
                let mut cmd = std::process::Command::new(&resolved);
                cmd.args(&args[1..]);
                for (name, val) in &assignment_values {
                    cmd.env(name, val);
                }
                cmd.exec()
            };

            if let Some(errno) = err.raw_os_error() {
                if errno == libc::ENOEXEC || errno == libc::EACCES {
                    if let Ok(content) = std::fs::read_to_string(&first) {
                        for (name, val) in &assignment_values {
                            vars.set(name, val, true);
                        }
                        let code = execute_script(&content, vars, aliases, funcs, jobs, shell_pgid);
                        shell_exit(code);
                    }
                }
            }

            eprintln!("sfsh: {}: {}", first, err);
            shell_exit(if err.raw_os_error() == Some(libc::ENOENT) {
                127
            } else {
                126
            });
        }
        Ok(ForkResult::Parent { child }) => {
            let child_pgid = Pid::from_raw(child.as_raw());
            let pgid = pgid.unwrap_or(child_pgid);
            unsafe {
                libc::setpgid(child.as_raw(), pgid.as_raw());
            }
            if background {
                let cmd_str = args.join(" ");
                let id = jobs.add(pgid, vec![child], cmd_str);
                if is_interactive() {
                    println!("[{}] {}", id, child.as_raw());
                }
                vars.last_bg_pid = child.as_raw() as u32;
                return ExecResult::Value(0);
            }

            if shell_pgid > 0 && is_interactive() {
                unsafe {
                    libc::tcsetpgrp(0, pgid.as_raw());
                }
            }

            let status = match wait_nointr(child, Some(WaitPidFlag::WUNTRACED), || {
                run_pending_traps(vars, aliases, funcs, jobs, shell_pgid);
            }) {
                Ok(status) => status,
                Err(e) => {
                    eprintln!("waitpid: {}", e);
                    WaitStatus::StillAlive
                }
            };

            if shell_pgid > 0 && is_interactive() {
                unsafe {
                    libc::tcsetpgrp(0, shell_pgid);
                }
            }
            ExecResult::Value(extract_status(status))
        }
        Err(e) => {
            eprintln!("fork: {}", e);
            ExecResult::Value(1)
        }
    }
}

fn execute_pipeline(
    cmds: &[AstCommand],
    vars: &mut ShellVars,
    aliases: &mut HashMap<String, String>,
    funcs: &mut HashMap<String, AstCommand>,
    jobs: &mut JobTable,
    shell_pgid: i32,
    background: bool,
) -> ExecResult {
    if cmds.is_empty() {
        return ExecResult::Value(0);
    }
    if cmds.len() == 1 {
        return execute_command(
            &cmds[0], vars, aliases, funcs, jobs, shell_pgid, background, None,
        );
    }

    // As in bash, `time` at the head of a pipeline times the whole pipeline.
    // Strip the reserved word before forking the stages so the report is
    // emitted by the parent shell and is not captured by the pipeline.
    let timed_cmds;
    let timing;
    let cmds = if let AstCommand::Simple(assignments, words, redirs) = &cmds[0] {
        if has_time_prefix(words) {
            let mut stripped = cmds.to_vec();
            stripped[0] = AstCommand::Simple(
                assignments.clone(),
                words[1..].to_vec(),
                redirs.clone(),
            );
            timing = Some(time_start());
            timed_cmds = stripped;
            &timed_cmds[..]
        } else {
            timing = None;
            cmds
        }
    } else {
        timing = None;
        cmds
    };

    let mut pipe_fds = Vec::new();
    for _ in 0..cmds.len() - 1 {
        let mut fds = [0i32; 2];
        unsafe {
            libc::pipe(fds.as_mut_ptr());
        }
        pipe_fds.push((fds[0], fds[1]));
    }

    let mut pgid: Option<Pid> = None;
    let mut children = Vec::new();
    let mut inline_status: Option<i32> = None;
    let lastpipe = vars.shopt("lastpipe") && !is_interactive() && !background;

    for (i, cmd) in cmds.iter().enumerate() {
        if lastpipe && i == cmds.len() - 1 {
            let saved = unsafe { libc::dup(0) };
            unsafe {
                libc::dup2(pipe_fds[i - 1].0, 0);
                for (r, w) in &pipe_fds {
                    libc::close(*r);
                    libc::close(*w);
                }
            }
            let result = execute_command(cmd, vars, aliases, funcs, jobs, shell_pgid, false, None);
            let st = match result {
                ExecResult::Value(v) | ExecResult::Return(v) | ExecResult::Exit(v) => v,
                _ => 0,
            };
            unsafe {
                libc::dup2(saved, 0);
                libc::close(saved);
            }
            inline_status = Some(st);
            continue;
        }
        match unsafe { fork() } {
            Ok(ForkResult::Child) => {
                if i > 0 {
                    unsafe {
                        libc::dup2(pipe_fds[i - 1].0, 0);
                    }
                }
                if i < cmds.len() - 1 {
                    unsafe {
                        libc::dup2(pipe_fds[i].1, 1);
                    }
                }
                for (r, w) in &pipe_fds {
                    unsafe {
                        libc::close(*r);
                        libc::close(*w);
                    }
                }

                let my_pgid = pgid.unwrap_or(Pid::from_raw(0));
                unsafe {
                    libc::setpgid(0, my_pgid.as_raw());
                }
                unsafe {
                    libc::signal(libc::SIGINT, libc::SIG_DFL);
                    libc::signal(libc::SIGQUIT, libc::SIG_DFL);
                }

                if let AstCommand::Simple(assignments, words, redirs) = cmd {
                    if words.is_empty() {
                        procsub_scope_start();
                        for assign in assignments {
                            if let Some((name, val)) =
                                apply_assignment(assign, vars, aliases, funcs)
                            {
                                vars.set(&name, &val, false);
                            }
                        }
                        if !apply_redirects(redirs, vars, aliases, funcs) {
                            procsub_scope_end(true);
                            shell_exit(1);
                        }
                        procsub_scope_end(true);
                        shell_exit(0);
                    }

                    let mut assignment_values: Vec<(String, String)> = Vec::new();
                    for assign in assignments {
                        if let Some(pair) = apply_assignment(assign, vars, aliases, funcs) {
                            assignment_values.push(pair);
                        }
                    }

                    let mut expanded: Vec<String> = Vec::new();
                    for w in words {
                        expanded.extend(expand_word(w, vars, aliases, funcs));
                    }

                    if expanded.is_empty() {
                        shell_exit(0);
                    }

                    if !expanded.is_empty() && expanded[0] == "--" {
                        expanded.remove(0);

                        if expanded.is_empty() {
                            shell_exit(0);
                        }
                    }

                    let first = expanded[0].clone();

                    if (is_shell_builtin(&first)
                        && crate::sfsh::builtin::is_builtin_enabled(&first))
                        || funcs.contains_key(&first)
                    {
                        if !apply_redirects(redirs, vars, aliases, funcs) {
                            shell_exit(1);
                        }
                        for (name, val) in &assignment_values {
                            vars.set(name, val, false);
                        }
                        let result = if funcs.contains_key(&first) {
                            let func = funcs.get(&first).cloned().unwrap();
                            vars.push_local();
                            vars.func_depth += 1;
                            vars.func_names.push(first.to_string());
                            vars.set_positional(expanded[1..].to_vec());
                            if vars.opts.get(&'T').copied().unwrap_or(false) {
                                // Mirror the function-entry DEBUG trap fired
                                // by execute_builtin_or_func.
                                run_hook_trap(
                                    "DEBUG",
                                    None,
                                    &DEBUG_TRAP_RUNNING,
                                    vars,
                                    aliases,
                                    funcs,
                                    jobs,
                                    shell_pgid,
                                );
                            }
                            let r = execute_command(
                                &func, vars, aliases, funcs, jobs, shell_pgid, false, None,
                            );
                            run_hook_trap(
                                "RETURN",
                                Some(first.as_str()),
                                &RETURN_TRAP_RUNNING,
                                vars,
                                aliases,
                                funcs,
                                jobs,
                                shell_pgid,
                            );
                            vars.func_depth -= 1;
                            vars.func_names.pop();
                            vars.pop_local();
                            r
                        } else {
                            run_builtin(&first, &expanded, vars, aliases, funcs, jobs, shell_pgid)
                                .unwrap_or(ExecResult::Value(0))
                        };
                        let code = match result {
                            ExecResult::Value(v) | ExecResult::Return(v) | ExecResult::Exit(v) => v,
                            _ => 0,
                        };
                        procsub_scope_end(true);
                        let _ = std::io::Write::flush(&mut std::io::stdout());
                        shell_exit(code);
                    }

                    if !apply_redirects(redirs, vars, aliases, funcs) {
                        shell_exit(1);
                    }

                    let err = {
                        let resolved =
                            crate::sfsh::builtin::hashed_command(&first).unwrap_or(first.clone());
                        let mut cmd = std::process::Command::new(&resolved);
                        cmd.args(&expanded[1..]);
                        for (name, val) in &assignment_values {
                            cmd.env(name, val);
                        }
                        cmd.exec()
                    };

                    if let Some(errno) = err.raw_os_error() {
                        if errno == libc::ENOEXEC || errno == libc::EACCES {
                            if let Ok(content) = std::fs::read_to_string(&first) {
                                for (name, val) in &assignment_values {
                                    vars.set(name, val, true);
                                }
                                let code = execute_script(
                                    &content, vars, aliases, funcs, jobs, shell_pgid,
                                );
                                shell_exit(code);
                            }
                        }
                    }

                    if err.raw_os_error() == Some(libc::ENOENT) {
                        eprintln!("sfsh: {}: command not found", first);
                        shell_exit(127);
                    } else {
                        eprintln!("sfsh: {}: {}", first, err);
                        shell_exit(126);
                    }
                } else {
                    let code = match execute_command(
                        cmd, vars, aliases, funcs, jobs, shell_pgid, false, pgid,
                    ) {
                        ExecResult::Value(v) | ExecResult::Return(v) | ExecResult::Exit(v) => v,
                        _ => 0,
                    };
                    let _ = std::io::Write::flush(&mut std::io::stdout());
                    shell_exit(code);
                }
            }
            Ok(ForkResult::Parent { child }) => {
                if pgid.is_none() {
                    pgid = Some(child);
                }
                unsafe {
                    libc::setpgid(child.as_raw(), pgid.unwrap().as_raw());
                }
                children.push(child);
            }
            Err(e) => {
                eprintln!("fork: {}", e);
                for (r, w) in &pipe_fds {
                    unsafe {
                        libc::close(*r);
                        libc::close(*w);
                    }
                }
                return ExecResult::Value(1);
            }
        }
    }

    for (r, w) in &pipe_fds {
        unsafe {
            libc::close(*r);
            libc::close(*w);
        }
    }

    let pgid = pgid.unwrap();
    if background {
        let id = jobs.add(pgid, children.clone(), "pipeline".to_string());
        if is_interactive() {
            println!("[{}] {}", id, pgid.as_raw());
        }
        vars.last_bg_pid = pgid.as_raw() as u32;
        if let Some((start, cpu_start)) = timing {
            print_time_report(start, cpu_start);
        }
        return ExecResult::Value(0);
    }

    if shell_pgid > 0 && is_interactive() {
        unsafe {
            libc::tcsetpgrp(0, pgid.as_raw());
        }
    }

    let mut last_status = 0;
    let mut statuses: Vec<String> = Vec::new();
    let pipefail = vars.opts.get(&'p').copied().unwrap_or(false);

    for child in children {
        match wait_nointr(child, Some(WaitPidFlag::WUNTRACED), || {}) {
            Ok(status) => {
                let st = extract_status(status);
                statuses.push(st.to_string());

                if !pipefail || st != 0 {
                    last_status = st;
                }
            }
            Err(Errno::ECHILD) => {}
            Err(e) => eprintln!("waitpid: {}", e),
        }
    }

    if let Some(st) = inline_status {
        statuses.push(st.to_string());
        if !pipefail || st != 0 {
            last_status = st;
        }
    }
    vars.set_array("PIPESTATUS", statuses);
    if shell_pgid > 0 && is_interactive() {
        unsafe {
            libc::tcsetpgrp(0, shell_pgid);
        }
    }
    if let Some((start, cpu_start)) = timing {
        print_time_report(start, cpu_start);
    }
    ExecResult::Value(last_status)
}

fn execute_list(
    list: &[(AstCommand, Option<String>)],
    vars: &mut ShellVars,
    aliases: &mut HashMap<String, String>,
    funcs: &mut HashMap<String, AstCommand>,
    jobs: &mut JobTable,
    shell_pgid: i32,
) -> ExecResult {
    let mut last = 0;
    let mut run_current = true;
    for (cmd, op) in list {
        if vars.noexec_stop {
            // `set -n` suppresses every remaining command in this parsed
            // input, including a `set +n` that appears later in it.
            break;
        }
        let bg = op.as_deref() == Some("&");
        if run_current {
            // Bash exempts a negated command from errexit even when `! true`
            // produces a non-zero status.
            let is_negated = matches!(cmd, AstCommand::Not(_));
            let is_left_of_conditional = matches!(op.as_deref(), Some("&&") | Some("||"));
            let old_suppress = vars.suppress_err;
            if is_left_of_conditional {
                vars.suppress_err = true;
            }
            let result = execute_command(cmd, vars, aliases, funcs, jobs, shell_pgid, bg, None);
            vars.suppress_err = old_suppress;
            last = match result {
                ExecResult::Value(v) => v,
                ExecResult::Return(v) => {
                    if vars.func_depth == 0 && !in_source() {
                        // Outside a function (and not inside a sourced file)
                        // this is an error status, not an unwind of the
                        // surrounding list.
                        2
                    } else {
                        return ExecResult::Return(v);
                    }
                }
                ExecResult::Exit(v) => return ExecResult::Exit(v),
                ExecResult::Break(_) | ExecResult::Continue(_) => {
                    let base = vars.func_loop_bases.last().copied().unwrap_or(0);
                    if vars.loop_depth <= base {
                        // No loop encloses this command in the current
                        // function: bash reports success and carries on.
                        0
                    } else {
                        return result;
                    }
                }
            };
            vars.last_status = last;
            run_pending_traps(vars, aliases, funcs, jobs, shell_pgid);
            let conditional = matches!(op.as_deref(), Some("&&") | Some("||"));
            if vars.opts.get(&'e').copied().unwrap_or(false)
                && last != 0
                && !bg
                && !conditional
                && !is_negated
                && !vars.suppress_err
            {
                return ExecResult::Exit(last);
            }
        }
        run_current = match op.as_deref() {
            Some("&&") => last == 0,
            Some("||") => last != 0,
            _ => true,
        };
    }
    ExecResult::Value(last)
}

fn dup_fd(raw: RawFd, target: RawFd) -> bool {
    if raw == target {
        return true;
    }
    let res = unsafe { libc::dup2(raw, target) };
    if res < 0 {
        unsafe {
            libc::close(raw);
        }
        eprintln!("sfsh: dup2: {}", std::io::Error::last_os_error());
        return false;
    }
    unsafe {
        libc::close(raw);
    }
    true
}

fn open_out_path(path: &str) -> std::io::Result<File> {
    if path.starts_with("/dev/fd/") {
        OpenOptions::new().write(true).open(path)
    } else {
        File::create(path)
    }
}

fn apply_redirects(
    redirs: &[Redirect],
    vars: &mut ShellVars,
    aliases: &HashMap<String, String>,
    funcs: &HashMap<String, AstCommand>,
) -> bool {
    let _ = std::io::Write::flush(&mut std::io::stdout());
    let _ = std::io::Write::flush(&mut std::io::stderr());
    for redir in redirs {
        match redir {
            Redirect::In(fd, word) => {
                let path = expand_word(word, vars, aliases, funcs).join(" ");
                match File::open(&path) {
                    Ok(f) => {
                        let raw = f.into_raw_fd();
                        let target = fd.unwrap_or(0) as RawFd;
                        if !dup_fd(raw, target) {
                            return false;
                        }
                    }
                    Err(e) => {
                        eprintln!("sfsh: {}: {}", path, e);
                        return false;
                    }
                }
            }
            Redirect::Out(fd, word) | Redirect::Clobber(fd, word) => {
                let path = expand_word(word, vars, aliases, funcs).join(" ");
                // noclobber only applies to plain stdout truncation; `>|`
                // explicitly overrides it and other fds are unaffected.
                let explicit_clobber = matches!(redir, Redirect::Clobber(_, _));
                let noclobber = !explicit_clobber
                    && fd.unwrap_or(1) == 1
                    && vars.opts.get(&'C').copied().unwrap_or(false);
                let opened = if noclobber {
                    OpenOptions::new().write(true).create_new(true).open(&path)
                } else {
                    open_out_path(&path)
                };
                match opened {
                    Ok(f) => {
                        let raw = f.into_raw_fd();
                        let target = fd.unwrap_or(1) as RawFd;
                        if !dup_fd(raw, target) {
                            return false;
                        }
                    }
                    Err(e) => {
                        if noclobber && e.kind() == std::io::ErrorKind::AlreadyExists {
                            eprintln!("sfsh: line 1: {}: cannot overwrite existing file", path);
                        } else {
                            eprintln!("sfsh: {}: {}", path, e);
                        }
                        return false;
                    }
                }
            }
            Redirect::Append(fd, word) => {
                let path = expand_word(word, vars, aliases, funcs).join(" ");
                match OpenOptions::new().create(true).append(true).open(&path) {
                    Ok(f) => {
                        let raw = f.into_raw_fd();
                        let target = fd.unwrap_or(1) as RawFd;
                        if !dup_fd(raw, target) {
                            return false;
                        }
                    }
                    Err(e) => {
                        eprintln!("sfsh: {}: {}", path, e);
                        return false;
                    }
                }
            }
            Redirect::Here(fd, _word, _strip, quoted, body) => {
                let body = match body {
                    Some(b) => b.clone(),
                    None => continue,
                };
                let mut expanded = String::new();
                for line in body.lines() {
                    if *quoted {
                        expanded.push_str(line);
                    } else {
                        let word = crate::sfsh::lexer::parse_word(line);
                        let line_expanded = expand_assignment(&word, vars, aliases, funcs);
                        expanded.push_str(&line_expanded);
                    }
                    expanded.push('\n');
                }
                let name = CString::new("sfsh_heredoc").unwrap();
                let raw = unsafe { libc::memfd_create(name.as_ptr(), 0) };
                if raw < 0 {
                    eprintln!("sfsh: memfd_create: {}", std::io::Error::last_os_error());
                    return false;
                }
                let bytes = expanded.as_bytes();
                let mut written = 0;
                while written < bytes.len() {
                    let n = unsafe {
                        libc::write(
                            raw,
                            bytes[written..].as_ptr() as *const libc::c_void,
                            bytes.len() - written,
                        )
                    };
                    if n < 0 {
                        unsafe {
                            libc::close(raw);
                        }
                        eprintln!("sfsh: heredoc write: {}", std::io::Error::last_os_error());
                        return false;
                    }
                    written += n as usize;
                }
                unsafe {
                    libc::lseek(raw, 0, libc::SEEK_SET);
                }
                let target = fd.unwrap_or(0) as RawFd;
                if !dup_fd(raw, target) {
                    return false;
                }
            }
            Redirect::DupIn(fd, word) => {
                let s = expand_word(word, vars, aliases, funcs).join(" ");
                let target = fd.unwrap_or(0) as RawFd;
                if s == "-" {
                    unsafe {
                        libc::close(target);
                    }
                } else if let Ok(n) = s.parse::<RawFd>() {
                    if n != target {
                        let res = unsafe { libc::dup2(n, target) };
                        if res < 0 {
                            eprintln!("sfsh: dup2: {}", std::io::Error::last_os_error());
                            return false;
                        }
                    }
                }
            }
            Redirect::DupOut(fd, word) => {
                let s = expand_word(word, vars, aliases, funcs).join(" ");
                let target = fd.unwrap_or(1) as RawFd;
                if s == "-" {
                    unsafe {
                        libc::close(target);
                    }
                } else if let Ok(n) = s.parse::<RawFd>() {
                    if n != target {
                        let res = unsafe { libc::dup2(n, target) };
                        if res < 0 {
                            eprintln!("sfsh: dup2: {}", std::io::Error::last_os_error());
                            return false;
                        }
                    }
                }
            }
            Redirect::ReadWrite(fd, word) => {
                let path = expand_word(word, vars, aliases, funcs).join(" ");
                match OpenOptions::new()
                    .read(true)
                    .write(true)
                    .create(true)
                    .open(&path)
                {
                    Ok(f) => {
                        let raw = f.into_raw_fd();
                        let target = fd.unwrap_or(0) as RawFd;
                        if !dup_fd(raw, target) {
                            return false;
                        }
                    }
                    Err(e) => {
                        eprintln!("sfsh: {}: {}", path, e);
                        return false;
                    }
                }
            }
            Redirect::HereString(fd, word) => {
                let mut content = expand_word(word, vars, aliases, funcs).join(" ");
                content.push('\n');
                let name = CString::new("sfsh_herestring").unwrap();
                let raw = unsafe { libc::memfd_create(name.as_ptr(), 0) };
                if raw < 0 {
                    eprintln!("sfsh: memfd_create: {}", std::io::Error::last_os_error());
                    return false;
                }
                let bytes = content.as_bytes();
                let mut written = 0;
                while written < bytes.len() {
                    let n = unsafe {
                        libc::write(
                            raw,
                            bytes[written..].as_ptr() as *const libc::c_void,
                            bytes.len() - written,
                        )
                    };
                    if n < 0 {
                        unsafe {
                            libc::close(raw);
                        }
                        eprintln!(
                            "sfsh: herestring write: {}",
                            std::io::Error::last_os_error()
                        );
                        return false;
                    }
                    written += n as usize;
                }
                unsafe {
                    libc::lseek(raw, 0, libc::SEEK_SET);
                }
                let target = fd.unwrap_or(0) as RawFd;
                if !dup_fd(raw, target) {
                    return false;
                }
            }
            Redirect::OutErr(word) => {
                let path = expand_word(word, vars, aliases, funcs).join(" ");
                match open_out_path(&path) {
                    Ok(f) => {
                        let raw = f.into_raw_fd();
                        let r1 = unsafe { libc::dup2(raw, 1) };
                        let r2 = unsafe { libc::dup2(raw, 2) };
                        unsafe {
                            libc::close(raw);
                        }
                        if r1 < 0 || r2 < 0 {
                            eprintln!("sfsh: dup2: {}", std::io::Error::last_os_error());
                            return false;
                        }
                    }
                    Err(e) => {
                        eprintln!("sfsh: {}: {}", path, e);
                        return false;
                    }
                }
            }
            Redirect::OutErrAppend(word) => {
                let path = expand_word(word, vars, aliases, funcs).join(" ");
                match OpenOptions::new().create(true).append(true).open(&path) {
                    Ok(f) => {
                        let raw = f.into_raw_fd();
                        let r1 = unsafe { libc::dup2(raw, 1) };
                        let r2 = unsafe { libc::dup2(raw, 2) };
                        unsafe {
                            libc::close(raw);
                        }
                        if r1 < 0 || r2 < 0 {
                            eprintln!("sfsh: dup2: {}", std::io::Error::last_os_error());
                            return false;
                        }
                    }
                    Err(e) => {
                        eprintln!("sfsh: {}: {}", path, e);
                        return false;
                    }
                }
            }
        }
    }
    true
}

fn extract_status(status: WaitStatus) -> i32 {
    match status {
        WaitStatus::Exited(_, code) => code,
        WaitStatus::Signaled(_, sig, _) => 128 + sig as i32,
        WaitStatus::Stopped(_, sig) => 128 + sig as i32,
        WaitStatus::Continued(_) => 0,
        _ => 1,
    }
}

fn eval_cond(
    expr: &crate::sfsh::ast::CondExpr,
    vars: &mut ShellVars,
    aliases: &HashMap<String, String>,
    funcs: &HashMap<String, AstCommand>,
) -> bool {
    use crate::sfsh::ast::CondExpr;

    match expr {
        CondExpr::Or(left, right) => {
            eval_cond(left, vars, aliases, funcs) || eval_cond(right, vars, aliases, funcs)
        }
        CondExpr::And(left, right) => {
            eval_cond(left, vars, aliases, funcs) && eval_cond(right, vars, aliases, funcs)
        }
        CondExpr::Not(inner) => !eval_cond(inner, vars, aliases, funcs),
        CondExpr::Paren(inner) => eval_cond(inner, vars, aliases, funcs),
        CondExpr::Unary(op, word) => {
            if matches!(op.as_str(), "-R" | "-v" | "-o") {
                let name = cond_word_text(word, vars, aliases, funcs);
                return match op.as_str() {
                    "-R" => vars.namerefs.contains_key(&name),
                    "-v" => test_var_is_set(vars, &name),
                    _ => crate::sfsh::builtin::set_option_char(&name)
                        .and_then(|c| vars.opts.get(&c).copied())
                        .unwrap_or(false),
                };
            }
            let val = expand_assignment(word, vars, aliases, funcs);
            eval_cond_unary(op, &val)
        }
        CondExpr::Binary(op, left, right) => {
            let lhs = expand_assignment(left, vars, aliases, funcs);
            // The RHS of `=~` needs its quoting preserved: unquoted expansions
            // contribute regex syntax while quoted ones are literal text.
            let rhs = if op == "=~" {
                String::new()
            } else {
                expand_assignment(right, vars, aliases, funcs)
            };

            match op.as_str() {
                "<" => lhs < rhs,
                ">" => lhs > rhs,
                "=" | "==" => {
                    let pattern = expand_glob_pattern(right, vars, aliases, funcs);
                    match_glob_with(&pattern, &lhs, vars.shopt("nocasematch"))
                }
                "!=" => {
                    let pattern = expand_glob_pattern(right, vars, aliases, funcs);
                    !match_glob_with(&pattern, &lhs, vars.shopt("nocasematch"))
                }
                "=~" => {
                    let pattern = expand_regex_pattern(right, vars, aliases, funcs);
                    if vars.shopt("nocasematch") {
                        regex_match_into(
                            &pattern.to_lowercase(),
                            &lhs.to_lowercase(),
                            vars,
                            &lhs,
                        )
                    } else {
                        regex_match_into(&pattern, &lhs, vars, &lhs)
                    }
                }
                "-eq" | "-ne" | "-lt" | "-le" | "-gt" | "-ge" => {
                    let l = match cond_arith_value(&lhs, vars, 0) {
                        Ok(v) => v,
                        Err(token) => {
                            eprintln!(
                                "[[: {}: value too great for base (error token is \"{}\")",
                                token, token
                            );
                            return false;
                        }
                    };
                    let r = match cond_arith_value(&rhs, vars, 0) {
                        Ok(v) => v,
                        Err(token) => {
                            eprintln!(
                                "[[: {}: value too great for base (error token is \"{}\")",
                                token, token
                            );
                            return false;
                        }
                    };
                    match op.as_str() {
                        "-eq" => l == r,
                        "-ne" => l != r,
                        "-lt" => l < r,
                        "-le" => l <= r,
                        "-gt" => l > r,
                        "-ge" => l >= r,
                        _ => false,
                    }
                }
                "-nt" | "-ot" | "-ef" => {
                    use std::os::unix::fs::MetadataExt;
                    let ma = std::fs::metadata(&lhs).ok();
                    let mb = std::fs::metadata(&rhs).ok();
                    match op.as_str() {
                        "-nt" => match (
                            ma.as_ref().and_then(|m| m.modified().ok()),
                            mb.as_ref().and_then(|m| m.modified().ok()),
                        ) {
                            (Some(ta), Some(tb)) => ta > tb,
                            (Some(_), None) => true,
                            _ => false,
                        },
                        "-ot" => match (
                            ma.as_ref().and_then(|m| m.modified().ok()),
                            mb.as_ref().and_then(|m| m.modified().ok()),
                        ) {
                            (Some(ta), Some(tb)) => ta < tb,
                            (None, Some(_)) => true,
                            _ => false,
                        },
                        "-ef" => match (ma, mb) {
                            (Some(a), Some(b)) => a.dev() == b.dev() && a.ino() == b.ino(),
                            _ => false,
                        },
                        _ => false,
                    }
                }
                _ => false,
            }
        }
    }
}

fn eval_cond_unary(op: &str, val: &str) -> bool {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};

    match op {
        "-z" => val.is_empty(),
        "-n" => !val.is_empty(),
        "-e" => std::path::Path::new(val).exists(),
        "-f" => std::path::Path::new(val).is_file(),
        "-d" => std::path::Path::new(val).is_dir(),
        "-h" | "-L" => std::fs::symlink_metadata(val)
            .map(|m| m.file_type().is_symlink())
            .unwrap_or(false),
        "-s" => std::fs::metadata(val).map(|m| m.len() > 0).unwrap_or(false),
        "-r" => std::fs::metadata(val)
            .map(|m| (m.permissions().mode() & 0o444) != 0)
            .unwrap_or(false),
        "-w" => std::fs::metadata(val)
            .map(|m| (m.permissions().mode() & 0o222) != 0)
            .unwrap_or(false),
        "-x" => std::fs::metadata(val)
            .map(|m| (m.permissions().mode() & 0o111) != 0)
            .unwrap_or(false),
        "-b" | "-c" | "-p" | "-S" => {
            let mode = std::fs::metadata(val)
                .map(|m| m.permissions().mode())
                .unwrap_or(0);

            match op {
                "-b" => (mode & libc::S_IFMT) == libc::S_IFBLK,
                "-c" => (mode & libc::S_IFMT) == libc::S_IFCHR,
                "-p" => (mode & libc::S_IFMT) == libc::S_IFIFO,
                "-S" => (mode & libc::S_IFMT) == libc::S_IFSOCK,
                _ => false,
            }
        }
        "-t" => val
            .parse::<i32>()
            .map(|fd| unsafe { libc::isatty(fd) != 0 })
            .unwrap_or(false),
        "-u" | "-g" | "-k" => {
            let mode = std::fs::metadata(val)
                .map(|m| m.permissions().mode())
                .unwrap_or(0);

            match op {
                "-u" => mode & libc::S_ISUID != 0,
                "-g" => mode & libc::S_ISGID != 0,
                "-k" => mode & libc::S_ISVTX != 0,
                _ => false,
            }
        }
        "-G" => std::fs::metadata(val)
            .map(|m| m.gid() == unsafe { libc::getegid() })
            .unwrap_or(false),
        "-O" => std::fs::metadata(val)
            .map(|m| m.uid() == unsafe { libc::geteuid() })
            .unwrap_or(false),
        "-N" => std::fs::metadata(val)
            .map(|m| m.mtime() > m.atime())
            .unwrap_or(false),
        _ => false,
    }
}

/// Expand a conditional-expression operand to plain text, dropping quote
/// characters so `[[ -v "a[*]" ]]` addresses the array element expression.
fn cond_word_text(
    w: &Word,
    vars: &mut ShellVars,
    aliases: &HashMap<String, String>,
    funcs: &HashMap<String, AstCommand>,
) -> String {
    let mut out = String::new();
    for part in &w.0 {
        out.push_str(&expand_part_text(part, vars, aliases, funcs));
    }
    out
}

/// Build the glob pattern for `[[ text == word ]]`. Quoted pieces contribute
/// literal text; unquoted pieces keep their glob meaning, as in bash.
fn expand_glob_pattern(
    w: &Word,
    vars: &mut ShellVars,
    aliases: &HashMap<String, String>,
    funcs: &HashMap<String, AstCommand>,
) -> String {
    let mut out = String::new();
    for part in &w.0 {
        match part {
            WordPart::SQuote(s) => out.push_str(&glob_quote_literal(s)),
            WordPart::DQuote(parts) => {
                let mut quoted = String::new();
                for p in parts {
                    quoted.push_str(&expand_part_text(p, vars, aliases, funcs));
                }
                out.push_str(&glob_quote_literal(&quoted));
            }
            other => out.push_str(&expand_part_text(other, vars, aliases, funcs)),
        }
    }
    out
}

/// Escape glob metacharacters (and backslash itself) so quoted text is matched
/// literally by `match_glob_with`.
fn glob_quote_literal(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if matches!(c, '\\' | '*' | '?' | '[' | ']' | '@' | '!' | '+' | '(' | ')') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

fn is_arith_identifier(s: &str) -> bool {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first.is_ascii_alphabetic() || first == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn arith_digit(c: char, base: u32) -> Option<i64> {
    let value = match c {
        '0'..='9' => c as i64 - '0' as i64,
        'a'..='z' => 10 + (c as i64 - 'a' as i64),
        'A'..='Z' => {
            if base <= 36 {
                10 + (c as i64 - 'A' as i64)
            } else {
                36 + (c as i64 - 'A' as i64)
            }
        }
        '@' => 62,
        '_' => 63,
        _ => return None,
    };
    (value < base as i64).then_some(value)
}

/// Parse a bash arithmetic integer literal: decimal, 0-prefixed octal, 0x
/// hexadecimal, or `base#digits`. `Ok(None)` means the text is not a literal.
fn parse_arith_literal(t: &str) -> Result<Option<i64>, String> {
    let (negative, body) = if let Some(r) = t.strip_prefix('-') {
        (true, r)
    } else if let Some(r) = t.strip_prefix('+') {
        (false, r)
    } else {
        (false, t)
    };
    if body.is_empty() || !body.as_bytes()[0].is_ascii_digit() {
        return Ok(None);
    }
    let magnitude = if let Some((base_text, digits)) = body.split_once('#') {
        let base: u32 = base_text.parse().map_err(|_| t.to_string())?;
        if !(2..=64).contains(&base) || digits.is_empty() {
            return Err(t.to_string());
        }
        let mut value = 0i64;
        for c in digits.chars() {
            let digit = arith_digit(c, base).ok_or_else(|| t.to_string())?;
            value = value
                .checked_mul(base as i64)
                .and_then(|v| v.checked_add(digit))
                .ok_or_else(|| t.to_string())?;
        }
        value
    } else if let Some(hex) = body.strip_prefix("0x").or_else(|| body.strip_prefix("0X")) {
        if hex.is_empty() {
            return Err(t.to_string());
        }
        i64::from_str_radix(hex, 16).map_err(|_| t.to_string())?
    } else if body.len() > 1 && body.starts_with('0') {
        if !body[1..].bytes().all(|b| (b'0'..=b'7').contains(&b)) {
            return Err(t.to_string());
        }
        i64::from_str_radix(&body[1..], 8).map_err(|_| t.to_string())?
    } else {
        body.parse::<i64>().map_err(|_| t.to_string())?
    };
    Ok(Some(if negative { -magnitude } else { magnitude }))
}

/// Evaluate one operand of `[[ x -eq y ]]` with bash arithmetic rules.
fn cond_arith_value(s: &str, vars: &ShellVars, depth: usize) -> Result<i64, String> {
    let t = s.trim();
    if t.is_empty() {
        return Ok(0);
    }
    if let Some(value) = parse_arith_literal(t)? {
        return Ok(value);
    }
    let (negative, ident) = if let Some(r) = t.strip_prefix('-') {
        (true, r)
    } else if let Some(r) = t.strip_prefix('+') {
        (false, r)
    } else {
        (false, t)
    };
    if is_arith_identifier(ident) {
        let value = if depth < 8 {
            match vars.get(ident) {
                Some(raw) => cond_arith_value(&raw, vars, depth + 1)?,
                None => 0,
            }
        } else {
            0
        };
        return Ok(if negative { -value } else { value });
    }
    Err(t.to_string())
}

/// Build the pattern used by `[[ text =~ word ]]`. Unquoted pieces keep their
/// regex meaning (including values coming from parameter expansion); quoted
/// pieces are escaped so they match literally, as in bash.
fn expand_regex_pattern(
    w: &Word,
    vars: &mut ShellVars,
    aliases: &HashMap<String, String>,
    funcs: &HashMap<String, AstCommand>,
) -> String {
    let mut out = String::new();

    for part in &w.0 {
        match part {
            WordPart::SQuote(s) => out.push_str(&regex_quote_literal(s)),
            WordPart::DQuote(parts) => {
                let mut quoted = String::new();
                for p in parts {
                    quoted.push_str(&expand_part_text(p, vars, aliases, funcs));
                }
                out.push_str(&regex_quote_literal(&quoted));
            }
            other => out.push_str(&expand_part_text(other, vars, aliases, funcs)),
        }
    }

    out
}

/// Escape characters that the built-in regex engine treats specially so the
/// text is matched as a literal string.
fn regex_quote_literal(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if matches!(c, '\\' | '.' | '[' | ']' | '(' | ')' | '*' | '+' | '?' | '^' | '$') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

enum RegexKind {
    Char(char),
    Any,
    Class(Vec<(char, char)>, bool),
    GroupStart(usize),
    GroupEnd(usize),
}

struct RegexToken {
    kind: RegexKind,
    quant: Option<char>,
}

/// Match a regular expression and populate BASH_REMATCH with the whole match
/// followed by each captured subgroup.
fn regex_match_into(pattern: &str, text: &str, vars: &mut ShellVars, original: &str) -> bool {
    let mut caps: Vec<Option<(usize, usize)>> = Vec::new();
    if !regex_match_core(pattern, text, &mut caps) {
        return false;
    }
    let chars: Vec<char> = original.chars().collect();
    let vals: Vec<String> = caps
        .iter()
        .map(|range| match range {
            Some((a, b)) if *a <= *b && *b <= chars.len() => chars[*a..*b].iter().collect(),
            _ => String::new(),
        })
        .collect();
    vars.set_array("BASH_REMATCH", vals);
    true
}

fn regex_match_core(
    pattern: &str,
    text: &str,
    caps: &mut Vec<Option<(usize, usize)>>,
) -> bool {
    let mut p = pattern;
    let mut anchor_start = false;
    let mut anchor_end = false;

    if let Some(stripped) = p.strip_prefix('^') {
        anchor_start = true;
        p = stripped;
    }

    if let Some(stripped) = strip_unescaped_dollar(p) {
        anchor_end = true;
        p = stripped;
    }

    let tokens = match parse_regex_tokens(p) {
        Some(t) => t,
        None => return false,
    };
    let groups = tokens
        .iter()
        .filter(|t| matches!(t.kind, RegexKind::GroupStart(_)))
        .count();
    caps.clear();
    caps.resize(groups + 1, None);

    let text_chars: Vec<char> = text.chars().collect();

    if anchor_start {
        regex_match_here(&tokens, 0, &text_chars, 0, anchor_end, caps, 0)
    } else {
        for start in 0..=text_chars.len() {
            if regex_match_here(&tokens, 0, &text_chars, start, anchor_end, caps, start) {
                return true;
            }
        }
        false
    }
}

fn strip_unescaped_dollar(s: &str) -> Option<&str> {
    if !s.ends_with('$') {
        return None;
    }

    let bytes = s.as_bytes();
    let mut backslashes = 0;
    let mut i = bytes.len() as isize - 2;

    while i >= 0 && bytes[i as usize] == b'\\' {
        backslashes += 1;
        i -= 1;
    }

    if backslashes % 2 == 0 {
        Some(&s[..s.len() - 1])
    } else {
        None
    }
}

fn parse_regex_tokens(p: &str) -> Option<Vec<RegexToken>> {
    let chars: Vec<char> = p.chars().collect();
    let mut tokens = Vec::new();
    let mut i = 0;
    let mut next_group = 0usize;
    let mut group_stack: Vec<usize> = Vec::new();

    while i < chars.len() {
        let kind = match chars[i] {
            '\\' => {
                i += 1;
                if i >= chars.len() {
                    return None;
                }
                let c = chars[i];
                i += 1;
                RegexKind::Char(c)
            }
            '.' => {
                i += 1;
                RegexKind::Any
            }
            '[' => {
                let (kind, next) = parse_regex_class(&chars, i + 1)?;
                i = next;
                kind
            }
            '(' => {
                i += 1;
                let g = next_group;
                next_group += 1;
                group_stack.push(g);
                RegexKind::GroupStart(g)
            }
            ')' => {
                i += 1;
                let g = group_stack.pop()?;
                RegexKind::GroupEnd(g)
            }
            c => {
                i += 1;
                RegexKind::Char(c)
            }
        };

        let is_group = matches!(kind, RegexKind::GroupStart(_) | RegexKind::GroupEnd(_));
        let quant = if !is_group && i < chars.len() && (chars[i] == '*' || chars[i] == '+' || chars[i] == '?') {
            let q = chars[i];
            i += 1;
            Some(q)
        } else {
            None
        };

        tokens.push(RegexToken { kind, quant });
    }

    Some(tokens)
}

fn parse_regex_class(chars: &[char], mut i: usize) -> Option<(RegexKind, usize)> {
    let mut negate = false;

    if i < chars.len() && (chars[i] == '!' || chars[i] == '^') {
        negate = true;
        i += 1;
    }

    let mut ranges = Vec::new();

    if i < chars.len() && chars[i] == ']' {
        ranges.push((']', ']'));
        i += 1;
    }

    while i < chars.len() && chars[i] != ']' {
        let start = if chars[i] == '\\' {
            i += 1;
            if i >= chars.len() {
                return None;
            }
            chars[i]
        } else {
            chars[i]
        };

        i += 1;

        if i + 1 < chars.len() && chars[i] == '-' && chars[i + 1] != ']' {
            i += 1;

            let end = if chars[i] == '\\' {
                i += 1;
                if i >= chars.len() {
                    return None;
                }
                chars[i]
            } else {
                chars[i]
            };

            i += 1;
            ranges.push((start, end));
        } else {
            ranges.push((start, start));
        }
    }

    if i >= chars.len() {
        return None;
    }

    i += 1;

    Some((RegexKind::Class(ranges, negate), i))
}

fn regex_match_here(
    tokens: &[RegexToken],
    ti: usize,
    text: &[char],
    si: usize,
    anchor_end: bool,
    caps: &mut Vec<Option<(usize, usize)>>,
    match_start: usize,
) -> bool {
    if ti == tokens.len() {
        if anchor_end && si != text.len() {
            return false;
        }
        if let Some(slot) = caps.first_mut() {
            *slot = Some((match_start, si));
        }
        return true;
    }

    let token = &tokens[ti];

    match &token.kind {
        RegexKind::GroupStart(g) => {
            let old = caps.get(g + 1).copied().flatten();
            if let Some(slot) = caps.get_mut(g + 1) {
                *slot = Some((si, si));
            }
            if regex_match_here(tokens, ti + 1, text, si, anchor_end, caps, match_start) {
                return true;
            }
            if let Some(slot) = caps.get_mut(g + 1) {
                *slot = old;
            }
            false
        }
        RegexKind::GroupEnd(g) => {
            let old = caps.get(g + 1).copied().flatten();
            if let Some(slot) = caps.get_mut(g + 1) {
                if let Some((start, _)) = old {
                    *slot = Some((start, si));
                }
            }
            if regex_match_here(tokens, ti + 1, text, si, anchor_end, caps, match_start) {
                return true;
            }
            if let Some(slot) = caps.get_mut(g + 1) {
                *slot = old;
            }
            false
        }
        kind => match token.quant {
            Some('*') => regex_match_repeat(
                tokens, ti, kind, 0, None, text, si, 0, anchor_end, caps, match_start,
            ),
            Some('+') => regex_match_repeat(
                tokens, ti, kind, 1, None, text, si, 0, anchor_end, caps, match_start,
            ),
            Some('?') => regex_match_repeat(
                tokens, ti, kind, 0, Some(1), text, si, 0, anchor_end, caps, match_start,
            ),
            _ => {
                si < text.len()
                    && regex_match_one(kind, text[si])
                    && regex_match_here(
                        tokens,
                        ti + 1,
                        text,
                        si + 1,
                        anchor_end,
                        caps,
                        match_start,
                    )
            }
        },
    }
}

/// Greedy backtracking for `*`, `+` and `?` quantifiers: consume another
/// matching character first, then try the rest of the pattern at each level.
fn regex_match_repeat(
    tokens: &[RegexToken],
    ti: usize,
    kind: &RegexKind,
    min: usize,
    max: Option<usize>,
    text: &[char],
    si: usize,
    count: usize,
    anchor_end: bool,
    caps: &mut Vec<Option<(usize, usize)>>,
    match_start: usize,
) -> bool {
    if max.map(|m| count < m).unwrap_or(true)
        && si < text.len()
        && regex_match_one(kind, text[si])
        && regex_match_repeat(
            tokens,
            ti,
            kind,
            min,
            max,
            text,
            si + 1,
            count + 1,
            anchor_end,
            caps,
            match_start,
        )
    {
        return true;
    }

    if count >= min {
        return regex_match_here(tokens, ti + 1, text, si, anchor_end, caps, match_start);
    }

    false
}

fn regex_match_one(kind: &RegexKind, c: char) -> bool {
    match kind {
        RegexKind::Char(x) => c == *x,
        RegexKind::Any => true,
        RegexKind::GroupStart(_) | RegexKind::GroupEnd(_) => false,
        RegexKind::Class(ranges, negate) => {
            let mut ok = false;

            for (a, b) in ranges {
                if c >= *a && c <= *b {
                    ok = true;
                    break;
                }
            }

            if *negate {
                !ok
            } else {
                ok
            }
        }
    }
}
