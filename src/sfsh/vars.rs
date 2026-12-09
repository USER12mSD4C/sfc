use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::env;
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

/// Marker for an unassigned slot in an indexed array. Shell values cannot
/// contain NUL, so this is safe as an internal sentinel.
pub const ARRAY_UNSET: &str = "\u{0}";

/// Associative array storage that reproduces bash's iteration order exactly.
///
/// bash keeps a chained hash table: FNV-1 (32-bit) over the key, 1024 buckets
/// initially, growing to `buckets * 4` when an insert would exceed twice the
/// bucket count. New keys are pushed at the head of their bucket chain, so a
/// bucket iterates newest-first; buckets iterate ascending. Rehashing walks
/// the old table in iteration order and head-inserts each key into the new
/// one, which is why the order cannot be recomputed from the key set alone -
/// the table state is maintained incrementally here.
#[derive(Clone, Debug)]
pub struct AssocMap {
    map: HashMap<String, String>,
    buckets: Vec<Vec<String>>,
    nbuckets: usize,
}

/// FNV-1 32-bit, the hash bash uses for associative-array keys.
pub fn assoc_hash(key: &str) -> u64 {
    let mut h: u32 = 2_166_136_261;
    for b in key.as_bytes() {
        h = h.wrapping_mul(16_777_619);
        h ^= *b as u32;
    }
    h as u64
}

impl AssocMap {
    pub fn new() -> Self {
        Self {
            map: HashMap::new(),
            buckets: vec![Vec::new(); 1024],
            nbuckets: 1024,
        }
    }

    fn rehash(&mut self) {
        let old = self.ordered_keys();
        self.nbuckets *= 4;
        self.buckets = vec![Vec::new(); self.nbuckets];
        for key in old {
            let b = (assoc_hash(&key) % self.nbuckets as u64) as usize;
            self.buckets[b].insert(0, key);
        }
    }

    pub fn insert(&mut self, key: String, value: String) {
        if self.map.contains_key(&key) {
            // Updating an existing key keeps its place in the table.
            self.map.insert(key, value);
            return;
        }
        if self.map.len() + 1 > 2 * self.nbuckets {
            self.rehash();
        }
        let b = (assoc_hash(&key) % self.nbuckets as u64) as usize;
        self.buckets[b].insert(0, key.clone());
        self.map.insert(key, value);
    }

    pub fn remove(&mut self, key: &str) -> Option<String> {
        let old = self.map.remove(key);
        if old.is_some() {
            let b = (assoc_hash(key) % self.nbuckets as u64) as usize;
            if let Some(chain) = self.buckets.get_mut(b) {
                if let Some(pos) = chain.iter().position(|k| k == key) {
                    chain.remove(pos);
                }
            }
        }
        old
    }

    /// Keys in bash's iteration order: buckets ascending, chains head-first.
    pub fn ordered_keys(&self) -> Vec<String> {
        let mut out = Vec::with_capacity(self.map.len());
        for chain in &self.buckets {
            for key in chain {
                if self.map.contains_key(key) {
                    out.push(key.clone());
                }
            }
        }
        out
    }
}

impl Default for AssocMap {
    fn default() -> Self {
        Self::new()
    }
}

impl std::ops::Deref for AssocMap {
    type Target = HashMap<String, String>;
    fn deref(&self) -> &Self::Target {
        &self.map
    }
}

/// `shopt` options that are enabled in a fresh shell. Bash publishes the
/// enabled options through `$BASHOPTS`; sfsh keeps only explicitly changed
/// options in `shopt_opts`, so the defaults are listed here as well.
const DEFAULT_ENABLED_SHOPTS: &[&str] = &[
    "checkwinsize",
    "cmdhist",
    "complete_fullquote",
    "extquote",
    "force_fignore",
    "globasciiranges",
    "globskipdots",
    "hostcomplete",
    "interactive_comments",
    "patsub_replacement",
    "progcomp",
    "promptvars",
    "sourcepath",
];

/// Names used to build `$SHELLOPTS` from the enabled `set -o` flags.
const SET_OPTION_NAMES: &[&str] = &[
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

fn system_hostname() -> &'static str {
    static HOST: OnceLock<String> = OnceLock::new();
    HOST.get_or_init(|| {
        if let Ok(name) = std::fs::read_to_string("/etc/hostname") {
            let name = name.trim();
            if !name.is_empty() {
                return name.to_string();
            }
        }
        let mut buf = [0i8; 256];
        if unsafe { libc::gethostname(buf.as_mut_ptr(), buf.len()) } == 0 {
            let name = unsafe { std::ffi::CStr::from_ptr(buf.as_ptr()) }
                .to_string_lossy()
                .into_owned();
            if !name.is_empty() {
                return name;
            }
        }
        "localhost".to_string()
    })
    .as_str()
}

#[derive(Clone)]
pub struct ShellVars {
    pub vars: HashMap<String, String>,
    pub exported: HashMap<String, String>,
    /// Names marked for export but still unset (`export NAME`,
    /// `declare -x NAME`). They must not appear as empty-valued variables.
    pub exported_unset: HashSet<String>,
    pub arrays: HashMap<String, Vec<String>>,
    pub assoc: HashMap<String, AssocMap>,
    pub positional: Vec<String>,
    pub last_status: i32,
    /// Set when an unbound variable is expanded with `set -u`.
    pub nounset_error: bool,
    /// Set when a glob fails to match while `failglob` is enabled.
    pub glob_error: bool,
    /// Set when an arithmetic expression has invalid syntax.
    pub arith_error: bool,
    /// Right-hand source of a division by zero, reported by bash as an error token.
    pub arith_div_zero: Option<String>,
    /// Error token for a negative exponent in `**`.
    pub arith_exponent_error: Option<String>,
    /// Error token for an unsupported prefixed base such as `0b101`.
    pub arith_base_error: Option<String>,
    /// Set when an invalid braced parameter expansion is encountered.
    pub bad_subst_error: bool,
    /// Exit status of the most recent command substitution, recorded by the
    /// parent so assignment-only commands can adopt it as bash does.
    pub last_cmdsub_status: Option<i32>,
    pub last_bg_pid: u32,
    pub shell_pid: u32,
    pub opts: HashMap<char, bool>,
    pub shopt_opts: HashMap<String, bool>,
    pub namerefs: HashMap<String, String>,
    /// declare attributes (i, x, r, a, A, n, l, u) by variable name.
    pub var_attrs: HashMap<String, String>,
    /// True while evaluating a condition where bash suppresses the ERR trap.
    pub suppress_err: bool,
    pub readonly: HashSet<String>,
    /// Functions marked readonly with `readonly -f`.
    pub readonly_funcs: HashSet<String>,
    pub local_stack: Vec<HashMap<String, String>>,
    /// Names declared local but currently unset. A marker keeps the outer
    /// scope shadowed after `unset x` inside a function, as bash does.
    pub local_unset: Vec<HashSet<String>>,
    /// Attributes attached to local variables. These disappear with the frame.
    pub local_attrs: Vec<HashMap<String, String>>,
    /// Number of function calls on the stack; `local` is only valid inside one.
    pub func_depth: usize,
    /// Active function names, innermost last (bash `$FUNCNAME`).
    pub func_names: Vec<String>,
    /// Line number of each active function call site, innermost last
    /// (bash `$BASH_LINENO`). Pushed together with `func_names`.
    pub bash_linenos: Vec<usize>,
    /// Source line of the command currently being executed. Used as the call
    /// site line when a function is entered.
    pub current_line: usize,
    /// State of the self-contained PRNG behind `$RANDOM`.
    pub random_state: Cell<u64>,
    /// Byte offset of the next option character in the current `getopts`
    /// argument (one-based, after the leading dash).
    pub getopts_pos: usize,
    /// Last `OPTIND` value written by `getopts`. An assignment outside the
    /// builtin clears this so an explicit reset restarts the current argument.
    pub getopts_optind_written: Option<usize>,
    /// Right-hand side of the assignment most recently expanded. Used to
    /// recognise `name+=value` when applying the integer attribute.
    pub pending_assignment_rhs: Option<String>,
    /// `set -n`: parse commands but skip execution until `set +n`.
    pub noexec: bool,
    /// Set when `set -n` is actually executed: the rest of the current parsed
    /// input is suppressed, including a later `set +n`. bash resets this when
    /// it starts reading a new input unit (e.g. the next interactive line).
    pub noexec_stop: bool,
    /// Number of enclosing loop bodies being executed.
    pub loop_depth: usize,
    /// `loop_depth` value at each function call, so `break` in a function
    /// cannot escape a loop that encloses the call.
    pub func_loop_bases: Vec<usize>,
    pub argv0: String,
    /// Source text of the command currently being executed (`$BASH_COMMAND`).
    pub bash_command: String,
    /// True while a DEBUG/ERR/EXIT trap body is running; trap bodies must see
    /// the command that triggered them, not their own source text.
    pub in_trap_body: bool,
    pub dir_stack: Vec<String>,
}

impl ShellVars {
    pub fn new() -> Self {
        let mut exported = HashMap::new();
        for (k, v) in env::vars() {
            exported.insert(k, v);
        }
        // A child process started with an explicit working directory can
        // inherit a stale $PWD. Shells initialize PWD to the real directory
        // unless the inherited value still names it.
        if let Ok(current) = env::current_dir() {
            let inherited_ok = env::var("PWD").ok().is_some_and(|pwd| {
                std::path::Path::new(&pwd).is_absolute()
                    && std::fs::canonicalize(&pwd).ok()
                        == std::fs::canonicalize(&current).ok()
            });
            if !inherited_ok {
                exported.insert("PWD".to_string(), current.to_string_lossy().into_owned());
            }
        }

        // bash starts every shell with OPTIND=1 even when the inherited
        // environment does not export it.
        let mut initial_vars = HashMap::new();
        initial_vars.insert("OPTIND".to_string(), "1".to_string());

        let mut opts = HashMap::new();
        opts.insert('B', true);
        opts.insert('C', false);
        opts.insert('E', false);
        opts.insert('e', false);
        opts.insert('f', false);
        opts.insert('h', true);
        opts.insert('I', true);
        opts.insert('p', false);
        opts.insert('u', false);
        opts.insert('x', false);

        Self {
            vars: initial_vars,
            exported,
            exported_unset: HashSet::new(),
            arrays: HashMap::new(),
            assoc: HashMap::new(),
            positional: Vec::new(),
            last_status: 0,
            nounset_error: false,
            glob_error: false,
            arith_error: false,
            arith_div_zero: None,
            arith_exponent_error: None,
            arith_base_error: None,
            bad_subst_error: false,
            last_cmdsub_status: None,
            last_bg_pid: 0,
            shell_pid: std::process::id(),
            opts,
            shopt_opts: HashMap::new(),
            namerefs: HashMap::new(),
            var_attrs: HashMap::new(),
            suppress_err: false,
            readonly: HashSet::new(),
            readonly_funcs: HashSet::new(),
            local_stack: Vec::new(),
            local_unset: Vec::new(),
            local_attrs: Vec::new(),
            func_depth: 0,
            func_names: Vec::new(),
            bash_linenos: Vec::new(),
            current_line: 1,
            random_state: Cell::new(Self::random_seed()),
            getopts_pos: 1,
            getopts_optind_written: None,
            pending_assignment_rhs: None,
            noexec: false,
            noexec_stop: false,
            loop_depth: 0,
            func_loop_bases: Vec::new(),
            argv0: std::env::args()
                .next()
                .unwrap_or_else(|| "sfsh".to_string()),
            bash_command: std::env::args()
                .next()
                .unwrap_or_else(|| "sfsh".to_string()),
            in_trap_body: false,
            dir_stack: Vec::new(),
        }
    }

    fn random_seed() -> u64 {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9e37_79b9_7f4a_7c15);
        let pid = std::process::id() as u64;
        let seed = nanos ^ (pid << 32) ^ (pid.wrapping_mul(0x9e37_79b9));
        if seed == 0 {
            0x9e37_79b9_7f4a_7c15
        } else {
            seed
        }
    }

    /// Advance the xorshift64* state and return a bash-compatible `$RANDOM`
    /// value (a 15-bit positive integer).
    pub fn next_random(&self) -> u32 {
        let mut x = self.random_state.get();
        if x == 0 {
            x = Self::random_seed();
        }
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.random_state.set(x);
        ((x >> 47) & 0x7fff) as u32
    }

    /// Values of the shell-maintained arrays that are not stored in
    /// `self.arrays` (innermost frame first, like bash).
    pub fn special_array_values(&self, name: &str) -> Option<Vec<String>> {
        match name {
            "FUNCNAME" => Some(self.func_names.iter().rev().cloned().collect()),
            "BASH_LINENO" => Some(
                self.bash_linenos
                    .iter()
                    .rev()
                    .map(|line| line.to_string())
                    .collect(),
            ),
            // Bash only exposes BASH_SOURCE while a function (or sourced file)
            // is active; at top level the array is unset.
            "BASH_SOURCE" if self.func_depth > 0 => Some(vec![self.argv0.clone()]),
            "BASH_VERSINFO" => Some(vec![
                "5".to_string(),
                "2".to_string(),
                "37".to_string(),
                "1".to_string(),
                "release".to_string(),
                format!(
                    "{}-unknown-{}-gnu",
                    env::consts::ARCH,
                    env::consts::OS
                ),
            ]),
            _ => None,
        }
    }

    pub fn special_array_elem(&self, name: &str, idx: usize) -> Option<String> {
        self.special_array_values(name)
            .and_then(|values| values.get(idx).cloned())
    }

    pub fn special_array_len(&self, name: &str) -> Option<usize> {
        self.special_array_values(name).map(|values| values.len())
    }

    pub fn get(&self, name: &str) -> Option<String> {
        if let Some(start) = name.find('[') {
            if name.ends_with(']') {
                let base = &name[..start];
                let key = &name[start + 1..name.len() - 1];
                if self.special_array_values(base).is_some() {
                    let idx = if let Ok(n) = key.parse::<usize>() {
                        n
                    } else {
                        let mut copy = ShellVars::clone(self);
                        crate::sfsh::expand::eval_arith(key, &mut copy)
                            .parse()
                            .unwrap_or(0)
                    };
                    return self.special_array_elem(base, idx);
                }
                if let Some(map) = self.assoc.get(base) {
                    return Some(map.get(key).cloned().unwrap_or_default());
                }
                if self.arrays.contains_key(base) {
                    let idx = if let Ok(n) = key.parse::<usize>() {
                        n
                    } else {
                        let mut copy = ShellVars::clone(self);
                        crate::sfsh::expand::eval_arith(key, &mut copy)
                            .parse()
                            .unwrap_or(0)
                    };
                    return Some(self.get_array_elem(base, idx).unwrap_or_default());
                }
            }
        }
        match name {
            "?" => Some(self.last_status.to_string()),
            "$" => Some(self.shell_pid.to_string()),
            "!" => Some(self.last_bg_pid.to_string()),
            "#" => Some(self.positional.len().to_string()),
            "-" => {
                let mut s = String::new();
                for (c, on) in &self.opts {
                    if *on {
                        s.push(*c);
                    }
                }
                Some(s)
            }
            "0" => Some(self.argv0.clone()),
            "@" | "*" => {
                if self.positional.is_empty() {
                    Some(String::new())
                } else {
                    Some(self.positional.join(" "))
                }
            }
            _ if name.chars().all(|c| c.is_ascii_digit()) && !name.is_empty() => {
                let n: usize = name.parse().unwrap_or(0);
                if n == 0 {
                    Some(self.argv0.clone())
                } else {
                    self.positional.get(n.saturating_sub(1)).cloned()
                }
            }
            _ if name.contains('[') && name.ends_with(']') => {
                let base = name.split('[').next().unwrap_or("");
                if let Some(values) = self.special_array_values(base) {
                    let key = &name[name.find('[').unwrap() + 1..name.len() - 1];
                    let idx: usize = key.parse().unwrap_or(0);
                    return values.get(idx).cloned();
                }
                match base {
                    "BASH_SOURCE" if self.func_depth > 0 => Some(self.argv0.clone()),
                    _ => None,
                }
            }
            "FUNCNAME" => self.func_names.last().cloned(),
            "RANDOM" => Some(self.next_random().to_string()),
            "BASH_VERSION" => Some("5.2.37(1)-release".to_string()),
            "BASH" => Some("/bin/bash".to_string()),
            "BASHOPTS" => Some(self.shopt_option_string()),
            "BASHPID" => Some(self.shell_pid.to_string()),
            "BASH_ALIASES" | "BASH_CMDS" | "BASH_EXECUTION_STRING"
            | "BASH_LOADABLES_PATH" | "BASH_MONOSECONDS" => Some(String::new()),
            "BASH_LINENO" => self.special_array_elem("BASH_LINENO", 0),
            "BASH_ARGC" | "BASH_ARGV" => Some("0".to_string()),
            "BASH_COMMAND" => Some(self.bash_command.clone()),
            "BASH_ARGV0" | "BASH_SOURCE" => Some(self.argv0.clone()),
            "BASH_SUBSHELL" => Some("0".to_string()),
            "BASH_VERSINFO" => Some("5".to_string()),
            "BASH_COMPAT" => Some("5.2".to_string()),
            "OSTYPE" => Some("linux-gnu".to_string()),
            "MACHTYPE" => Some("x86_64-pc-linux-gnu".to_string()),
            "HOSTTYPE" => Some("x86_64".to_string()),
            "EUID" => Some(unsafe { libc::geteuid() }.to_string()),
            "UID" => Some(unsafe { libc::getuid() }.to_string()),
            "PPID" => Some(unsafe { libc::getppid() }.to_string()),
            "HOSTNAME" => Some(system_hostname().to_string()),
            "SHELLOPTS" => Some(self.shell_option_string()),
            _ => {
                if let Some(target) = self.namerefs.get(name).cloned() {
                    return self.get(&target);
                }
                for i in (0..self.local_stack.len()).rev() {
                    if self.local_unset[i].contains(name) {
                        return None;
                    }
                    if let Some(v) = self.local_stack[i].get(name) {
                        return Some(v.clone());
                    }
                }

                self.vars
                    .get(name)
                    .or_else(|| self.exported.get(name))
                    .cloned()
            }
        }
    }

    pub fn set(&mut self, name: &str, val: &str, export: bool) {
        self.pending_assignment_rhs = None;
        if name == "OPTIND" {
            // Assigning OPTIND outside `getopts` restarts option scanning.
            self.getopts_pos = 1;
            self.getopts_optind_written = None;
        }
        if name == "RANDOM" {
            // Bash treats an assignment to RANDOM as seeding the generator.
            let seed = val.parse::<u64>().unwrap_or_else(|_| Self::random_seed());
            self.random_state.set(if seed == 0 { Self::random_seed() } else { seed });
            return;
        }
        if let Some(target) = self.namerefs.get(name).cloned() {
            self.set(&target, val, export);
            return;
        }
        if self.readonly.contains(name) {
            eprintln!("sfsh: {}: readonly variable", name);
            return;
        }

        self.set_force(name, val, export);
    }

    pub fn set_force(&mut self, name: &str, val: &str, export: bool) {
        if let Some(start) = name.find('[') {
            if name.ends_with(']') {
                let base = &name[..start];
                let idx_str = &name[start + 1..name.len() - 1];

                if idx_str != "@" && idx_str != "*" && is_var_name(base) {
                    if self.assoc.contains_key(base) {
                        self.assoc
                            .entry(base.to_string())
                            .or_default()
                            .insert(idx_str.to_string(), val.to_string());
                        return;
                    }
                    let idx = if let Ok(n) = idx_str.parse::<usize>() {
                        n
                    } else {
                        crate::sfsh::expand::eval_arith(idx_str, self)
                            .parse()
                            .unwrap_or(0)
                    };

                    self.set_array_elem(base, idx, val);
                    return;
                }
            }
        }

        let was_exported =
            self.exported.contains_key(name) || self.exported_unset.contains(name);
        self.exported_unset.remove(name);

        if export {
            self.vars.remove(name);
            self.exported.insert(name.to_string(), val.to_string());
            env::set_var(name, val);
        } else {
            for i in (0..self.local_stack.len()).rev() {
                if self.local_unset[i].contains(name) {
                    self.local_unset[i].remove(name);
                    self.local_stack[i].insert(name.to_string(), val.to_string());
                    return;
                }
                if self.local_stack[i].contains_key(name) {
                    self.local_stack[i].insert(name.to_string(), val.to_string());
                    return;
                }
            }

            if was_exported {
                self.exported.insert(name.to_string(), val.to_string());
                env::set_var(name, val);
            } else {
                self.vars.insert(name.to_string(), val.to_string());
            }
        }
    }

    pub fn is_readonly(&self, name: &str) -> bool {
        self.readonly.contains(name) || self.has_effective_attr(name, 'r')
    }

    pub fn mark_readonly(&mut self, name: &str) {
        self.readonly.insert(name.to_string());

        if self.get(name).is_none() {
            self.set_force(name, "", false);
        }
    }

    pub fn unset(&mut self, name: &str) {
        if self.is_readonly(name) {
            eprintln!("sfsh: {}: readonly variable", name);
            return;
        }
        if name == "OPTIND" {
            self.getopts_pos = 1;
            self.getopts_optind_written = None;
        }

        // Unsetting a local variable must leave an unset marker in that frame
        // so the outer value stays hidden until the function returns.
        for i in (0..self.local_stack.len()).rev() {
            if self.local_stack[i].contains_key(name) || self.local_unset[i].contains(name) {
                self.local_stack[i].remove(name);
                self.local_unset[i].insert(name.to_string());
                self.local_attrs[i].remove(name);
                return;
            }
        }

        self.vars.remove(name);
        self.exported.remove(name);
        self.exported_unset.remove(name);
        self.arrays.remove(name);
        self.assoc.remove(name);
        self.namerefs.remove(name);
        self.var_attrs.remove(name);
        env::remove_var(name);
    }

    pub fn export(&mut self, name: &str) {
        if let Some(v) = self.vars.remove(name) {
            self.exported_unset.remove(name);
            self.exported.insert(name.to_string(), v.clone());
            env::set_var(name, &v);
        } else if !self.exported.contains_key(name) {
            // Marked for export but still unset: bash does not put an empty
            // value into the child environment until a value is assigned.
            self.exported_unset.insert(name.to_string());
            env::remove_var(name);
        }
    }

    /// Remove the export attribute while keeping the value as a normal shell
    /// variable (`declare +x NAME` / `export -n NAME`).
    pub fn unexport(&mut self, name: &str) {
        if self.exported_unset.remove(name) {
            env::remove_var(name);
            self.remove_attr(name, 'x');
            return;
        }
        if let Some(v) = self.exported.remove(name) {
            self.vars.entry(name.to_string()).or_insert(v);
        }
        env::remove_var(name);
        self.remove_attr(name, 'x');
    }

    pub fn set_positional(&mut self, args: Vec<String>) {
        self.positional = args;
    }

    pub fn set_opt(&mut self, c: char, val: bool) {
        self.opts.insert(c, val);
    }

    pub fn shopt(&self, name: &str) -> bool {
        self.shopt_opts
            .get(name)
            .copied()
            .unwrap_or_else(|| crate::sfsh::builtin::shopt_default(name).unwrap_or(false))
    }

    pub fn set_shopt(&mut self, name: &str, val: bool) {
        self.shopt_opts.insert(name.to_string(), val);
    }

    pub fn shopt_explicit(&self, name: &str) -> Option<bool> {
        self.shopt_opts.get(name).copied()
    }

    pub fn shopt_option_string(&self) -> String {
        let mut names: Vec<&str> = DEFAULT_ENABLED_SHOPTS.to_vec();
        names.extend(self.shopt_opts.keys().map(String::as_str));
        names.sort_unstable();
        names.dedup();
        names
            .into_iter()
            .filter(|name| self.shopt(name))
            .collect::<Vec<_>>()
            .join(":")
    }

    /// colon-separated `set -o` options that are currently enabled (`$SHELLOPTS`).
    pub fn shell_option_string(&self) -> String {
        let mut names: Vec<&str> = Vec::new();
        for name in SET_OPTION_NAMES {
            let enabled = crate::sfsh::builtin::set_option_char(name)
                .and_then(|c| self.opts.get(&c).copied())
                .unwrap_or_else(|| {
                    matches!(*name, "braceexpand" | "hashall" | "interactive-comments")
                });
            if enabled {
                names.push(name);
            }
        }
        names.join(":")
    }

    pub fn add_attr(&mut self, name: &str, attr: char) {
        let entry = self.var_attrs.entry(name.to_string()).or_default();
        if !entry.contains(attr) {
            entry.push(attr);
            let mut chars: Vec<char> = entry.chars().collect();
            chars.sort_unstable();
            chars.dedup();
            *entry = chars.into_iter().collect();
        }
    }

    pub fn has_attr(&self, name: &str, attr: char) -> bool {
        self.var_attrs
            .get(name)
            .map(|s| s.contains(attr))
            .unwrap_or(false)
    }

    pub fn remove_attr(&mut self, name: &str, attr: char) {
        if let Some(entry) = self.var_attrs.get_mut(name) {
            entry.retain(|a| a != attr);
        }
    }

    pub fn push_local(&mut self) {
        self.local_stack.push(HashMap::new());
        self.local_unset.push(HashSet::new());
        self.local_attrs.push(HashMap::new());
        self.bash_linenos.push(self.current_line);
    }

    pub fn pop_local(&mut self) {
        self.local_stack.pop();
        self.local_unset.pop();
        self.local_attrs.pop();
        self.bash_linenos.pop();
    }

    /// True when `name` is declared in the innermost local frame.
    pub fn local_has(&self, name: &str) -> bool {
        self.local_stack.last().is_some_and(|frame| frame.contains_key(name))
            || self.local_unset.last().is_some_and(|names| names.contains(name))
    }

    /// Declare `name` in the innermost frame without giving it a value.
    pub fn declare_local_unset(&mut self, name: &str) {
        if name == "OPTIND" {
            self.getopts_pos = 1;
            self.getopts_optind_written = None;
        }
        if let (Some(frame), Some(unset)) = (
            self.local_stack.last_mut(),
            self.local_unset.last_mut(),
        ) {
            frame.remove(name);
            unset.insert(name.to_string());
        } else {
            self.vars.remove(name);
        }
    }

    pub fn local_set(&mut self, name: &str, val: &str) {
        if name == "OPTIND" {
            self.getopts_pos = 1;
            self.getopts_optind_written = None;
        }
        if let (Some(frame), Some(unset)) = (
            self.local_stack.last_mut(),
            self.local_unset.last_mut(),
        ) {
            unset.remove(name);
            frame.insert(name.to_string(), val.to_string());
        } else {
            self.vars.insert(name.to_string(), val.to_string());
        }
    }

    pub fn local_add_attr(&mut self, name: &str, attr: char) {
        if let Some(frame) = self.local_attrs.last_mut() {
            let entry = frame.entry(name.to_string()).or_default();
            if !entry.contains(attr) {
                entry.push(attr);
                let mut chars: Vec<char> = entry.chars().collect();
                chars.sort_unstable();
                chars.dedup();
                *entry = chars.into_iter().collect();
            }
        } else {
            self.add_attr(name, attr);
        }
    }

    pub fn local_remove_attr(&mut self, name: &str, attr: char) {
        if let Some(frame) = self.local_attrs.last_mut() {
            if let Some(entry) = frame.get_mut(name) {
                entry.retain(|a| a != attr);
            }
        } else {
            self.remove_attr(name, attr);
        }
    }

    /// Attributes from active local frames shadow global `declare` attributes.
    pub fn has_effective_attr(&self, name: &str, attr: char) -> bool {
        if self.local_attrs.iter().rev().any(|frame| {
            frame
                .get(name)
                .is_some_and(|attrs| attrs.contains(attr))
        }) {
            return true;
        }
        self.var_attrs
            .get(name)
            .is_some_and(|attrs| attrs.contains(attr))
    }

    pub fn is_exported(&self, name: &str) -> bool {
        self.exported.contains_key(name)
            || self.exported_unset.contains(name)
            || self.has_effective_attr(name, 'x')
    }

    pub fn array_is_set(&self, name: &str) -> bool {
        let name = self.resolve_nameref(name);
        self.arrays.contains_key(&name)
            || self.assoc.contains_key(&name)
            || self.special_array_values(&name).is_some()
    }

    pub fn set_array(&mut self, name: &str, vals: Vec<String>) {
        self.arrays.insert(name.to_string(), vals);
    }

    pub fn get_array(&self, name: &str) -> Option<&Vec<String>> {
        let name = self.resolve_nameref(name);
        self.arrays.get(&name)
    }

    pub fn get_assoc(&self, name: &str) -> Option<&AssocMap> {
        let name = self.resolve_nameref(name);
        self.assoc.get(&name)
    }

    pub fn get_assoc_elem(&self, name: &str, key: &str) -> Option<String> {
        let name = self.resolve_nameref(name);
        self.assoc.get(&name).and_then(|m| m.get(key).cloned())
    }

    pub fn set_assoc_elem(&mut self, name: &str, key: &str, val: &str) {
        self.assoc
            .entry(name.to_string())
            .or_default()
            .insert(key.to_string(), val.to_string());
    }

    /// Follow nameref chains for array operations. A subscript on a nameref
    /// applies to its target, just as `${ref[0]}` does in bash.
    fn resolve_nameref(&self, name: &str) -> String {
        let mut current = name.to_string();
        let mut seen: Vec<String> = Vec::new();
        while let Some(next) = self.namerefs.get(&current).cloned() {
            if seen.contains(&next) {
                break;
            }
            seen.push(next.clone());
            current = next;
        }
        current
    }

    pub fn get_array_elem(&self, name: &str, idx: usize) -> Option<String> {
        let name = self.resolve_nameref(name);
        if let Some(elem) = self.special_array_elem(&name, idx) {
            return Some(elem);
        }
        self.arrays
            .get(&name)
            .and_then(|a| a.get(idx))
            .filter(|v| v.as_str() != ARRAY_UNSET)
            .cloned()
    }

    pub fn array_values(&self, name: &str) -> Vec<String> {
        let name = self.resolve_nameref(name);
        if let Some(values) = self.special_array_values(&name) {
            return values;
        }
        if let Some(map) = self.assoc.get(&name) {
            return Self::assoc_keys_ordered(map)
                .into_iter()
                .filter_map(|k| map.get(&k).cloned())
                .collect();
        }
        self.arrays
            .get(&name)
            .map(|a| {
                a.iter()
                    .filter(|v| v.as_str() != ARRAY_UNSET)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn array_assigned_len(&self, name: &str) -> usize {
        let name = self.resolve_nameref(name);
        if let Some(len) = self.special_array_len(&name) {
            return len;
        }
        if let Some(map) = self.assoc.get(&name) {
            return map.len();
        }
        self.arrays
            .get(&name)
            .map(|a| a.iter().filter(|v| v.as_str() != ARRAY_UNSET).count())
            .unwrap_or(0)
    }

    /// Order associative keys exactly as bash's hash-table walk does.
    pub fn assoc_keys_ordered(map: &AssocMap) -> Vec<String> {
        map.ordered_keys()
    }

    pub fn remove_array_elem(&mut self, name: &str, idx: usize) {
        if let Some(values) = self.arrays.get_mut(name) {
            if let Some(elem) = values.get_mut(idx) {
                // Keep the slot so later indices do not shift, like bash.
                *elem = ARRAY_UNSET.to_string();
            }
        }
    }

    pub fn get_array_len(&self, name: &str) -> usize {
        if let Some(len) = self.special_array_len(name) {
            return len;
        }
        self.arrays.get(name).map(|a| a.len()).unwrap_or(0)
    }

    pub fn set_array_elem(&mut self, name: &str, idx: usize, val: &str) {
        let arr = self.arrays.entry(name.to_string()).or_default();

        if idx >= arr.len() {
            arr.resize(idx + 1, ARRAY_UNSET.to_string());
        }

        arr[idx] = val.to_string();
    }
}

/// Bash `declare -c` capitalises the first letter of each word assigned to a
/// variable.
pub fn capitalize_value(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut at_word_start = true;
    for c in s.chars() {
        if at_word_start && c.is_alphabetic() {
            for u in c.to_uppercase() {
                out.push(u);
            }
            at_word_start = false;
        } else {
            out.push(c);
            at_word_start = c.is_whitespace();
        }
    }
    out
}

pub(crate) fn is_var_name(s: &str) -> bool {
    let mut chars = s.chars();

    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return false,
    }

    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}
