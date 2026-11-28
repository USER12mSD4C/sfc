use std::collections::BTreeMap;
use std::env;
use std::fs::{self, File};
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

const CACHE_PREFIX: &str = "# lem-cache-v2:";

static TMP_ID: AtomicUsize = AtomicUsize::new(0);

pub fn lem_dir() -> PathBuf {
    if let Ok(dir) = env::var("LEM_HOME") {
        if !dir.is_empty() {
            return PathBuf::from(dir);
        }
    }
    PathBuf::from(env::var("HOME").unwrap_or_default()).join(".lem")
}

pub fn envs_dir() -> PathBuf {
    lem_dir().join("envs")
}

fn is_nixos() -> bool {
    Path::new("/run/current-system").exists()
}

fn is_gentoo() -> bool {
    Path::new("/etc/gentoo-release").exists()
}

fn env_path(name: &str) -> PathBuf {
    envs_dir().join(name)
}

fn packages_file(name: &str) -> PathBuf {
    env_path(name).join("packages")
}

fn cache_file(name: &str) -> PathBuf {
    env_path(name).join("cache")
}

fn vars_file(name: &str) -> PathBuf {
    env_path(name).join("vars")
}

fn config_file(name: &str) -> PathBuf {
    env_path(name).join("config")
}

fn validate_name(name: &str) -> Result<(), String> {
    if name.is_empty() || name.len() > 64 {
        return Err(format!("invalid environment name '{}'", name));
    }
    if name == "." || name == ".." {
        return Err(format!("invalid environment name '{}'", name));
    }
    let first = name.chars().next().unwrap();
    if first == '.' || first == '-' || !name.chars().all(|c| {
        c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.'
    }) {
        return Err(format!("invalid environment name '{}'", name));
    }
    Ok(())
}

fn validate_package(pkg: &str) -> Result<(), String> {
    if pkg.is_empty()
        || pkg.len() > 256
        || pkg
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || c == '\0')
    {
        return Err(format!("invalid package '{}'", pkg));
    }
    Ok(())
}

fn validate_var_name(name: &str) -> Result<(), String> {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return Err("empty variable name".to_string());
    };
    if !(first.is_ascii_alphabetic() || first == '_')
        || !chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return Err(format!("invalid variable name '{}'", name));
    }
    Ok(())
}

fn validate_value(value: &str) -> Result<(), String> {
    if value
        .chars()
        .any(|c| c == '\n' || c == '\r' || c == '\0' || (c.is_control() && c != '\t'))
    {
        return Err("variable value contains a control character".to_string());
    }
    Ok(())
}

#[derive(Clone, Debug, Default)]
struct Vars(Vec<(String, String)>);

impl Vars {
    fn new() -> Self {
        Self(Vec::new())
    }

    fn from_env() -> Self {
        Self(env::vars().collect())
    }

    fn get(&self, key: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    fn set(&mut self, key: String, value: String) {
        if let Some(entry) = self.0.iter_mut().find(|(k, _)| *k == key) {
            entry.1 = value;
        } else {
            self.0.push((key, value));
        }
    }

    fn iter(&self) -> impl Iterator<Item = &(String, String)> {
        self.0.iter()
    }
}

fn atomic_write(path: &Path, contents: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("cannot create {}: {}", parent.display(), e))?;
    }
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "file".to_string());
    let tmp = path.with_file_name(format!(
        ".{}.{}.{}",
        name,
        std::process::id(),
        TMP_ID.fetch_add(1, Ordering::Relaxed)
    ));
    let mut file =
        File::create(&tmp).map_err(|e| format!("cannot create {}: {}", tmp.display(), e))?;
    file.write_all(contents.as_bytes())
        .map_err(|e| format!("cannot write {}: {}", tmp.display(), e))?;
    file.sync_all()
        .map_err(|e| format!("cannot sync {}: {}", tmp.display(), e))?;
    drop(file);
    fs::rename(&tmp, path)
        .map_err(|e| format!("cannot replace {}: {}", path.display(), e))
}

fn read_entries(path: &Path) -> Vec<String> {
    fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect()
}

fn write_entries(path: &Path, entries: &[String]) -> Result<(), String> {
    let mut content = entries.join("\n");
    if !content.is_empty() {
        content.push('\n');
    }
    atomic_write(path, &content)
}

fn invalidate_cache(name: &str) {
    let _ = fs::remove_file(cache_file(name));
}

fn expand_dollar<I>(chars: &mut std::iter::Peekable<I>, current: &Vars, out: &mut String)
where
    I: Iterator<Item = char>,
{
    if chars.peek() == Some(&'$') {
        chars.next();
        out.push('$');
        return;
    }
    let braced = chars.peek() == Some(&'{');
    if braced {
        chars.next();
    }
    let mut var = String::new();
    while let Some(&c) = chars.peek() {
        chars.next();
        if braced && c == '}' {
            break;
        }
        if !braced && !(c.is_ascii_alphanumeric() || c == '_') {
            out.push(c);
            break;
        }
        var.push(c);
    }
    if let Ok(()) = validate_var_name(&var) {
        out.push_str(current.get(&var).unwrap_or(""));
    } else {
        out.push('$');
        if braced {
            out.push('{');
            out.push_str(&var);
            out.push('}');
        } else {
            out.push_str(&var);
        }
    }
}

fn expand_refs(s: &str, current: &Vars) -> String {
    let mut chars = s.chars().peekable();
    let mut out = String::new();
    while let Some(c) = chars.next() {
        if c == '$' {
            expand_dollar(&mut chars, current, &mut out);
        } else {
            out.push(c);
        }
    }
    out
}

fn parse_value(raw: &str, current: &Vars) -> Result<String, String> {
    let raw = raw.trim();
    if raw.len() >= 2 && raw.starts_with('\'') && raw.ends_with('\'') {
        let inner = &raw[1..raw.len() - 1];
        let mut chars = inner.chars();
        let mut out = String::new();
        while let Some(c) = chars.next() {
            if c == '\\' {
                match chars.next() {
                    Some('\'') => out.push('\''),
                    Some('\\') => out.push('\\'),
                    Some(other) => {
                        out.push('\\');
                        out.push(other);
                    }
                    None => out.push('\\'),
                }
            } else {
                out.push(c);
            }
        }
        validate_value(&out)?;
        return Ok(out);
    }
    if raw.len() >= 2 && raw.starts_with('"') && raw.ends_with('"') {
        let inner = &raw[1..raw.len() - 1];
        let mut chars = inner.chars().peekable();
        let mut out = String::new();
        while let Some(c) = chars.next() {
            if c == '\\' {
                match chars.next() {
                    Some('t') => out.push('\t'),
                    Some('"') => out.push('"'),
                    Some('\\') => out.push('\\'),
                    Some('$') => out.push('$'),
                    Some(other) => {
                        out.push('\\');
                        out.push(other);
                    }
                    None => out.push('\\'),
                }
            } else if c == '$' {
                expand_dollar(&mut chars, current, &mut out);
            } else {
                out.push(c);
            }
        }
        validate_value(&out)?;
        return Ok(out);
    }
    let out = expand_refs(raw, current);
    validate_value(&out)?;
    Ok(out)
}

fn parse_var_lines(content: &str, current: &mut Vars) -> Result<Vars, String> {
    let mut overlay = Vars::new();
    for (idx, line) in content.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let trimmed = trimmed.strip_prefix("export ").unwrap_or(trimmed).trim_start();
        let (key, raw) = trimmed
            .split_once('=')
            .ok_or_else(|| format!("vars line {}: expected KEY=VALUE", idx + 1))?;
        let key = key.trim();
        validate_var_name(key)?;
        let value = parse_value(raw.trim(), current)?;
        current.set(key.to_string(), value.clone());
        overlay.set(key.to_string(), value);
    }
    Ok(overlay)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Backend {
    NixShell,
    NixFlake,
    Gentoo,
    Generic,
}

impl Backend {
    fn as_str(self) -> &'static str {
        match self {
            Backend::NixShell => "nix-shell",
            Backend::NixFlake => "nix-flake",
            Backend::Gentoo => "gentoo",
            Backend::Generic => "generic",
        }
    }

    fn is_nix(self) -> bool {
        matches!(self, Backend::NixShell | Backend::NixFlake)
    }
}

fn read_config(name: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    if let Ok(content) = fs::read_to_string(config_file(name)) {
        for line in content.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = line.split_once('=') {
                map.insert(k.trim().to_string(), v.trim().to_string());
            }
        }
    }
    map
}

fn backend_for(config: &BTreeMap<String, String>) -> Result<Backend, String> {
    match config.get("backend").map(String::as_str) {
        None => {
            if is_nixos() {
                Ok(Backend::NixShell)
            } else if is_gentoo() {
                Ok(Backend::Gentoo)
            } else {
                Ok(Backend::Generic)
            }
        }
        Some("nix" | "nix-shell") => Ok(Backend::NixShell),
        Some("flake" | "nix-flake") => Ok(Backend::NixFlake),
        Some("gentoo") => Ok(Backend::Gentoo),
        Some("generic" | "none") => Ok(Backend::Generic),
        Some(other) => Err(format!("unknown lem backend '{}'", other)),
    }
}

fn fnv1a(data: &[u8]) -> u64 {
    let mut hash = 0xcbf29ce484222325u64;
    for byte in data {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

fn manifest_hash(name: &str) -> String {
    let mut data = Vec::new();
    for path in [
        config_file(name),
        packages_file(name),
        vars_file(name),
    ] {
        if let Ok(content) = fs::read_to_string(&path) {
            data.extend_from_slice(content.as_bytes());
        }
        data.push(0);
    }
    format!("{:016x}", fnv1a(&data))
}

fn read_cache(name: &str, expected: &str) -> Option<Vars> {
    let content = fs::read_to_string(cache_file(name)).ok()?;
    let mut lines = content.lines();
    let header = lines.next()?.strip_prefix(CACHE_PREFIX)?;
    if header != expected {
        return None;
    }
    let mut vars = Vars::new();
    for line in lines {
        if line.starts_with('#') {
            continue;
        }
        let (key, value) = line.split_once('=')?;
        validate_var_name(key).ok()?;
        validate_value(value).ok()?;
        vars.set(key.to_string(), value.to_string());
    }
    Some(vars)
}

fn write_cache(name: &str, hash: &str, vars: &Vars) -> Result<(), String> {
    let mut content = format!("{}{}\n", CACHE_PREFIX, hash);
    for (key, value) in vars.iter() {
        content.push_str(key);
        content.push('=');
        content.push_str(value);
        content.push('\n');
    }
    atomic_write(&cache_file(name), &content)
}

fn want_nix_var(key: &str) -> bool {
    if validate_var_name(key).is_err() {
        return false;
    }
    matches!(
        key,
        "PATH"
            | "LD_LIBRARY_PATH"
            | "LIBRARY_PATH"
            | "PKG_CONFIG_PATH"
            | "PKG_CONFIG_LIBDIR"
            | "PKG_CONFIG_SYSROOT_DIR"
            | "MANPATH"
            | "INFOPATH"
            | "CPATH"
            | "C_INCLUDE_PATH"
            | "CPLUS_INCLUDE_PATH"
            | "CFLAGS"
            | "CXXFLAGS"
            | "CPPFLAGS"
            | "LDFLAGS"
            | "RUSTFLAGS"
            | "PYTHONPATH"
            | "PERL5LIB"
            | "NODE_PATH"
            | "GEM_HOME"
            | "GEM_PATH"
            | "CARGO_HOME"
            | "RUSTUP_HOME"
            | "CC"
            | "CXX"
            | "AR"
            | "RANLIB"
            | "LD"
            | "STRIP"
            | "TARGET"
            | "SYSROOT"
            | "CROSS_COMPILE"
    ) || key.starts_with("NIX_")
        || key.starts_with("CARGO_")
        || key.starts_with("RUST_")
        || key.starts_with("GCC_")
        || key.starts_with("CLANG_")
        || key.starts_with("LLVM_")
        || key.starts_with("PKG_CONFIG_")
        || key.starts_with("PYTHON_")
        || key.starts_with("CONDA_")
        || key.starts_with("CMAKE_")
        || key.starts_with("MESON_")
        || key.starts_with("MAKEFLAGS")
}

fn parse_env_output(stdout: &str) -> Vars {
    let mut vars = Vars::new();
    for line in stdout.lines() {
        if line.starts_with('#') {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            if want_nix_var(key) {
                vars.set(key.to_string(), value.to_string());
            }
        }
    }
    vars
}

fn run_nix_shell(packages: &[String]) -> Result<Vars, String> {
    let mut cmd = Command::new("nix-shell");
    for pkg in packages {
        cmd.arg("-p").arg(pkg);
    }
    cmd.arg("--run").arg("env");
    let output = cmd
        .output()
        .map_err(|e| format!("cannot run nix-shell: {}", e))?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "nix-shell failed: {}",
            err.trim().lines().last().unwrap_or("unknown error")
        ));
    }
    Ok(parse_env_output(&String::from_utf8_lossy(&output.stdout)))
}

fn run_nix_develop(name: &str, config: &BTreeMap<String, String>) -> Result<Vars, String> {
    let mut cmd = Command::new("nix");
    cmd.arg("develop");
    if let Some(flake) = config.get("flake") {
        cmd.arg(flake);
    }
    cmd.arg("--command").arg("env");
    let output = cmd
        .output()
        .map_err(|e| format!("cannot run nix develop: {}", e))?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "nix develop failed: {}",
            err.trim().lines().last().unwrap_or("unknown error")
        ));
    }
    let _ = name;
    Ok(parse_env_output(&String::from_utf8_lossy(&output.stdout)))
}

fn gentoo_package_base(pkg: &str) -> &str {
    let mut base = pkg.trim_start_matches(|c| matches!(c, '=' | '>' | '<' | '~' | '!'));
    if let Some((_, slot)) = base.split_once(':') {
        let _ = slot;
        base = base.split(':').next().unwrap_or(base);
    }
    if let Some(pos) = base.rfind('-') {
        if base[pos + 1..]
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_digit())
        {
            return &base[..pos];
        }
    }
    base
}

fn check_gentoo_package(pkg: &str) -> bool {
    let base = gentoo_package_base(pkg);
    let Some((category, name)) = base.split_once('/') else {
        return false;
    };
    let cat_dir = Path::new("/var/db/pkg").join(category);
    let Ok(entries) = fs::read_dir(cat_dir) else {
        return false;
    };
    for entry in entries.flatten() {
        let installed = entry.file_name().to_string_lossy().into_owned();
        if installed == name || installed.starts_with(&format!("{}-", name)) {
            return true;
        }
    }
    false
}

fn apply_user_vars(name: &str, mut overlay: Vars) -> Result<Vars, String> {
    let mut current = Vars::from_env();
    for (key, value) in overlay.iter() {
        current.set(key.clone(), value.clone());
    }
    let content = fs::read_to_string(vars_file(name)).unwrap_or_default();
    let user = parse_var_lines(&content, &mut current)?;
    for (key, value) in user.iter() {
        overlay.set(key.clone(), value.clone());
    }
    Ok(overlay)
}

fn build_env_vars(name: &str) -> Result<Vars, String> {
    validate_name(name)?;
    if !env_path(name).exists() {
        return Err(format!("environment '{}' not found", name));
    }
    let config = read_config(name);
    let backend = backend_for(&config)?;
    let packages = read_entries(&packages_file(name));

    if backend.is_nix() {
        let hash = manifest_hash(name);
        if let Some(vars) = read_cache(name, &hash) {
            return apply_user_vars(name, vars);
        }
        let resolved = match backend {
            Backend::NixShell => run_nix_shell(&packages)?,
            Backend::NixFlake => run_nix_develop(name, &config)?,
            _ => unreachable!(),
        };
        write_cache(name, &hash, &resolved)?;
        return apply_user_vars(name, resolved);
    }

    let mut overlay = Vars::new();
    overlay.set(
        "PATH".to_string(),
        env::var("PATH").unwrap_or_else(|_| "/usr/bin:/bin".to_string()),
    );
    if backend == Backend::Gentoo {
        for pkg in &packages {
            if !check_gentoo_package(pkg) {
                eprintln!(
                    "lem: '{}' is not installed; try: emerge {}",
                    pkg,
                    gentoo_package_base(pkg)
                );
            }
        }
    } else if !packages.is_empty() {
        eprintln!(
            "lem: backend '{}' cannot resolve packages; only vars are applied",
            backend.as_str()
        );
    }
    apply_user_vars(name, overlay)
}

fn with_lem_env(name: &str, mut vars: Vars) -> Vars {
    vars.set("LEM_ENV".to_string(), name.to_string());
    vars
}

fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

fn export_env(name: &str) -> Result<i32, String> {
    let vars = with_lem_env(name, build_env_vars(name)?);
    for (key, value) in vars.iter() {
        if validate_var_name(key).is_ok() {
            println!("export {}={}", key, shell_quote(value));
        }
    }
    Ok(0)
}

fn is_executable(path: &Path) -> bool {
    fs::metadata(path)
        .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

fn resolve_program(program: &str, vars: &Vars) -> Result<PathBuf, String> {
    if program.contains('/') {
        let path = PathBuf::from(program);
        if is_executable(&path) {
            return Ok(path);
        }
        return Err(format!("command not executable: {}", program));
    }
    let path = vars
        .get("PATH")
        .map(str::to_string)
        .or_else(|| env::var("PATH").ok())
        .unwrap_or_default();
    for dir in path.split(':') {
        let dir = if dir.is_empty() {
            PathBuf::from(".")
        } else {
            PathBuf::from(dir)
        };
        let candidate = dir.join(program);
        if is_executable(&candidate) {
            return Ok(candidate);
        }
    }
    Err(format!("command not found: {}", program))
}

pub fn enter_env(name: &str) -> Result<i32, String> {
    validate_name(name)?;
    let vars = with_lem_env(name, build_env_vars(name)?);
    let exe = env::current_exe().map_err(|e| format!("cannot find sfsh: {}", e))?;
    let mut cmd = Command::new(exe);
    for (key, value) in vars.iter() {
        cmd.env(key, value);
    }
    cmd.env("LEM_ENV", name);
    cmd.stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit());
    let status = cmd.status().map_err(|e| format!("cannot start sfsh: {}", e))?;
    Ok(status.code().unwrap_or(0))
}

pub fn exec_in_env(name: &str, command: &[String]) -> Result<i32, String> {
    validate_name(name)?;
    if command.is_empty() {
        return Err("no command specified".to_string());
    }
    let vars = with_lem_env(name, build_env_vars(name)?);
    let program = resolve_program(&command[0], &vars)?;
    let mut cmd = Command::new(program);
    cmd.args(&command[1..]);
    for (key, value) in vars.iter() {
        cmd.env(key, value);
    }
    cmd.env("LEM_ENV", name);
    cmd.stdin(Stdio::inherit())
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit());
    let status = cmd
        .status()
        .map_err(|e| format!("cannot execute '{}': {}", command[0], e))?;
    Ok(status.code().unwrap_or(0))
}

pub fn list_envs() -> Vec<String> {
    let mut envs = Vec::new();
    if let Ok(entries) = fs::read_dir(envs_dir()) {
        for entry in entries.flatten() {
            if entry.path().is_dir() {
                if let Some(name) = entry.file_name().to_str() {
                    if validate_name(name).is_ok() {
                        envs.push(name.to_string());
                    }
                }
            }
        }
    }
    envs.sort();
    envs
}

fn print_list() -> Result<i32, String> {
    let envs = list_envs();
    if envs.is_empty() {
        println!("no environments");
    } else {
        let active = env::var("LEM_ENV").unwrap_or_default();
        for name in envs {
            if name == active {
                println!("* {}", name);
            } else {
                println!("  {}", name);
            }
        }
    }
    Ok(0)
}

pub fn create_env(name: &str, packages: &[String]) -> Result<(), String> {
    validate_name(name)?;
    for pkg in packages {
        validate_package(pkg)?;
    }
    fs::create_dir_all(envs_dir())
        .map_err(|e| format!("cannot create environment store: {}", e))?;
    let path = env_path(name);
    fs::create_dir(&path)
        .map_err(|e| format!("cannot create environment '{}': {}", name, e))?;
    write_entries(&packages_file(name), packages)?;
    atomic_write(&vars_file(name), "")?;
    atomic_write(&config_file(name), "")?;
    println!("created environment '{}'", name);
    println!("enter with: sfsh lem enter {}", name);
    Ok(())
}

fn clone_env(src: &str, dst: &str) -> Result<i32, String> {
    validate_name(src)?;
    validate_name(dst)?;
    if !env_path(src).exists() {
        return Err(format!("environment '{}' not found", src));
    }
    if env_path(dst).exists() {
        return Err(format!("environment '{}' already exists", dst));
    }
    fs::create_dir(&env_path(dst))
        .map_err(|e| format!("cannot create environment '{}': {}", dst, e))?;
    for file in ["packages", "vars", "config"] {
        let from = env_path(src).join(file);
        if from.exists() {
            let content = fs::read_to_string(&from)
                .map_err(|e| format!("cannot read {}: {}", from.display(), e))?;
            atomic_write(&env_path(dst).join(file), &content)?;
        }
    }
    println!("cloned '{}' to '{}'", src, dst);
    Ok(0)
}

fn rename_env(src: &str, dst: &str) -> Result<i32, String> {
    validate_name(src)?;
    validate_name(dst)?;
    if !env_path(src).exists() {
        return Err(format!("environment '{}' not found", src));
    }
    if env_path(dst).exists() {
        return Err(format!("environment '{}' already exists", dst));
    }
    fs::rename(env_path(src), env_path(dst))
        .map_err(|e| format!("cannot rename '{}': {}", src, e))?;
    println!("renamed '{}' to '{}'", src, dst);
    Ok(0)
}

pub fn remove_env(name: &str) -> Result<(), String> {
    validate_name(name)?;
    let path = env_path(name);
    if !path.exists() {
        return Err(format!("environment '{}' not found", name));
    }
    fs::remove_dir_all(&path).map_err(|e| format!("cannot remove '{}': {}", name, e))?;
    println!("removed environment '{}'", name);
    Ok(())
}

pub fn add_package(name: &str, packages: &[String]) -> Result<(), String> {
    validate_name(name)?;
    for pkg in packages {
        validate_package(pkg)?;
    }
    if !env_path(name).exists() {
        return Err(format!("environment '{}' not found", name));
    }
    let mut current = read_entries(&packages_file(name));
    for pkg in packages {
        if current.iter().any(|p| p == pkg) {
            return Err(format!(
                "package '{}' already in environment '{}'",
                pkg, name
            ));
        }
        current.push(pkg.clone());
    }
    write_entries(&packages_file(name), &current)?;
    invalidate_cache(name);
    println!("added {} to environment '{}'", packages.join(", "), name);
    Ok(())
}

fn remove_packages(name: &str, packages: &[String]) -> Result<i32, String> {
    validate_name(name)?;
    for pkg in packages {
        validate_package(pkg)?;
    }
    if !env_path(name).exists() {
        return Err(format!("environment '{}' not found", name));
    }
    let current = read_entries(&packages_file(name));
    let kept: Vec<String> = current
        .into_iter()
        .filter(|p| !packages.contains(p))
        .collect();
    if kept.len() == read_entries(&packages_file(name)).len() {
        return Err(format!("no listed packages matched in '{}'", name));
    }
    write_entries(&packages_file(name), &kept)?;
    invalidate_cache(name);
    println!(
        "removed {} from environment '{}'",
        packages.join(", "),
        name
    );
    Ok(0)
}

fn set_var(name: &str, assignment: &str) -> Result<i32, String> {
    validate_name(name)?;
    let (key, value) = assignment
        .split_once('=')
        .ok_or_else(|| "usage: sfsh lem set <name> KEY=VALUE".to_string())?;
    let key = key.trim();
    validate_var_name(key)?;
    validate_value(value)?;
    if !env_path(name).exists() {
        return Err(format!("environment '{}' not found", name));
    }
    let path = vars_file(name);
    let mut lines: Vec<String> = fs::read_to_string(&path)
        .unwrap_or_default()
        .lines()
        .map(str::to_string)
        .collect();
    let mut found = false;
    for line in &mut lines {
        let trimmed = line.trim_start();
        let trimmed = trimmed.strip_prefix("export ").unwrap_or(trimmed);
        if let Some((k, _)) = trimmed.split_once('=') {
            if k.trim() == key {
                *line = format!("{}={}", key, value);
                found = true;
            }
        }
    }
    if !found {
        lines.push(format!("{}={}", key, value));
    }
    let mut content = lines.join("\n");
    if !content.is_empty() {
        content.push('\n');
    }
    atomic_write(&path, &content)?;
    invalidate_cache(name);
    println!("set {}={} in environment '{}'", key, value, name);
    Ok(0)
}

fn unset_var(name: &str, key: &str) -> Result<i32, String> {
    validate_name(name)?;
    validate_var_name(key)?;
    if !env_path(name).exists() {
        return Err(format!("environment '{}' not found", name));
    }
    let path = vars_file(name);
    let mut lines: Vec<String> = fs::read_to_string(&path)
        .unwrap_or_default()
        .lines()
        .map(str::to_string)
        .collect();
    let before = lines.len();
    lines.retain(|line| {
        let trimmed = line.trim_start();
        let trimmed = trimmed.strip_prefix("export ").unwrap_or(trimmed);
        !trimmed
            .split_once('=')
            .is_some_and(|(k, _)| k.trim() == key)
    });
    if lines.len() == before {
        return Err(format!("variable '{}' not set in '{}'", key, name));
    }
    let mut content = lines.join("\n");
    if !content.is_empty() {
        content.push('\n');
    }
    atomic_write(&path, &content)?;
    invalidate_cache(name);
    println!("unset {} in environment '{}'", key, name);
    Ok(0)
}

fn config_cmd(name: &str, args: &[String]) -> Result<i32, String> {
    validate_name(name)?;
    if !env_path(name).exists() {
        return Err(format!("environment '{}' not found", name));
    }
    let mut map = read_config(name);
    if args.is_empty() {
        for (key, value) in &map {
            println!("{}={}", key, value);
        }
        return Ok(0);
    }
    for arg in args {
        let (key, value) = arg
            .split_once('=')
            .ok_or_else(|| "usage: sfsh lem config <name> KEY=VALUE".to_string())?;
        let key = key.trim();
        if !matches!(key, "backend" | "flake" | "description") {
            return Err(format!("unknown config key '{}'", key));
        }
        map.insert(key.to_string(), value.trim().to_string());
    }
    backend_for(&map)?;
    let mut content = String::new();
    for (key, value) in &map {
        content.push_str(&format!("{}={}\n", key, value));
    }
    atomic_write(&config_file(name), &content)?;
    invalidate_cache(name);
    println!("updated configuration for '{}'", name);
    Ok(0)
}

pub fn env_status(name: &str) -> Result<(), String> {
    validate_name(name)?;
    if !env_path(name).exists() {
        return Err(format!("environment '{}' not found", name));
    }
    let config = read_config(name);
    let backend = backend_for(&config)?;
    let active = env::var("LEM_ENV").unwrap_or_default() == name;
    let packages = read_entries(&packages_file(name));
    let vars = fs::read_to_string(vars_file(name)).unwrap_or_default();

    println!("environment: {}{}", name, if active { " (active)" } else { "" });
    println!("path: {}", env_path(name).display());
    println!("backend: {}", backend.as_str());
    if let Some(desc) = config.get("description") {
        println!("description: {}", desc);
    }
    if let Some(flake) = config.get("flake") {
        println!("flake: {}", flake);
    }

    println!("packages ({}):", packages.len());
    for pkg in &packages {
        let state = match backend {
            Backend::Gentoo => {
                if check_gentoo_package(pkg) {
                    "installed"
                } else {
                    "missing"
                }
            }
            _ => "listed",
        };
        println!("  {} [{}]", pkg, state);
    }

    let var_names: Vec<&str> = vars
        .lines()
        .filter_map(|l| {
            let l = l.trim();
            let l = l.strip_prefix("export ").unwrap_or(l);
            l.split_once('=').map(|(k, _)| k.trim())
        })
        .filter(|k| !k.is_empty())
        .collect();
    println!("vars ({}):", var_names.len());
    for key in var_names {
        println!("  {}", key);
    }

    if backend.is_nix() {
        let hash = manifest_hash(name);
        match read_cache(name, &hash) {
            Some(_) => println!("cache: valid"),
            None => println!("cache: none or stale"),
        }
    } else {
        println!("cache: not used");
    }
    println!("enter: sfsh lem enter {}", name);
    println!("exec:  sfsh lem exec {} <command>", name);
    Ok(())
}

const USAGE: &str = "usage: sfsh lem <command> [args]\n\
commands:\n\
  create <name> [packages...]     create an environment\n\
  add <name> <package>...         add packages\n\
  rm-pkg <name> <package>...      remove packages\n\
  set <name> KEY=VALUE            set a variable\n\
  unset <name> KEY                remove a variable\n\
  config <name> [KEY=VALUE]...    show or edit environment config\n\
  list                            list environments (* = active)\n\
  active                          print the active environment name\n\
  status [name]                   show environment details\n\
  enter <name>                    start sfsh inside the environment\n\
  exec <name> <command...>        run a command in the environment\n\
  export <name>                   emit shell exports for eval\n\
  clone <src> <dst>               copy an environment\n\
  rename <old> <new>              rename an environment\n\
  remove <name>                   delete an environment\n\
  help                            show this help";

fn active_cmd() -> Result<i32, String> {
    match env::var("LEM_ENV") {
        Ok(name) if !name.is_empty() => println!("{}", name),
        _ => println!("none"),
    }
    Ok(0)
}

pub fn lem_main(args: &[String]) -> Result<i32, String> {
    let Some(command) = args.first() else {
        println!("{}", USAGE);
        return Ok(0);
    };
    let rest = &args[1..];

    match command.as_str() {
        "help" | "-h" | "--help" => {
            println!("{}", USAGE);
            Ok(0)
        }
        "list" => print_list(),
        "active" => active_cmd(),
        "create" => {
            let (name, packages) = rest
                .split_first()
                .ok_or_else(|| "usage: sfsh lem create <name> [packages...]".to_string())?;
            create_env(name, packages)?;
            Ok(0)
        }
        "add" => {
            let (name, packages) = rest
                .split_first()
                .ok_or_else(|| "usage: sfsh lem add <name> <package>...".to_string())?;
            add_package(name, packages)?;
            Ok(0)
        }
        "rm-pkg" | "remove-pkg" | "del-pkg" => {
            let (name, packages) = rest.split_first().ok_or_else(|| {
                "usage: sfsh lem rm-pkg <name> <package>...".to_string()
            })?;
            remove_packages(name, packages)
        }
        "set" => {
            if rest.len() != 2 {
                return Err("usage: sfsh lem set <name> KEY=VALUE".to_string());
            }
            set_var(&rest[0], &rest[1])
        }
        "unset" => {
            if rest.len() != 2 {
                return Err("usage: sfsh lem unset <name> KEY".to_string());
            }
            unset_var(&rest[0], &rest[1])
        }
        "config" => {
            let (name, kv) = rest
                .split_first()
                .ok_or_else(|| "usage: sfsh lem config <name> [KEY=VALUE]...".to_string())?;
            config_cmd(name, kv)
        }
        "status" => {
            let name = if let Some(name) = rest.first() {
                name.clone()
            } else {
                env::var("LEM_ENV")
                    .ok()
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| "usage: sfsh lem status [name] (no active environment)".to_string())?
            };
            env_status(&name)?;
            Ok(0)
        }
        "enter" => {
            let name = rest
                .first()
                .ok_or_else(|| "usage: sfsh lem enter <name>".to_string())?;
            enter_env(name)
        }
        "exec" => {
            let (name, command) = rest
                .split_first()
                .ok_or_else(|| "usage: sfsh lem exec <name> <command...>".to_string())?;
            exec_in_env(name, command)
        }
        "export" => {
            let name = rest
                .first()
                .ok_or_else(|| "usage: sfsh lem export <name>".to_string())?;
            export_env(name)
        }
        "clone" => {
            if rest.len() != 2 {
                return Err("usage: sfsh lem clone <src> <dst>".to_string());
            }
            clone_env(&rest[0], &rest[1])
        }
        "rename" => {
            if rest.len() != 2 {
                return Err("usage: sfsh lem rename <old> <new>".to_string());
            }
            rename_env(&rest[0], &rest[1])
        }
        "remove" => {
            let name = rest
                .first()
                .ok_or_else(|| "usage: sfsh lem remove <name>".to_string())?;
            remove_env(name)?;
            Ok(0)
        }
        other => Err(format!("unknown lem command: {}", other)),
    }
}
