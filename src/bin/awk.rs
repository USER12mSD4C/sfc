use sfc::regex::{char_ranges_to_bytes, Mode, Regex};
use std::collections::HashMap;
use std::fs;
use std::io::{self, Read, Write};

const VERSION: &str = "awk (sfc coreutils) 1.6.0";
const HELP: &str = "Usage: awk [-F sepstring] [-v var=value] [--] 'program' [file...]\n";

#[derive(Clone, Debug)]
enum Val {
    Num(f64),
    Str(String),
}

impl Val {
    fn num(&self) -> f64 {
        match self {
            Val::Num(n) => *n,
            Val::Str(s) => parse_num(s),
        }
    }
    fn text(&self) -> String {
        match self {
            Val::Num(n) => format_num(*n),
            Val::Str(s) => s.clone(),
        }
    }
    fn truthy(&self) -> bool {
        match self {
            Val::Num(n) => *n != 0.0,
            Val::Str(s) => !s.is_empty(),
        }
    }
}

fn parse_num(s: &str) -> f64 {
    let t = s.trim();
    if t.is_empty() {
        return 0.0;
    }
    t.parse::<f64>().unwrap_or(0.0)
}

fn format_num(n: f64) -> String {
    if n.is_nan() {
        return "nan".to_string();
    }
    if n.is_infinite() {
        return if n > 0.0 { "inf" } else { "-inf" }.to_string();
    }
    if n == n.trunc() && n.abs() < 1e15 {
        return format!("{:.0}", n);
    }
    let s = format!("{n:.6}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

#[derive(Clone, Debug)]
enum Expr {
    Num(f64),
    Str(String),
    Var(String),
    Field(Box<Expr>),
    Array(String, Box<Expr>),
    Regex(String),
    Unary(char, Box<Expr>),
    Binary(char, Box<Expr>, Box<Expr>),
    Assign(char, Box<Expr>, Box<Expr>),
    Cond(Box<Expr>, Box<Expr>, Box<Expr>),
    Call(String, Vec<Expr>),
    In(Box<Expr>, String),
    IncDec(Box<Expr>, bool, i32),
}

#[derive(Clone, Debug)]
enum Stmt {
    Block(Vec<Stmt>),
    Print(Vec<Expr>, Option<u8>),
    If(Expr, Box<Stmt>, Option<Box<Stmt>>),
    While(Expr, Box<Stmt>),
    DoWhile(Box<Stmt>, Expr),
    For(Option<Box<Stmt>>, Option<Expr>, Option<Box<Expr>>, Box<Stmt>),
    ForIn(String, String, Box<Stmt>),
    Break,
    Continue,
    Next,
    Exit(Option<Expr>),
    Return(Option<Expr>),
    ExprStmt(Expr),
    Delete(String, Box<Expr>),
    Null,
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Num(f64),
    Str(String),
    Ident(String),
    Regex(String),
    Op(String),
    Eof,
}

struct Lexer {
    chars: Vec<char>,
    pos: usize,
}

impl Lexer {
    fn new(s: &str) -> Self {
        Self {
            chars: s.chars().collect(),
            pos: 0,
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn next(&mut self) -> Option<char> {
        let c = self.peek();
        if c.is_some() {
            self.pos += 1;
        }
        c
    }

    fn tokenize(mut self) -> Result<Vec<Tok>, String> {
        fn update_expect(expect: &mut bool, tok: &Tok) {
            *expect = match tok {
                Tok::Ident(s) => matches!(
                    s.as_str(),
                    "print" | "printf" | "return" | "if" | "else" | "while" | "for" | "do"
                        | "in" | "next" | "exit" | "break" | "continue" | "delete" | "function"
                        | "func" | "BEGIN" | "END"
                ),
                Tok::Op(o) => !matches!(o.as_str(), ")" | "]" | "++" | "--" | "$"),
                _ => false,
            };
        }

        let mut out = Vec::new();
        let mut expect_regex = true;
        while let Some(c) = self.peek() {
            if c.is_whitespace() {
                self.next();
                continue;
            }
            if c == '#' {
                while self.peek().is_some_and(|c| c != '\n') {
                    self.next();
                }
                continue;
            }
            if c == '"' {
                self.next();
                let mut s = String::new();
                while let Some(ch) = self.next() {
                    if ch == '"' {
                        break;
                    }
                    if ch == '\\' {
                        match self.next() {
                            Some('n') => s.push('\n'),
                            Some('t') => s.push('\t'),
                            Some('r') => s.push('\r'),
                            Some('"') => s.push('"'),
                            Some('\\') => s.push('\\'),
                            Some(other) => {
                                s.push('\\');
                                s.push(other);
                            }
                            None => s.push('\\'),
                        }
                    } else {
                        s.push(ch);
                    }
                }
                out.push(Tok::Str(s));
                update_expect(&mut expect_regex, out.last().unwrap());
                continue;
            }
            if c == '/'
                && expect_regex
                && self.chars.get(self.pos + 1) != Some(&'/')
                && self.chars.get(self.pos + 1) != Some(&'=')
            {
                // Regex literal unless context says division (handled in parser by
                // checking the previous token).
                self.next();
                let mut re = String::new();
                let mut in_class = false;
                while let Some(ch) = self.next() {
                    if ch == '\\' {
                        re.push(ch);
                        if let Some(n) = self.next() {
                            re.push(n);
                        }
                        continue;
                    }
                    if ch == '[' {
                        in_class = true;
                    } else if ch == ']' {
                        in_class = false;
                    } else if ch == '/' && !in_class {
                        break;
                    }
                    re.push(ch);
                }
                out.push(Tok::Regex(re));
                update_expect(&mut expect_regex, out.last().unwrap());
                continue;
            }
            if c.is_ascii_digit() || (c == '.' && self.chars.get(self.pos + 1).is_some_and(|d| d.is_ascii_digit())) {
                let mut s = String::new();
                while self.peek().is_some_and(|c| c.is_ascii_digit() || c == '.') {
                    s.push(self.next().unwrap());
                }
                if self.peek() == Some('e') || self.peek() == Some('E') {
                    s.push(self.next().unwrap());
                    if self.peek() == Some('+') || self.peek() == Some('-') {
                        s.push(self.next().unwrap());
                    }
                    while self.peek().is_some_and(|c| c.is_ascii_digit()) {
                        s.push(self.next().unwrap());
                    }
                }
                out.push(Tok::Num(s.parse().unwrap_or(0.0)));
                update_expect(&mut expect_regex, out.last().unwrap());
                continue;
            }
            if c.is_alphabetic() || c == '_' {
                let mut s = String::new();
                while self
                    .peek()
                    .is_some_and(|c| c.is_alphanumeric() || c == '_')
                {
                    s.push(self.next().unwrap());
                }
                out.push(Tok::Ident(s));
                update_expect(&mut expect_regex, out.last().unwrap());
                continue;
            }
            let two: String = self.chars[self.pos..].iter().take(2).collect();
            let ops = [
                "**", "==", "!=", "<=", ">=", "&&", "||", "++", "--", "+=", "-=", "*=", "/=", "%=",
                "^=", "~=", ">>", "<<",
            ];
            if ops.contains(&two.as_str()) {
                self.next();
                self.next();
                out.push(Tok::Op(two));
                update_expect(&mut expect_regex, out.last().unwrap());
                continue;
            }
            self.next();
            out.push(Tok::Op(c.to_string()));
            update_expect(&mut expect_regex, out.last().unwrap());
        }
        out.push(Tok::Eof);
        Ok(out)
    }
}

struct Parser {
    toks: Vec<Tok>,
    pos: usize,
}

impl Parser {
    fn new(toks: Vec<Tok>) -> Self {
        Self { toks, pos: 0 }
    }

    fn peek(&self) -> &Tok {
        self.toks.get(self.pos).unwrap_or(&Tok::Eof)
    }

    fn next(&mut self) -> Tok {
        let t = self.peek().clone();
        self.pos += 1;
        t
    }

    fn op(&self, s: &str) -> bool {
        matches!(self.peek(), Tok::Op(o) if o == s)
    }

    fn eat_op(&mut self, s: &str) -> bool {
        if self.op(s) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn expect_op(&mut self, s: &str) -> Result<(), String> {
        if self.eat_op(s) {
            Ok(())
        } else {
            Err(format!("expected '{s}', found {:?}", self.peek()))
        }
    }

    fn eat_ident(&mut self, s: &str) -> bool {
        if matches!(self.peek(), Tok::Ident(i) if i == s) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn parse_program(&mut self) -> Result<Vec<Rule>, String> {
        let mut rules = Vec::new();
        while !matches!(self.peek(), Tok::Eof) {
            self.eat_op(";");
            if matches!(self.peek(), Tok::Eof) {
                break;
            }
            if self.eat_ident("BEGIN") {
                rules.push(Rule::Begin(self.parse_block()?));
            } else if self.eat_ident("END") {
                rules.push(Rule::End(self.parse_block()?));
            } else if self.eat_ident("function") || self.eat_ident("func") {
                let Tok::Ident(name) = self.next() else { return Err("expected function name".into()) };
                self.expect_op("(")?;
                let mut params = Vec::new();
                if !self.op(")") {
                    loop {
                        let Tok::Ident(p) = self.next() else { return Err("expected parameter".into()) };
                        params.push(p);
                        if !self.eat_op(",") {
                            break;
                        }
                    }
                }
                self.expect_op(")")?;
                let body = self.parse_block()?;
                rules.push(Rule::Function(name, params, body));
            } else {
                let pattern = if self.op("{") {
                    None
                } else if self.eat_ident("BEGIN") {
                    unreachable!()
                } else {
                    Some(self.parse_expr(0)?)
                };
                if self.op(",") && pattern.is_some() {
                    self.pos += 1;
                    let end = self.parse_expr(0)?;
                    let start = pattern.clone().unwrap();
                    let body = self.parse_block()?;
                    rules.push(Rule::Range(start, end, body));
                } else {
                    let body = self.parse_block()?;
                    rules.push(Rule::Pattern(pattern, body));
                }
            }
            self.eat_op(";");
        }
        Ok(rules)
    }

    fn parse_block(&mut self) -> Result<Vec<Stmt>, String> {
        self.expect_op("{")?;
        let mut stmts = Vec::new();
        while !self.op("}") && !matches!(self.peek(), Tok::Eof) {
            self.eat_op(";");
            if self.op("}") {
                break;
            }
            stmts.push(self.parse_stmt()?);
            self.eat_op(";");
        }
        self.expect_op("}")?;
        Ok(stmts)
    }

    fn parse_stmt(&mut self) -> Result<Stmt, String> {
        if self.eat_op("{") {
            self.pos -= 1;
            return Ok(Stmt::Block(self.parse_block()?));
        }
        if self.eat_ident("print") || self.eat_ident("printf") {
            let is_printf = matches!(self.toks.get(self.pos - 1), Some(Tok::Ident(i)) if i == "printf");
            let redir = if self.op(">") || self.op(">>") || self.op("|") {
                let o = if let Tok::Op(s) = self.next() { s } else { String::new() };
                Some(if o == ">>" { b'>' } else if o == "|" { b'|' } else { b'>' })
            } else {
                None
            };
            let mut args = Vec::new();
            if !self.op(";") && !self.op("}") && !matches!(self.peek(), Tok::Eof) {
                args.push(self.parse_expr(0)?);
                while self.eat_op(",") {
                    args.push(self.parse_expr(0)?);
                }
            }
            if is_printf {
                if args.is_empty() {
                    return Ok(Stmt::Null);
                }
                let fmt = args.remove(0);
                return Ok(Stmt::Block(vec![
                    Stmt::ExprStmt(Expr::Call("__printf".to_string(), {
                        let mut v = vec![fmt];
                        v.extend(args);
                        v
                    })),
                ]));
            }
            return Ok(Stmt::Print(args, redir));
        }
        if self.eat_ident("if") {
            self.expect_op("(")?;
            let cond = self.parse_expr(0)?;
            self.expect_op(")")?;
            let then = Box::new(self.parse_stmt()?);
            self.eat_op(";");
            let els = if self.eat_ident("else") {
                Some(Box::new(self.parse_stmt()?))
            } else {
                None
            };
            return Ok(Stmt::If(cond, then, els));
        }
        if self.eat_ident("while") {
            self.expect_op("(")?;
            let cond = self.parse_expr(0)?;
            self.expect_op(")")?;
            return Ok(Stmt::While(cond, Box::new(self.parse_stmt()?)));
        }
        if self.eat_ident("do") {
            let body = Box::new(self.parse_stmt()?);
            if !self.eat_ident("while") {
                return Err("expected while after do".into());
            }
            self.expect_op("(")?;
            let cond = self.parse_expr(0)?;
            self.expect_op(")")?;
            return Ok(Stmt::DoWhile(body, cond));
        }
        if self.eat_ident("for") {
            self.expect_op("(")?;
            if self.op(";") {
                // for (;;)
                self.pos += 1;
                let cond = if self.op(";") { None } else { Some(self.parse_expr(0)?) };
                self.expect_op(";")?;
                let incr = if self.op(")") { None } else { Some(Box::new(self.parse_expr(0)?)) };
                self.expect_op(")")?;
                let body = Box::new(self.parse_stmt()?);
                return Ok(Stmt::For(None, cond, incr, body));
            }
            // for (i in array)
            if let Tok::Ident(name) = self.peek().clone() {
                if matches!(self.toks.get(self.pos + 1), Some(Tok::Ident(i)) if i == "in") {
                    self.pos += 2;
                    let Tok::Ident(array) = self.next() else { return Err("expected array name".into()) };
                    self.expect_op(")")?;
                    return Ok(Stmt::ForIn(name, array, Box::new(self.parse_stmt()?)));
                }
                let init = Box::new(self.parse_stmt()?);
                self.expect_op(";")?;
                let cond = if self.op(";") { None } else { Some(self.parse_expr(0)?) };
                self.expect_op(";")?;
                let incr = if self.op(")") { None } else { Some(Box::new(self.parse_expr(0)?)) };
                self.expect_op(")")?;
                return Ok(Stmt::For(Some(init), cond, incr, Box::new(self.parse_stmt()?)));
            }
            let init = Box::new(self.parse_stmt()?);
            self.expect_op(";")?;
            let cond = if self.op(";") { None } else { Some(self.parse_expr(0)?) };
            self.expect_op(";")?;
            let incr = if self.op(")") { None } else { Some(Box::new(self.parse_expr(0)?)) };
            self.expect_op(")")?;
            return Ok(Stmt::For(Some(init), cond, incr, Box::new(self.parse_stmt()?)));
        }
        if self.eat_ident("break") {
            return Ok(Stmt::Break);
        }
        if self.eat_ident("continue") {
            return Ok(Stmt::Continue);
        }
        if self.eat_ident("next") {
            return Ok(Stmt::Next);
        }
        if self.eat_ident("exit") {
            let e = if self.op(";") || self.op("}") || matches!(self.peek(), Tok::Eof) {
                None
            } else {
                Some(self.parse_expr(0)?)
            };
            return Ok(Stmt::Exit(e));
        }
        if self.eat_ident("return") {
            let e = if self.op(";") || self.op("}") || matches!(self.peek(), Tok::Eof) {
                None
            } else {
                Some(self.parse_expr(0)?)
            };
            return Ok(Stmt::Return(e));
        }
        if self.eat_ident("delete") {
            if let Tok::Ident(name) = self.next() {
                self.expect_op("[")?;
                let key = self.parse_expr(0)?;
                self.expect_op("]")?;
                return Ok(Stmt::Delete(name, Box::new(key)));
            }
            return Err("expected array element after delete".into());
        }
        Ok(Stmt::ExprStmt(self.parse_expr(0)?))
    }

    fn parse_expr(&mut self, min_prec: u8) -> Result<Expr, String> {
        let mut left = self.parse_prefix()?;
        loop {
            let (op, prec, right_assoc) = match self.peek() {
                Tok::Op(o) => match o.as_str() {
                    "?" => (o.clone(), 2, true),
                    "||" => (o.clone(), 3, false),
                    "&&" => (o.clone(), 4, false),
                    "==" | "!=" => (o.clone(), 5, false),
                    "<" | "<=" | ">" | ">=" | "~" | "!~" => (o.clone(), 6, false),
                    "+" | "-" => (o.clone(), 7, false),
                    "*" | "/" | "%" => (o.clone(), 8, false),
                    "^" | "**" => (o.clone(), 9, true),
                    "=" | "+=" | "-=" | "*=" | "/=" | "%=" | "^=" => (o.clone(), 1, true),
                    _ => break,
                },
                Tok::Ident(i) if i == "in" => (i.clone(), 6, false),
                _ => {
                    // Implicit concatenation: two expressions side by side.
                    if self.starts_expr() && min_prec <= 7 {
                        (" ".to_string(), 7, false)
                    } else {
                        break;
                    }
                }
            };
            if prec < min_prec {
                break;
            }
            if op == " " {
                let right = self.parse_expr(prec + 1)?;
                left = Expr::Binary(' ', Box::new(left), Box::new(right));
                continue;
            }
            self.pos += 1;
            if op == "?" {
                let yes = self.parse_expr(0)?;
                self.expect_op(":")?;
                let no = self.parse_expr(2)?;
                left = Expr::Cond(Box::new(left), Box::new(yes), Box::new(no));
                continue;
            }
            let next_min = if right_assoc { prec } else { prec + 1 };
            let right = self.parse_expr(next_min)?;
            if op == " " {
                left = Expr::Binary(' ', Box::new(left), Box::new(right));
            } else if op == "in" {
                let name = match right {
                    Expr::Var(n) => n,
                    _ => return Err("expected array name after 'in'".into()),
                };
                left = Expr::In(Box::new(left), name);
            } else if matches!(op.as_str(), "=" | "+=" | "-=" | "*=" | "/=" | "%=" | "^=") {
                left = Expr::Assign(op.as_bytes()[0] as char, Box::new(left), Box::new(right));
            } else {
                let c = match op.as_str() {
                    "<=" => 'l',
                    ">=" => 'g',
                    "!=" => 'n',
                    "!~" => 'N',
                    _ => op.as_bytes()[0] as char,
                };
                left = Expr::Binary(c, Box::new(left), Box::new(right));
            }
        }
        Ok(left)
    }

    fn starts_expr(&self) -> bool {
        match self.peek() {
            Tok::Num(_) | Tok::Str(_) | Tok::Ident(_) | Tok::Regex(_) => true,
            Tok::Op(o) => o == "$" || o == "(" || o == "!",
            _ => false,
        }
    }

    fn parse_prefix(&mut self) -> Result<Expr, String> {
        match self.next() {
            Tok::Num(n) => Ok(Expr::Num(n)),
            Tok::Str(s) => Ok(Expr::Str(s)),
            Tok::Regex(r) => Ok(Expr::Regex(r)),
            Tok::Op(o) if o == "$" => Ok(Expr::Field(Box::new(self.parse_prefix()?))),
            Tok::Op(o) if o == "(" => {
                let e = self.parse_expr(0)?;
                self.expect_op(")")?;
                Ok(e)
            }
            Tok::Op(o) if o == "-" || o == "!" || o == "+" => {
                Ok(Expr::Unary(o.as_bytes()[0] as char, Box::new(self.parse_expr(9)?)))
            }
            Tok::Op(o) if o == "++" || o == "--" => {
                let delta = if o == "++" { 1 } else { -1 };
                Ok(self.parse_lvalue(true, delta)?)
            }
            Tok::Ident(name) => {
                if self.op("(") {
                    self.pos += 1;
                    let mut args = Vec::new();
                    if !self.op(")") {
                        loop {
                            args.push(self.parse_expr(0)?);
                            if !self.eat_op(",") {
                                break;
                            }
                        }
                    }
                    self.expect_op(")")?;
                    return Ok(Expr::Call(name, args));
                }
                if self.op("[") {
                    self.pos += 1;
                    let key = self.parse_expr(0)?;
                    self.expect_op("]")?;
                    let mut e = Expr::Array(name, Box::new(key));
                    if self.op("++") || self.op("--") {
                        let delta = if self.eat_op("++") { 1 } else { self.pos += 1; -1 };
                        e = Expr::IncDec(Box::new(e), true, delta);
                    }
                    return Ok(e);
                }
                let mut e = Expr::Var(name.clone());
                if self.op("++") || self.op("--") {
                    let delta = if self.eat_op("++") { 1 } else { self.pos += 1; -1 };
                    e = Expr::IncDec(Box::new(e), false, delta);
                }
                Ok(e)
            }
            Tok::Eof => Err("unexpected end of program".into()),
            other => Err(format!("unexpected token {other:?}")),
        }
    }

    fn parse_lvalue(&mut self, prefix: bool, delta: i32) -> Result<Expr, String> {
        let target = match self.next() {
            Tok::Ident(n) => {
                if self.op("[") {
                    self.pos += 1;
                    let key = self.parse_expr(0)?;
                    self.expect_op("]")?;
                    Expr::Array(n, Box::new(key))
                } else {
                    Expr::Var(n)
                }
            }
            Tok::Op(o) if o == "$" => Expr::Field(Box::new(self.parse_prefix()?)),
            other => return Err(format!("invalid ++/-- target {other:?}")),
        };
        Ok(Expr::IncDec(Box::new(target), prefix, delta))
    }
}

#[derive(Clone)]
enum Rule {
    Begin(Vec<Stmt>),
    End(Vec<Stmt>),
    Pattern(Option<Expr>, Vec<Stmt>),
    Range(Expr, Expr, Vec<Stmt>),
    Function(String, Vec<String>, Vec<Stmt>),
}

#[derive(Clone)]
enum Cell {
    Scalar(Val),
    Array(HashMap<String, Val>),
}

struct Interp {
    vars: HashMap<String, Cell>,
    fields: Vec<String>,
    funcs: HashMap<String, (Vec<String>, Vec<Stmt>)>,
    output: Vec<u8>,
    exit_code: i32,
    rng: u64,
    in_range: HashMap<usize, bool>,
}

#[derive(Clone)]
enum Flow {
    Normal,
    Break,
    Continue,
    Next,
    Exit(i32),
    Return(Val),
}

impl PartialEq for Flow {
    fn eq(&self, other: &Self) -> bool {
        matches!(
            (self, other),
            (Flow::Normal, Flow::Normal)
                | (Flow::Break, Flow::Break)
                | (Flow::Continue, Flow::Continue)
                | (Flow::Next, Flow::Next)
        ) || matches!(
            (self, other),
            (Flow::Exit(a), Flow::Exit(b)) if a == b
        )
    }
}

impl Interp {
    fn new() -> Self {
        let mut vars = HashMap::new();
        vars.insert("FS".into(), Cell::Scalar(Val::Str(" ".into())));
        vars.insert("OFS".into(), Cell::Scalar(Val::Str(" ".into())));
        vars.insert("ORS".into(), Cell::Scalar(Val::Str("\n".into())));
        vars.insert("RS".into(), Cell::Scalar(Val::Str("\n".into())));
        vars.insert("SUBSEP".into(), Cell::Scalar(Val::Str("\x1c".into())));
        vars.insert("CONVFMT".into(), Cell::Scalar(Val::Str("%.6g".into())));
        vars.insert("OFMT".into(), Cell::Scalar(Val::Str("%.6g".into())));
        vars.insert("NR".into(), Cell::Scalar(Val::Num(0.0)));
        vars.insert("FNR".into(), Cell::Scalar(Val::Num(0.0)));
        vars.insert("NF".into(), Cell::Scalar(Val::Num(0.0)));
        vars.insert("FILENAME".into(), Cell::Scalar(Val::Str(String::new())));
        vars.insert("RSTART".into(), Cell::Scalar(Val::Num(0.0)));
        vars.insert("RLENGTH".into(), Cell::Scalar(Val::Num(0.0)));
        Self {
            vars,
            fields: Vec::new(),
            funcs: HashMap::new(),
            output: Vec::new(),
            exit_code: 0,
            rng: 1,
            in_range: HashMap::new(),
        }
    }

    fn get(&self, name: &str) -> Val {
        match self.vars.get(name) {
            Some(Cell::Scalar(v)) => v.clone(),
            Some(Cell::Array(_)) => Val::Num(0.0),
            None => Val::Str(String::new()),
        }
    }

    fn set(&mut self, name: &str, v: Val) {
        self.vars.insert(name.to_string(), Cell::Scalar(v));
    }

    fn set_field(&mut self, index: usize, value: String) {
        if index == 0 {
            self.set_record(&value);
            return;
        }
        while self.fields.len() <= index {
            self.fields.push(String::new());
        }
        self.fields[index] = value;
        self.set("NF", Val::Num((self.fields.len() - 1) as f64));
        let ofs = self.get("OFS").text();
        let joined = self.fields[1..].join(&ofs);
        self.fields[0] = joined;
    }

    fn field(&self, index: usize) -> Val {
        if index == 0 {
            Val::Str(self.fields.first().cloned().unwrap_or_default())
        } else {
            Val::Str(self.fields.get(index).cloned().unwrap_or_default())
        }
    }

    fn eval(&mut self, e: &Expr) -> Result<Val, String> {
        match e {
            Expr::Num(n) => Ok(Val::Num(*n)),
            Expr::Str(s) => Ok(Val::Str(s.clone())),
            Expr::Var(name) => Ok(self.get(name)),
            Expr::Field(idx) => {
                let v = self.eval(idx)?;
                let n = v.num() as isize;
                if n < 0 {
                    return Ok(Val::Str(String::new()));
                }
                Ok(self.field(n as usize))
            }
            Expr::Array(name, key) => {
                let k = self.eval(key)?.text();
                Ok(match self.vars.get(name) {
                    Some(Cell::Array(a)) => a.get(&k).cloned().unwrap_or(Val::Str(String::new())),
                    _ => Val::Str(String::new()),
                })
            }
            Expr::Regex(r) => Ok(Val::Str(r.clone())),
            Expr::Unary(op, x) => {
                let v = self.eval(x)?;
                Ok(match op {
                    '-' => Val::Num(-v.num()),
                    '+' => Val::Num(v.num()),
                    '!' => Val::Num(if v.truthy() { 0.0 } else { 1.0 }),
                    _ => v,
                })
            }
            Expr::Binary(op, a, b) => {
                if *op == ' ' {
                    let x = self.eval(a)?.text();
                    let y = self.eval(b)?.text();
                    return Ok(Val::Str(format!("{x}{y}")));
                }
                if *op == '~' || *op == 'N' {
                    let text = self.eval(a)?.text();
                    let pat = self.eval(b)?.text();
                    let re = Regex::new(&pat, Mode::Ere).map_err(|e| format!("invalid regex: {e}"))?;
                    let hit = re.is_match(&text);
                    return Ok(Val::Num(((*op == '~') == hit) as i32 as f64));
                }
                let av = self.eval(a)?;
                let bv = self.eval(b)?;
                match op {
                    '+' => Ok(Val::Num(av.num() + bv.num())),
                    '-' => Ok(Val::Num(av.num() - bv.num())),
                    '*' => Ok(Val::Num(av.num() * bv.num())),
                    '/' => {
                        let d = bv.num();
                        if d == 0.0 {
                            Err("division by zero".into())
                        } else {
                            Ok(Val::Num(av.num() / d))
                        }
                    }
                    '%' => Ok(Val::Num(av.num() % bv.num())),
                    '^' => Ok(Val::Num(av.num().powf(bv.num()))),
                    '&' => Ok(Val::Num(if av.truthy() && bv.truthy() { 1.0 } else { 0.0 })),
                    '|' => Ok(Val::Num(if av.truthy() || bv.truthy() { 1.0 } else { 0.0 })),
                    '<' => Ok(Val::Num(self.compare(&av, &bv, |o| o.is_lt()) as i32 as f64)),
                    'l' => Ok(Val::Num(self.compare(&av, &bv, |o| !o.is_gt()) as i32 as f64)),
                    '>' => Ok(Val::Num(self.compare(&av, &bv, |o| o.is_gt()) as i32 as f64)),
                    'g' => Ok(Val::Num(self.compare(&av, &bv, |o| !o.is_lt()) as i32 as f64)),
                    '=' => Ok(Val::Num(self.compare_eq(&av, &bv) as i32 as f64)),
                    'n' => Ok(Val::Num((!self.compare_eq(&av, &bv)) as i32 as f64)),
                    _ => Ok(Val::Num(0.0)),
                }
            }
            Expr::Assign(op, target, value) => {
                let v = self.eval(value)?;
                let old = self.eval(target)?;
                let new = match op {
                    '=' => v,
                    '+' => Val::Num(old.num() + v.num()),
                    '-' => Val::Num(old.num() - v.num()),
                    '*' => Val::Num(old.num() * v.num()),
                    '/' => Val::Num(old.num() / v.num()),
                    '%' => Val::Num(old.num() % v.num()),
                    '^' => Val::Num(old.num().powf(v.num())),
                    _ => v,
                };
                self.assign(target, new.clone())?;
                Ok(new)
            }
            Expr::Cond(c, y, n) => {
                if self.eval(c)?.truthy() {
                    self.eval(y)
                } else {
                    self.eval(n)
                }
            }
            Expr::Call(name, args) => self.call(name, args),
            Expr::In(key, array) => {
                let k = self.eval(key)?.text();
                Ok(Val::Num(match self.vars.get(array) {
                    Some(Cell::Array(a)) if a.contains_key(&k) => 1.0,
                    _ => 0.0,
                }))
            }
            Expr::IncDec(target, _prefix, delta) => {
                let old = self.eval(target)?;
                let new = Val::Num(old.num() + *delta as f64);
                self.assign(target, new)?;
                Ok(old)
            }
        }
    }

    fn compare(&self, a: &Val, b: &Val, f: impl Fn(std::cmp::Ordering) -> bool) -> bool {
        use std::cmp::Ordering;
        let ord = match (a, b) {
            (Val::Num(x), Val::Num(y)) => x.partial_cmp(y).unwrap_or(Ordering::Equal),
            (Val::Str(x), Val::Str(y)) => x.cmp(y),
            _ => {
                let ax = a.num();
                let bx = b.num();
                if ax.partial_cmp(&bx).is_some() && (a.text().parse::<f64>().is_ok() && b.text().parse::<f64>().is_ok()) {
                    ax.partial_cmp(&bx).unwrap()
                } else {
                    a.text().cmp(&b.text())
                }
            }
        };
        f(ord)
    }

    fn compare_eq(&self, a: &Val, b: &Val) -> bool {
        match (a, b) {
            (Val::Num(x), Val::Num(y)) => (x - y).abs() < f64::EPSILON,
            (Val::Str(x), Val::Str(y)) => x == y,
            _ => a.text() == b.text(),
        }
    }

    fn assign(&mut self, target: &Expr, value: Val) -> Result<(), String> {
        match target {
            Expr::Var(name) => {
                self.set(name, value);
            }
            Expr::Array(name, key) => {
                let k = self.eval(key)?.text();
                let cell = self
                    .vars
                    .entry(name.clone())
                    .or_insert_with(|| Cell::Array(HashMap::new()));
                if let Cell::Array(a) = cell {
                    a.insert(k, value);
                }
            }
            Expr::Field(idx) => {
                let n = self.eval(idx)?.num() as usize;
                self.set_field(n, value.text());
            }
            _ => return Err("invalid assignment target".into()),
        }
        Ok(())
    }

    fn call(&mut self, name: &str, args: &[Expr]) -> Result<Val, String> {
        if name == "__printf" || name == "sprintf" {
            let mut vals = Vec::new();
            for a in args {
                vals.push(self.eval(a)?);
            }
            let fmt = vals.first().map(|v| v.text()).unwrap_or_default();
            let text = format_printf(&fmt, &vals[1..]);
            if name == "sprintf" {
                return Ok(Val::Str(text));
            }
            self.output.extend_from_slice(text.as_bytes());
            return Ok(Val::Num(text.len() as f64));
        }
        if let Some((params, body)) = self.funcs.get(name).cloned() {
            let mut saved = HashMap::new();
            for (i, p) in params.iter().enumerate() {
                saved.insert(p.clone(), self.vars.get(p).cloned());
                let v = if let Some(a) = args.get(i) {
                    self.eval(a)?
                } else {
                    Val::Str(String::new())
                };
                self.set(p, v);
            }
            let flow = self.exec_block(&body);
            for (p, old) in saved {
                match old {
                    Some(c) => {
                        self.vars.insert(p, c);
                    }
                    None => {
                        self.vars.remove(&p);
                    }
                }
            }
            return Ok(match flow {
                Flow::Return(v) => v,
                _ => Val::Str(String::new()),
            });
        }
        let mut vals = Vec::new();
        for a in args {
            vals.push(self.eval(a)?);
        }
        Ok(match name {
            "length" => {
                let s = if vals.is_empty() {
                    self.fields.first().cloned().unwrap_or_default()
                } else {
                    vals[0].text()
                };
                Val::Num(s.chars().count() as f64)
            }
            "substr" => {
                let s = vals.first().map(|v| v.text()).unwrap_or_default();
                let chars: Vec<char> = s.chars().collect();
                let start = vals.get(1).map(|v| v.num() as isize).unwrap_or(1);
                let len = vals.get(2).map(|v| v.num() as isize);
                let from = if start < 1 { 0 } else { (start - 1) as usize };
                let to = match len {
                    Some(l) => (from + l.max(0) as usize).min(chars.len()),
                    None => chars.len(),
                };
                Val::Str(if from <= chars.len() { chars[from.min(chars.len())..to].iter().collect() } else { String::new() })
            }
            "index" => {
                let hay = vals.first().map(|v| v.text()).unwrap_or_default();
                let needle = vals.get(1).map(|v| v.text()).unwrap_or_default();
                Val::Num(hay.find(&needle).map(|i| hay[..i].chars().count() + 1).unwrap_or(0) as f64)
            }
            "split" => {
                let s = vals.first().map(|v| v.text()).unwrap_or_default();
                let sep = vals.get(2).map(|v| v.text()).unwrap_or_else(|| self.get("FS").text());
                let parts = split_text(&s, &sep);
                let arr = match args.get(1) {
                    Some(Expr::Var(n)) => n.clone(),
                    Some(e) => self.eval(e)?.text(),
                    None => String::new(),
                };
                let cell = self.vars.entry(arr).or_insert_with(|| Cell::Array(HashMap::new()));
                if let Cell::Array(a) = cell {
                    a.clear();
                    for (i, p) in parts.iter().enumerate() {
                        a.insert((i + 1).to_string(), Val::Str(p.clone()));
                    }
                }
                Val::Num(parts.len() as f64)
            }
            "sub" | "gsub" => {
                let pattern = vals.first().map(|v| v.text()).unwrap_or_default();
                let repl = vals.get(1).map(|v| v.text()).unwrap_or_default();
                let text = if args.len() > 2 {
                    vals[2].text()
                } else {
                    self.fields.first().cloned().unwrap_or_default()
                };
                let re = Regex::new(&pattern, Mode::Ere).map_err(|e| format!("invalid regex: {e}"))?;
                let (new, count) = substitute_all(&re, &text, &repl, name == "gsub");
                match args.get(2) {
                    Some(Expr::Var(n)) => self.set(n, Val::Str(new.clone())),
                    Some(Expr::Field(idx)) => {
                        let i = self.eval(idx)?.num() as usize;
                        self.set_field(i, new.clone());
                    }
                    _ => self.set_field(0, new.clone()),
                }
                Val::Num(count as f64)
            }
            "match" => {
                let s = vals.first().map(|v| v.text()).unwrap_or_default();
                let pat = vals.get(1).map(|v| v.text()).unwrap_or_default();
                let re = Regex::new(&pat, Mode::Ere).map_err(|e| format!("invalid regex: {e}"))?;
                match re.find(&s) {
                    Some(caps) => {
                        let byte = char_ranges_to_bytes(&s, &caps);
                        let (a, b) = byte.first().copied().flatten().unwrap_or((0, 0));
                        let start = s[..a].chars().count() + 1;
                        let len = s[a..b].chars().count();
                        self.set("RSTART", Val::Num(start as f64));
                        self.set("RLENGTH", Val::Num(len as f64));
                        Val::Num(start as f64)
                    }
                    None => {
                        self.set("RSTART", Val::Num(0.0));
                        self.set("RLENGTH", Val::Num(-1.0));
                        Val::Num(0.0)
                    }
                }
            }
            "toupper" => Val::Str(vals.first().map(|v| v.text()).unwrap_or_default().to_uppercase()),
            "tolower" => Val::Str(vals.first().map(|v| v.text()).unwrap_or_default().to_lowercase()),
            "int" => Val::Num(vals.first().map(|v| v.num()).unwrap_or(0.0).trunc()),
            "sqrt" => Val::Num(vals.first().map(|v| v.num()).unwrap_or(0.0).sqrt()),
            "exp" => Val::Num(vals.first().map(|v| v.num()).unwrap_or(0.0).exp()),
            "log" => Val::Num(vals.first().map(|v| v.num()).unwrap_or(0.0).ln()),
            "sin" => Val::Num(vals.first().map(|v| v.num()).unwrap_or(0.0).sin()),
            "cos" => Val::Num(vals.first().map(|v| v.num()).unwrap_or(0.0).cos()),
            "atan2" => Val::Num(
                vals.first().map(|v| v.num()).unwrap_or(0.0)
                    .atan2(vals.get(1).map(|v| v.num()).unwrap_or(1.0)),
            ),
            "rand" => {
                self.rng = self.rng.wrapping_mul(6364136223846793005).wrapping_add(1);
                Val::Num((self.rng >> 33) as f64 / (1u64 << 31) as f64)
            }
            "srand" => {
                let seed = vals.first().map(|v| v.num() as u64).unwrap_or_else(|| {
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_secs()
                });
                self.rng = seed.max(1);
                Val::Num(0.0)
            }
            "system" => {
                let cmd = vals.first().map(|v| v.text()).unwrap_or_default();
                let status = std::process::Command::new("sfsh").arg("-c").arg(cmd).status().ok();
                Val::Num(status.map(|s| s.code().unwrap_or(0) as f64 * 256.0).unwrap_or(-1.0))
            }
            "getline" => {
                Val::Num(0.0)
            }
            _ => Val::Str(String::new()),
        })
    }

    fn exec_block(&mut self, stmts: &[Stmt]) -> Flow {
        for s in stmts {
            let flow = self.exec(s);
            if flow != Flow::Normal {
                return flow;
            }
        }
        Flow::Normal
    }

    fn exec(&mut self, s: &Stmt) -> Flow {
        match s {
            Stmt::Null => Flow::Normal,
            Stmt::Block(stmts) => self.exec_block(stmts),
            Stmt::ExprStmt(e) => match self.eval(e) {
                Ok(_) => Flow::Normal,
                Err(err) => {
                    eprintln!("awk: {err}");
                    Flow::Exit(2)
                }
            },
            Stmt::Print(args, _redir) => {
                let mut parts = Vec::new();
                for a in args {
                    parts.push(self.eval(a).map(|v| v.text()).unwrap_or_default());
                }
                let ofs = self.get("OFS").text();
                let ors = self.get("ORS").text();
                let line = if parts.is_empty() {
                    self.fields.first().cloned().unwrap_or_default()
                } else {
                    parts.join(&ofs)
                };
                self.output.extend_from_slice(line.as_bytes());
                self.output.extend_from_slice(ors.as_bytes());
                Flow::Normal
            }
            Stmt::If(c, t, e) => {
                let hit = self.eval(c).map(|v| v.truthy()).unwrap_or(false);
                if hit {
                    self.exec(t)
                } else if let Some(e) = e {
                    self.exec(e)
                } else {
                    Flow::Normal
                }
            }
            Stmt::While(c, body) => {
                while self.eval(c).map(|v| v.truthy()).unwrap_or(false) {
                    match self.exec(body) {
                        Flow::Normal | Flow::Continue => {}
                        Flow::Break => break,
                        other => return other,
                    }
                }
                Flow::Normal
            }
            Stmt::DoWhile(body, c) => {
                loop {
                    match self.exec(body) {
                        Flow::Normal | Flow::Continue => {}
                        Flow::Break => break,
                        other => return other,
                    }
                    if !self.eval(c).map(|v| v.truthy()).unwrap_or(false) {
                        break;
                    }
                }
                Flow::Normal
            }
            Stmt::For(init, cond, incr, body) => {
                if let Some(init) = init {
                    let f = self.exec(init);
                    if f != Flow::Normal {
                        return f;
                    }
                }
                loop {
                    if let Some(c) = cond {
                        if !self.eval(c).map(|v| v.truthy()).unwrap_or(false) {
                            break;
                        }
                    }
                    match self.exec(body) {
                        Flow::Normal | Flow::Continue => {}
                        Flow::Break => break,
                        other => return other,
                    }
                    if let Some(i) = incr {
                        let _ = self.eval(i);
                    }
                }
                Flow::Normal
            }
            Stmt::ForIn(var, array, body) => {
                let mut keys: Vec<String> = match self.vars.get(array) {
                    Some(Cell::Array(a)) => a.keys().cloned().collect(),
                    _ => Vec::new(),
                };
                keys.sort();
                for k in keys {
                    self.set(var, Val::Str(k));
                    match self.exec(body) {
                        Flow::Normal | Flow::Continue => {}
                        Flow::Break => break,
                        other => return other,
                    }
                }
                Flow::Normal
            }
            Stmt::Break => Flow::Break,
            Stmt::Continue => Flow::Continue,
            Stmt::Next => Flow::Next,
            Stmt::Exit(e) => {
                let code = e.as_ref().and_then(|e| self.eval(e).ok()).map(|v| v.num() as i32).unwrap_or(0);
                Flow::Exit(code)
            }
            Stmt::Return(e) => Flow::Return(e.as_ref().and_then(|e| self.eval(e).ok()).unwrap_or(Val::Str(String::new()))),
            Stmt::Delete(name, key) => {
                let k = self.eval(key).map(|v| v.text()).unwrap_or_default();
                if let Some(Cell::Array(a)) = self.vars.get_mut(name) {
                    a.remove(&k);
                }
                Flow::Normal
            }
        }
    }

    fn set_record(&mut self, line: &str) {
        let fs = self.get("FS").text();
        let parts = split_text(line, &fs);
        self.fields = Vec::with_capacity(parts.len() + 1);
        self.fields.push(line.to_string());
        self.fields.extend(parts);
        self.set("NF", Val::Num((self.fields.len() - 1) as f64));
    }
}

fn split_text(s: &str, sep: &str) -> Vec<String> {
    if sep == " " {
        s.split_whitespace().map(|x| x.to_string()).collect()
    } else if sep.chars().count() == 1 {
        let c = sep.chars().next().unwrap();
        s.split(c).map(|x| x.to_string()).collect()
    } else if sep.is_empty() {
        s.chars().map(|c| c.to_string()).collect()
    } else if let Ok(re) = Regex::new(sep, Mode::Ere) {
        let mut out = Vec::new();
        let mut from = 0usize;
        while from <= s.len() {
            match re.find_at(s, from) {
                Some(caps) => {
                    let byte = char_ranges_to_bytes(s, &caps);
                    match byte.first().copied().flatten() {
                        Some((a, b)) if b > a => {
                            out.push(s[from..a].to_string());
                            from = b;
                        }
                        _ => break,
                    }
                }
                None => break,
            }
        }
        out.push(s[from..].to_string());
        out
    } else {
        vec![s.to_string()]
    }
}

fn substitute_all(re: &Regex, text: &str, repl: &str, global: bool) -> (String, usize) {
    let mut out = String::new();
    let mut from = 0usize;
    let mut count = 0usize;
    while from <= text.len() {
        let Some(caps) = re.find_at(text, from) else { break };
        let ranges = char_ranges_to_bytes(text, &caps);
        let Some(Some((a, b))) = ranges.first().copied() else { break };
        out.push_str(&text[from..a]);
        let mut rep = String::new();
        let mut chars = repl.chars().peekable();
        while let Some(c) = chars.next() {
            if c == '&' {
                rep.push_str(&text[a..b]);
            } else if c == '\\' && chars.peek() == Some(&'&') {
                chars.next();
                rep.push('&');
            } else {
                rep.push(c);
            }
        }
        out.push_str(&rep);
        count += 1;
        from = b;
        if !global || b == a {
            if b == a && from < text.len() {
                let ch = text[from..].chars().next().unwrap();
                out.push(ch);
                from += ch.len_utf8();
            } else {
                break;
            }
        }
    }
    out.push_str(&text[from.min(text.len())..]);
    (out, count)
}

fn format_printf(fmt: &str, args: &[Val]) -> String {
    let bytes = fmt.as_bytes();
    let mut out = String::new();
    let mut i = 0usize;
    let mut ai = 0usize;
    while i < bytes.len() {
        if bytes[i] != b'%' {
            out.push(bytes[i] as char);
            i += 1;
            continue;
        }
        i += 1;
        if i < bytes.len() && bytes[i] == b'%' {
            out.push('%');
            i += 1;
            continue;
        }
        let mut left = false;
        let mut zero = false;
        while i < bytes.len() && matches!(bytes[i], b'-' | b'+' | b' ' | b'0') {
            match bytes[i] {
                b'-' => left = true,
                b'0' => zero = true,
                _ => {}
            }
            i += 1;
        }
        let mut width = String::new();
        let mut precision = String::new();
        while i < bytes.len() && (bytes[i].is_ascii_digit()) {
            width.push(bytes[i] as char);
            i += 1;
        }
        if i < bytes.len() && bytes[i] == b'.' {
            i += 1;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                precision.push(bytes[i] as char);
                i += 1;
            }
        }
        if i >= bytes.len() {
            break;
        }
        let spec = bytes[i] as char;
        i += 1;
        let v = args.get(ai).cloned().unwrap_or(Val::Num(0.0));
        ai += 1;
        let w: usize = width.parse().unwrap_or(0);
        let p: usize = precision.parse().unwrap_or(6);
        let text = match spec {
            's' => v.text(),
            'd' | 'i' => (v.num() as i64).to_string(),
            'c' => char::from_u32(v.num() as u32).unwrap_or('\0').to_string(),
            'f' => format!("{:.*}", p, v.num()),
            'e' | 'E' => format!("{:.*e}", p, v.num()),
            'g' | 'G' => {
                let s = format!("{:.*}", p, v.num());
                s.trim_end_matches('0').trim_end_matches('.').to_string()
            }
            'o' => format!("{:o}", v.num() as i64),
            'x' => format!("{:x}", v.num() as i64),
            'X' => format!("{:X}", v.num() as i64),
            _ => spec.to_string(),
        };
        if text.len() < w {
            let pad = w - text.len();
            if left {
                out.push_str(&text);
                out.push_str(&" ".repeat(pad));
            } else {
                if zero && matches!(spec, 'd' | 'i' | 'o' | 'x' | 'X' | 'f' | 'e' | 'E' | 'g' | 'G') {
                    out.push_str(&"0".repeat(pad));
                } else {
                    out.push_str(&" ".repeat(pad));
                }
                out.push_str(&text);
            }
        } else {
            out.push_str(&text);
        }
    }
    out
}

fn parse_args() -> Result<(String, Vec<String>, Vec<(String, String)>), String> {
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|s| s.to_string_lossy().into_owned())
        .collect();
    let mut program: Option<String> = None;
    let mut files = Vec::new();
    let mut vars = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let a = args[i].clone();
        match a.as_str() {
            "--help" => {
                print!("{HELP}");
                std::process::exit(0);
            }
            "--version" => {
                println!("{VERSION}");
                std::process::exit(0);
            }
            "--" => {
                i += 1;
                while i < args.len() {
                    files.push(args[i].clone());
                    i += 1;
                }
                break;
            }
            "-F" => {
                i += 1;
                if i >= args.len() {
                    return Err("option requires an argument -- F".into());
                }
                vars.push(("FS".into(), args[i].clone()));
            }
            "-v" => {
                i += 1;
                if i + 1 >= args.len() {
                    return Err("option requires an argument -- v".into());
                }
                vars.push((args[i].clone(), args[i + 1].clone()));
                i += 1;
            }
            _ if a.starts_with("-F") && a.len() > 2 => vars.push(("FS".into(), a[2..].to_string())),
            _ if a.starts_with("-v") && a.len() > 2 => {
                let body = &a[2..];
                if let Some((k, v)) = body.split_once('=') {
                    vars.push((k.to_string(), v.to_string()));
                }
            }
            _ if a.starts_with('-') && a.len() > 1 => return Err(format!("invalid option -- '{}'", &a[1..])),
            _ => {
                if program.is_none() {
                    program = Some(a);
                } else {
                    files.push(a);
                }
            }
        }
        i += 1;
    }
    Ok((program.ok_or("no program specified")?, files, vars))
}

fn main() {
    let (program, files, vars) = match parse_args() {
        Ok(v) => v,
        Err(e) => {
            eprintln!("awk: {e}");
            std::process::exit(2);
        }
    };
    let toks = match Lexer::new(&program).tokenize() {
        Ok(t) => t,
        Err(e) => {
            eprintln!("awk: {e}");
            std::process::exit(2);
        }
    };
    let mut parser = Parser::new(toks);
    let rules = match parser.parse_program() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("awk: syntax error: {e}");
            std::process::exit(2);
        }
    };
    let mut interp = Interp::new();
    for rule in &rules {
        if let Rule::Function(name, params, body) = rule {
            interp.funcs.insert(name.clone(), (params.clone(), body.clone()));
        }
    }
    for (k, v) in &vars {
        interp.set(k, Val::Str(v.clone()));
    }

    // BEGIN rules
    for (idx, rule) in rules.iter().enumerate() {
        if let Rule::Begin(body) = rule {
            let flow = interp.exec_block(body);
            if let Flow::Exit(code) = flow {
                interp.exit_code = code;
                let _ = io::stdout().write_all(&interp.output);
                std::process::exit(code);
            }
        }
        let _ = idx;
    }

    let mut nr = 0usize;
    if files.is_empty() {
        let mut input = String::new();
        io::stdin().read_to_string(&mut input).ok();
        process_input(&mut interp, &rules, &input, "", &mut nr);
    } else {
        for path in &files {
            let input = match fs::read_to_string(path) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("awk: {}: {}", path, e);
                    interp.exit_code = 2;
                    continue;
                }
            };
            process_input(&mut interp, &rules, &input, path, &mut nr);
            if interp.exit_code != 0 {
                break;
            }
        }
    }

    // END rules
    for rule in &rules {
        if let Rule::End(body) = rule {
            let flow = interp.exec_block(body);
            if let Flow::Exit(code) = flow {
                interp.exit_code = code;
            }
        }
    }
    let stdout = io::stdout();
    let mut out = stdout.lock();
    let _ = out.write_all(&interp.output);
    let _ = out.flush();
    std::process::exit(interp.exit_code);
}

fn process_input(interp: &mut Interp, rules: &[Rule], input: &str, name: &str, nr: &mut usize) {
    let rs = interp.get("RS").text();
    let delim = rs.chars().next().unwrap_or('\n');
    let mut records: Vec<String> = input.split(delim).map(|s| s.to_string()).collect();
    if input.ends_with(delim) && records.last().is_some_and(|s| s.is_empty()) {
        records.pop();
    }
    let mut fnr = 0usize;
    for line in records {
        *nr += 1;
        fnr += 1;
        interp.set("NR", Val::Num(*nr as f64));
        interp.set("FNR", Val::Num(fnr as f64));
        interp.set("FILENAME", Val::Str(name.to_string()));
        interp.set_record(&line);
        let mut exit_flow = false;
        for (idx, rule) in rules.iter().enumerate() {
            let (pattern, body) = match rule {
                Rule::Pattern(p, body) => (p.clone(), body),
                Rule::Range(start, end, body) => {
                    let active = *interp.in_range.get(&idx).unwrap_or(&false);
                    let on = if active {
                        let done = interp.eval(end).map(|v| v.truthy()).unwrap_or(false);
                        if done {
                            interp.in_range.insert(idx, false);
                        }
                        true
                    } else if interp.eval(start).map(|v| v.truthy()).unwrap_or(false) {
                        let done = interp.eval(end).map(|v| v.truthy()).unwrap_or(false);
                        if !done {
                            interp.in_range.insert(idx, true);
                        }
                        true
                    } else {
                        false
                    };
                    if !on {
                        continue;
                    }
                    (None, body)
                }
                _ => continue,
            };
            let matched = match &pattern {
                None => true,
                Some(Expr::Regex(r)) => Regex::new(r, Mode::Ere)
                    .map(|re| re.is_match(&line))
                    .unwrap_or(false),
                Some(e) => interp.eval(e).map(|v| v.truthy()).unwrap_or(false),
            };
            if matched {
                match interp.exec_block(body) {
                    Flow::Next | Flow::Break | Flow::Continue => break,
                    Flow::Exit(code) => {
                        interp.exit_code = code;
                        exit_flow = true;
                        break;
                    }
                    Flow::Return(v) => {
                        interp.set("__return", v);
                        break;
                    }
                    Flow::Normal => {}
                }
            }
        }
        if exit_flow {
            break;
        }
    }
}
