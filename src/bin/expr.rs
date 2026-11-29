use std::env;

const VERSION: &str = "expr (sfc coreutils) 1.6.0";
const HELP: &str = "Usage: expr EXPRESSION\n  or:  expr OPTION\n\n      --help     display this help and exit\n      --version  output version information and exit";

#[derive(Clone, Debug)]
enum Val { Str(String), Num(i64) }

impl Val {
    fn as_num(&self) -> Option<i64> {
        match self { Val::Num(n) => Some(*n), Val::Str(s) => s.parse::<i64>().ok() }
    }
    fn as_str(&self) -> String {
        match self { Val::Num(n) => n.to_string(), Val::Str(s) => s.clone() }
    }
    fn is_null(&self) -> bool {
        match self {
            Val::Num(n) => *n == 0,
            Val::Str(s) => s.is_empty() || s == "0",
        }
    }
}

fn err(msg: &str) -> ! { eprintln!("expr: {}", msg); std::process::exit(2); }
fn err3(msg: &str) -> ! { eprintln!("expr: {}", msg); std::process::exit(3); }

struct P { t: Vec<String>, i: usize }
impl P {
    fn peek(&self) -> Option<&str> { self.t.get(self.i).map(|s| s.as_str()) }
    fn next(&mut self) -> Option<String> { let v = self.t.get(self.i).cloned(); if v.is_some() { self.i += 1; } v }
    fn at(&self, s: &str) -> bool { self.peek() == Some(s) }
    fn eat(&mut self, s: &str) -> bool { if self.at(s) { self.i += 1; true } else { false } }
}

fn parse_or(p: &mut P) -> Val {
    let mut left = parse_and(p);
    while p.eat("|") {
        let right = parse_and(p);
        left = if !left.is_null() { left } else { right };
    }
    left
}
fn parse_and(p: &mut P) -> Val {
    let mut left = parse_cmp(p);
    while p.eat("&") {
        let right = parse_cmp(p);
        left = if !left.is_null() && !right.is_null() { left } else { Val::Num(0) };
    }
    left
}
fn parse_cmp(p: &mut P) -> Val {
    let left = parse_add(p);
    if let Some(op) = p.peek().map(|s| s.to_string()) {
        let is_cmp = matches!(op.as_str(), "="|"=="|"!="|"<"|"<="|">"|">=");
        if is_cmp {
            p.next();
            let right = parse_add(p);
            let ln = left.as_num(); let rn = right.as_num();
            let res = if let (Some(a), Some(b)) = (ln, rn) {
                match op.as_str() { "="|"=="=>a==b, "!="=>a!=b, "<"=>a<b, "<="=>a<=b, ">"=>a>b, ">="=>a>=b, _=>false }
            } else {
                let a = left.as_str(); let b = right.as_str();
                match op.as_str() { "="|"=="=>a==b, "!="=>a!=b, "<"=>a<b, "<="=>a<=b, ">"=>a>b, ">="=>a>=b, _=>false }
            };
            return Val::Num(if res {1} else {0});
        }
    }
    left
}
fn parse_add(p: &mut P) -> Val {
    let mut left = parse_mul(p);
    loop {
        if p.eat("+") {
            let right = parse_mul(p);
            let a = left.as_num().unwrap_or_else(|| err("non-integer argument"));
            let b = right.as_num().unwrap_or_else(|| err("non-integer argument"));
            left = Val::Num(a.wrapping_add(b));
        } else if p.eat("-") {
            let right = parse_mul(p);
            let a = left.as_num().unwrap_or_else(|| err("non-integer argument"));
            let b = right.as_num().unwrap_or_else(|| err("non-integer argument"));
            left = Val::Num(a.wrapping_sub(b));
        } else { break; }
    }
    left
}
fn parse_mul(p: &mut P) -> Val {
    let mut left = parse_colon(p);
    loop {
        if p.eat("*") {
            let right = parse_colon(p);
            let a = left.as_num().unwrap_or_else(|| err("non-integer argument"));
            let b = right.as_num().unwrap_or_else(|| err("non-integer argument"));
            left = Val::Num(a.wrapping_mul(b));
        } else if p.eat("/") {
            let right = parse_colon(p);
            let a = left.as_num().unwrap_or_else(|| err("non-integer argument"));
            let b = right.as_num().unwrap_or_else(|| err("non-integer argument"));
            if b == 0 { err3("division by zero"); }
            left = Val::Num(a / b);
        } else if p.eat("%") {
            let right = parse_colon(p);
            let a = left.as_num().unwrap_or_else(|| err("non-integer argument"));
            let b = right.as_num().unwrap_or_else(|| err("non-integer argument"));
            if b == 0 { err3("division by zero"); }
            left = Val::Num(a % b);
        } else { break; }
    }
    left
}
fn parse_colon(p: &mut P) -> Val {
    let left = parse_primary(p);
    if p.eat(":") {
        let right = parse_primary(p);
        let s = left.as_str();
        let re = right.as_str();
        let (len, cap) = regex_match_anchored(&s, &re);
        if let Some(c) = cap { return Val::Str(c); }
        return Val::Num(len as i64);
    }
    left
}
fn parse_primary(p: &mut P) -> Val {
    let Some(tok) = p.next() else { err("syntax error"); };
    match tok.as_str() {
        "(" => {
            let v = parse_or(p);
            if !p.eat(")") { err("syntax error: expected ')'"); }
            v
        }
        "+" => {
            let v = p.next().unwrap_or_else(|| err("syntax error"));
            Val::Str(v)
        }
        "length" => { let v = parse_primary(p); Val::Num(v.as_str().chars().count() as i64) }
        "index" => { let s = parse_primary(p).as_str(); let chars = parse_primary(p).as_str(); Val::Num(index_chars(&s, &chars) as i64) }
        "substr" => {
            let s = parse_primary(p).as_str();
            let pos = parse_primary(p).as_num().unwrap_or_else(|| err("non-integer argument"));
            let len = parse_primary(p).as_num().unwrap_or_else(|| err("non-integer argument"));
            Val::Str(substr_chars(&s, pos, len))
        }
        "match" => {
            let s = parse_primary(p).as_str();
            let re = parse_primary(p).as_str();
            let (len, cap) = regex_match_anchored(&s, &re);
            if let Some(c) = cap { Val::Str(c) } else { Val::Num(len as i64) }
        }
        _ => {
            if let Ok(n) = tok.parse::<i64>() { Val::Num(n) } else { Val::Str(tok) }
        }
    }
}

fn substr_chars(s: &str, pos: i64, len: i64) -> String {
    if pos <= 0 || len <= 0 { return String::new(); }
    let start = (pos - 1) as usize;
    let take = len as usize;
    s.chars().skip(start).take(take).collect()
}
fn index_chars(s: &str, chars: &str) -> usize {
    let set: Vec<char> = chars.chars().collect();
    for (i, c) in s.chars().enumerate() { if set.contains(&c) { return i + 1; } }
    0
}

// Anchored BRE matcher supporting literals, ., [], ^, $, \( \), \|, \+, *, and backrefs.
#[derive(Clone)]
enum ReNode {
    Lit(char),
    Any,
    Class { chars: Vec<char>, neg: bool },
    Repeat { node: Box<ReNode>, min: usize },
    Group { index: usize, branches: Vec<Vec<ReNode>> },
    Backref(usize),
    End,
}

type Caps = Vec<Option<(usize, usize)>>;

fn apply_quantifier(re: &[char], pos: &mut usize, node: ReNode, branch: &mut Vec<ReNode>) {
    let (min, advance) = if *pos < re.len() && re[*pos] == '*' {
        (0, 1)
    } else if *pos + 1 < re.len() && re[*pos] == '\\' && re[*pos + 1] == '+' {
        (1, 2)
    } else {
        branch.push(node);
        return;
    };
    *pos += advance;
    branch.push(ReNode::Repeat { node: Box::new(node), min });
}

fn parse_class(re: &[char], pos: &mut usize) -> ReNode {
    *pos += 1;
    let mut neg = false;
    if *pos < re.len() && re[*pos] == '^' { neg = true; *pos += 1; }
    let mut chars = Vec::new();
    if *pos < re.len() && re[*pos] == ']' { chars.push(']'); *pos += 1; }
    while *pos < re.len() && re[*pos] != ']' {
        if *pos + 2 < re.len() && re[*pos + 1] == '-' && re[*pos + 2] != ']' {
            let lo = (re[*pos] as u32).min(re[*pos + 2] as u32);
            let hi = (re[*pos] as u32).max(re[*pos + 2] as u32);
            for v in lo..=hi { if let Some(c) = char::from_u32(v) { chars.push(c); } }
            *pos += 3;
        } else {
            chars.push(re[*pos]);
            *pos += 1;
        }
    }
    if *pos < re.len() { *pos += 1; }
    ReNode::Class { chars, neg }
}

fn parse_branches(re: &[char], pos: &mut usize, groups: &mut usize, in_group: bool) -> Vec<Vec<ReNode>> {
    let mut branches: Vec<Vec<ReNode>> = vec![Vec::new()];
    while *pos < re.len() {
        if re[*pos] == '\\' && *pos + 1 < re.len() {
            let next = re[*pos + 1];
            match next {
                ')' if in_group => { *pos += 2; break; }
                '|' => { *pos += 2; branches.push(Vec::new()); }
                '(' => {
                    *pos += 2;
                    let index = *groups + 1;
                    *groups += 1;
                    let inner = parse_branches(re, pos, groups, true);
                    let node = ReNode::Group { index, branches: inner };
                    apply_quantifier(re, pos, node, branches.last_mut().unwrap());
                }
                '1'..='9' => {
                    let n = next as usize - '0' as usize;
                    *pos += 2;
                    let node = ReNode::Backref(n);
                    apply_quantifier(re, pos, node, branches.last_mut().unwrap());
                }
                _ => {
                    *pos += 2;
                    let node = ReNode::Lit(next);
                    apply_quantifier(re, pos, node, branches.last_mut().unwrap());
                }
            }
            continue;
        }
        let c = re[*pos];
        match c {
            '$' if *pos + 1 == re.len() => {
                branches.last_mut().unwrap().push(ReNode::End);
                *pos += 1;
            }
            '.' => {
                *pos += 1;
                apply_quantifier(re, pos, ReNode::Any, branches.last_mut().unwrap());
            }
            '[' => {
                let node = parse_class(re, pos);
                apply_quantifier(re, pos, node, branches.last_mut().unwrap());
            }
            _ => {
                *pos += 1;
                apply_quantifier(re, pos, ReNode::Lit(c), branches.last_mut().unwrap());
            }
        }
    }
    branches
}

// All end positions (with their capture state) reachable by matching `nodes` from `pos`.
fn all_ends(nodes: &[ReNode], s: &[char], pos: usize, caps: &Caps) -> Vec<(usize, Caps)> {
    if nodes.is_empty() { return vec![(pos, caps.clone())]; }
    let head = &nodes[0];
    let rest = &nodes[1..];
    let mut out = Vec::new();
    let single = |c: char, out: &mut Vec<(usize, Caps)>| {
        if pos < s.len() && s[pos] == c {
            out.extend(all_ends(rest, s, pos + 1, caps));
        }
    };
    match head {
        ReNode::Lit(c) => single(*c, &mut out),
        ReNode::Any => {
            if pos < s.len() { out.extend(all_ends(rest, s, pos + 1, caps)); }
        }
        ReNode::Class { chars, neg } => {
            if pos < s.len() && (chars.contains(&s[pos]) != *neg) {
                out.extend(all_ends(rest, s, pos + 1, caps));
            }
        }
        ReNode::End => {
            if pos == s.len() { out.extend(all_ends(rest, s, pos, caps)); }
        }
        ReNode::Backref(n) => {
            if let Some(Some((a, b))) = caps.get(*n) {
                let len = b - a;
                if pos + len <= s.len() && s[pos..pos + len] == s[*a..*b] {
                    out.extend(all_ends(rest, s, pos + len, caps));
                }
            }
        }
        ReNode::Group { index, branches } => {
            for branch in branches {
                for (end, mut updated) in all_ends(branch, s, pos, caps) {
                    updated[*index] = Some((pos, end));
                    out.extend(all_ends(rest, s, end, &updated));
                }
            }
        }
        ReNode::Repeat { node, min } => {
            let mut current: Vec<(usize, Caps)> = vec![(pos, caps.clone())];
            let mut levels: Vec<Vec<(usize, Caps)>> = vec![current.clone()];
            for _ in 0..=s.len() {
                let mut next = Vec::new();
                for (p, c) in &current {
                    for (end, updated) in all_ends(std::slice::from_ref(node), s, *p, c) {
                        if end > *p { next.push((end, updated)); }
                    }
                }
                if next.is_empty() { break; }
                current = next;
                levels.push(current.clone());
            }
            // GNU/POSIX regex matching is greedy: among matches that reach
            // the same overall end, the earliest quantifier consumes as much
            // as possible. Visit repeat counts from longest to shortest so
            // captures follow that rule.
            for (count, level) in levels.iter().enumerate().rev() {
                if count >= *min {
                    for (p, c) in level { out.extend(all_ends(rest, s, *p, c)); }
                }
            }
        }
    }
    out
}

fn regex_match_anchored(s: &str, re: &str) -> (usize, Option<String>) {
    let s_chars: Vec<char> = s.chars().collect();
    let re_chars: Vec<char> = re.chars().collect();
    let mut pos = 0usize;
    let anchored = re_chars.first() == Some(&'^');
    if anchored { pos = 1; }
    let mut groups = 0usize;
    let branches = parse_branches(&re_chars, &mut pos, &mut groups, false);
    let caps = vec![None; groups + 1];
    let starts: Vec<usize> = if anchored { vec![0] } else { (0..=s_chars.len()).collect() };
    for start in starts {
        let mut best: Option<(usize, Caps)> = None;
        for branch in &branches {
            for (end, final_caps) in all_ends(branch, &s_chars, start, &caps) {
                if best.as_ref().map(|(e, _)| end > *e).unwrap_or(true) {
                    best = Some((end, final_caps));
                }
            }
        }
        if let Some((end, final_caps)) = best {
            let cap = final_caps.get(1).and_then(|x| *x)
                .map(|(a, b)| s_chars[a..b].iter().collect());
            return (end, cap);
        }
    }
    // When the regex contains a parenthesized subexpression, GNU expr prints
    // an empty string (not a numeric zero) when there is no match.
    if groups > 0 {
        (0, Some(String::new()))
    } else {
        (0, None)
    }
}

fn main() {
    let mut args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() { eprintln!("expr: missing operand"); std::process::exit(2); }
    if args.len() == 1 && args[0] == "--help" { println!("{}", HELP); return; }
    if args.len() == 1 && args[0] == "--version" { println!("{}", VERSION); return; }
    if args[0] == "--" { args.remove(0); if args.is_empty() { eprintln!("expr: missing operand"); std::process::exit(2); } }

    let mut p = P { t: args, i: 0 };
    let v = parse_or(&mut p);
    if p.i < p.t.len() { err("syntax error"); }
    match &v {
        Val::Num(n) => { println!("{}", n); std::process::exit(if *n == 0 { 1 } else { 0 }); }
        Val::Str(s) => { println!("{}", s); let is_zero = s.parse::<i64>().map(|n| n==0).unwrap_or(false); std::process::exit(if s.is_empty() || is_zero { 1 } else { 0 }); }
    }
}
