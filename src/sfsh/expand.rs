use crate::sfsh::ast::*;
use crate::sfsh::exec::execute_script_capture;
use crate::sfsh::vars::ShellVars;
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Bash counts bytes for `${#var}` in the C/POSIX locale and characters in a
/// UTF-8 locale.
fn string_display_len(value: &str) -> usize {
    let locale = std::env::var("LC_ALL")
        .or_else(|_| std::env::var("LC_CTYPE"))
        .or_else(|_| std::env::var("LANG"))
        .unwrap_or_default();
    let bytes = locale.is_empty() || locale == "C" || locale == "POSIX";
    if bytes { value.len() } else { value.chars().count() }
}

/// Marker used internally for an escaped `&` in a `${var/pat/repl}`
/// replacement. The lexer strips the backslash from `\&`, so `exec.rs` swaps
/// escaped ampersands for this character before tokenization and expansion
/// turns it back into a literal `&`.
pub const ESCAPED_AMP: char = '\u{e000}';

/// Private-use marker for an IFS character that came from a quoted portion of
/// an unquoted `${var:-word}` expansion. It must survive field splitting.
const PROTECTED_IFS_BASE: u32 = 0xF0100;

fn protected_ifs_char(c: char) -> Option<char> {
    if c.is_whitespace() {
        char::from_u32(PROTECTED_IFS_BASE + c as u32)
    } else {
        None
    }
}

fn protect_ifs_chars(s: &str) -> String {
    s.chars()
        .map(|c| protected_ifs_char(c).unwrap_or(c))
        .collect()
}

fn unprotect_ifs_markers(s: &str) -> String {
    s.chars()
        .map(|c| {
            let value = c as u32;
            if (PROTECTED_IFS_BASE..PROTECTED_IFS_BASE + 0x100).contains(&value) {
                char::from_u32(value - PROTECTED_IFS_BASE).unwrap_or(c)
            } else {
                c
            }
        })
        .collect()
}

/// Evaluate the arithmetic expression stored in a `${var:offset:length}`
/// operator. Offsets may contain parameter references such as `$n`.
fn eval_num_expr(
    text: &str,
    vars: &mut ShellVars,
    aliases: &HashMap<String, String>,
    funcs: &HashMap<String, Command>,
) -> i64 {
    let expanded = expand_param_word(text, vars, aliases, funcs);
    eval_arith(&expanded, vars).trim().parse::<i64>().unwrap_or(0)
}

fn report_substring_error(expr: &str, vars: &mut ShellVars) {
    let line = vars.get("LINENO").unwrap_or_else(|| "1".to_string());
    eprintln!("sfsh: line {}: {}: substring expression < 0", line, expr);
    vars.bad_subst_error = true;
}

fn scalar_offset_from_expr(
    text: &str,
    len: usize,
    vars: &mut ShellVars,
    aliases: &HashMap<String, String>,
    funcs: &HashMap<String, Command>,
) -> usize {
    let n = eval_num_expr(text, vars, aliases, funcs);
    if n < 0 {
        let mag = n.unsigned_abs() as usize;
        if mag > len {
            len
        } else {
            len - mag
        }
    } else {
        n as usize
    }
}

fn scalar_length_from_expr(
    text: &str,
    start: usize,
    total: usize,
    vars: &mut ShellVars,
    aliases: &HashMap<String, String>,
    funcs: &HashMap<String, Command>,
) -> Option<usize> {
    let n = eval_num_expr(text, vars, aliases, funcs);
    if n < 0 {
        let end = (total as i64) + n;
        if end < start as i64 {
            report_substring_error(text, vars);
            return None;
        }
        Some((end as usize) - start)
    } else {
        Some(n as usize)
    }
}

fn slice_offset_from_expr(
    text: &str,
    len: usize,
    vars: &mut ShellVars,
    aliases: &HashMap<String, String>,
    funcs: &HashMap<String, Command>,
) -> Option<usize> {
    let n = eval_num_expr(text, vars, aliases, funcs);
    if n < 0 {
        let mag = n.unsigned_abs() as usize;
        if mag > len {
            None
        } else {
            Some(len - mag)
        }
    } else {
        Some(n as usize)
    }
}

fn slice_length_from_expr(
    text: &str,
    _start: usize,
    _total: usize,
    vars: &mut ShellVars,
    aliases: &HashMap<String, String>,
    funcs: &HashMap<String, Command>,
) -> Option<usize> {
    let n = eval_num_expr(text, vars, aliases, funcs);
    if n < 0 {
        report_substring_error(text, vars);
        None
    } else {
        Some(n as usize)
    }
}

fn shell_quote_value(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

fn locale_is_utf8() -> bool {
    let locale = std::env::var("LC_ALL")
        .or_else(|_| std::env::var("LC_CTYPE"))
        .or_else(|_| std::env::var("LANG"))
        .unwrap_or_default()
        .to_ascii_lowercase();
    locale.contains("utf")
}

fn push_ansi_c_byte(byte: u8, out: &mut String) {
    match byte {
        b'\n' => out.push_str("\\n"),
        b'\t' => out.push_str("\\t"),
        b'\r' => out.push_str("\\r"),
        0x07 => out.push_str("\\a"),
        0x08 => out.push_str("\\b"),
        0x0c => out.push_str("\\f"),
        0x0b => out.push_str("\\v"),
        0x1b => out.push_str("\\e"),
        b'\\' => out.push_str("\\\\"),
        b'\'' => out.push_str("\\'"),
        0x20..=0x7e => out.push(byte as char),
        _ => out.push_str(&format!("\\{:03o}", byte)),
    }
}

/// Quote a value in the form bash uses for `${var@Q}`, `${var@K}`, and the
/// value half of `${var@A}`. Control bytes and, in non-UTF-8 locales, all
/// non-ASCII bytes force `$'...'` quoting.
fn bash_quote_value(s: &str) -> String {
    let utf8 = locale_is_utf8();
    let needs_ansi = s.chars().any(|c| c.is_control())
        || (!utf8 && s.chars().any(|c| !c.is_ascii()));
    if !needs_ansi {
        return shell_quote_value(s);
    }

    let mut out = String::from("$'");
    if utf8 {
        for c in s.chars() {
            if c.is_ascii() {
                push_ansi_c_byte(c as u8, &mut out);
            } else if c.is_control() {
                for byte in c.to_string().as_bytes() {
                    out.push_str(&format!("\\{:03o}", byte));
                }
            } else {
                out.push(c);
            }
        }
    } else {
        for &byte in s.as_bytes() {
            push_ansi_c_byte(byte, &mut out);
        }
    }
    out.push('\'');
    out
}

fn assignment_quote_value(s: &str) -> String {
    bash_quote_value(s)
}

fn double_quote_value(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"").replace('$', "\\$").replace('`', "\\`"))
}

/// `${!name}` where `name` is a nameref expands to the name it points at.
/// bash follows chains of namerefs to the final, non-nameref target name.
pub(crate) fn nameref_target_name(name: &str, vars: &ShellVars) -> Option<String> {
    if !vars.namerefs.contains_key(name) {
        return None;
    }
    let mut current = name.to_string();
    let mut seen: Vec<String> = Vec::new();
    while let Some(next) = vars.namerefs.get(&current).cloned() {
        if seen.contains(&next) {
            break;
        }
        seen.push(next.clone());
        current = next;
    }
    Some(current)
}

/// Resolve the target of `${!name}`; an array target expands to element 0.
fn indirect_value(name: &str, vars: &ShellVars) -> String {
    if let Some(value) = vars.get(name) {
        return value;
    }
    if let Some(values) = vars.get_array(name) {
        return values
            .iter()
            .find(|v| v.as_str() != crate::sfsh::vars::ARRAY_UNSET)
            .cloned()
            .unwrap_or_default();
    }
    if let Some(map) = vars.get_assoc(name) {
        if let Some(value) = map.get("0") {
            return value.clone();
        }
        let keys = ShellVars::assoc_keys_ordered(map);
        return keys.first().and_then(|k| map.get(k)).cloned().unwrap_or_default();
    }
    String::new()
}

/// Attribute letters for `${var@a}` / `${var@A}`, in bash's canonical order.
/// Container attributes lead; case attributes are mutually exclusive and are
/// both suppressed when declared together. Namerefs do not report `n` here.
fn attribute_flags(name: &str, vars: &ShellVars, container: Option<char>) -> String {
    let mut attrs = String::new();
    if let Some(c) = container {
        attrs.push(c);
    }
    let lower = vars.has_effective_attr(name, 'l');
    let upper = vars.has_effective_attr(name, 'u');
    for c in ['i', 'r', 'x', 'l', 'u'] {
        if (c == 'l' && upper) || (c == 'u' && lower) {
            continue;
        }
        let present = match c {
            'x' => vars.is_exported(name),
            'r' => vars.is_readonly(name),
            _ => vars.has_effective_attr(name, c),
        };
        if present {
            attrs.push(c);
        }
    }
    attrs
}

/// `${a[@]@A}` rebuilds the complete array assignment, unlike `${a@A}` which
/// only expands the referenced element.
fn array_assignment_repr(base: &str, vars: &ShellVars) -> String {
    if let Some(map) = vars.get_assoc(base) {
        let attrs = attribute_flags(base, vars, Some('A'));
        let keys = ShellVars::assoc_keys_ordered(map);
        let parts: Vec<String> = keys
            .iter()
            .map(|k| format!("[{}]={}", k, double_quote_value(&map[k])))
            .collect();
        if parts.is_empty() {
            format!("declare -{} {}", attrs, base)
        } else {
            format!("declare -{} {}=({} )", attrs, base, parts.join(" "))
        }
    } else {
        let attrs = attribute_flags(base, vars, Some('a'));
        let arr = vars.get_array(base).cloned().unwrap_or_default();
        let parts: Vec<String> = arr
            .iter()
            .enumerate()
            .filter(|(_, v)| v.as_str() != crate::sfsh::vars::ARRAY_UNSET)
            .map(|(i, v)| format!("[{}]={}", i, double_quote_value(v)))
            .collect();
        format!("declare -{} {}=({})", attrs, base, parts.join(" "))
    }
}

/// Quoted `${a[@]@A}` emits the three top-level words separately while keeping
/// the assignment itself (including spaces inside quoted values) in one word.
fn array_assignment_fields(base: &str, vars: &ShellVars) -> Vec<String> {
    array_assignment_repr(base, vars)
        .splitn(3, ' ')
        .map(str::to_string)
        .collect()
}

fn prefix_names(prefix: &str, vars: &ShellVars) -> String {
    let special = [
        "BASH", "BASHOPTS", "BASHPID", "BASH_ALIASES", "BASH_ARGC", "BASH_ARGV",
        "BASH_ARGV0", "BASH_CMDS", "BASH_COMMAND", "BASH_EXECUTION_STRING", "BASH_LINENO",
        "BASH_LOADABLES_PATH", "BASH_MONOSECONDS", "BASH_SOURCE", "BASH_SUBSHELL",
        "BASH_VERSINFO", "BASH_VERSION",
    ];
    let mut names: Vec<String> = vars
        .vars
        .keys()
        .chain(vars.exported.keys())
        .chain(vars.exported_unset.iter())
        .map(|s| s.as_str())
        .chain(special.iter().copied())
        .filter(|k| k.starts_with(prefix))
        .map(|s| s.to_string())
        .collect();
    names.sort();
    names.dedup();
    names.join(" ")
}

fn ifs_separator(vars: &ShellVars) -> String {
    vars.get("IFS")
        .unwrap_or_else(|| " \t\n".to_string())
        .chars()
        .next()
        .unwrap_or(' ')
        .to_string()
}

/// Slice an array-like list using bash's `${arr[@]:offset[:length]}`
/// semantics. Returns `None` for operators that are not slices.
fn slice_values(
    mut values: Vec<String>,
    op: &ParamOp,
    vars: &mut ShellVars,
    aliases: &HashMap<String, String>,
    funcs: &HashMap<String, Command>,
) -> Option<Vec<String>> {
    match op {
        ParamOp::Off(off) => {
            let start = slice_offset_from_expr(off, values.len(), vars, aliases, funcs)?;
            Some(values.into_iter().skip(start).collect())
        }
        ParamOp::OffLen(off, len) => {
            let start = slice_offset_from_expr(off, values.len(), vars, aliases, funcs)?;
            values = values.into_iter().skip(start).collect();
            let length = slice_length_from_expr(len, start, values.len(), vars, aliases, funcs)?;
            values.truncate(length);
            Some(values)
        }
        _ => None,
    }
}

/// Bash numbers positional parameters from 1 for `${@:offset}`. An offset of
/// zero includes `$0`, and negative offsets count backwards from the end.
fn positional_slice_source(
    offset: i64,
    vars: &mut ShellVars,
) -> Vec<String> {
    let vals = vars.positional.clone();
    let total = vals.len() as i64;
    if offset < 0 {
        let mag = offset.unsigned_abs() as i64;
        if mag > total + 1 {
            Vec::new()
        } else if mag == total + 1 {
            let mut v = vec![vars.get("0").unwrap_or_default()];
            v.extend(vals);
            v
        } else {
            vals[(total - mag) as usize..].to_vec()
        }
    } else if offset == 0 {
        vals
    } else {
        let start = offset as usize;
        if start <= vals.len() {
            vals[start - 1..].to_vec()
        } else {
            Vec::new()
        }
    }
}

fn slice_positional_values(
    op: &ParamOp,
    vars: &mut ShellVars,
    aliases: &HashMap<String, String>,
    funcs: &HashMap<String, Command>,
) -> Option<Vec<String>> {
    match op {
        ParamOp::Off(off) => {
            let offset = eval_num_expr(off, vars, aliases, funcs);
            Some(positional_slice_source(offset, vars))
        }
        ParamOp::OffLen(off, len) => {
            let offset = eval_num_expr(off, vars, aliases, funcs);
            let source = positional_slice_source(offset, vars);
            let length = slice_length_from_expr(len, 0, source.len(), vars, aliases, funcs)?;
            Some(source.into_iter().take(length).collect())
        }
        _ => None,
    }
}

fn array_indices(base: &str, vars: &ShellVars) -> Vec<String> {
    if let Some(len) = vars.special_array_len(base) {
        return (0..len).map(|i| i.to_string()).collect();
    }
    if let Some(map) = vars.get_assoc(base) {
        ShellVars::assoc_keys_ordered(map)
    } else {
        vars.get_array(base)
            .map(|a| {
                a.iter()
                    .enumerate()
                    .filter(|(_, v)| v.as_str() != crate::sfsh::vars::ARRAY_UNSET)
                    .map(|(i, _)| i.to_string())
                    .collect()
            })
            .unwrap_or_default()
    }
}

fn scalar_assignment_repr(name: &str, value: &str, vars: &ShellVars) -> String {
    let attrs = attribute_flags(name, vars, None);
    let value = assignment_quote_value(value);
    if attrs.is_empty() {
        format!("{}={}", name, value)
    } else {
        format!("declare -{} {}={}", attrs, name, value)
    }
}

/// Resolve a name through namerefs before reporting its attributes, the same
/// way `${var@A}` reports the target's declaration.
fn transform_base(name: &str, vars: &ShellVars) -> String {
    let base = name.split('[').next().unwrap_or(name);
    nameref_target_name(base, vars).unwrap_or_else(|| base.to_string())
}

/// `${name@A}`: bash emits a reusable declaration. For arrays it reports the
/// referenced element (or no value at all when that element is unset).
fn at_a_repr(name: &str, vars: &mut ShellVars) -> String {
    let target = transform_base(name, vars);
    if vars.arrays.contains_key(&target) {
        let idx = match parse_array_subscript(name) {
            Some((_, index)) => array_index(index, vars, &target),
            None => 0,
        };
        let attrs = attribute_flags(&target, vars, Some('a'));
        match vars.get_array(&target).and_then(|a| a.get(idx)) {
            Some(v) if v.as_str() != crate::sfsh::vars::ARRAY_UNSET => {
                format!(
                    "declare -{} {}={}",
                    attrs,
                    target,
                    assignment_quote_value(v)
                )
            }
            _ => format!("declare -{} {}", attrs, target),
        }
    } else if vars.assoc.contains_key(&target) {
        let attrs = attribute_flags(&target, vars, Some('A'));
        format!("declare -{} {}", attrs, target)
    } else {
        match vars.get(&target) {
            Some(value) => scalar_assignment_repr(&target, &value, vars),
            None => {
                let attrs = attribute_flags(&target, vars, None);
                if attrs.is_empty() {
                    String::new()
                } else {
                    format!("declare -{} {}", attrs, target)
                }
            }
        }
    }
}

fn transform_parameter(value: &str, kind: char, name: &str, vars: &mut ShellVars) -> String {
    match kind {
        'Q' | 'K' => {
            let target = transform_base(name, vars);
            if vars.assoc.contains_key(&target)
                || (vars.get(&target).is_none() && !vars.arrays.contains_key(&target))
            {
                String::new()
            } else {
                let array_value = if name.contains('[') {
                    None
                } else {
                    vars.get_array(&target).and_then(|a| {
                        a.iter()
                            .find(|v| v.as_str() != crate::sfsh::vars::ARRAY_UNSET)
                            .cloned()
                    })
                };
                bash_quote_value(array_value.as_deref().unwrap_or(value))
            }
        }
        'U' => value.to_uppercase(),
        'u' => {
            let mut chars = value.chars();
            match chars.next() {
                Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        }
        'L' => value.to_lowercase(),
        'E' => crate::sfsh::builtin::printf_interpret_escapes(value),
        'P' => crate::sfsh::builtin::prompt_interpret_escapes(value),
        'A' => at_a_repr(name, vars),
        'a' => {
            let target = transform_base(name, vars);
            if vars.arrays.contains_key(&target) {
                attribute_flags(&target, vars, Some('a'))
            } else if vars.assoc.contains_key(&target) {
                attribute_flags(&target, vars, Some('A'))
            } else {
                attribute_flags(&target, vars, None)
            }
        }
        'k' => {
            let base = name.split('[').next().unwrap_or(name);
            // bash quotes the value of any set scalar (attributes or not),
            // but produces nothing for an unset scalar or an array value.
            if vars.assoc.contains_key(base)
                || vars.arrays.contains_key(base)
                || vars.get(base).is_none()
            {
                String::new()
            } else {
                shell_quote_value(value)
            }
        }
        _ => value.to_string(),
    }
}

pub fn expand_word(
    w: &Word,
    vars: &mut ShellVars,
    aliases: &HashMap<String, String>,
    funcs: &HashMap<String, Command>,
) -> Vec<String> {
    let ifs = vars.get("IFS").unwrap_or_else(|| " \t\n".to_string());

    if w.0.len() == 1 {
        if let WordPart::Param(name, op) = &w.0[0] {
            let indices = match op {
                Some(ParamOp::Indices) | Some(ParamOp::IndicesStar) => Some(array_indices(name, vars)),
                _ => None,
            };
            if let Some(arr) = indices {
                let noglob = vars.opts.get(&'f').copied().unwrap_or(false);
                if noglob {
                    return arr;
                }
                let mut result = Vec::new();
                for item in arr {
                    result.extend(glob_word(&item, vars));
                }
                return result;
            }
            if op.is_none() {
                if let Some((base, index)) = parse_array_subscript(name) {
                    if index == "@" {
                        let arr = vars.array_values(base);
                        let noglob = vars.opts.get(&'f').copied().unwrap_or(false);

                        if noglob {
                            return arr;
                        }

                        let mut result = Vec::new();

                        for item in arr {
                            result.extend(glob_word(&item, vars));
                        }

                        return result;
                    }
                }
            }
        }
    }
    let mut fields: Vec<(String, bool)> = vec![(String::new(), false)];

    for p in &w.0 {
        match p {
            WordPart::SQuote(s) => {
                let last = fields.last_mut().unwrap();
                last.0.push_str(s);
                last.1 = true;
            }
            WordPart::DQuote(parts) => {
                let generated = expand_dquote_fields(parts, vars, aliases, funcs);

                if !generated.is_empty() {
                    let mut iter = generated.into_iter();

                    if let Some(first) = iter.next() {
                        let last = fields.last_mut().unwrap();
                        last.0.push_str(&first);
                        last.1 = true;
                    }

                    for extra in iter {
                        fields.push((extra, true));
                    }
                }
            }
            WordPart::Lit(_)
            | WordPart::Tilde(_)
            | WordPart::Arith(_)
            | WordPart::ProcSubIn(_)
            | WordPart::ProcSubOut(_) => {
                let mut s = String::new();
                expand_part(p, vars, &mut s, aliases, funcs);
                fields.last_mut().unwrap().0.push_str(&s);
            }
            WordPart::Param(_, _) | WordPart::Cmd(_) => {
                let mut s = String::new();
                expand_part(p, vars, &mut s, aliases, funcs);
                split_into_fields_quoted(&s, &ifs, &mut fields);
            }
        }
    }

    let mut result = Vec::new();
    let noglob = vars.opts.get(&'f').copied().unwrap_or(false);

    for (text, quoted) in fields {
        if text.is_empty() && !quoted {
            continue;
        }

        let variants = if quoted || !vars.opts.get(&'B').copied().unwrap_or(true) {
            vec![text]
        } else {
            expand_braces(&text)
        };

        for variant in variants {
            if quoted || noglob {
                result.push(variant);
            } else {
                result.extend(glob_word(&variant, vars));
            }
        }
    }

    result
}

/// Expand `{a,b}` and `{1..3}` expressions in an unquoted word. Quoted
/// fields (including `${...}` parameter references) are left alone.
fn expand_braces(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let mut i = 0usize;
    let mut found = None;

    while i < bytes.len() {
        match bytes[i] {
            b'\\' => {
                i += 2;
                continue;
            }
            b'\'' | b'"' => {
                let quote = bytes[i];
                i += 1;
                while i < bytes.len() && bytes[i] != quote {
                    if bytes[i] == b'\\' {
                        i += 1;
                    }
                    i += 1;
                }
            }
            b'{' if i == 0 || bytes[i - 1] != b'$' => {
                if let Some(end) = brace_close(bytes, i) {
                    if brace_has_sep(&text[i + 1..end]) {
                        found = Some((i, end));
                        break;
                    }
                }
            }
            _ => {}
        }
        i += 1;
    }

    let Some((start, end)) = found else {
        return vec![text.to_string()];
    };

    let prefix = &text[..start];
    let inner = &text[start + 1..end];
    let suffix = &text[end + 1..];
    let options = brace_range(inner).unwrap_or_else(|| split_brace_options(inner));

    let mut out = Vec::new();
    for option in options {
        let candidate = format!("{}{}", option, suffix);
        for tail in expand_braces(&candidate) {
            out.push(format!("{}{}", prefix, tail));
        }
    }
    out
}

fn brace_close(bytes: &[u8], open: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut i = open;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => {
                i += 2;
                continue;
            }
            b'\'' | b'"' => {
                let quote = bytes[i];
                i += 1;
                while i < bytes.len() && bytes[i] != quote {
                    i += 1;
                }
            }
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

fn brace_has_sep(inner: &str) -> bool {
    let bytes = inner.as_bytes();
    let mut depth = 0usize;
    let mut i = 0usize;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => {
                i += 2;
                continue;
            }
            b'\'' | b'"' => {
                let quote = bytes[i];
                i += 1;
                while i < bytes.len() && bytes[i] != quote {
                    i += 1;
                }
            }
            b'{' => depth += 1,
            b'}' => depth = depth.saturating_sub(1),
            b',' if depth == 0 => return true,
            b'.' if depth == 0 && bytes.get(i + 1) == Some(&b'.') => return true,
            _ => {}
        }
        i += 1;
    }
    false
}

fn split_brace_options(inner: &str) -> Vec<String> {
    let bytes = inner.as_bytes();
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut depth = 0usize;
    let mut i = 0usize;

    while i < bytes.len() {
        match bytes[i] {
            b'\\' => {
                i += 2;
                continue;
            }
            b'\'' | b'"' => {
                let quote = bytes[i];
                i += 1;
                while i < bytes.len() && bytes[i] != quote {
                    i += 1;
                }
            }
            b'{' => depth += 1,
            b'}' => depth = depth.saturating_sub(1),
            b',' if depth == 0 => {
                out.push(inner[start..i].to_string());
                start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    out.push(inner[start..].to_string());
    out
}

fn brace_range(inner: &str) -> Option<Vec<String>> {
    let parts: Vec<&str> = inner.split("..").collect();
    if parts.len() != 2 && parts.len() != 3 {
        return None;
    }
    if parts[0].chars().count() == 1 && parts[1].chars().count() == 1 {
        let start = parts[0].chars().next()? as u32;
        let end = parts[1].chars().next()? as u32;
        let step: i32 = if parts.len() == 3 {
            parts[2].parse().ok()?
        } else if start <= end {
            1
        } else {
            -1
        };
        if step == 0 {
            return None;
        }
        let mut out = Vec::new();
        let mut value = start as i64;
        let end = end as i64;
        let step = step as i64;
        loop {
            if (step > 0 && value > end) || (step < 0 && value < end) {
                break;
            }
            out.push(char::from_u32(value as u32)?.to_string());
            value = value.checked_add(step)?;
        }
        return Some(out);
    }

    let start: i64 = parts[0].parse().ok()?;
    let end: i64 = parts[1].parse().ok()?;
    let step: i64 = if parts.len() == 3 {
        parts[2].parse().ok()?
    } else if start <= end {
        1
    } else {
        -1
    };
    if step == 0 {
        return None;
    }

    let width = parts[0].trim_start_matches('-').len();
    let mut out = Vec::new();
    let mut value = start;
    loop {
        if (step > 0 && value > end) || (step < 0 && value < end) {
            break;
        }
        out.push(format!("{:0width$}", value, width = width));
        value = value.checked_add(step)?;
    }
    Some(out)
}

pub fn expand_assignment(
    w: &Word,
    vars: &mut ShellVars,
    aliases: &HashMap<String, String>,
    funcs: &HashMap<String, Command>,
) -> String {
    // A subsequent `eval_arith` may need the RHS to distinguish `x+=2` from a
    // plain assignment when applying the integer attribute.
    vars.pending_assignment_rhs = None;
    let mut out = String::new();

    for p in &w.0 {
        expand_part(p, vars, &mut out, aliases, funcs);
    }

    vars.pending_assignment_rhs = Some(out.clone());
    out
}

fn split_into_fields_quoted(s: &str, ifs: &str, fields: &mut Vec<(String, bool)>) {
    if ifs.is_empty() {
        fields.last_mut().unwrap().0.push_str(s);
        return;
    }

    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    let is_ifs_ws =
        |c: char| -> bool { (c == ' ' || c == '\t' || c == '\n') && ifs.contains(c) };
    let is_ifs_nonws = |c: char| -> bool { ifs.contains(c) && !is_ifs_ws(c) };

    // Skip leading IFS whitespace.
    while i < chars.len() && is_ifs_ws(chars[i]) {
        i += 1;
    }
    // A leading non-whitespace IFS delimiter produces an empty field.
    if i < chars.len() && is_ifs_nonws(chars[i]) {
        // Keep current (empty) field as first empty field, delimiter handled in loop.
    }

    while i < chars.len() {
        let c = chars[i];
        let value = c as u32;
        if (PROTECTED_IFS_BASE..PROTECTED_IFS_BASE + 0x100).contains(&value) {
            fields
                .last_mut()
                .unwrap()
                .0
                .push(char::from_u32(value - PROTECTED_IFS_BASE).unwrap_or(c));
            i += 1;
            continue;
        }
        if !ifs.contains(c) {
            fields.last_mut().unwrap().0.push(c);
            i += 1;
            continue;
        }

        if is_ifs_ws(c) {
            while i < chars.len() && is_ifs_ws(chars[i]) {
                i += 1;
            }
            if i >= chars.len() {
                break; // trailing whitespace ignored
            }
            if is_ifs_nonws(chars[i]) {
                // whitespace + nonws (+ ws) forms one delimiter
                i += 1;
                while i < chars.len() && is_ifs_ws(chars[i]) {
                    i += 1;
                }
                if i >= chars.len() {
                    break;
                }
                fields.push((String::new(), true));
                while i < chars.len() && is_ifs_nonws(chars[i]) {
                    i += 1;
                    while i < chars.len() && is_ifs_ws(chars[i]) {
                        i += 1;
                    }
                    if i >= chars.len() {
                        return;
                    }
                    fields.push((String::new(), true));
                }
            } else {
                // pure whitespace delimiter
                fields.push((String::new(), true));
            }
        } else {
            // non-whitespace IFS delimiter
            i += 1;
            while i < chars.len() && is_ifs_ws(chars[i]) {
                i += 1;
            }
            if i >= chars.len() {
                break;
            }
            if fields.last().unwrap().0.is_empty() {
                fields.last_mut().unwrap().1 = true;
            }
            fields.push((String::new(), true));
            while i < chars.len() && is_ifs_nonws(chars[i]) {
                i += 1;
                while i < chars.len() && is_ifs_ws(chars[i]) {
                    i += 1;
                }
                if i >= chars.len() {
                    return;
                }
                fields.push((String::new(), true));
            }
        }
    }
}

fn expand_dquote_fields(
    parts: &[WordPart],
    vars: &mut ShellVars,
    aliases: &HashMap<String, String>,
    funcs: &HashMap<String, Command>,
) -> Vec<String> {
    if parts.len() == 1 {
        if let WordPart::Param(name, Some(op)) = &parts[0] {
            match op {
                ParamOp::Indices => return array_indices(name, vars),
                ParamOp::IndicesStar => {
                    return vec![array_indices(name, vars).join(&ifs_separator(vars))];
                }
                ParamOp::Off(_) | ParamOp::OffLen(_, _) => {
                    if name == "@" {
                        return slice_positional_values(op, vars, aliases, funcs)
                            .unwrap_or_default();
                    }
                    if name == "*" {
                        let values =
                            slice_positional_values(op, vars, aliases, funcs).unwrap_or_default();
                        return vec![values.join(&ifs_separator(vars))];
                    }
                    if let Some((base, index)) = parse_array_subscript(name) {
                        if index == "@" {
                            return slice_values(vars.array_values(base), op, vars, aliases, funcs)
                                .unwrap_or_default();
                        }
                        if index == "*" {
                            let values =
                                slice_values(vars.array_values(base), op, vars, aliases, funcs)
                                    .unwrap_or_default();
                            return vec![values.join(&ifs_separator(vars))];
                        }
                    }
                }
                _ => {}
            }
        }
    }

    if parts.len() == 1 {
        if let WordPart::Param(name, None) = &parts[0] {
            if let Some((base, index)) = parse_array_subscript(name) {
                if index == "@" {
                    return vars.array_values(base);
                }
                if index == "*" {
                    let arr = vars.array_values(base);
                    let sep = vars
                        .get("IFS")
                        .unwrap_or_else(|| " \t\n".to_string())
                        .chars()
                        .next()
                        .unwrap_or(' ')
                        .to_string();
                    return vec![arr.join(&sep)];
                }
            }

            if name == "@" {
                return vars.positional.clone();
            }

            if name == "*" {
                if vars.positional.is_empty() {
                    return vec![String::new()];
                }

                let sep = vars
                    .get("IFS")
                    .unwrap_or_else(|| " \t\n".to_string())
                    .chars()
                    .next()
                    .unwrap_or(' ')
                    .to_string();

                return vec![vars.positional.join(&sep)];
            }
        }
    }

    if parts.len() == 1 {
        if let WordPart::Param(name, Some(op)) = &parts[0] {
            match op {
                ParamOp::Transform(kind) => {
                    if name == "@" {
                        let vals = vars.positional.clone();
                        return vals
                            .iter()
                            .map(|v| transform_parameter(v, *kind, name, vars))
                            .collect();
                    }
                    if let Some((base, index)) = parse_array_subscript(name) {
                        if index == "@" {
                            if *kind == 'A' {
                                return array_assignment_fields(base, vars);
                            }
                            let vals = vars.array_values(base);
                            return vals
                                .iter()
                                .map(|v| transform_parameter(v, *kind, name, vars))
                                .collect();
                        }
                        if index == "*" && *kind == 'A' {
                            return vec![array_assignment_repr(base, vars)];
                        }
                    }
                }
                ParamOp::UpperFirst
                | ParamOp::UpperAll
                | ParamOp::LowerFirst
                | ParamOp::LowerAll
                | ParamOp::UpperFirstPat(_)
                | ParamOp::UpperAllPat(_)
                | ParamOp::LowerFirstPat(_)
                | ParamOp::LowerAllPat(_) => {
                    if let Some((base, index)) = parse_array_subscript(name) {
                        if index == "@" {
                            let pat = case_op_pattern(op);
                            let vals = vars.array_values(base);
                            return vals
                                .iter()
                                .map(|v| case_op_transform(v, op, pat, vars, aliases, funcs))
                                .collect();
                        }
                    }
                }
                ParamOp::Replace(..)
                | ParamOp::ReplacePrefix(..)
                | ParamOp::ReplaceSuffix(..)
                | ParamOp::RemSF(..)
                | ParamOp::RemLF(..)
                | ParamOp::RemSB(..)
                | ParamOp::RemLB(..) => {
                    if let Some((base, index)) = parse_array_subscript(name) {
                        if index == "@" || index == "*" {
                            let (pattern, replacement, prefix, suffix, all) = match op {
                                ParamOp::Replace(p, r, all) => {
                                    (p.as_str(), r.as_str(), false, false, *all)
                                }
                                ParamOp::ReplacePrefix(p, r) => {
                                    (p.as_str(), r.as_str(), true, false, false)
                                }
                                ParamOp::ReplaceSuffix(p, r) => {
                                    (p.as_str(), r.as_str(), false, true, false)
                                }
                                ParamOp::RemSF(p) => (p.as_str(), "", false, false, false),
                                ParamOp::RemLF(p) => (p.as_str(), "", false, false, false),
                                ParamOp::RemSB(p) => (p.as_str(), "", false, false, false),
                                ParamOp::RemLB(p) => (p.as_str(), "", false, false, false),
                                _ => unreachable!(),
                            };
                            let pattern =
                                expand_param_word_ctx(pattern, vars, aliases, funcs, true);
                            let replacement =
                                expand_param_word_ctx(replacement, vars, aliases, funcs, true);
                            let vals = vars.array_values(base);
                            let mapped: Vec<String> = vals
                                .iter()
                                .map(|v| match op {
                                    ParamOp::RemSF(_) => remove_prefix(v, &pattern, false),
                                    ParamOp::RemLF(_) => remove_prefix(v, &pattern, true),
                                    ParamOp::RemSB(_) => remove_suffix(v, &pattern, false),
                                    ParamOp::RemLB(_) => remove_suffix(v, &pattern, true),
                                    _ => replace_pattern(
                                        v,
                                        &pattern,
                                        &replacement,
                                        all,
                                        prefix,
                                        suffix,
                                    ),
                                })
                                .collect();
                            if index == "*" {
                                return vec![mapped.join(&ifs_separator(vars))];
                            }
                            return mapped;
                        }
                    }
                }
                _ => {}
            }
        }
    }

    let mut fields: Vec<String> = vec![String::new()];

    for p in parts {
        match p {
            WordPart::Param(name, None) if name == "@" => {
                let vals = vars.positional.clone();

                if vals.is_empty() {
                    continue;
                }

                let mut iter = vals.into_iter();

                if let Some(first) = iter.next() {
                    fields.last_mut().unwrap().push_str(&first);
                }

                for val in iter {
                    fields.push(val);
                }
            }
            WordPart::Param(name, None) if name == "*" => {
                let sep = vars
                    .get("IFS")
                    .unwrap_or_else(|| " \t\n".to_string())
                    .chars()
                    .next()
                    .unwrap_or(' ')
                    .to_string();

                let joined = vars.positional.join(&sep);
                fields.last_mut().unwrap().push_str(&joined);
            }
            WordPart::DQuote(inner) => {
                let inner_fields = expand_dquote_fields(inner, vars, aliases, funcs);
                let mut iter = inner_fields.into_iter();

                if let Some(first) = iter.next() {
                    fields.last_mut().unwrap().push_str(&first);
                }

                for extra in iter {
                    fields.push(extra);
                }
            }
            _ => {
                let mut s = String::new();
                expand_part_quoted(p, vars, &mut s, aliases, funcs);
                fields.last_mut().unwrap().push_str(&s);
            }
        }
    }

    fields
}

fn collect_globstar_dirs(base: &str, dir: &str, dotglob: bool, out: &mut Vec<String>) {
    if let Ok(entries) = std::fs::read_dir(dir) {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with('.') && !dotglob {
                continue;
            }
            if !e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                continue;
            }
            let full = if base.is_empty() {
                name.clone()
            } else if base == "/" {
                format!("/{}", name)
            } else {
                format!("{}/{}", base, name)
            };
            out.push(full.clone());
            collect_globstar_dirs(&full, &full, dotglob, out);
        }
    }
}

fn glob_path(pattern: &str, vars: &ShellVars) -> Vec<String> {
    let absolute = pattern.starts_with('/');
    let components: Vec<&str> = pattern.split('/').filter(|c| !c.is_empty()).collect();
    if components.is_empty() {
        return vec![if absolute { "/".to_string() } else { String::new() }];
    }
    let nocase = vars.shopt("nocaseglob");
    let dotglob = vars.shopt("dotglob");
    let globstar = vars.shopt("globstar");
    let mut paths: Vec<String> = vec![if absolute { "/".to_string() } else { String::new() }];

    for comp in components {
        let mut next = Vec::new();
        for base in &paths {
            let dir = if base.is_empty() { "." } else { base.as_str() };
            if comp == "**" && globstar {
                next.push(base.clone());
                collect_globstar_dirs(base, dir, dotglob, &mut next);
                continue;
            }
            if let Ok(entries) = std::fs::read_dir(dir) {
                for e in entries.flatten() {
                    let name = e.file_name().to_string_lossy().to_string();
                    if name.starts_with('.') && !comp.starts_with('.') && !dotglob {
                        continue;
                    }
                    if match_glob_with(comp, &name, nocase) {
                        let full = if base.is_empty() {
                            name
                        } else if base == "/" {
                            format!("/{}", name)
                        } else {
                            format!("{}/{}", base, name)
                        };
                        next.push(full);
                    }
                }
            }
        }
        paths = next;
    }
    paths
}

fn has_glob_meta(s: &str) -> bool {
    if s.contains('*') || s.contains('?') || s.contains('[') {
        return true;
    }
    let bytes = s.as_bytes();
    (0..bytes.len()).any(|i| {
        matches!(bytes[i], b'@' | b'!' | b'+' | b'?' | b'*')
            && bytes.get(i + 1) == Some(&b'(')
    })
}

fn glob_word(s: &str, vars: &mut ShellVars) -> Vec<String> {
    if !has_glob_meta(s) {
        return vec![s.to_string()];
    }
    let mut res = glob_path(s, vars);
    if res.is_empty() && vars.shopt("failglob") {
        let line = vars.get("LINENO").unwrap_or_else(|| "1".to_string());
        eprintln!("sfsh: line {}: no match: {}", line, s);
        vars.glob_error = true;
        Vec::new()
    } else if res.is_empty() && vars.shopt("nullglob") {
        Vec::new()
    } else if res.is_empty() {
        vec![s.to_string()]
    } else {
        res.sort();
        res
    }
}

pub fn match_glob(pat: &str, s: &str) -> bool {
    match_glob_with(pat, s, false)
}

pub fn match_glob_with(pat: &str, s: &str, nocase: bool) -> bool {
    let pat = if nocase { pat.to_lowercase() } else { pat.to_string() };
    let s = if nocase { s.to_lowercase() } else { s.to_string() };
    let pc: Vec<char> = pat.chars().collect();
    let sc: Vec<char> = s.chars().collect();
    match_glob_chars(&pc, &sc)
}

fn parse_ext_alts(pc: &[char], start: usize) -> Option<(Vec<Vec<char>>, usize)> {
    if pc.get(start + 1) != Some(&'(') {
        return None;
    }
    let mut depth = 1usize;
    let mut current = Vec::new();
    let mut alts = Vec::new();
    let mut i = start + 2;
    while i < pc.len() {
        match pc[i] {
            '(' => {
                depth += 1;
                current.push(pc[i]);
            }
            ')' => {
                depth -= 1;
                if depth == 0 {
                    alts.push(current);
                    return Some((alts, i + 1));
                }
                current.push(pc[i]);
            }
            '|' if depth == 1 => {
                alts.push(std::mem::take(&mut current));
            }
            c => current.push(c),
        }
        i += 1;
    }
    None
}

fn ext_alt_matches(alts: &[Vec<char>], text: &[char]) -> bool {
    alts.iter().any(|alt| match_glob_chars(alt, text))
}

fn ext_star_matches(alts: &[Vec<char>], sc: &[char], si: usize, tail: &[char]) -> bool {
    if match_glob_chars(tail, &sc[si..]) {
        return true;
    }
    for end in (si + 1)..=sc.len() {
        if ext_alt_matches(alts, &sc[si..end]) && ext_star_matches(alts, sc, end, tail) {
            return true;
        }
    }
    false
}

fn match_glob_chars(pc: &[char], sc: &[char]) -> bool {
    let mut pi = 0;
    let mut si = 0;
    while pi < pc.len() {
        // An unquoted backslash quotes the following glob character.
        if pc[pi] == '\\' {
            if pi + 1 >= pc.len() {
                return si < sc.len() && sc[si] == '\\' && si + 1 == sc.len();
            }
            if si >= sc.len() || pc[pi + 1] != sc[si] {
                return false;
            }
            pi += 2;
            si += 1;
            continue;
        }
        if matches!(pc[pi], '@' | '!' | '?' | '*' | '+')
            && pc.get(pi + 1) == Some(&'(')
        {
            if let Some((alts, next)) = parse_ext_alts(pc, pi) {
                let op = pc[pi];
                let tail = &pc[next..];
                return match op {
                    '@' => (si..=sc.len()).any(|end| {
                        ext_alt_matches(&alts, &sc[si..end])
                            && match_glob_chars(tail, &sc[end..])
                    }),
                    '?' => {
                        match_glob_chars(tail, &sc[si..])
                            || (si + 1..=sc.len()).any(|end| {
                                ext_alt_matches(&alts, &sc[si..end])
                                    && match_glob_chars(tail, &sc[end..])
                            })
                    }
                    '*' => ext_star_matches(&alts, sc, si, tail),
                    '+' => (si + 1..=sc.len()).any(|end| {
                        ext_alt_matches(&alts, &sc[si..end])
                            && ext_star_matches(&alts, sc, end, tail)
                    }),
                    '!' => (si + 1..=sc.len()).any(|end| {
                        !ext_alt_matches(&alts, &sc[si..end])
                            && match_glob_chars(tail, &sc[end..])
                    }),
                    _ => false,
                };
            }
        }
        if pc[pi] == '*' {
            pi += 1;
            if pi == pc.len() {
                return true;
            }
            for i in si..=sc.len() {
                if match_glob_chars(&pc[pi..], &sc[i..]) {
                    return true;
                }
            }
            return false;
        }
        if si >= sc.len() {
            return false;
        }
        if pc[pi] == '?' {
            pi += 1;
            si += 1;
            continue;
        }
        if pc[pi] == '[' {
            let mut end = pi + 1;
            let negate = end < pc.len() && (pc[end] == '!' || pc[end] == '^');
            if negate {
                end += 1;
            }
            if end < pc.len() && pc[end] == ']' {
                end += 1;
            }
            while end < pc.len() && pc[end] != ']' {
                if pc[end] == '[' && pc.get(end + 1) == Some(&':') {
                    // POSIX character class [:name:] inside a bracket expression.
                    end += 2;
                    while end + 1 < pc.len() && !(pc[end] == ':' && pc[end + 1] == ']') {
                        end += 1;
                    }
                    end += 2;
                    continue;
                }
                end += 1;
            }
            if end >= pc.len() {
                if pc[pi] != sc[si] {
                    return false;
                }
                pi += 1;
                si += 1;
                continue;
            }
            let class = &pc[if negate { pi + 2 } else { pi + 1 }..end];
            let matched = match_char_class(class, sc[si]);
            if negate == matched {
                return false;
            }
            pi = end + 1;
            si += 1;
            continue;
        }
        if pc[pi] != sc[si] {
            return false;
        }
        pi += 1;
        si += 1;
    }
    si == sc.len()
}

fn match_char_class(class: &[char], c: char) -> bool {
    if class.len() >= 5
        && class[0] == '['
        && class[1] == ':'
        && class[class.len() - 2] == ':'
        && class[class.len() - 1] == ']'
    {
        let name: String = class[2..class.len() - 2].iter().collect();
        return match name.as_str() {
            "digit" => c.is_ascii_digit(),
            "alpha" => c.is_ascii_alphabetic(),
            "alnum" => c.is_ascii_alphanumeric(),
            "lower" => c.is_ascii_lowercase(),
            "upper" => c.is_ascii_uppercase(),
            "space" => c.is_ascii_whitespace(),
            "blank" => c == ' ' || c == '\t',
            "punct" => c.is_ascii_punctuation(),
            "print" => c.is_ascii_graphic() || c == ' ',
            "graph" => c.is_ascii_graphic(),
            "cntrl" => c.is_ascii_control(),
            "xdigit" => c.is_ascii_hexdigit(),
            "word" => c.is_ascii_alphanumeric() || c == '_',
            _ => false,
        };
    }
    let mut i = 0;
    while i < class.len() {
        if i + 2 < class.len() && class[i + 1] == '-' {
            if c >= class[i] && c <= class[i + 2] {
                return true;
            }
            i += 3;
        } else {
            if class[i] == c {
                return true;
            }
            i += 1;
        }
    }
    false
}

// The lexer stores the word after :- / := / :? / :+ as raw text. In an
// unquoted expansion the text is a shell word: quotes are syntax and spaces
// separate fields. In a quoted expansion the text is literal except for
// parameter, command, and arithmetic expansions.
fn expand_param_word(
    text: &str,
    vars: &mut ShellVars,
    aliases: &HashMap<String, String>,
    funcs: &HashMap<String, Command>,
) -> String {
    use crate::sfsh::lexer::Token;
    let mut out = String::new();
    for tok in crate::sfsh::lexer::lex(text) {
        match tok {
            Token::Word(w) => {
                for part in &w.0 {
                    expand_part(part, vars, &mut out, aliases, funcs);
                }
            }
            Token::Op(s) => out.push_str(&s),
            Token::IoNumber(n) => out.push_str(&n.to_string()),
            Token::HereBody(s) => out.push_str(&s),
            Token::Newline => out.push('\n'),
            Token::Eof => {}
        }
    }
    out
}

fn expand_param_word_quoted(
    text: &str,
    vars: &mut ShellVars,
    aliases: &HashMap<String, String>,
    funcs: &HashMap<String, Command>,
) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0usize;

    while i < chars.len() {
        let c = chars[i];
        // Inside a double-quoted `${...}`, backslashes and quote characters
        // are data, not shell syntax.
        if c == '\\' && i + 1 < chars.len() {
            out.push(c);
            out.push(chars[i + 1]);
            i += 2;
            continue;
        }
        if c != '$' && c != '`' {
            out.push(c);
            i += 1;
            continue;
        }

        if c == '`' {
            let Some(end) = (i + 1..chars.len()).find(|&j| chars[j] == '`') else {
                out.push(c);
                i += 1;
                continue;
            };
            let cmd: String = chars[i + 1..end].iter().collect();
            expand_part_quoted(&WordPart::Cmd(cmd), vars, &mut out, aliases, funcs);
            i = end + 1;
            continue;
        }

        let Some(next) = chars.get(i + 1).copied() else {
            out.push(c);
            i += 1;
            continue;
        };

        if next == '{' {
            let mut depth = 1usize;
            let mut j = i + 2;
            while j < chars.len() && depth > 0 {
                match chars[j] {
                    '{' => depth += 1,
                    '}' => depth -= 1,
                    _ => {}
                }
                if depth > 0 {
                    j += 1;
                }
            }
            if depth == 0 {
                let inner: String = chars[i + 2..j].iter().collect();
                let (name, op) = crate::sfsh::lexer::parse_param_expansion(&inner);
                expand_part_quoted(
                    &WordPart::Param(name, op),
                    vars,
                    &mut out,
                    aliases,
                    funcs,
                );
                i = j + 1;
                continue;
            }
        } else if next == '(' {
            let is_arith = chars.get(i + 2) == Some(&'(');
            let open = if is_arith { i + 3 } else { i + 2 };
            let mut depth = 1usize;
            let mut j = open;
            while j < chars.len() && depth > 0 {
                match chars[j] {
                    '(' => depth += 1,
                    ')' => depth -= 1,
                    _ => {}
                }
                if depth > 0 {
                    j += 1;
                }
            }
            if depth == 0 {
                let body: String = chars[open..j].iter().collect();
                if is_arith && chars.get(j + 1) == Some(&')') {
                    expand_part_quoted(
                        &WordPart::Arith(body),
                        vars,
                        &mut out,
                        aliases,
                        funcs,
                    );
                    i = j + 2;
                } else {
                    expand_part_quoted(&WordPart::Cmd(body), vars, &mut out, aliases, funcs);
                    i = j + 1;
                }
                continue;
            }
        } else if next.is_ascii_alphanumeric() || next == '_' {
            let mut j = i + 1;
            while j < chars.len()
                && (chars[j].is_ascii_alphanumeric() || chars[j] == '_')
            {
                j += 1;
            }
            let name: String = chars[i + 1..j].iter().collect();
            expand_part_quoted(
                &WordPart::Param(name, None),
                vars,
                &mut out,
                aliases,
                funcs,
            );
            i = j;
            continue;
        }

        out.push(c);
        i += 1;
    }
    out
}

fn expand_param_word_ctx(
    text: &str,
    vars: &mut ShellVars,
    aliases: &HashMap<String, String>,
    funcs: &HashMap<String, Command>,
    quoted: bool,
) -> String {
    if quoted {
        expand_param_word_quoted(text, vars, aliases, funcs)
    } else {
        expand_param_word(text, vars, aliases, funcs)
    }
}

/// Expand the `word` of `${var:-word}` and friends for use as the value of a
/// parameter expansion. Quoted spans inside an unquoted word keep their IFS
/// characters protected from the caller's field splitting.
fn expand_param_word_param(
    text: &str,
    vars: &mut ShellVars,
    aliases: &HashMap<String, String>,
    funcs: &HashMap<String, Command>,
    quoted: bool,
) -> String {
    if quoted {
        return expand_param_word_quoted(text, vars, aliases, funcs);
    }

    use crate::sfsh::lexer::Token;
    let mut fields = Vec::new();
    for tok in crate::sfsh::lexer::lex(text) {
        match tok {
            Token::Word(w) => {
                let mut field = String::new();
                for part in &w.0 {
                    match part {
                        WordPart::SQuote(s) => field.push_str(&protect_ifs_chars(s)),
                        WordPart::DQuote(inner) => {
                            let joined = expand_dquote_fields(inner, vars, aliases, funcs)
                                .join(" ");
                            field.push_str(&protect_ifs_chars(&joined));
                        }
                        _ => expand_part(part, vars, &mut field, aliases, funcs),
                    }
                }
                fields.push(field);
            }
            Token::Op(s) => fields.push(s),
            Token::IoNumber(n) => fields.push(n.to_string()),
            Token::HereBody(s) => fields.push(s),
            Token::Newline => fields.push("\n".to_string()),
            Token::Eof => {}
        }
    }
    fields.join(" ")
}

/// Replace `$(cmd)` occurrences inside an arithmetic expression with the
/// command's output (newlines trimmed), mirroring bash's arithmetic expansion.
fn expand_arith_command_subs(
    expr: &str,
    vars: &mut ShellVars,
    aliases: &HashMap<String, String>,
    funcs: &HashMap<String, Command>,
) -> String {
    let chars: Vec<char> = expr.chars().collect();
    let mut out = String::new();
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i] == '$' && i + 1 < chars.len() && chars[i + 1] == '(' {
            let start = i + 2;
            let mut depth = 1usize;
            let mut j = start;
            let mut in_squote = false;
            let mut in_dquote = false;
            while j < chars.len() && depth > 0 {
                match chars[j] {
                    '\'' if !in_dquote => in_squote = !in_squote,
                    '"' if !in_squote => in_dquote = !in_dquote,
                    '(' if !in_squote && !in_dquote => depth += 1,
                    ')' if !in_squote && !in_dquote => depth -= 1,
                    _ => {}
                }
                if depth > 0 {
                    j += 1;
                }
            }
            if depth == 0 {
                let cmd: String = chars[start..j].iter().collect();
                match execute_script_capture(&cmd, vars, aliases, funcs) {
                    Ok(mut buf) => {
                        while buf.ends_with('\n') || buf.ends_with('\r') {
                            buf.pop();
                        }
                        out.push_str(buf.trim());
                    }
                    Err(_) => out.push('0'),
                }
                i = j + 1;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// Expand a single word part to plain text without field splitting. Used by
/// `[[ ... =~ ... ]]` where each part of the pattern must be expanded but
/// quoted parts must be matched literally.
pub fn expand_part_text(
    p: &WordPart,
    vars: &mut ShellVars,
    aliases: &HashMap<String, String>,
    funcs: &HashMap<String, Command>,
) -> String {
    let mut out = String::new();
    expand_part(p, vars, &mut out, aliases, funcs);
    out
}

static INDIRECT_TEMP_COUNTER: AtomicUsize = AtomicUsize::new(0);

fn valid_indirect_parameter_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Resolve the parameter name used by `${!name}`. Bash rejects an unset
/// source separately from a source whose value is not a valid variable name.
fn resolve_indirect_name(
    name: &str,
    value: &str,
    present: bool,
    vars: &mut ShellVars,
) -> Option<String> {
    if let Some(target) = nameref_target_name(name, vars) {
        return Some(target);
    }
    let line = vars.get("LINENO").unwrap_or_else(|| "1".to_string());
    if !present {
        eprintln!("sfsh: line {line}: {name}: invalid indirect expansion");
        vars.bad_subst_error = true;
        return None;
    }
    if !valid_indirect_parameter_name(value) {
        eprintln!("sfsh: line {line}: {value}: invalid variable name");
        vars.bad_subst_error = true;
        return None;
    }
    Some(value.to_string())
}

/// Apply an operator to a resolved indirect target. The existing operator logic
/// works on a variable name, so the resolved value is staged in a temporary
/// variable and restored afterwards.
fn apply_indirect_op(
    base_value: String,
    nameref_target: Option<String>,
    resolved: String,
    inner: &ParamOp,
    vars: &mut ShellVars,
    aliases: &HashMap<String, String>,
    funcs: &HashMap<String, Command>,
    out: &mut String,
) {
    if let ParamOp::Transform('A') = inner {
        let target = nameref_target.unwrap_or(base_value);
        out.push_str(&transform_parameter(&resolved, 'A', &target, vars));
        return;
    }
    let temp = format!(
        "__SFSH_INDIRECT_{}_{}",
        std::process::id(),
        INDIRECT_TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)
    );
    let previous = vars.get(&temp);
    let was_exported = vars.exported.contains_key(&temp);
    vars.set_force(&temp, &resolved, false);

    out.push_str(&expand_part_text(
        &WordPart::Param(temp.clone(), Some(inner.clone())),
        vars,
        aliases,
        funcs,
    ));

    if matches!(inner, ParamOp::Assign(..)) {
        let assigned = vars.get(&temp).unwrap_or_default();
        let target = nameref_target.unwrap_or(base_value);
        if !target.is_empty() {
            vars.set(&target, &assigned, false);
        }
    }
    match previous {
        Some(value) => vars.set_force(&temp, &value, was_exported),
        None => vars.unset(&temp),
    }
}

/// Apply an operator to the value reached through `${!name<op>}`.
fn expand_indirect_op(
    name: &str,
    inner: &ParamOp,
    vars: &mut ShellVars,
    aliases: &HashMap<String, String>,
    funcs: &HashMap<String, Command>,
    out: &mut String,
) {
    // With an operator present, `${!a[@]...}` treats the array values (not the
    // keys) as the indirect parameter name. Joining multiple values usually
    // produces an invalid name, which bash reports as a fatal expansion error.
    if let Some((base, index)) = parse_array_subscript(name) {
        if index == "@" || index == "*" {
            let values = vars.array_values(base);
            let sep = if index == "*" {
                ifs_separator(vars)
            } else {
                " ".to_string()
            };
            let target = values.join(&sep);
            if !values.is_empty() && !valid_indirect_parameter_name(&target) {
                let line = vars.get("LINENO").unwrap_or_else(|| "1".to_string());
                eprintln!("sfsh: line {line}: {target}: invalid variable name");
                vars.bad_subst_error = true;
                return;
            }
            let nameref_target = nameref_target_name(base, vars);
            let resolved = indirect_value(&target, vars);
            apply_indirect_op(
                target,
                nameref_target,
                resolved,
                inner,
                vars,
                aliases,
                funcs,
                out,
            );
            return;
        }
    }

    let base_value = vars.get(name).unwrap_or_default();
    let nameref_target = nameref_target_name(name, vars);
    let resolved = nameref_target
        .clone()
        .unwrap_or_else(|| indirect_value(&base_value, vars));
    apply_indirect_op(
        base_value,
        nameref_target,
        resolved,
        inner,
        vars,
        aliases,
        funcs,
        out,
    );
}

fn expand_part(
    p: &WordPart,
    vars: &mut ShellVars,
    out: &mut String,
    aliases: &HashMap<String, String>,
    funcs: &HashMap<String, Command>,
) {
    expand_part_impl(p, vars, out, aliases, funcs, false);
}

fn expand_part_quoted(
    p: &WordPart,
    vars: &mut ShellVars,
    out: &mut String,
    aliases: &HashMap<String, String>,
    funcs: &HashMap<String, Command>,
) {
    expand_part_impl(p, vars, out, aliases, funcs, true);
}

fn expand_part_impl(
    p: &WordPart,
    vars: &mut ShellVars,
    out: &mut String,
    aliases: &HashMap<String, String>,
    funcs: &HashMap<String, Command>,
    quoted: bool,
) {
    match p {
        WordPart::Lit(s) | WordPart::SQuote(s) => out.push_str(s),
        WordPart::Tilde(ref s) => {
            if s.is_empty() {
                out.push_str(&std::env::var("HOME").unwrap_or_default());
            } else {
                if let Some(home) = lookup_user_home(s) {
                    out.push_str(&home);
                } else {
                    out.push('~');
                    out.push_str(s);
                }
            }
        }
        WordPart::Param(name, op) => {
            if let Some(ParamOp::BadSubstitution(expr)) = op {
                let line = vars.get("LINENO").unwrap_or_else(|| "1".to_string());
                eprintln!("sfsh: line {}: {}: bad substitution", line, expr);
                vars.bad_subst_error = true;
                return;
            }
            if let Some(ParamOp::BadTransform(expr)) = op {
                let line = vars.get("LINENO").unwrap_or_else(|| "1".to_string());
                eprintln!("sfsh: line {}: {}: bad substitution", line, expr);
                vars.nounset_error = true;
                return;
            }
            if let Some(ParamOp::IndirectOp(inner)) = op {
                expand_indirect_op(name, inner, vars, aliases, funcs, out);
                return;
            }
            if matches!(op, Some(ParamOp::Indices | ParamOp::IndicesStar)) {
                let keys = array_indices(name, vars);
                let sep = if matches!(op, Some(ParamOp::IndicesStar)) {
                    ifs_separator(vars)
                } else {
                    " ".to_string()
                };
                out.push_str(&keys.join(&sep));
                return;
            }
            if let Some((base, index)) = parse_array_subscript(name) {
                if matches!(op, Some(ParamOp::Len)) {
                    if index == "@" || index == "*" {
                        let len = vars.array_assigned_len(base);
                        out.push_str(&len.to_string());
                    } else {
                        let elem = if let Some(v) = vars.get_assoc_elem(base, index) {
                            v
                        } else {
                            let idx = array_index(index, vars, base);
                            vars.get_array_elem(base, idx).unwrap_or_default()
                        };
                        out.push_str(&string_display_len(&elem).to_string());
                    }

                    return;
                }

                if matches!(op, Some(ParamOp::Transform('A')))
                    && (index == "@" || index == "*")
                {
                    out.push_str(&array_assignment_repr(base, vars));
                    return;
                }

                if index == "@" {
                    if let Some(o) = op {
                        if matches!(
                            o,
                            ParamOp::Replace(..)
                                | ParamOp::ReplacePrefix(..)
                                | ParamOp::ReplaceSuffix(..)
                                | ParamOp::RemSF(..)
                                | ParamOp::RemLF(..)
                                | ParamOp::RemSB(..)
                                | ParamOp::RemLB(..)
                                | ParamOp::UpperFirst
                                | ParamOp::UpperAll
                                | ParamOp::LowerFirst
                                | ParamOp::LowerAll
                                | ParamOp::UpperFirstPat(_)
                                | ParamOp::UpperAllPat(_)
                                | ParamOp::LowerFirstPat(_)
                                | ParamOp::LowerAllPat(_)
                                | ParamOp::Transform(_)
                        ) {
                            let case_pat = case_op_pattern(o);
                            let mapped: Vec<String> = vars
                                .array_values(base)
                                .iter()
                                .map(|v| match o {
                                    ParamOp::Replace(p, r, all) => {
                                        let p = expand_param_word_ctx(p, vars, aliases, funcs, quoted);
                                        let r = expand_param_word_ctx(r, vars, aliases, funcs, quoted);
                                        replace_pattern(v, &p, &r, *all, false, false)
                                    }
                                    ParamOp::ReplacePrefix(p, r) => {
                                        let p = expand_param_word_ctx(p, vars, aliases, funcs, quoted);
                                        let r = expand_param_word_ctx(r, vars, aliases, funcs, quoted);
                                        replace_pattern(v, &p, &r, false, true, false)
                                    }
                                    ParamOp::ReplaceSuffix(p, r) => {
                                        let p = expand_param_word_ctx(p, vars, aliases, funcs, quoted);
                                        let r = expand_param_word_ctx(r, vars, aliases, funcs, quoted);
                                        replace_pattern(v, &p, &r, false, false, true)
                                    }
                                    ParamOp::RemSF(p) => remove_prefix(v, p, false),
                                    ParamOp::RemLF(p) => remove_prefix(v, p, true),
                                    ParamOp::RemSB(p) => remove_suffix(v, p, false),
                                    ParamOp::RemLB(p) => remove_suffix(v, p, true),
                                    ParamOp::UpperFirst
                                    | ParamOp::UpperAll
                                    | ParamOp::LowerFirst
                                    | ParamOp::LowerAll
                                    | ParamOp::UpperFirstPat(_)
                                    | ParamOp::UpperAllPat(_)
                                    | ParamOp::LowerFirstPat(_)
                                    | ParamOp::LowerAllPat(_) => {
                                        case_op_transform(v, o, case_pat, vars, aliases, funcs)
                                    }
                                    ParamOp::Transform(k) => {
                                        transform_parameter(v, *k, name, vars)
                                    }
                                    _ => v.clone(),
                                })
                                .collect();
                            out.push_str(&mapped.join(" "));
                            return;
                        }
                    }
                }

                if index == "@" || index == "*" {
                    // `${arr[@]-word}` uses the default when the array itself
                    // is unset, not merely when it has no elements.
                    if !vars.array_is_set(base) {
                        match op {
                            Some(ParamOp::Def(def, false))
                            | Some(ParamOp::Assign(def, false)) => {
                                out.push_str(&expand_param_word_param(def, vars, aliases, funcs, quoted));
                                return;
                            }
                            _ => {}
                        }
                    }
                    let mut arr = vars.array_values(base);

                    if let Some(o) = op {
                        match o {
                            ParamOp::Off(off) => {
                                let Some(start) =
                                    slice_offset_from_expr(off, arr.len(), vars, aliases, funcs)
                                else {
                                    arr.clear();
                                    out.push_str("");
                                    return;
                                };
                                arr = arr.into_iter().skip(start).collect();
                            }
                            ParamOp::OffLen(off, len) => {
                                let Some(start) =
                                    slice_offset_from_expr(off, arr.len(), vars, aliases, funcs)
                                else {
                                    arr.clear();
                                    out.push_str("");
                                    return;
                                };
                                let Some(length) =
                                    slice_length_from_expr(len, start, arr.len(), vars, aliases, funcs)
                                else {
                                    return;
                                };
                                arr = arr.into_iter().skip(start).take(length).collect();
                            }
                            _ => {}
                        }
                    }

                    let sep = if index == "*" {
                        vars.get("IFS")
                            .unwrap_or_else(|| " \t\n".to_string())
                            .chars()
                            .next()
                            .unwrap_or(' ')
                            .to_string()
                    } else {
                        " ".to_string()
                    };

                    out.push_str(&arr.join(&sep));
                    return;
                }

                let idx = array_index(index, vars, base);
                let mut val = if let Some(v) = vars.get_assoc_elem(base, index) {
                    v
                } else {
                    vars.get_array_elem(base, idx).unwrap_or_default()
                };

                if let Some(o) = op {
                    match o {
                        ParamOp::IndirectOp(_)
                        | ParamOp::BadSubstitution(_)
                        | ParamOp::BadTransform(_) => {}
                        ParamOp::Def(def, col) => {
                            if val.is_empty() {
                                let _ = col;
                                val = expand_param_word_param(def, vars, aliases, funcs, quoted);
                            }
                        }
                        ParamOp::Assign(def, col) => {
                            if val.is_empty() {
                                let _ = col;
                                val = expand_param_word_param(def, vars, aliases, funcs, quoted);
                                vars.set_array_elem(base, idx, &unprotect_ifs_markers(&val));
                            }
                        }
                        ParamOp::Err(msg, col) => {
                            if val.is_empty() {
                                let _ = col;
                                let msg = expand_param_word_param(msg, vars, aliases, funcs, quoted);
                                let line = vars
                                    .get("LINENO")
                                    .unwrap_or_else(|| "1".to_string());
                                eprintln!("sfsh: line {}: {}[{}]: {}", line, base, idx, unprotect_ifs_markers(&msg));
                                vars.nounset_error = true;
                                val = String::new();
                            }
                        }
                        ParamOp::Alt(alt, col) => {
                            if *col {
                                if !val.is_empty() {
                                    val = expand_param_word_param(alt, vars, aliases, funcs, quoted);
                                } else {
                                    val = String::new();
                                }
                            } else if !val.is_empty() {
                                val = expand_param_word_param(alt, vars, aliases, funcs, quoted);
                            } else {
                                val = String::new();
                            }
                        }
                        ParamOp::Off(off) => {
                            let total = val.chars().count();
                            let start =
                                scalar_offset_from_expr(off, total, vars, aliases, funcs);
                            val = val.chars().skip(start).collect();
                        }
                        ParamOp::OffLen(off, len) => {
                            let total = val.chars().count();
                            let start =
                                scalar_offset_from_expr(off, total, vars, aliases, funcs);
                            if let Some(length) =
                                scalar_length_from_expr(len, start, total, vars, aliases, funcs)
                            {
                                val = val.chars().skip(start).take(length).collect();
                            } else {
                                val = String::new();
                            }
                        }
                        ParamOp::RemSF(pat) => {
                            val = remove_prefix(&val, pat, false);
                        }
                        ParamOp::RemLF(pat) => {
                            val = remove_prefix(&val, pat, true);
                        }
                        ParamOp::RemSB(pat) => {
                            val = remove_suffix(&val, pat, false);
                        }
                        ParamOp::RemLB(pat) => {
                            val = remove_suffix(&val, pat, true);
                        }
                        ParamOp::Replace(pat, rep, all) => {
                            let pat = expand_param_word_quoted(pat, vars, aliases, funcs);
                            let rep = expand_param_word_quoted(rep, vars, aliases, funcs);
                            val = replace_pattern(&val, &pat, &rep, *all, false, false);
                        }
                        ParamOp::ReplacePrefix(pat, rep) => {
                            let pat = expand_param_word_quoted(pat, vars, aliases, funcs);
                            let rep = expand_param_word_quoted(rep, vars, aliases, funcs);
                            val = replace_pattern(&val, &pat, &rep, false, true, false);
                        }
                        ParamOp::ReplaceSuffix(pat, rep) => {
                            let pat = expand_param_word_quoted(pat, vars, aliases, funcs);
                            let rep = expand_param_word_quoted(rep, vars, aliases, funcs);
                            val = replace_pattern(&val, &pat, &rep, false, false, true);
                        }
                        ParamOp::UpperFirst => {
                            val = case_transform(&val, true, false);
                        }
                        ParamOp::UpperAll => {
                            val = case_transform(&val, true, true);
                        }
                        ParamOp::LowerFirst => {
                            val = case_transform(&val, false, false);
                        }
                        ParamOp::LowerAll => {
                            val = case_transform(&val, false, true);
                        }
                        ParamOp::UpperFirstPat(p) => {
                            val = case_transform_pattern(&val, true, false, p, vars, aliases, funcs);
                        }
                        ParamOp::UpperAllPat(p) => {
                            val = case_transform_pattern(&val, true, true, p, vars, aliases, funcs);
                        }
                        ParamOp::LowerFirstPat(p) => {
                            val = case_transform_pattern(&val, false, false, p, vars, aliases, funcs);
                        }
                        ParamOp::LowerAllPat(p) => {
                            val = case_transform_pattern(&val, false, true, p, vars, aliases, funcs);
                        }
                        ParamOp::Indirect => {
                            let present = vars.get(&format!("{}[{}]", base, idx)).is_some();
                            let via_nameref = nameref_target_name(base, vars).is_some();
                            if let Some(target) = resolve_indirect_name(base, &val, present, vars)
                            {
                                val = if via_nameref {
                                    target
                                } else {
                                    indirect_value(&target, vars)
                                };
                            }
                        }
                        ParamOp::PrefixNames(_) => {
                            val = prefix_names(name, vars);
                        }
                        ParamOp::Indices => {
                            val = array_indices(name, vars).join(" ");
                        }
                        ParamOp::IndicesStar => {
                            val = array_indices(name, vars).join(&ifs_separator(vars));
                        }
                        ParamOp::Transform(kind) => {
                            val = transform_parameter(&val, *kind, name, vars);
                        }
                        ParamOp::Len => unreachable!(),
                    }
                }

                out.push_str(&val);
                return;
            }

            if name == "@" || name == "*" {
                let vals: Vec<String> = vars.positional.clone();
                if let Some(ref o) = op {
                    match o {
                        ParamOp::Def(def, _) | ParamOp::Assign(def, _) if vals.is_empty() => {
                            let value = expand_param_word_param(def, vars, aliases, funcs, quoted);
                            if matches!(o, ParamOp::Assign(..)) {
                                vars.set_positional(vec![unprotect_ifs_markers(&value)]);
                            }
                            out.push_str(&value);
                            return;
                        }
                        ParamOp::Err(msg, _) if vals.is_empty() => {
                            let msg = expand_param_word_param(msg, vars, aliases, funcs, quoted);
                            let line =
                                vars.get("LINENO").unwrap_or_else(|| "1".to_string());
                            eprintln!("sfsh: line {}: @: {}", line, unprotect_ifs_markers(&msg));
                            vars.nounset_error = true;
                            return;
                        }
                        ParamOp::Alt(alt, _) if !vals.is_empty() => {
                            out.push_str(&expand_param_word_param(alt, vars, aliases, funcs, quoted));
                            return;
                        }
                        ParamOp::Len => {
                            out.push_str(&vals.len().to_string());
                            return;
                        }
                        ParamOp::Off(_) | ParamOp::OffLen(_, _) => {
                            let sliced =
                                slice_positional_values(o, vars, aliases, funcs).unwrap_or_default();
                            let sep = if name == "*" {
                                ifs_separator(vars)
                            } else {
                                " ".to_string()
                            };
                            out.push_str(&sliced.join(&sep));
                            return;
                        }
                        _ => {}
                    }
                }
                let sep = if name == "*" {
                    vars.get("IFS")
                        .unwrap_or_else(|| " \t\n".to_string())
                        .chars()
                        .next()
                        .unwrap_or(' ')
                        .to_string()
                } else {
                    " ".to_string()
                };
                out.push_str(&vals.join(&sep));
                return;
            }

            let mut clean_name = name.as_str();
            if let Some(bracket_pos) = clean_name.find('[') {
                clean_name = &clean_name[..bracket_pos];
            }

            let val_opt = match clean_name {
                "BASH_SOURCE" => vars.get("0"),
                "BASH_LINENO" => vars.get("BASH_LINENO"),
                "FUNCNAME" => vars.get("FUNCNAME"),
                "EUID" => Some(unsafe { libc::geteuid() }.to_string()),
                "UID" => Some(unsafe { libc::getuid() }.to_string()),
                "SECONDS" => Some("0".to_string()),
                "LINENO" => Some("1".to_string()),
                _ => vars.get(clean_name),
            };

            let unset = val_opt.is_none();

            if unset && vars.opts.get(&'u').copied().unwrap_or(false) && op.is_none() {
                if !vars.nounset_error {
                    let line = vars.get("LINENO").unwrap_or_else(|| "1".to_string());
                    eprintln!("sfsh: line {}: {}: unbound variable", line, clean_name);
                }
                vars.nounset_error = true;
            }

            let mut val = val_opt.unwrap_or_default();

            if let Some(ref o) = op {
                match o {
                    ParamOp::IndirectOp(_)
                    | ParamOp::BadSubstitution(_)
                    | ParamOp::BadTransform(_) => {}
                    ParamOp::Def(def, col) => {
                        let col = *col;
                        if (col && val.is_empty()) || (!col && unset) {
                            val = expand_param_word_param(def, vars, aliases, funcs, quoted);
                        }
                    }
                    ParamOp::Assign(def, col) => {
                        let col = *col;
                        if (col && val.is_empty()) || (!col && unset) {
                            val = expand_param_word_param(def, vars, aliases, funcs, quoted);
                            vars.set(name, &unprotect_ifs_markers(&val), false);
                        }
                    }
                    ParamOp::Err(msg, col) => {
                        let col = *col;
                        if (col && val.is_empty()) || (!col && unset) {
                            let msg = expand_param_word_param(msg, vars, aliases, funcs, quoted);
                            let line =
                                vars.get("LINENO").unwrap_or_else(|| "1".to_string());
                            eprintln!("sfsh: line {}: {}: {}", line, name, unprotect_ifs_markers(&msg));
                            vars.nounset_error = true;
                            val = String::new();
                        }
                    }
                    ParamOp::Alt(alt, col) => {
                        let col = *col;
                        if col {
                            if !val.is_empty() {
                                val = expand_param_word_param(alt, vars, aliases, funcs, quoted);
                            } else {
                                val = String::new();
                            }
                        } else {
                            if !unset {
                                val = expand_param_word_param(alt, vars, aliases, funcs, quoted);
                            } else {
                                val = String::new();
                            }
                        }
                    }
                    ParamOp::Len => {
                        val = string_display_len(&vars.get(name).unwrap_or_default()).to_string();
                    }
                    ParamOp::Off(off) => {
                        let v = vars.get(name).unwrap_or_default();
                        let total = v.chars().count();
                        let start =
                            scalar_offset_from_expr(off, total, vars, aliases, funcs);
                        val = v.chars().skip(start).collect();
                    }
                    ParamOp::OffLen(off, len) => {
                        let v = vars.get(name).unwrap_or_default();
                        let total = v.chars().count();
                        let start =
                            scalar_offset_from_expr(off, total, vars, aliases, funcs);
                        if let Some(length) =
                            scalar_length_from_expr(len, start, total, vars, aliases, funcs)
                        {
                            val = v.chars().skip(start).take(length).collect();
                        } else {
                            val = String::new();
                        }
                    }
                    ParamOp::RemSF(pat) => {
                        let v = vars.get(name).unwrap_or_default();
                        val = remove_prefix(&v, pat, false);
                    }
                    ParamOp::RemLF(pat) => {
                        let v = vars.get(name).unwrap_or_default();
                        val = remove_prefix(&v, pat, true);
                    }
                    ParamOp::RemSB(pat) => {
                        let v = vars.get(name).unwrap_or_default();
                        val = remove_suffix(&v, pat, false);
                    }
                    ParamOp::RemLB(pat) => {
                        let v = vars.get(name).unwrap_or_default();
                        val = remove_suffix(&v, pat, true);
                    }
                    ParamOp::Replace(pat, rep, all) => {
                        let pat = expand_param_word_quoted(pat, vars, aliases, funcs);
                        let rep = expand_param_word_quoted(rep, vars, aliases, funcs);
                        val = replace_pattern(&val, &pat, &rep, *all, false, false);
                    }
                    ParamOp::ReplacePrefix(pat, rep) => {
                        let pat = expand_param_word_quoted(pat, vars, aliases, funcs);
                        let rep = expand_param_word_quoted(rep, vars, aliases, funcs);
                        val = replace_pattern(&val, &pat, &rep, false, true, false);
                    }
                    ParamOp::ReplaceSuffix(pat, rep) => {
                        let pat = expand_param_word_quoted(pat, vars, aliases, funcs);
                        let rep = expand_param_word_quoted(rep, vars, aliases, funcs);
                        val = replace_pattern(&val, &pat, &rep, false, false, true);
                    }
                    ParamOp::UpperFirst => {
                        val = case_transform(&val, true, false);
                    }
                    ParamOp::UpperAll => {
                        val = case_transform(&val, true, true);
                    }
                    ParamOp::LowerFirst => {
                        val = case_transform(&val, false, false);
                    }
                    ParamOp::LowerAll => {
                        val = case_transform(&val, false, true);
                    }
                    ParamOp::UpperFirstPat(p) => {
                        val = case_transform_pattern(&val, true, false, p, vars, aliases, funcs);
                    }
                    ParamOp::UpperAllPat(p) => {
                        val = case_transform_pattern(&val, true, true, p, vars, aliases, funcs);
                    }
                    ParamOp::LowerFirstPat(p) => {
                        val = case_transform_pattern(&val, false, false, p, vars, aliases, funcs);
                    }
                    ParamOp::LowerAllPat(p) => {
                        val = case_transform_pattern(&val, false, true, p, vars, aliases, funcs);
                    }
                    ParamOp::Indirect => {
                        let via_nameref = nameref_target_name(clean_name, vars).is_some();
                        if let Some(target) =
                            resolve_indirect_name(clean_name, &val, !unset, vars)
                        {
                            val = if via_nameref {
                                target
                            } else {
                                indirect_value(&target, vars)
                            };
                        }
                    }
                    ParamOp::PrefixNames(_) => {
                        val = prefix_names(name, vars);
                    }
                    ParamOp::Indices => {
                        val = array_indices(name, vars).join(" ");
                    }
                    ParamOp::IndicesStar => {
                        val = array_indices(name, vars).join(&ifs_separator(vars));
                    }
                    ParamOp::Transform(kind) => {
                        val = transform_parameter(&val, *kind, name, vars);
                    }
                }
            }
            out.push_str(&val);
        }
        WordPart::ProcSubIn(cmd) => {
            out.push_str(&crate::sfsh::exec::spawn_procsub(
                cmd, true, vars, aliases, funcs,
            ));
        }
        WordPart::ProcSubOut(cmd) => {
            out.push_str(&crate::sfsh::exec::spawn_procsub(
                cmd, false, vars, aliases, funcs,
            ));
        }
        WordPart::Cmd(cmd) => match execute_script_capture(cmd, vars, aliases, funcs) {
            Ok(mut buf) => {
                while buf.ends_with('\n') {
                    buf.pop();
                }
                out.push_str(&buf);
            }
            Err(_) => {}
        },
        WordPart::Arith(expr) => {
            let expanded = expand_arith_command_subs(expr, vars, aliases, funcs);
            out.push_str(&eval_arith(&expanded, vars));
        }
        WordPart::DQuote(parts) => {
            for p in parts {
                expand_part_quoted(p, vars, out, aliases, funcs);
            }
        }
    }
}

fn parse_array_subscript(name: &str) -> Option<(&str, &str)> {
    let start = name.find('[')?;

    if !name.ends_with(']') {
        return None;
    }

    Some((&name[..start], &name[start + 1..name.len() - 1]))
}

fn array_index(index: &str, vars: &mut ShellVars, base: &str) -> usize {
    if index == "@" || index == "*" {
        return 0;
    }

    let parsed = index
        .parse::<i64>()
        .ok()
        .or_else(|| eval_arith(index, vars).parse::<i64>().ok())
        .unwrap_or(0);
    if parsed < 0 {
        let len = vars.get_array_len(base) as i64;
        return (len + parsed).max(0) as usize;
    }
    parsed as usize
}

fn remove_prefix(val: &str, pat: &str, longest: bool) -> String {
    let vc: Vec<char> = val.chars().collect();
    let pc: Vec<char> = pat.chars().collect();
    let mut best = 0;
    let mut found = false;
    for end in 1..=vc.len() {
        if match_glob_chars(&pc, &vc[..end]) {
            if !longest {
                return vc[end..].iter().collect();
            }
            best = end;
            found = true;
        }
    }
    if found {
        vc[best..].iter().collect()
    } else {
        val.to_string()
    }
}

fn remove_suffix(val: &str, pat: &str, longest: bool) -> String {
    let vc: Vec<char> = val.chars().collect();
    let pc: Vec<char> = pat.chars().collect();
    let mut best = None;

    for start in 0..=vc.len() {
        if match_glob_chars(&pc, &vc[start..]) {
            if longest {
                return vc[..start].iter().collect();
            }

            best = Some(start);
        }
    }

    match best {
        Some(start) => vc[..start].iter().collect(),
        None => val.to_string(),
    }
}

fn glob_match_prefix(pc: &[char], sc: &[char]) -> Option<usize> {
    for end in (0..=sc.len()).rev() {
        if match_glob_chars(pc, &sc[..end]) {
            return Some(end);
        }
    }

    None
}

/// Append a replacement string, expanding `&` to the matched text and keeping
/// an escaped ampersand (marked by `ESCAPED_AMP`) literal.
fn push_replacement(out: &mut String, rep: &str, matched: &[char]) {
    for c in rep.chars() {
        if c == ESCAPED_AMP {
            out.push('&');
        } else if c == '&' {
            out.extend(matched.iter().copied());
        } else {
            out.push(c);
        }
    }
}

fn replace_pattern(
    val: &str,
    pat: &str,
    rep: &str,
    all: bool,
    prefix_only: bool,
    suffix_only: bool,
) -> String {
    let pc: Vec<char> = pat.chars().collect();
    let sc: Vec<char> = val.chars().collect();

    if prefix_only {
        if let Some(len) = glob_match_prefix(&pc, &sc) {
            let mut out = String::new();
            push_replacement(&mut out, rep, &sc[..len]);
            out.extend(sc[len..].iter().copied());
            return out;
        }

        return val.to_string();
    }

    if suffix_only {
        for start in 0..=sc.len() {
            if match_glob_chars(&pc, &sc[start..]) {
                let mut out: String = sc[..start].iter().collect();
                push_replacement(&mut out, rep, &sc[start..]);
                return out;
            }
        }

        return val.to_string();
    }

    if !all {
        for pos in 0..=sc.len() {
            if let Some(len) = glob_match_prefix(&pc, &sc[pos..]) {
                if len > 0 || pat.is_empty() {
                    let mut out: String = sc[..pos].iter().collect();
                    push_replacement(&mut out, rep, &sc[pos..pos + len]);

                    if len == 0 {
                        if pos < sc.len() {
                            out.push(sc[pos]);
                            out.extend(sc[pos + 1..].iter().copied());
                        }
                    } else {
                        out.extend(sc[pos + len..].iter().copied());
                    }

                    return out;
                }
            }
        }

        return val.to_string();
    }

    let mut out = String::new();
    let mut pos = 0;

    while pos <= sc.len() {
        let mut matched = false;

        for start in pos..=sc.len() {
            if let Some(len) = glob_match_prefix(&pc, &sc[start..]) {
                if len > 0 || pat.is_empty() {
                    out.extend(sc[pos..start].iter().copied());
                    push_replacement(&mut out, rep, &sc[start..start + len]);

                    if len == 0 {
                        if start < sc.len() {
                            out.push(sc[start]);
                            pos = start + 1;
                        } else {
                            pos = start + 1;
                        }
                    } else {
                        pos = start + len;
                    }

                    matched = true;
                    break;
                }
            }
        }

        if !matched {
            out.extend(sc[pos..].iter().copied());
            break;
        }
    }

    out
}

fn case_transform(s: &str, upper: bool, all: bool) -> String {
    if all {
        if upper {
            s.to_uppercase()
        } else {
            s.to_lowercase()
        }
    } else {
        let mut chars = s.chars();

        match chars.next() {
            Some(c) => {
                let mut out: String = if upper {
                    c.to_uppercase().collect()
                } else {
                    c.to_lowercase().collect()
                };

                out.push_str(chars.as_str());
                out
            }
            None => String::new(),
        }
    }
}

#[derive(Clone, Debug)]
enum GlobAtom {
    Lit(char),
    Any,
    Star,
    Bracket { negate: bool, items: Vec<GlobBracketItem> },
    Ext(char, Vec<Vec<GlobAtom>>),
}

#[derive(Clone, Debug)]
enum GlobBracketItem {
    Char(char),
    Range(char, char),
    Class(String),
}

fn push_case_pattern_atoms(
    parts: &[WordPart],
    vars: &mut ShellVars,
    aliases: &HashMap<String, String>,
    funcs: &HashMap<String, Command>,
    quoted: bool,
    out: &mut Vec<GlobAtom>,
) {
    for p in parts {
        match p {
            WordPart::Lit(s) => {
                let chars: Vec<char> = s.chars().collect();
                let mut i = 0;
                while i < chars.len() {
                    let c = chars[i];
                    if quoted {
                        out.push(GlobAtom::Lit(c));
                        i += 1;
                        continue;
                    }
                    if c == '\\' {
                        i += 1;
                        if i < chars.len() {
                            out.push(GlobAtom::Lit(chars[i]));
                            i += 1;
                        } else {
                            out.push(GlobAtom::Lit('\\'));
                        }
                        continue;
                    }
                    if matches!(c, '@' | '!' | '?' | '*' | '+') && chars.get(i + 1) == Some(&'(') {
                        if let Some((alts, next)) = parse_case_ext_alts(&chars, i, vars, aliases, funcs) {
                            out.push(GlobAtom::Ext(c, alts));
                            i = next;
                            continue;
                        }
                    }
                    match c {
                        '*' => out.push(GlobAtom::Star),
                        '?' => out.push(GlobAtom::Any),
                        '[' => {
                            if let Some((atom, next)) = parse_case_bracket(&chars, i) {
                                out.push(atom);
                                i = next;
                            } else {
                                out.push(GlobAtom::Lit('['));
                                i += 1;
                            }
                        }
                        _ => out.push(GlobAtom::Lit(c)),
                    }
                    i += 1;
                }
            }
            WordPart::SQuote(s) => {
                for c in s.chars() {
                    out.push(GlobAtom::Lit(c));
                }
            }
            WordPart::DQuote(inner) => {
                push_case_pattern_atoms(inner, vars, aliases, funcs, true, out);
            }
            WordPart::Tilde(s) => {
                let mut t = String::from("~");
                t.push_str(s);
                for c in t.chars() {
                    out.push(if quoted { GlobAtom::Lit(c) } else { GlobAtom::Lit(c) });
                }
            }
            WordPart::Param(_, _)
            | WordPart::Cmd(_)
            | WordPart::Arith(_)
            | WordPart::ProcSubIn(_)
            | WordPart::ProcSubOut(_) => {
                let mut expanded = String::new();
                expand_part(p, vars, &mut expanded, aliases, funcs);
                for c in expanded.chars() {
                    if quoted {
                        out.push(GlobAtom::Lit(c));
                    } else {
                        match c {
                            '*' => out.push(GlobAtom::Star),
                            '?' => out.push(GlobAtom::Any),
                            '[' => out.push(GlobAtom::Lit('[')), // conservative; bracket parsing from expanded text is complex
                            _ => out.push(GlobAtom::Lit(c)),
                        }
                    }
                }
            }
        }
    }
}

fn parse_case_bracket(chars: &[char], start: usize) -> Option<(GlobAtom, usize)> {
    let mut end = start + 1;
    let negate = end < chars.len() && (chars[end] == '!' || chars[end] == '^');
    if negate {
        end += 1;
    }
    if end < chars.len() && chars[end] == ']' {
        end += 1;
    }
    while end < chars.len() && chars[end] != ']' {
        if chars[end] == '[' && chars.get(end + 1) == Some(&':') {
            end += 2;
            while end + 1 < chars.len() && !(chars[end] == ':' && chars[end + 1] == ']') {
                end += 1;
            }
            if end + 1 >= chars.len() {
                return None;
            }
            end += 2;
            continue;
        }
        end += 1;
    }
    if end >= chars.len() {
        return None;
    }
    let class = &chars[if negate { start + 2 } else { start + 1 }..end];
    let mut items = Vec::new();
    let mut i = 0;
    while i < class.len() {
        if class[i] == '['
            && class.get(i + 1) == Some(&':')
            && class.len() >= i + 5
        {
            if let Some(pos) = class[i + 2..].windows(2).position(|w| w == [':', ']']) {
                let name: String = class[i + 2..i + 2 + pos].iter().collect();
                items.push(GlobBracketItem::Class(name));
                i = i + 2 + pos + 2;
                continue;
            }
        }
        if i + 2 < class.len() && class[i + 1] == '-' {
            items.push(GlobBracketItem::Range(class[i], class[i + 2]));
            i += 3;
        } else {
            items.push(GlobBracketItem::Char(class[i]));
            i += 1;
        }
    }
    Some((GlobAtom::Bracket { negate, items }, end + 1))
}

fn parse_case_ext_alts(
    pc: &[char],
    start: usize,
    vars: &mut ShellVars,
    aliases: &HashMap<String, String>,
    funcs: &HashMap<String, Command>,
) -> Option<(Vec<Vec<GlobAtom>>, usize)> {
    if pc.get(start + 1) != Some(&'(') {
        return None;
    }
    let mut depth = 1usize;
    let mut current: Vec<char> = Vec::new();
    let mut alts = Vec::new();
    let mut i = start + 2;
    while i < pc.len() {
        match pc[i] {
            '(' => {
                depth += 1;
                current.push(pc[i]);
            }
            ')' => {
                depth -= 1;
                if depth == 0 {
                    let s: String = current.iter().collect();
                    alts.push(case_pattern_atoms_from_str(&s, vars, aliases, funcs));
                    return Some((alts, i + 1));
                }
                current.push(pc[i]);
            }
            '|' if depth == 1 => {
                let s: String = current.iter().collect();
                alts.push(case_pattern_atoms_from_str(&s, vars, aliases, funcs));
                current.clear();
            }
            c => current.push(c),
        }
        i += 1;
    }
    None
}

fn case_pattern_atoms_from_str(
    s: &str,
    vars: &mut ShellVars,
    aliases: &HashMap<String, String>,
    funcs: &HashMap<String, Command>,
) -> Vec<GlobAtom> {
    let parts = crate::sfsh::lexer::parse_param_word_parts(s);
    let mut out = Vec::new();
    push_case_pattern_atoms(&parts, vars, aliases, funcs, false, &mut out);
    out
}

fn case_pattern_atoms(
    parts: &[WordPart],
    vars: &mut ShellVars,
    aliases: &HashMap<String, String>,
    funcs: &HashMap<String, Command>,
) -> Vec<GlobAtom> {
    let mut out = Vec::new();
    push_case_pattern_atoms(parts, vars, aliases, funcs, false, &mut out);
    out
}

fn match_glob_atoms(pa: &[GlobAtom], sc: &[char]) -> bool {
    let mut pi = 0;
    let mut si = 0;
    while pi < pa.len() {
        match &pa[pi] {
            GlobAtom::Lit(c) => {
                if si >= sc.len() || sc[si] != *c {
                    return false;
                }
                pi += 1;
                si += 1;
            }
            GlobAtom::Any => {
                if si >= sc.len() {
                    return false;
                }
                pi += 1;
                si += 1;
            }
            GlobAtom::Star => {
                pi += 1;
                if pi == pa.len() {
                    return true;
                }
                for i in si..=sc.len() {
                    if match_glob_atoms(&pa[pi..], &sc[i..]) {
                        return true;
                    }
                }
                return false;
            }
            GlobAtom::Bracket { negate, items } => {
                if si >= sc.len() {
                    return false;
                }
                let matched = match_bracket_items(items, sc[si]);
                if *negate == matched {
                    return false;
                }
                pi += 1;
                si += 1;
            }
            GlobAtom::Ext(op, alts) => {
                let tail = &pa[pi + 1..];
                return match *op {
                    '@' => (si..=sc.len()).any(|end| {
                        ext_alt_matches_atoms(alts, &sc[si..end]) && match_glob_atoms(tail, &sc[end..])
                    }),
                    '?' => {
                        match_glob_atoms(tail, &sc[si..])
                            || (si + 1..=sc.len()).any(|end| {
                                ext_alt_matches_atoms(alts, &sc[si..end])
                                    && match_glob_atoms(tail, &sc[end..])
                            })
                    }
                    '*' => ext_star_matches_atoms(alts, sc, si, tail),
                    '+' => (si + 1..=sc.len()).any(|end| {
                        ext_alt_matches_atoms(alts, &sc[si..end])
                            && ext_star_matches_atoms(alts, sc, end, tail)
                    }),
                    '!' => (si..=sc.len()).any(|end| {
                        !ext_alt_matches_atoms(alts, &sc[si..end])
                            && match_glob_atoms(tail, &sc[end..])
                    }),
                    _ => false,
                };
            }
        }
    }
    si == sc.len()
}

fn match_bracket_items(items: &[GlobBracketItem], c: char) -> bool {
    for item in items {
        match item {
            GlobBracketItem::Char(x) => if *x == c { return true; },
            GlobBracketItem::Range(a, b) => if c >= *a && c <= *b { return true; },
            GlobBracketItem::Class(name) => {
                let ok = match name.as_str() {
                    "digit" => c.is_ascii_digit(),
                    "alpha" => c.is_ascii_alphabetic(),
                    "alnum" => c.is_ascii_alphanumeric(),
                    "lower" => c.is_ascii_lowercase(),
                    "upper" => c.is_ascii_uppercase(),
                    "space" => c.is_ascii_whitespace(),
                    "blank" => c == ' ' || c == '\t',
                    "punct" => c.is_ascii_punctuation(),
                    "print" => c.is_ascii_graphic() || c == ' ',
                    "graph" => c.is_ascii_graphic(),
                    "cntrl" => c.is_ascii_control(),
                    "xdigit" => c.is_ascii_hexdigit(),
                    "word" => c.is_ascii_alphanumeric() || c == '_',
                    _ => false,
                };
                if ok { return true; }
            }
        }
    }
    false
}

fn ext_alt_matches_atoms(alts: &[Vec<GlobAtom>], text: &[char]) -> bool {
    alts.iter().any(|alt| match_glob_atoms(alt, text))
}

fn ext_star_matches_atoms(alts: &[Vec<GlobAtom>], sc: &[char], si: usize, tail: &[GlobAtom]) -> bool {
    if match_glob_atoms(tail, &sc[si..]) {
        return true;
    }
    for end in (si + 1)..=sc.len() {
        if ext_alt_matches_atoms(alts, &sc[si..end]) && ext_star_matches_atoms(alts, sc, end, tail) {
            return true;
        }
    }
    false
}

/// `${var^^pattern}` / `${var,,pattern}`: bash matches the pattern against
/// each character on its own, then changes the case of the matching ones.
/// `${var^pattern}` / `${var,pattern}` change only the first match.
fn case_transform_pattern(
    s: &str,
    upper: bool,
    all: bool,
    parts: &[WordPart],
    vars: &mut ShellVars,
    aliases: &HashMap<String, String>,
    funcs: &HashMap<String, Command>,
) -> String {
    let pat = case_pattern_atoms(parts, vars, aliases, funcs);
    let mut out = String::new();
    let mut converted = false;

    for c in s.chars() {
        let matches = match_glob_atoms(&pat, &[c]);
        if matches && (all || !converted) {
            if upper {
                out.extend(c.to_uppercase());
            } else {
                out.extend(c.to_lowercase());
            }
            if !all {
                converted = true;
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Expand the pattern carried by a case-modifying parameter operation (empty
/// for the plain `${var^^}` / `${var,}` forms).
fn case_op_pattern(
    op: &ParamOp,
) -> &[WordPart] {
    match op {
        ParamOp::UpperFirstPat(p)
        | ParamOp::UpperAllPat(p)
        | ParamOp::LowerFirstPat(p)
        | ParamOp::LowerAllPat(p) => p,
        _ => &[],
    }
}

/// Apply a case-modifying parameter operation to one value.
fn case_op_transform(
    value: &str,
    op: &ParamOp,
    pat: &[WordPart],
    vars: &mut ShellVars,
    aliases: &HashMap<String, String>,
    funcs: &HashMap<String, Command>,
) -> String {
    match op {
        ParamOp::UpperFirst => case_transform(value, true, false),
        ParamOp::UpperAll => case_transform(value, true, true),
        ParamOp::LowerFirst => case_transform(value, false, false),
        ParamOp::LowerAll => case_transform(value, false, true),
        ParamOp::UpperFirstPat(_) => {
            case_transform_pattern(value, true, false, pat, vars, aliases, funcs)
        }
        ParamOp::UpperAllPat(_) => {
            case_transform_pattern(value, true, true, pat, vars, aliases, funcs)
        }
        ParamOp::LowerFirstPat(_) => {
            case_transform_pattern(value, false, false, pat, vars, aliases, funcs)
        }
        ParamOp::LowerAllPat(_) => {
            case_transform_pattern(value, false, true, pat, vars, aliases, funcs)
        }
        _ => value.to_string(),
    }
}

fn lookup_user_home(user: &str) -> Option<String> {
    let passwd = std::fs::read_to_string("/etc/passwd").ok()?;
    for line in passwd.lines() {
        let fields: Vec<&str> = line.split(':').collect();
        if fields.len() >= 6 && fields[0] == user {
            return Some(fields[5].to_string());
        }
    }
    None
}

fn parse_arith_number(s: &str, vars: &mut ShellVars) -> Result<i64, ()> {
    if let Some(hash_pos) = s.find('#') {
        let base_str = &s[..hash_pos];
        let num_str = &s[hash_pos + 1..];
        let base = base_str.parse::<u32>().map_err(|_| ())?;

        if base < 2 || base > 64 {
            vars.arith_base_error = Some(s.to_string());
            return Err(());
        }

        let mut val = 0i64;

        for ch in num_str.chars() {
            let digit = match ch {
                '0'..='9' => ch as u32 - '0' as u32,
                'a'..='z' => ch as u32 - 'a' as u32 + 10,
                'A'..='Z' => ch as u32 - 'A' as u32 + 10,
                '@' => 62,
                '_' => 63,
                _ => return Err(()),
            };

            if digit >= base {
                vars.arith_base_error = Some(s.to_string());
                return Err(());
            }

            val = val
                .checked_mul(base as i64)
                .and_then(|v| v.checked_add(digit as i64))
                .ok_or(())?;
        }

        return Ok(val);
    }

    if s.starts_with("0x") || s.starts_with("0X") {
        return i64::from_str_radix(&s[2..], 16).map_err(|_| ());
    }

    if s.starts_with("0b") || s.starts_with("0B") || s.starts_with("0o") || s.starts_with("0O") {
        // Bash only accepts base prefixes of the form `2#101`; `0b`/`0o` are
        // parsed as invalid octal constants.
        vars.arith_base_error = Some(s.to_string());
        return Err(());
    }

    if s.starts_with('0') && s.len() > 1 {
        return i64::from_str_radix(s, 8).map_err(|_| {
            vars.arith_base_error = Some(s.to_string());
        });
    }

    s.parse().map_err(|_| ())
}

#[derive(Debug, Clone, PartialEq)]
enum ArithToken {
    Num(i64),
    Ident(String),
    Assign,
    AddAssign,
    SubAssign,
    MulAssign,
    DivAssign,
    ModAssign,
    AndAssign,
    OrAssign,
    XorAssign,
    ShlAssign,
    ShrAssign,
    Inc,
    Dec,
    Question,
    Colon,
    Comma,
    Or,
    And,
    BitOr,
    BitXor,
    BitAnd,
    Eq,
    Ne,
    Lt,
    Gt,
    Le,
    Ge,
    Shl,
    Shr,
    Plus,
    Minus,
    Star,
    Power,
    Slash,
    Percent,
    Not,
    BitNot,
    LParen,
    RParen,
    LBracket,
    RBracket,
    Eof,
}

fn arith_token_source(token: &ArithToken) -> String {
    match token {
        ArithToken::Num(n) => n.to_string(),
        ArithToken::Ident(s) => s.clone(),
        _ => String::new(),
    }
}

fn tokenize_arith(s: &str, vars: &mut ShellVars) -> Result<Vec<ArithToken>, ()> {
    let mut tokens = Vec::new();
    let mut chars = s.chars().peekable();

    while let Some(&c) = chars.peek() {
        if c.is_whitespace() {
            chars.next();
            continue;
        }

        if c.is_ascii_digit() {
            let mut num_str = String::new();

            while let Some(&ch) = chars.peek() {
                if ch.is_alphanumeric() || ch == '#' {
                    num_str.push(ch);
                    chars.next();
                } else {
                    break;
                }
            }

            let val = parse_arith_number(&num_str, vars)?;
            tokens.push(ArithToken::Num(val));
            continue;
        }

        if c.is_alphabetic() || c == '_' || c == '$' {
            let mut name = String::new();

            if c == '$' {
                chars.next();

                if let Some(&'{') = chars.peek() {
                    chars.next();

                    while let Some(&ch) = chars.peek() {
                        if ch == '}' {
                            chars.next();
                            break;
                        }

                        name.push(ch);
                        chars.next();
                    }
                } else if let Some(&ch) = chars.peek() {
                    if "?$!#-@*".contains(ch) || ch.is_ascii_digit() {
                        name.push(ch);
                        chars.next();
                    } else {
                        while let Some(&ch) = chars.peek() {
                            if ch.is_alphanumeric() || ch == '_' {
                                name.push(ch);
                                chars.next();
                            } else {
                                break;
                            }
                        }
                    }
                }
            } else {
                name.push(c);
                chars.next();

                while let Some(&ch) = chars.peek() {
                    if ch.is_alphanumeric() || ch == '_' {
                        name.push(ch);
                        chars.next();
                    } else {
                        break;
                    }
                }
            }

            tokens.push(ArithToken::Ident(name));
            continue;
        }

        match c {
            '+' => {
                chars.next();
                if let Some(&'+') = chars.peek() {
                    chars.next();
                    tokens.push(ArithToken::Inc);
                } else if let Some(&'=') = chars.peek() {
                    chars.next();
                    tokens.push(ArithToken::AddAssign);
                } else {
                    tokens.push(ArithToken::Plus);
                }
            }
            '-' => {
                chars.next();
                if let Some(&'-') = chars.peek() {
                    chars.next();
                    tokens.push(ArithToken::Dec);
                } else if let Some(&'=') = chars.peek() {
                    chars.next();
                    tokens.push(ArithToken::SubAssign);
                } else {
                    tokens.push(ArithToken::Minus);
                }
            }
            '*' => {
                chars.next();
                if let Some(&'*') = chars.peek() {
                    chars.next();
                    tokens.push(ArithToken::Power);
                } else if let Some(&'=') = chars.peek() {
                    chars.next();
                    tokens.push(ArithToken::MulAssign);
                } else {
                    tokens.push(ArithToken::Star);
                }
            }
            '/' => {
                chars.next();
                if let Some(&'=') = chars.peek() {
                    chars.next();
                    tokens.push(ArithToken::DivAssign);
                } else {
                    tokens.push(ArithToken::Slash);
                }
            }
            '%' => {
                chars.next();
                if let Some(&'=') = chars.peek() {
                    chars.next();
                    tokens.push(ArithToken::ModAssign);
                } else {
                    tokens.push(ArithToken::Percent);
                }
            }
            '&' => {
                chars.next();
                if let Some(&'&') = chars.peek() {
                    chars.next();
                    tokens.push(ArithToken::And);
                } else if let Some(&'=') = chars.peek() {
                    chars.next();
                    tokens.push(ArithToken::AndAssign);
                } else {
                    tokens.push(ArithToken::BitAnd);
                }
            }
            '|' => {
                chars.next();
                if let Some(&'|') = chars.peek() {
                    chars.next();
                    tokens.push(ArithToken::Or);
                } else if let Some(&'=') = chars.peek() {
                    chars.next();
                    tokens.push(ArithToken::OrAssign);
                } else {
                    tokens.push(ArithToken::BitOr);
                }
            }
            '^' => {
                chars.next();
                if let Some(&'=') = chars.peek() {
                    chars.next();
                    tokens.push(ArithToken::XorAssign);
                } else {
                    tokens.push(ArithToken::BitXor);
                }
            }
            '<' => {
                chars.next();
                if let Some(&'<') = chars.peek() {
                    chars.next();
                    if let Some(&'=') = chars.peek() {
                        chars.next();
                        tokens.push(ArithToken::ShlAssign);
                    } else {
                        tokens.push(ArithToken::Shl);
                    }
                } else if let Some(&'=') = chars.peek() {
                    chars.next();
                    tokens.push(ArithToken::Le);
                } else {
                    tokens.push(ArithToken::Lt);
                }
            }
            '>' => {
                chars.next();
                if let Some(&'>') = chars.peek() {
                    chars.next();
                    if let Some(&'=') = chars.peek() {
                        chars.next();
                        tokens.push(ArithToken::ShrAssign);
                    } else {
                        tokens.push(ArithToken::Shr);
                    }
                } else if let Some(&'=') = chars.peek() {
                    chars.next();
                    tokens.push(ArithToken::Ge);
                } else {
                    tokens.push(ArithToken::Gt);
                }
            }
            '=' => {
                chars.next();
                if let Some(&'=') = chars.peek() {
                    chars.next();
                    tokens.push(ArithToken::Eq);
                } else {
                    tokens.push(ArithToken::Assign);
                }
            }
            '!' => {
                chars.next();
                if let Some(&'=') = chars.peek() {
                    chars.next();
                    tokens.push(ArithToken::Ne);
                } else {
                    tokens.push(ArithToken::Not);
                }
            }
            '~' => {
                chars.next();
                tokens.push(ArithToken::BitNot);
            }
            '?' => {
                chars.next();
                tokens.push(ArithToken::Question);
            }
            ':' => {
                chars.next();
                tokens.push(ArithToken::Colon);
            }
            ',' => {
                chars.next();
                tokens.push(ArithToken::Comma);
            }
            '(' => {
                chars.next();
                tokens.push(ArithToken::LParen);
            }
            ')' => {
                chars.next();
                tokens.push(ArithToken::RParen);
            }
            '[' => {
                chars.next();
                tokens.push(ArithToken::LBracket);
            }
            ']' => {
                chars.next();
                tokens.push(ArithToken::RBracket);
            }
            _ => return Err(()),
        }
    }

    tokens.push(ArithToken::Eof);
    Ok(tokens)
}

/// Bash re-parses the stored value of an arithmetic variable as another
/// arithmetic expression.  This bounds chains such as `v=v` or `a=b; b=a`.
const MAX_ARITH_VAR_DEPTH: usize = 32;

struct ArithParser<'a> {
    tokens: Vec<ArithToken>,
    pos: usize,
    vars: &'a mut ShellVars,
    depth: usize,
}

impl<'a> ArithParser<'a> {
    fn new(tokens: Vec<ArithToken>, vars: &'a mut ShellVars, depth: usize) -> Self {
        Self {
            tokens,
            pos: 0,
            vars,
            depth,
        }
    }

    fn peek(&self) -> &ArithToken {
        self.tokens.get(self.pos).unwrap_or(&ArithToken::Eof)
    }

    fn next(&mut self) -> ArithToken {
        let t = self
            .tokens
            .get(self.pos)
            .cloned()
            .unwrap_or(ArithToken::Eof);
        self.pos += 1;
        t
    }

    fn get_var(&mut self, name: &str) -> i64 {
        // Bare name: check nounset if completely unset (not in vars/exported/arrays/specials).
        let base = name.split('[').next().unwrap_or(name);
        let exists = self.vars.get(base).is_some()
            || self.vars.get_array(base).is_some()
            || self.vars.get_assoc(base).is_some()
            || self.vars.special_array_values(base).is_some()
            || matches!(
                base,
                "?" | "$" | "!" | "#" | "-" | "0" | "@" | "*"
                    | "RANDOM" | "LINENO" | "SECONDS" | "BASH_SUBSHELL"
                    | "BASH_VERSINFO" | "BASH_VERSION" | "BASH"
                    | "EUID" | "UID" | "PPID" | "OPTIND" | "IFS"
            );
        if !exists && self.vars.opts.get(&'u').copied().unwrap_or(false) {
            if !self.vars.nounset_error {
                eprintln!("sfsh: {}: unbound variable", base);
            }
            self.vars.nounset_error = true;
            return 0;
        }
        match self.vars.get(name) {
            Some(value) => {
                // Bash evaluates a variable's value as an arithmetic expression:
                // leading-zero octal, 0x/base#n literals, embedded operators and
                // nested variable references all need another parser pass.  An
                // empty value is treated as zero by `eval_arith_depth`.
                let evaluated = eval_arith_depth(&value, self.vars, self.depth + 1);
                evaluated.trim().parse::<i64>().unwrap_or(0)
            }
            None => 0,
        }
    }

    fn set_var(&mut self, name: &str, val: i64) {
        self.vars.set(name, &val.to_string(), false);
    }

    fn parse(&mut self) -> Result<i64, ()> {
        let (val, _) = self.parse_comma()?;
        Ok(val)
    }

    fn parse_comma(&mut self) -> Result<(i64, Option<String>), ()> {
        let mut result = self.parse_assign()?;

        while *self.peek() == ArithToken::Comma {
            self.next();
            result = self.parse_assign()?;
        }

        Ok(result)
    }

    fn parse_assign(&mut self) -> Result<(i64, Option<String>), ()> {
        let (left, var_name) = self.parse_ternary()?;

        if let Some(name) = var_name.clone() {
            let op = self.peek().clone();

            match op {
                ArithToken::Assign => {
                    self.next();
                    let (right, _) = self.parse_assign()?;
                    self.set_var(&name, right);
                    return Ok((right, None));
                }
                ArithToken::AddAssign => {
                    self.next();
                    let (right, _) = self.parse_assign()?;
                    let val = left.checked_add(right).ok_or(())?;
                    self.set_var(&name, val);
                    return Ok((val, None));
                }
                ArithToken::SubAssign => {
                    self.next();
                    let (right, _) = self.parse_assign()?;
                    let val = left.checked_sub(right).ok_or(())?;
                    self.set_var(&name, val);
                    return Ok((val, None));
                }
                ArithToken::MulAssign => {
                    self.next();
                    let (right, _) = self.parse_assign()?;
                    let val = left.checked_mul(right).ok_or(())?;
                    self.set_var(&name, val);
                    return Ok((val, None));
                }
                ArithToken::DivAssign => {
                    self.next();
                    let (right, _) = self.parse_assign()?;
                    if right == 0 {
                        return Err(());
                    }
                    let val = left / right;
                    self.set_var(&name, val);
                    return Ok((val, None));
                }
                ArithToken::ModAssign => {
                    self.next();
                    let (right, _) = self.parse_assign()?;
                    if right == 0 {
                        return Err(());
                    }
                    let val = left % right;
                    self.set_var(&name, val);
                    return Ok((val, None));
                }
                ArithToken::AndAssign => {
                    self.next();
                    let (right, _) = self.parse_assign()?;
                    let val = left & right;
                    self.set_var(&name, val);
                    return Ok((val, None));
                }
                ArithToken::OrAssign => {
                    self.next();
                    let (right, _) = self.parse_assign()?;
                    let val = left | right;
                    self.set_var(&name, val);
                    return Ok((val, None));
                }
                ArithToken::XorAssign => {
                    self.next();
                    let (right, _) = self.parse_assign()?;
                    let val = left ^ right;
                    self.set_var(&name, val);
                    return Ok((val, None));
                }
                ArithToken::ShlAssign => {
                    self.next();
                    let (right, _) = self.parse_assign()?;
                    let val = left << right;
                    self.set_var(&name, val);
                    return Ok((val, None));
                }
                ArithToken::ShrAssign => {
                    self.next();
                    let (right, _) = self.parse_assign()?;
                    let val = left >> right;
                    self.set_var(&name, val);
                    return Ok((val, None));
                }
                _ => {}
            }
        }

        Ok((left, var_name))
    }

    fn parse_ternary(&mut self) -> Result<(i64, Option<String>), ()> {
        let (cond, var_name) = self.parse_logical_or()?;

        if *self.peek() == ArithToken::Question {
            self.next();
            let (then_val, _) = self.parse_assign()?;

            if *self.peek() != ArithToken::Colon {
                return Err(());
            }
            self.next();

            let (else_val, _) = self.parse_assign()?;

            let val = if cond != 0 { then_val } else { else_val };
            Ok((val, None))
        } else {
            Ok((cond, var_name))
        }
    }

    fn parse_logical_or(&mut self) -> Result<(i64, Option<String>), ()> {
        let mut left = self.parse_logical_and()?;

        while *self.peek() == ArithToken::Or {
            self.next();
            let right = self.parse_logical_and()?;
            let val = if left.0 != 0 || right.0 != 0 { 1 } else { 0 };
            left = (val, None);
        }

        Ok(left)
    }

    fn parse_logical_and(&mut self) -> Result<(i64, Option<String>), ()> {
        let mut left = self.parse_bit_or()?;

        while *self.peek() == ArithToken::And {
            self.next();
            let right = self.parse_bit_or()?;
            let val = if left.0 != 0 && right.0 != 0 { 1 } else { 0 };
            left = (val, None);
        }

        Ok(left)
    }

    fn parse_bit_or(&mut self) -> Result<(i64, Option<String>), ()> {
        let mut left = self.parse_bit_xor()?;

        while *self.peek() == ArithToken::BitOr {
            self.next();
            let right = self.parse_bit_xor()?;
            let val = left.0 | right.0;
            left = (val, None);
        }

        Ok(left)
    }

    fn parse_bit_xor(&mut self) -> Result<(i64, Option<String>), ()> {
        let mut left = self.parse_bit_and()?;

        while *self.peek() == ArithToken::BitXor {
            self.next();
            let right = self.parse_bit_and()?;
            let val = left.0 ^ right.0;
            left = (val, None);
        }

        Ok(left)
    }

    fn parse_bit_and(&mut self) -> Result<(i64, Option<String>), ()> {
        let mut left = self.parse_equality()?;

        while *self.peek() == ArithToken::BitAnd {
            self.next();
            let right = self.parse_equality()?;
            let val = left.0 & right.0;
            left = (val, None);
        }

        Ok(left)
    }

    fn parse_equality(&mut self) -> Result<(i64, Option<String>), ()> {
        let mut left = self.parse_relational()?;

        loop {
            match self.peek() {
                ArithToken::Eq => {
                    self.next();
                    let right = self.parse_relational()?;
                    let val = if left.0 == right.0 { 1 } else { 0 };
                    left = (val, None);
                }
                ArithToken::Ne => {
                    self.next();
                    let right = self.parse_relational()?;
                    let val = if left.0 != right.0 { 1 } else { 0 };
                    left = (val, None);
                }
                _ => break,
            }
        }

        Ok(left)
    }

    fn parse_relational(&mut self) -> Result<(i64, Option<String>), ()> {
        let mut left = self.parse_shift()?;

        loop {
            match self.peek() {
                ArithToken::Lt => {
                    self.next();
                    let right = self.parse_shift()?;
                    let val = if left.0 < right.0 { 1 } else { 0 };
                    left = (val, None);
                }
                ArithToken::Gt => {
                    self.next();
                    let right = self.parse_shift()?;
                    let val = if left.0 > right.0 { 1 } else { 0 };
                    left = (val, None);
                }
                ArithToken::Le => {
                    self.next();
                    let right = self.parse_shift()?;
                    let val = if left.0 <= right.0 { 1 } else { 0 };
                    left = (val, None);
                }
                ArithToken::Ge => {
                    self.next();
                    let right = self.parse_shift()?;
                    let val = if left.0 >= right.0 { 1 } else { 0 };
                    left = (val, None);
                }
                _ => break,
            }
        }

        Ok(left)
    }

    fn parse_shift(&mut self) -> Result<(i64, Option<String>), ()> {
        let mut left = self.parse_additive()?;

        loop {
            match self.peek() {
                ArithToken::Shl => {
                    self.next();
                    let right = self.parse_additive()?;
                    let val = left.0 << right.0;
                    left = (val, None);
                }
                ArithToken::Shr => {
                    self.next();
                    let right = self.parse_additive()?;
                    let val = left.0 >> right.0;
                    left = (val, None);
                }
                _ => break,
            }
        }

        Ok(left)
    }

    fn parse_additive(&mut self) -> Result<(i64, Option<String>), ()> {
        let mut left = self.parse_multiplicative()?;

        loop {
            match self.peek() {
                ArithToken::Plus => {
                    self.next();
                    let right = self.parse_multiplicative()?;
                    let val = left.0.wrapping_add(right.0);
                    left = (val, None);
                }
                ArithToken::Minus => {
                    self.next();
                    let right = self.parse_multiplicative()?;
                    let val = left.0.wrapping_sub(right.0);
                    left = (val, None);
                }
                _ => break,
            }
        }

        Ok(left)
    }

    /// `**` binds tighter than `*`, `/`, `%` and is right-associative.
    fn parse_power(&mut self) -> Result<(i64, Option<String>), ()> {
        let base = self.parse_unary()?;
        if matches!(self.peek(), ArithToken::Power) {
            self.next();
            let (exp, _) = self.parse_power()?;
            if exp < 0 {
                self.vars.arith_exponent_error = Some(exp.unsigned_abs().to_string());
                return Err(());
            }
            let val = base.0.wrapping_pow(exp as u32);
            Ok((val, None))
        } else {
            Ok(base)
        }
    }

    fn parse_multiplicative(&mut self) -> Result<(i64, Option<String>), ()> {
        let mut left = self.parse_power()?;

        loop {
            match self.peek() {
                ArithToken::Star => {
                    self.next();
                    let right = self.parse_power()?;
                    let val = left.0.wrapping_mul(right.0);
                    left = (val, None);
                }
                ArithToken::Slash => {
                    self.next();
                    let token = arith_token_source(self.peek());
                    let right = self.parse_power()?;
                    if right.0 == 0 {
                        self.vars.arith_div_zero =
                            Some(if token.is_empty() { right.0.to_string() } else { token });
                        return Err(());
                    }
                    let val = left.0 / right.0;
                    left = (val, None);
                }
                ArithToken::Percent => {
                    self.next();
                    let token = arith_token_source(self.peek());
                    let right = self.parse_power()?;
                    if right.0 == 0 {
                        self.vars.arith_div_zero =
                            Some(if token.is_empty() { right.0.to_string() } else { token });
                        return Err(());
                    }
                    let val = left.0 % right.0;
                    left = (val, None);
                }
                _ => break,
            }
        }

        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<(i64, Option<String>), ()> {
        match self.peek() {
            ArithToken::Plus => {
                self.next();
                let (val, _) = self.parse_unary()?;
                Ok((val, None))
            }
            ArithToken::Minus => {
                self.next();
                let (val, _) = self.parse_unary()?;
                Ok((val.wrapping_neg(), None))
            }
            ArithToken::Not => {
                self.next();
                let (val, _) = self.parse_unary()?;
                Ok((if val == 0 { 1 } else { 0 }, None))
            }
            ArithToken::BitNot => {
                self.next();
                let (val, _) = self.parse_unary()?;
                Ok((!val, None))
            }
            ArithToken::Inc => {
                self.next();
                let (val, var) = self.parse_unary()?;
                if let Some(name) = var {
                    let new_val = val + 1;
                    self.set_var(&name, new_val);
                    Ok((new_val, None))
                } else {
                    Err(())
                }
            }
            ArithToken::Dec => {
                self.next();
                let (val, var) = self.parse_unary()?;
                if let Some(name) = var {
                    let new_val = val - 1;
                    self.set_var(&name, new_val);
                    Ok((new_val, None))
                } else {
                    Err(())
                }
            }
            _ => self.parse_postfix(),
        }
    }

    fn parse_postfix(&mut self) -> Result<(i64, Option<String>), ()> {
        let (val, var) = self.parse_primary()?;

        match self.peek() {
            ArithToken::Inc => {
                if let Some(name) = var {
                    self.next();
                    let new_val = val + 1;
                    self.set_var(&name, new_val);
                    Ok((val, None))
                } else {
                    Err(())
                }
            }
            ArithToken::Dec => {
                if let Some(name) = var {
                    self.next();
                    let new_val = val - 1;
                    self.set_var(&name, new_val);
                    Ok((val, None))
                } else {
                    Err(())
                }
            }
            _ => Ok((val, var)),
        }
    }

    fn parse_primary(&mut self) -> Result<(i64, Option<String>), ()> {
        match self.next() {
            ArithToken::Num(n) => Ok((n, None)),
            ArithToken::Ident(name) => {
                if *self.peek() == ArithToken::LBracket {
                    self.next();
                    let (idx, _) = self.parse_comma()?;
                    if *self.peek() != ArithToken::RBracket {
                        return Err(());
                    }
                    self.next();
                    let lvalue = format!("{}[{}]", name, idx);
                    let val = self.get_var(&lvalue);
                    Ok((val, Some(lvalue)))
                } else {
                    let val = self.get_var(&name);
                    Ok((val, Some(name)))
                }
            }
            ArithToken::LParen => {
                let (val, _) = self.parse_comma()?;
                if *self.peek() != ArithToken::RParen {
                    return Err(());
                }
                self.next();
                Ok((val, None))
            }
            _ => Err(()),
        }
    }
}

/// `name+=value` is parsed as a plain append followed by attribute
/// application. For an integer variable bash evaluates the whole thing as
/// `old + value` rather than evaluating the decimal concatenation.
fn integer_append_value(expr: &str, vars: &mut ShellVars) -> Option<String> {
    let rhs = vars.pending_assignment_rhs.take()?;
    let names: Vec<String> = vars
        .vars
        .keys()
        .chain(vars.exported.keys())
        .chain(vars.exported_unset.iter())
        .cloned()
        .collect();
    for name in names {
        if !vars.has_attr(&name, 'i') {
            continue;
        }
        let old = vars.get(&name).unwrap_or_default();
        if format!("{}{}", old, rhs) == expr {
            let combined = format!("({}) + ({})", old, rhs);
            return Some(eval_arith(&combined, vars));
        }
    }
    None
}

pub fn eval_arith(expr: &str, vars: &mut ShellVars) -> String {
    eval_arith_depth(expr, vars, 0)
}

fn eval_arith_depth(expr: &str, vars: &mut ShellVars, depth: usize) -> String {
    if depth > MAX_ARITH_VAR_DEPTH {
        return arith_syntax_error(expr, vars);
    }
    if let Some(value) = integer_append_value(expr, vars) {
        return value;
    }
    if expr.trim().is_empty() {
        return "0".to_string();
    }

    let tokens = match tokenize_arith(expr, vars) {
        Ok(tokens) => tokens,
        Err(_) => return arith_syntax_error(expr, vars),
    };
    let had_error = vars.arith_error;
    let result = {
        let mut parser = ArithParser::new(tokens, vars, depth);
        parser.parse()
    };
    // A nested variable reference may have failed to evaluate; preserve its
    // error instead of turning it into a valid-looking zero result.
    if vars.arith_error != had_error {
        return String::new();
    }
    match result {
        Ok(val) => val.to_string(),
        Err(_) => arith_syntax_error(expr, vars),
    }
}

fn arith_syntax_error(expr: &str, vars: &mut ShellVars) -> String {
    // Array element references are not yet parsed by the arithmetic evaluator;
    // keep the legacy non-fatal behaviour for those expressions.
    if expr.contains('[') {
        return String::new();
    }
    if !vars.arith_error {
        let line = vars.get("LINENO").unwrap_or_else(|| "1".to_string());
        if let Some(token) = vars.arith_div_zero.take() {
            eprintln!(
                "sfsh: line {}: {}: division by 0 (error token is \"{}\")",
                line, expr, token
            );
        } else if let Some(token) = vars.arith_exponent_error.take() {
            eprintln!(
                "sfsh: line {}: {}: exponent less than 0 (error token is \"{}\")",
                line, expr, token
            );
        } else if let Some(token) = vars.arith_base_error.take() {
            eprintln!(
                "sfsh: line {}: {}: value too great for base (error token is \"{}\")",
                line, expr, token
            );
        } else {
            eprintln!("sfsh: {}: arithmetic syntax error", expr);
        }
        vars.arith_error = true;
    }
    String::new()
}

pub fn read_cmd_substitution(
    cmd: &str,
    vars: &mut ShellVars,
    aliases: &HashMap<String, String>,
    funcs: &HashMap<String, Command>,
) -> Option<String> {
    let trimmed = cmd.trim_start();
    if !trimmed.starts_with('<') {
        return None;
    }
    let mut chars = trimmed.chars();
    chars.next();
    match chars.next() {
        Some(c) if c.is_whitespace() => {}
        Some('(') => return None,
        Some(_) => {}
        None => return None,
    }
    let rest = trimmed[1..].trim();
    if rest.is_empty() {
        return None;
    }
    let word = crate::sfsh::lexer::parse_word(rest);
    let path = expand_assignment(&word, vars, aliases, funcs);
    let path = path.trim().to_string();
    std::fs::read_to_string(&path).ok()
}
