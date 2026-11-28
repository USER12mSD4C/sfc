use std::env;

const VERSION: &str = "expr (sfc coreutils) 0.1.0";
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

// Minimal anchored regex for GNU expr (BRE-ish subset): literals, ., *, \( \), [...], ^, $
#[derive(Clone)]
enum Atom { Any, Literal(char), Class { chars: Vec<char>, negated: bool } }
fn parse_atom(re: &[char], ri: usize) -> Option<(Atom, usize)> {
    if ri >= re.len() { return None; }
    let c = re[ri];
    if c == '.' { Some((Atom::Any, ri + 1)) }
    else if c == '[' {
        let mut j = ri + 1;
        let negated = if j < re.len() && re[j] == '^' { j += 1; true } else { false };
        let mut chars = Vec::new();
        if j < re.len() && re[j] == ']' { chars.push(']'); j += 1; }
        while j < re.len() && re[j] != ']' {
            if j + 2 < re.len() && re[j + 1] == '-' && re[j + 2] != ']' {
                let start = re[j] as u32; let end = re[j + 2] as u32;
                let (lo, hi) = if start <= end { (start, end) } else { (end, start) };
                for v in lo..=hi { if let Some(ch) = char::from_u32(v) { chars.push(ch); } }
                j += 3;
            } else { chars.push(re[j]); j += 1; }
        }
        if j < re.len() && re[j] == ']' { j += 1; }
        Some((Atom::Class { chars, negated }, j))
    } else if c == '\\' && ri + 1 < re.len() {
        Some((Atom::Literal(re[ri + 1]), ri + 2))
    } else { Some((Atom::Literal(c), ri + 1)) }
}
fn atom_matches(atom: &Atom, c: char) -> bool {
    match atom {
        Atom::Any => true,
        Atom::Literal(l) => c == *l,
        Atom::Class { chars, negated } => { let found = chars.contains(&c); if *negated { !found } else { found } }
    }
}
fn match_here(s: &[char], si: usize, re: &[char], ri: usize, cap_start: &mut Option<usize>, cap_end: &mut Option<usize>, group_stack: &mut Vec<usize>) -> Option<usize> {
    let mut si = si; let mut ri = ri;
    loop {
        if ri + 1 < re.len() && re[ri] == '\\' && re[ri + 1] == '(' {
            let sp = group_stack.len(); group_stack.push(si);
            let ss=*cap_start; let se=*cap_end;
            let res = match_here(s, si, re, ri+2, cap_start, cap_end, group_stack);
            if let Some(end_si) = res { return Some(end_si); }
            group_stack.truncate(sp); *cap_start=ss; *cap_end=se; return None;
        }
        if ri + 1 < re.len() && re[ri] == '\\' && re[ri + 1] == ')' {
            if let Some(start) = group_stack.pop() {
                let ss=*cap_start; let se=*cap_end;
                if cap_start.is_none() { *cap_start = Some(start); *cap_end = Some(si); }
                let res = match_here(s, si, re, ri+2, cap_start, cap_end, group_stack);
                if res.is_some() { return res; }
                *cap_start=ss; *cap_end=se; group_stack.push(start); return None;
            }
        }
        if ri >= re.len() { return Some(si); }
        if re[ri] == '$' && ri + 1 == re.len() { return if si == s.len() { Some(si) } else { None }; }
        if ri + 1 < re.len() && re[ri] == '\\' && (re[ri + 1] == '(' || re[ri + 1] == ')') { return None; }
        let (atom, next_ri) = match parse_atom(re, ri) { Some(x)=>x, None=>return Some(si) };
        if next_ri < re.len() && re[next_ri] == '*' {
            let after_star = next_ri + 1;
            let mut k = si;
            while k < s.len() && atom_matches(&atom, s[k]) { k += 1; }
            loop {
                let ss=*cap_start; let se=*cap_end; let gs=group_stack.clone();
                if let Some(res) = match_here(s, k, re, after_star, cap_start, cap_end, group_stack) { return Some(res); }
                *cap_start=ss; *cap_end=se; *group_stack=gs;
                if k == si { break; }
                k -= 1;
            }
            return None;
        }
        if si < s.len() && atom_matches(&atom, s[si]) { si += 1; ri = next_ri; continue; } else { return None; }
    }
}
fn regex_match_anchored(s: &str, re: &str) -> (usize, Option<String>) {
    let s_chars: Vec<char> = s.chars().collect();
    let re_chars: Vec<char> = re.chars().collect();
    let mut ri = 0;
    if ri < re_chars.len() && re_chars[ri] == '^' { ri += 1; }
    let mut cap_start=None; let mut cap_end=None; let mut group_stack=Vec::new();
    match match_here(&s_chars, 0, &re_chars, ri, &mut cap_start, &mut cap_end, &mut group_stack) {
        Some(si) => {
            let cap = if let (Some(a),Some(b))=(cap_start,cap_end) { Some(s_chars[a..b].iter().collect()) } else { None };
            (si, cap)
        }
        None => (0, None),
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
