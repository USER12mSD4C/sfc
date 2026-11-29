use std::cmp::Ordering;
use std::env;
use std::fmt;
use std::io::{self, Write};
use std::os::unix::ffi::OsStrExt;
use std::process;

const VERSION: &str = "expr (sfc coreutils) 1.6.0";
const HELP: &str = "Usage: expr EXPRESSION\n  or:  expr OPTION\n\n      --help     display this help and exit\n      --version  output version information and exit";

fn err(msg: &str) -> ! {
    eprintln!("expr: {}", msg);
    process::exit(2);
}

fn tokstr(t: &[u8]) -> String {
    String::from_utf8_lossy(t).into_owned()
}

// A small arbitrary-precision signed decimal integer. Magnitude digits are
// stored least-significant first and are canonical (no leading zero digits;
// zero has an empty magnitude).
#[derive(Clone, Debug, Eq, PartialEq)]
struct BigInt {
    neg: bool,
    d: Vec<u8>,
}

impl BigInt {
    fn zero() -> Self {
        Self { neg: false, d: Vec::new() }
    }

    fn one() -> Self {
        Self { neg: false, d: vec![1] }
    }

    // GNU expr recognizes integers as an optional '-' followed by digits.
    // A leading '+' and strings such as "00" stay strings at parse time.
    fn parse_bytes(s: &[u8]) -> Option<Self> {
        if s.is_empty() {
            return None;
        }
        let (neg, start) = if s[0] == b'-' { (true, 1) } else { (false, 0) };
        if start == s.len() || !s[start..].iter().all(u8::is_ascii_digit) {
            return None;
        }
        let mut d: Vec<u8> = s[start..].iter().rev().map(|b| b - b'0').collect();
        while d.len() > 1 && d.last() == Some(&0) {
            d.pop();
        }
        if d.iter().all(|x| *x == 0) {
            return Some(Self::zero());
        }
        Some(Self { neg, d })
    }

    fn from_usize(n: usize) -> Self {
        if n == 0 {
            return Self::zero();
        }
        let mut d = Vec::new();
        let mut v = n;
        loop {
            d.push((v % 10) as u8);
            v /= 10;
            if v == 0 {
                break;
            }
        }
        Self { neg: false, d }
    }

    fn is_zero(&self) -> bool {
        self.d.is_empty()
    }

    fn to_usize(&self) -> usize {
        let mut n: usize = 0;
        for &digit in self.d.iter().rev() {
            n = n.saturating_mul(10).saturating_add(digit as usize);
        }
        n
    }

    fn negated(&self) -> Self {
        if self.is_zero() {
            Self::zero()
        } else {
            Self { neg: !self.neg, d: self.d.clone() }
        }
    }

    fn add(&self, other: &Self) -> Self {
        if self.neg == other.neg {
            Self { neg: self.neg, d: add_mag(&self.d, &other.d) }
        } else {
            match cmp_mag(&self.d, &other.d) {
                Ordering::Greater => Self { neg: self.neg, d: sub_mag(&self.d, &other.d) },
                Ordering::Less => Self { neg: other.neg, d: sub_mag(&other.d, &self.d) },
                Ordering::Equal => Self::zero(),
            }
        }
    }

    fn sub(&self, other: &Self) -> Self {
        self.add(&other.negated())
    }

    fn mul(&self, other: &Self) -> Self {
        if self.is_zero() || other.is_zero() {
            return Self::zero();
        }
        Self { neg: self.neg ^ other.neg, d: mul_mag(&self.d, &other.d) }
    }

    fn div_rem(&self, other: &Self) -> (Self, Self) {
        if other.is_zero() {
            err("division by zero");
        }
        if self.is_zero() {
            return (Self::zero(), Self::zero());
        }
        let (q, r) = div_rem_mag(&self.d, &other.d);
        (
            Self { neg: self.neg ^ other.neg && !q.is_empty(), d: q },
            Self { neg: self.neg && !r.is_empty(), d: r },
        )
    }
}

impl fmt::Display for BigInt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.neg {
            write!(f, "-")?;
        }
        if self.d.is_empty() {
            return write!(f, "0");
        }
        for digit in self.d.iter().rev() {
            write!(f, "{}", digit)?;
        }
        Ok(())
    }
}

impl Ord for BigInt {
    fn cmp(&self, other: &Self) -> Ordering {
        if self.neg != other.neg {
            return if self.neg { Ordering::Less } else { Ordering::Greater };
        }
        let c = cmp_mag(&self.d, &other.d);
        if self.neg { c.reverse() } else { c }
    }
}

impl PartialOrd for BigInt {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

fn cmp_mag(a: &[u8], b: &[u8]) -> Ordering {
    match a.len().cmp(&b.len()) {
        Ordering::Equal => {}
        other => return other,
    }
    for i in (0..a.len()).rev() {
        if a[i] != b[i] {
            return a[i].cmp(&b[i]);
        }
    }
    Ordering::Equal
}

fn trim_mag(mut v: Vec<u8>) -> Vec<u8> {
    while v.len() > 1 && v.last() == Some(&0) {
        v.pop();
    }
    if v.iter().all(|x| *x == 0) {
        v.clear();
    }
    v
}

fn add_mag(a: &[u8], b: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(a.len().max(b.len()) + 1);
    let mut carry = 0u16;
    for i in 0..a.len().max(b.len()) {
        let sum = a.get(i).copied().unwrap_or(0) as u16
            + b.get(i).copied().unwrap_or(0) as u16
            + carry;
        out.push((sum % 10) as u8);
        carry = sum / 10;
    }
    if carry > 0 {
        out.push(carry as u8);
    }
    trim_mag(out)
}

fn sub_mag(a: &[u8], b: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(a.len());
    let mut borrow = 0i16;
    for (i, &av) in a.iter().enumerate() {
        let av = av as i16;
        let bv = b.get(i).copied().unwrap_or(0) as i16;
        let mut v = av - bv - borrow;
        if v < 0 {
            v += 10;
            borrow = 1;
        } else {
            borrow = 0;
        }
        out.push(v as u8);
    }
    trim_mag(out)
}

fn mul_small(a: &[u8], m: u8) -> Vec<u8> {
    let mut out = Vec::with_capacity(a.len() + 1);
    let mut carry = 0u16;
    for &digit in a {
        let v = digit as u16 * m as u16 + carry;
        out.push((v % 10) as u8);
        carry = v / 10;
    }
    while carry > 0 {
        out.push((carry % 10) as u8);
        carry /= 10;
    }
    trim_mag(out)
}

fn mul_mag(a: &[u8], b: &[u8]) -> Vec<u8> {
    if a.is_empty() || b.is_empty() {
        return Vec::new();
    }
    let mut out = vec![0u8; a.len() + b.len() + 1];
    for (i, &da) in a.iter().enumerate() {
        let mut carry = 0u32;
        for (j, &db) in b.iter().enumerate() {
            let v = out[i + j] as u32 + da as u32 * db as u32 + carry;
            out[i + j] = (v % 10) as u8;
            carry = v / 10;
        }
        let mut k = i + b.len();
        while carry > 0 {
            let v = out[k] as u32 + carry;
            out[k] = (v % 10) as u8;
            carry = v / 10;
            k += 1;
        }
    }
    trim_mag(out)
}

fn div_rem_mag(a: &[u8], b: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let mut q = Vec::with_capacity(a.len());
    let mut rem: Vec<u8> = Vec::new();
    for idx in (0..a.len()).rev() {
        let mut carry = a[idx] as u32;
        for x in rem.iter_mut() {
            let v = *x as u32 * 10 + carry;
            *x = (v % 10) as u8;
            carry = v / 10;
        }
        while carry > 0 {
            rem.push((carry % 10) as u8);
            carry /= 10;
        }
        let mut qdigit = 0u8;
        for candidate in (1..=9u8).rev() {
            let product = mul_small(b, candidate);
            if cmp_mag(&product, &rem) != Ordering::Greater {
                qdigit = candidate;
                rem = sub_mag(&rem, &product);
                break;
            }
        }
        q.push(qdigit);
    }
    q.reverse();
    (trim_mag(q), trim_mag(rem))
}

#[derive(Clone, Debug)]
enum Val {
    Str(Vec<u8>),
    Num(BigInt),
}

impl Val {
    fn as_num(&self) -> Option<BigInt> {
        match self {
            Val::Num(n) => Some(n.clone()),
            Val::Str(s) => BigInt::parse_bytes(s),
        }
    }

    fn as_bytes(&self) -> Vec<u8> {
        match self {
            Val::Num(n) => n.to_string().into_bytes(),
            Val::Str(s) => s.clone(),
        }
    }

    fn is_null(&self) -> bool {
        match self {
            Val::Num(n) => n.is_zero(),
            Val::Str(s) => s.is_empty() || BigInt::parse_bytes(s).is_some_and(|n| n.is_zero()),
        }
    }
}

// The expression is parsed into a tree so `|` and `&` can parse their right
// operand without evaluating it when the left operand decides the result.
enum Expr {
    Lit(Val),
    Or(Box<Expr>, Box<Expr>),
    And(Box<Expr>, Box<Expr>),
    Cmp(Vec<u8>, Box<Expr>, Box<Expr>),
    Add(Box<Expr>, Box<Expr>),
    Sub(Box<Expr>, Box<Expr>),
    Mul(Box<Expr>, Box<Expr>),
    Div(Box<Expr>, Box<Expr>),
    Rem(Box<Expr>, Box<Expr>),
    Colon(Box<Expr>, Box<Expr>),
    Length(Box<Expr>),
    Index(Box<Expr>, Box<Expr>),
    Substr(Box<Expr>, Box<Expr>, Box<Expr>),
    Match(Box<Expr>, Box<Expr>),
}

struct P {
    t: Vec<Vec<u8>>,
    i: usize,
}

impl P {
    fn peek(&self) -> Option<&[u8]> {
        self.t.get(self.i).map(|s| s.as_slice())
    }

    fn next(&mut self) -> Option<Vec<u8>> {
        let v = self.t.get(self.i).cloned();
        if v.is_some() {
            self.i += 1;
        }
        v
    }

    fn at(&self, s: &[u8]) -> bool {
        self.peek() == Some(s)
    }

    fn eat(&mut self, s: &[u8]) -> bool {
        if self.at(s) {
            self.i += 1;
            true
        } else {
            false
        }
    }

    fn prev(&self) -> Option<&[u8]> {
        if self.i == 0 { None } else { self.t.get(self.i - 1).map(|s| s.as_slice()) }
    }

    fn missing_operand(&self) -> ! {
        match self.prev() {
            Some(t) => err(&format!("syntax error: missing argument after '{}'", tokstr(t))),
            None => err("syntax error"),
        }
    }
}

fn is_cmp(op: &[u8]) -> bool {
    matches!(op, b"=" | b"==" | b"!=" | b"<" | b"<=" | b">" | b">=")
}

fn parse_or(p: &mut P) -> Expr {
    let mut left = parse_and(p);
    while p.eat(b"|") {
        let right = parse_and(p);
        left = Expr::Or(Box::new(left), Box::new(right));
    }
    left
}

fn parse_and(p: &mut P) -> Expr {
    let mut left = parse_cmp(p);
    while p.eat(b"&") {
        let right = parse_cmp(p);
        left = Expr::And(Box::new(left), Box::new(right));
    }
    left
}

fn parse_cmp(p: &mut P) -> Expr {
    let mut left = parse_add(p);
    while let Some(op) = p.peek() {
        if !is_cmp(op) {
            break;
        }
        let op = op.to_vec();
        p.next();
        let right = parse_add(p);
        left = Expr::Cmp(op, Box::new(left), Box::new(right));
    }
    left
}

fn parse_add(p: &mut P) -> Expr {
    let mut left = parse_mul(p);
    loop {
        if p.eat(b"+") {
            let right = parse_mul(p);
            left = Expr::Add(Box::new(left), Box::new(right));
        } else if p.eat(b"-") {
            let right = parse_mul(p);
            left = Expr::Sub(Box::new(left), Box::new(right));
        } else {
            break;
        }
    }
    left
}

fn parse_mul(p: &mut P) -> Expr {
    let mut left = parse_colon(p);
    loop {
        if p.eat(b"*") {
            let right = parse_colon(p);
            left = Expr::Mul(Box::new(left), Box::new(right));
        } else if p.eat(b"/") {
            let right = parse_colon(p);
            left = Expr::Div(Box::new(left), Box::new(right));
        } else if p.eat(b"%") {
            let right = parse_colon(p);
            left = Expr::Rem(Box::new(left), Box::new(right));
        } else {
            break;
        }
    }
    left
}

fn parse_colon(p: &mut P) -> Expr {
    let left = parse_primary(p);
    if p.eat(b":") {
        let right = parse_primary(p);
        Expr::Colon(Box::new(left), Box::new(right))
    } else {
        left
    }
}

fn parse_primary(p: &mut P) -> Expr {
    let tok = match p.next() {
        Some(t) => t,
        None => p.missing_operand(),
    };
    match tok.as_slice() {
        b"(" => {
            let v = parse_or(p);
            if !p.eat(b")") {
                match p.prev() {
                    Some(t) => err(&format!("syntax error: expecting ')' after '{}'", tokstr(t))),
                    None => err("syntax error: missing argument after '('"),
                }
            }
            v
        }
        b")" => err("syntax error: unexpected ')'"),
        b"+" => {
            let v = p.next().unwrap_or_else(|| p.missing_operand());
            Expr::Lit(Val::Str(v))
        }
        b"length" => Expr::Length(Box::new(parse_primary(p))),
        b"index" => {
            let s = parse_primary(p);
            let chars = parse_primary(p);
            Expr::Index(Box::new(s), Box::new(chars))
        }
        b"substr" => {
            let s = parse_primary(p);
            let pos = parse_primary(p);
            let len = parse_primary(p);
            Expr::Substr(Box::new(s), Box::new(pos), Box::new(len))
        }
        b"match" => {
            let s = parse_primary(p);
            let re = parse_primary(p);
            Expr::Match(Box::new(s), Box::new(re))
        }
        _ => Expr::Lit(Val::Str(tok)),
    }
}

fn eval(e: &Expr) -> Val {
    match e {
        Expr::Lit(v) => v.clone(),
        Expr::Or(a, b) => {
            let left = eval(a);
            if !left.is_null() { left } else { eval(b) }
        }
        Expr::And(a, b) => {
            let left = eval(a);
            if left.is_null() || eval(b).is_null() {
                Val::Num(BigInt::zero())
            } else {
                left
            }
        }
        Expr::Cmp(op, a, b) => {
            let left = eval(a);
            let right = eval(b);
            let result = if let (Some(ln), Some(rn)) = (left.as_num(), right.as_num()) {
                compare_with_op(op, ln.cmp(&rn))
            } else {
                compare_with_op(op, left.as_bytes().cmp(&right.as_bytes()))
            };
            Val::Num(if result { BigInt::one() } else { BigInt::zero() })
        }
        Expr::Add(a, b) => {
            let x = eval(a).as_num().unwrap_or_else(|| err("non-integer argument"));
            let y = eval(b).as_num().unwrap_or_else(|| err("non-integer argument"));
            Val::Num(x.add(&y))
        }
        Expr::Sub(a, b) => {
            let x = eval(a).as_num().unwrap_or_else(|| err("non-integer argument"));
            let y = eval(b).as_num().unwrap_or_else(|| err("non-integer argument"));
            Val::Num(x.sub(&y))
        }
        Expr::Mul(a, b) => {
            let x = eval(a).as_num().unwrap_or_else(|| err("non-integer argument"));
            let y = eval(b).as_num().unwrap_or_else(|| err("non-integer argument"));
            Val::Num(x.mul(&y))
        }
        Expr::Div(a, b) => {
            let x = eval(a).as_num().unwrap_or_else(|| err("non-integer argument"));
            let y = eval(b).as_num().unwrap_or_else(|| err("non-integer argument"));
            Val::Num(x.div_rem(&y).0)
        }
        Expr::Rem(a, b) => {
            let x = eval(a).as_num().unwrap_or_else(|| err("non-integer argument"));
            let y = eval(b).as_num().unwrap_or_else(|| err("non-integer argument"));
            Val::Num(x.div_rem(&y).1)
        }
        Expr::Colon(a, b) => {
            let s = eval(a).as_bytes();
            let re = eval(b).as_bytes();
            let (len, cap) = regex_match_anchored(&s, &re);
            match cap {
                Some(c) => Val::Str(c),
                None => Val::Num(BigInt::from_usize(len)),
            }
        }
        Expr::Match(a, b) => {
            let s = eval(a).as_bytes();
            let re = eval(b).as_bytes();
            let (len, cap) = regex_match_anchored(&s, &re);
            match cap {
                Some(c) => Val::Str(c),
                None => Val::Num(BigInt::from_usize(len)),
            }
        }
        Expr::Length(a) => Val::Num(BigInt::from_usize(eval(a).as_bytes().len())),
        Expr::Index(a, b) => {
            let s = eval(a).as_bytes();
            let set = eval(b).as_bytes();
            let found = s.iter().position(|c| set.contains(c)).map(|i| i + 1).unwrap_or(0);
            Val::Num(BigInt::from_usize(found))
        }
        Expr::Substr(a, pos, len) => {
            let s = eval(a).as_bytes();
            let start_num = eval(pos).as_num().unwrap_or_else(|| err("non-integer argument"));
            let len_num = eval(len).as_num().unwrap_or_else(|| err("non-integer argument"));
            let value = if start_num.neg || len_num.neg || start_num.is_zero() || len_num.is_zero() {
                Vec::new()
            } else {
                let start = start_num.to_usize() - 1;
                if start >= s.len() {
                    Vec::new()
                } else {
                    let n = len_num.to_usize().min(s.len() - start);
                    s[start..start + n].to_vec()
                }
            };
            Val::Str(value)
        }
    }
}

fn compare_with_op(op: &[u8], ord: Ordering) -> bool {
    match op {
        b"=" | b"==" => ord == Ordering::Equal,
        b"!=" => ord != Ordering::Equal,
        b"<" => ord == Ordering::Less,
        b"<=" => ord != Ordering::Greater,
        b">" => ord == Ordering::Greater,
        b">=" => ord != Ordering::Less,
        _ => false,
    }
}

// Anchored BRE matcher over bytes (the C/POSIX locale used by the probe).
#[derive(Clone)]
enum ReNode {
    Lit(u8),
    Any,
    Class { bytes: Vec<u8>, neg: bool },
    Repeat { node: Box<ReNode>, min: usize, max: Option<usize> },
    Group { index: usize, branches: Vec<Vec<ReNode>> },
    Backref(usize),
    End,
}

type Caps = Vec<Option<(usize, usize)>>;

fn validate_regex(re: &[u8]) -> Result<(), &'static str> {
    let mut i = 0usize;
    let mut depth = 0i32;
    while i < re.len() {
        match re[i] {
            b'\\' => {
                if i + 1 >= re.len() {
                    return Err("Trailing backslash");
                }
                match re[i + 1] {
                    b'(' => depth += 1,
                    b')' => {
                        depth -= 1;
                        if depth < 0 {
                            return Err("Unmatched ) or \\)");
                        }
                    }
                    _ => {}
                }
                i += 2;
            }
            b'[' => {
                let mut j = i + 1;
                if j < re.len() && re[j] == b'^' {
                    j += 1;
                }
                if j < re.len() && re[j] == b']' {
                    j += 1;
                }
                let mut closed = false;
                while j < re.len() {
                    if re[j] == b']' {
                        closed = true;
                        break;
                    }
                    j += 1;
                }
                if !closed {
                    return Err("Invalid regular expression");
                }
                i = j + 1;
            }
            _ => i += 1,
        }
    }
    if depth > 0 {
        return Err("Unmatched ( or \\(");
    }
    Ok(())
}

fn at_interval_end(re: &[u8], i: usize) -> bool {
    i + 1 < re.len() && re[i] == b'\\' && re[i + 1] == b'}'
}

// Parse \{m\}, \{m,\} or \{m,n\} starting at the opening backslash.
fn parse_interval(re: &[u8], start: usize) -> Option<(usize, Option<usize>, usize)> {
    let mut i = start + 2;
    let min_start = i;
    while i < re.len() && re[i].is_ascii_digit() {
        i += 1;
    }
    if i == min_start {
        return None;
    }
    let min: usize = std::str::from_utf8(&re[min_start..i]).ok()?.parse().ok()?;
    let max = if at_interval_end(re, i) {
        Some(min)
    } else if i < re.len() && re[i] == b',' {
        i += 1;
        if at_interval_end(re, i) {
            None
        } else {
            let max_start = i;
            while i < re.len() && re[i].is_ascii_digit() {
                i += 1;
            }
            if i == max_start {
                return None;
            }
            let n: usize = std::str::from_utf8(&re[max_start..i]).ok()?.parse().ok()?;
            Some(n)
        }
    } else {
        return None;
    };
    if !at_interval_end(re, i) {
        return None;
    }
    if max.is_some_and(|m| m < min) {
        return None;
    }
    Some((min, max, i + 2 - start))
}

fn apply_quantifier(re: &[u8], pos: &mut usize, node: ReNode, branch: &mut Vec<ReNode>) {
    let (min, max, advance) = if *pos < re.len() && re[*pos] == b'*' {
        (0, None, 1)
    } else if *pos + 1 < re.len() && re[*pos] == b'\\' && re[*pos + 1] == b'+' {
        (1, None, 2)
    } else if *pos + 1 < re.len() && re[*pos] == b'\\' && re[*pos + 1] == b'?' {
        (0, Some(1), 2)
    } else if *pos + 1 < re.len() && re[*pos] == b'\\' && re[*pos + 1] == b'{' {
        match parse_interval(re, *pos) {
            Some(v) => v,
            None => err("Invalid regular expression"),
        }
    } else {
        branch.push(node);
        return;
    };
    *pos += advance;
    branch.push(ReNode::Repeat { node: Box::new(node), min, max });
}

fn parse_class(re: &[u8], pos: &mut usize) -> ReNode {
    *pos += 1;
    let mut neg = false;
    if *pos < re.len() && re[*pos] == b'^' {
        neg = true;
        *pos += 1;
    }
    let mut bytes = Vec::new();
    if *pos < re.len() && re[*pos] == b']' {
        bytes.push(b']');
        *pos += 1;
    }
    while *pos < re.len() && re[*pos] != b']' {
        if *pos + 2 < re.len() && re[*pos + 1] == b'-' && re[*pos + 2] != b']' {
            let lo = re[*pos].min(re[*pos + 2]);
            let hi = re[*pos].max(re[*pos + 2]);
            for v in lo..=hi {
                bytes.push(v);
            }
            *pos += 3;
        } else {
            bytes.push(re[*pos]);
            *pos += 1;
        }
    }
    if *pos < re.len() {
        *pos += 1;
    }
    ReNode::Class { bytes, neg }
}

fn parse_branches(re: &[u8], pos: &mut usize, groups: &mut usize, in_group: bool) -> Vec<Vec<ReNode>> {
    let mut branches: Vec<Vec<ReNode>> = vec![Vec::new()];
    while *pos < re.len() {
        if re[*pos] == b'\\' && *pos + 1 < re.len() {
            let next = re[*pos + 1];
            match next {
                b')' if in_group => {
                    *pos += 2;
                    break;
                }
                b'|' => {
                    *pos += 2;
                    branches.push(Vec::new());
                }
                b'(' => {
                    *pos += 2;
                    let index = *groups + 1;
                    *groups += 1;
                    let inner = parse_branches(re, pos, groups, true);
                    let node = ReNode::Group { index, branches: inner };
                    apply_quantifier(re, pos, node, branches.last_mut().unwrap());
                }
                b'1'..=b'9' => {
                    let n = (next - b'0') as usize;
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
            b'$' if *pos + 1 == re.len() => {
                branches.last_mut().unwrap().push(ReNode::End);
                *pos += 1;
            }
            b'^' if branches.last().is_some_and(|b| b.is_empty()) => {
                *pos += 1;
            }
            b'.' => {
                *pos += 1;
                apply_quantifier(re, pos, ReNode::Any, branches.last_mut().unwrap());
            }
            b'[' => {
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

fn all_ends(nodes: &[ReNode], s: &[u8], pos: usize, caps: &Caps) -> Vec<(usize, Caps)> {
    if nodes.is_empty() {
        return vec![(pos, caps.clone())];
    }
    let head = &nodes[0];
    let rest = &nodes[1..];
    let mut out = Vec::new();
    let single = |c: u8, out: &mut Vec<(usize, Caps)>| {
        if pos < s.len() && s[pos] == c {
            out.extend(all_ends(rest, s, pos + 1, caps));
        }
    };
    match head {
        ReNode::Lit(c) => single(*c, &mut out),
        ReNode::Any => {
            if pos < s.len() {
                out.extend(all_ends(rest, s, pos + 1, caps));
            }
        }
        ReNode::Class { bytes, neg } => {
            if pos < s.len() && (bytes.contains(&s[pos]) != *neg) {
                out.extend(all_ends(rest, s, pos + 1, caps));
            }
        }
        ReNode::End => {
            if pos == s.len() {
                out.extend(all_ends(rest, s, pos, caps));
            }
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
        ReNode::Repeat { node, min, max } => {
            let cap = max.map(|m| m.min(s.len())).unwrap_or(s.len());
            let mut current: Vec<(usize, Caps)> = vec![(pos, caps.clone())];
            let mut levels: Vec<Vec<(usize, Caps)>> = vec![current.clone()];
            for _ in 0..cap {
                let mut next = Vec::new();
                for (p, c) in &current {
                    for (end, updated) in all_ends(std::slice::from_ref(node), s, *p, c) {
                        if end > *p {
                            next.push((end, updated));
                        }
                    }
                }
                if next.is_empty() {
                    break;
                }
                current = next;
                levels.push(current.clone());
            }
            for (count, level) in levels.iter().enumerate().rev() {
                if count >= *min {
                    for (p, c) in level {
                        out.extend(all_ends(rest, s, *p, c));
                    }
                }
            }
        }
    }
    out
}

fn regex_match_anchored(s: &[u8], re: &[u8]) -> (usize, Option<Vec<u8>>) {
    if let Err(msg) = validate_regex(re) {
        err(msg);
    }
    let mut pos = 0usize;
    if re.first() == Some(&b'^') {
        pos = 1;
    }
    let mut groups = 0usize;
    let branches = parse_branches(re, &mut pos, &mut groups, false);
    let caps = vec![None; groups + 1];
    let mut best: Option<(usize, Caps)> = None;
    for branch in &branches {
        for (end, final_caps) in all_ends(branch, s, 0, &caps) {
            if best.as_ref().map(|(e, _)| end > *e).unwrap_or(true) {
                best = Some((end, final_caps));
            }
        }
    }
    if let Some((end, final_caps)) = best {
        let cap = final_caps.get(1).and_then(|x| *x).map(|(a, b)| s[a..b].to_vec());
        return (end, cap);
    }
    if groups > 0 {
        (0, Some(Vec::new()))
    } else {
        (0, None)
    }
}

fn main() {
    let mut args: Vec<Vec<u8>> = env::args_os()
        .skip(1)
        .map(|a: std::ffi::OsString| a.as_os_str().as_bytes().to_vec())
        .collect();
    if args.is_empty() {
        err("missing operand");
    }
    if args.len() == 1 && args[0].as_slice() == b"--help" {
        println!("{}", HELP);
        return;
    }
    if args.len() == 1 && args[0].as_slice() == b"--version" {
        println!("{}", VERSION);
        return;
    }
    if args[0].as_slice() == b"--" {
        args.remove(0);
        if args.is_empty() {
            err("missing operand");
        }
    }

    let mut p = P { t: args, i: 0 };
    let tree = parse_or(&mut p);
    if p.i < p.t.len() {
        err(&format!("syntax error: unexpected argument '{}'", tokstr(&p.t[p.i])));
    }
    let value = eval(&tree);
    let bytes = value.as_bytes();
    let stdout = io::stdout();
    let mut out = stdout.lock();
    let _ = out.write_all(&bytes);
    let _ = out.write_all(b"\n");
    let _ = out.flush();
    process::exit(if value.is_null() { 1 } else { 0 });
}
