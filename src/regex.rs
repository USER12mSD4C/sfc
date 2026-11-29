//! Self-contained regular expression engine used by the SFC text tools.
//!
//! Supports the constructs needed by grep/sed/awk: BRE, ERE and Perl modes,
//! alternation, grouping (including non-capturing groups), capture groups,
//! back references, bounded and unbounded quantifiers (greedy or lazy),
//! character classes (including POSIX classes), anchors, word boundaries,
//! inline case-insensitive flags and zero-width lookaround assertions.
//! No external regex crate.

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Bre,
    Ere,
    /// ERE-like syntax plus Perl zero-width assertions (`(?=...)`, `(?<=...)`).
    Perl,
}

#[derive(Clone)]
enum ClassItem {
    Char(char),
    Range(char, char),
    Posix(Posix),
}

#[derive(Clone)]
struct CharClass {
    negate: bool,
    items: Vec<ClassItem>,
}

#[derive(Clone, Copy)]
enum Posix {
    Alnum,
    Alpha,
    Blank,
    Cntrl,
    Digit,
    Graph,
    Lower,
    Print,
    Punct,
    Space,
    Upper,
    Xdigit,
}

impl Posix {
    fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "alnum" => Self::Alnum,
            "alpha" => Self::Alpha,
            "blank" => Self::Blank,
            "cntrl" => Self::Cntrl,
            "digit" => Self::Digit,
            "graph" => Self::Graph,
            "lower" => Self::Lower,
            "print" => Self::Print,
            "punct" => Self::Punct,
            "space" => Self::Space,
            "upper" => Self::Upper,
            "xdigit" => Self::Xdigit,
            _ => return None,
        })
    }

    fn matches(self, c: char) -> bool {
        match self {
            Self::Alnum => c.is_ascii_alphanumeric(),
            Self::Alpha => c.is_ascii_alphabetic(),
            Self::Blank => c == ' ' || c == '\t',
            Self::Cntrl => c.is_ascii_control(),
            Self::Digit => c.is_ascii_digit(),
            Self::Graph => c.is_ascii_graphic(),
            Self::Lower => c.is_ascii_lowercase(),
            Self::Print => c.is_ascii_graphic() || c == ' ',
            Self::Punct => c.is_ascii_punctuation(),
            Self::Space => c.is_ascii_whitespace(),
            Self::Upper => c.is_ascii_uppercase(),
            Self::Xdigit => c.is_ascii_hexdigit(),
        }
    }
}

impl CharClass {
    fn matches(&self, c: char) -> bool {
        let hit = self.items.iter().any(|item| match item {
            ClassItem::Char(x) => *x == c,
            ClassItem::Range(a, b) => *a <= c && c <= *b,
            ClassItem::Posix(p) => p.matches(c),
        });
        hit != self.negate
    }

    /// Case-insensitive matching for inline `(?i)` scopes. ASCII letters in
    /// explicit items and ranges are folded on both sides. POSIX classes keep
    /// their own definition, matching PCRE's behaviour (`[[:upper:]]` stays
    /// uppercase-only even under `(?i)`).
    fn matches_ci(&self, c: char) -> bool {
        let lower = c.to_ascii_lowercase();
        let hit = self.items.iter().any(|item| match item {
            ClassItem::Char(x) => x.to_ascii_lowercase() == lower,
            ClassItem::Range(a, b) => {
                let lo = a.to_ascii_lowercase();
                let hi = b.to_ascii_lowercase();
                lo <= lower && lower <= hi
            }
            ClassItem::Posix(p) => p.matches(c),
        });
        hit != self.negate
    }
}

#[derive(Clone)]
enum Ast {
    Empty,
    Lit(char),
    Any,
    Class(CharClass),
    Bol,
    Eol,
    WordBoundary(bool),
    Backref(usize),
    Concat(Vec<Ast>),
    Alt(Vec<Ast>),
    Repeat(Box<Ast>, usize, Option<usize>, bool),
    Group(usize, Box<Ast>),
    /// Case sensitivity scope introduced by an inline `(?i)` / `(?-i)`.
    Case(Box<Ast>, bool),
    /// Zero-width assertions: the compiled sub-expression must match at the
    /// current position without consuming any input.
    LookAhead(Regex),
    LookBehind(Regex),
    NegLookAhead(Regex),
    NegLookBehind(Regex),
    /// PCRE `\K`: reset the start of the overall match to this position.
    ResetStart,
}

#[derive(Clone)]
enum Inst {
    Char(char),
    CharNoCase(char),
    Any,
    Class(CharClass),
    ClassNoCase(CharClass),
    Bol,
    Eol,
    WordBoundary(bool),
    Save(usize),
    Split(usize, usize),
    Loop(usize, usize, usize, bool),
    Jump(usize),
    Backref(usize),
    BackrefNoCase(usize),
    LookAhead(Regex),
    LookBehind(Regex),
    NegLookAhead(Regex),
    NegLookBehind(Regex),
    ResetStart,
    Match,
}

/// Capture slots: a zero-width start/end mark per slot, paired by group.
type Caps = Vec<Option<(usize, usize)>>;

/// A compiled regular expression.
#[derive(Clone)]
pub struct Regex {
    prog: Vec<Inst>,
    ngroups: usize,
    ncaps: usize,
    /// Upper bound on the number of characters the expression can consume.
    /// Used to bound the starting positions tried by lookbehind.
    max_width: usize,
    /// POSIX ERE/BRE select the longest match at the leftmost start; Perl
    /// mode keeps the traditional first-match (leftmost-first) behaviour.
    posix: bool,
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

struct Parser {
    chars: Vec<char>,
    pos: usize,
    mode: Mode,
    groups: usize,
    /// Current inline case-insensitivity state (Perl mode only).
    ci: bool,
}

impl Parser {
    fn new(pattern: &str, mode: Mode) -> Self {
        Self {
            chars: pattern.chars().collect(),
            pos: 0,
            mode,
            groups: 0,
            ci: false,
        }
    }

    /// Recognise `(?i)`, `(?-i)` and their scoped forms `(?i:...)` /
    /// `(?-i:...)`. Called with `pos` just after the opening `(`.
    /// Returns `(case_insensitive, scoped)`.
    fn inline_flag(&self) -> Option<(bool, bool)> {
        if self.peek() != Some('?') {
            return None;
        }
        match self.chars.get(self.pos + 1).copied() {
            Some('i') => match self.chars.get(self.pos + 2).copied() {
                Some(')') => Some((true, false)),
                Some(':') => Some((true, true)),
                _ => None,
            },
            Some('-') if self.chars.get(self.pos + 2) == Some(&'i') => {
                match self.chars.get(self.pos + 3).copied() {
                    Some(')') => Some((false, false)),
                    Some(':') => Some((false, true)),
                    _ => None,
                }
            }
            _ => None,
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

    fn parse(&mut self) -> Result<Ast, String> {
        let ast = self.parse_alt()?;
        Ok(ast)
    }

    fn parse_alt(&mut self) -> Result<Ast, String> {
        let mut branches = vec![self.parse_concat()?];
        loop {
            let is_alt = match self.mode {
                Mode::Ere | Mode::Perl => self.peek() == Some('|'),
                Mode::Bre => self.peek() == Some('\\') && self.chars.get(self.pos + 1) == Some(&'|'),
            };
            if !is_alt {
                break;
            }
            self.pos += if self.mode == Mode::Bre { 2 } else { 1 };
            branches.push(self.parse_concat()?);
        }
        if branches.len() == 1 {
            Ok(branches.remove(0))
        } else {
            Ok(Ast::Alt(branches))
        }
    }

    fn parse_concat(&mut self) -> Result<Ast, String> {
        let mut items = Vec::new();
        loop {
            let c = match self.peek() {
                Some(c) => c,
                None => break,
            };
            let stops = match self.mode {
                Mode::Ere | Mode::Perl => c == '|' || c == ')',
                Mode::Bre => {
                    c == ')'
                        || (c == '\\' && self.chars.get(self.pos + 1) == Some(&'|'))
                        || (c == '\\' && self.chars.get(self.pos + 1) == Some(&')'))
                }
            };
            if stops {
                break;
            }
            items.push(self.parse_repeat()?);
        }
        if items.is_empty() {
            Ok(Ast::Empty)
        } else if items.len() == 1 {
            Ok(items.remove(0))
        } else {
            Ok(Ast::Concat(items))
        }
    }

    fn parse_repeat(&mut self) -> Result<Ast, String> {
        let atom = self.parse_atom()?;
        let mut quant: Option<(usize, Option<usize>)> = None;
        match self.mode {
            Mode::Ere | Mode::Perl => match self.peek() {
                Some('*') => {
                    self.pos += 1;
                    quant = Some((0, None));
                }
                Some('+') => {
                    self.pos += 1;
                    quant = Some((1, None));
                }
                Some('?') => {
                    self.pos += 1;
                    quant = Some((0, Some(1)));
                }
                Some('{') => {
                    if let Some((next, m, n)) = parse_interval(&self.chars, self.pos) {
                        self.pos = next;
                        quant = Some((m, n));
                    }
                }
                _ => {}
            },
            Mode::Bre => match (self.peek(), self.chars.get(self.pos + 1)) {
                (Some('*'), _) => {
                    self.pos += 1;
                    quant = Some((0, None));
                }
                (Some('\\'), Some('+')) => {
                    self.pos += 2;
                    quant = Some((1, None));
                }
                (Some('\\'), Some('?')) => {
                    self.pos += 2;
                    quant = Some((0, Some(1)));
                }
                (Some('\\'), Some('{')) => {
                    if let Some((next, m, n)) = parse_interval(&self.chars, self.pos + 1) {
                        self.pos = next;
                        quant = Some((m, n));
                    }
                }
                _ => {}
            },
        }
        let Some((min, max)) = quant else {
            return Ok(atom);
        };
        let greedy = if self.peek() == Some('?')
            && matches!(self.mode, Mode::Ere | Mode::Perl)
        {
            self.pos += 1;
            false
        } else {
            true
        };
        Ok(Ast::Repeat(Box::new(atom), min, max, greedy))
    }

    fn parse_atom(&mut self) -> Result<Ast, String> {
        let c = self.next().ok_or("unexpected end of pattern")?;
        let ast = match c {
            '^' => Ast::Bol,
            '$' if self.peek().is_none() || matches!(self.mode, Mode::Ere | Mode::Perl) => {
                Ast::Eol
            }
            '.' => Ast::Any,
            '[' => Ast::Class(self.parse_class()?),
            '(' if self.mode == Mode::Perl
                && self.peek() == Some('?')
                && (self.chars.get(self.pos + 1) == Some(&'=')
                    || self.chars.get(self.pos + 1) == Some(&'!')) =>
            {
                // (?=...) / (?!...) — positive/negative lookahead.
                let neg = self.chars.get(self.pos + 1) == Some(&'!');
                self.pos += 2;
                let inner = self.parse_alt()?;
                if self.next() != Some(')') {
                    return Err("unmatched lookahead assertion".to_string());
                }
                let sub = Regex::compile_ast(&inner, 2 * (self.groups + 1), self.mode);
                if neg { Ast::NegLookAhead(sub) } else { Ast::LookAhead(sub) }
            }
            '(' if self.mode == Mode::Perl
                && self.peek() == Some('?')
                && self.chars.get(self.pos + 1) == Some(&'<')
                && (self.chars.get(self.pos + 2) == Some(&'=')
                    || self.chars.get(self.pos + 2) == Some(&'!')) =>
            {
                // (?<=...) / (?<!...) — positive/negative lookbehind.
                let neg = self.chars.get(self.pos + 2) == Some(&'!');
                self.pos += 3;
                let inner = self.parse_alt()?;
                if self.next() != Some(')') {
                    return Err("unmatched lookbehind assertion".to_string());
                }
                let sub = Regex::compile_ast(&inner, 2 * (self.groups + 1), self.mode);
                if neg { Ast::NegLookBehind(sub) } else { Ast::LookBehind(sub) }
            }
            '(' if self.mode == Mode::Perl && self.inline_flag().is_some() => {
                let (ci, scoped) = self.inline_flag().unwrap();
                let negated = self.chars.get(self.pos + 1) == Some(&'-');
                // Consume `?`, the optional `-`, `i` and `)` or `:`.
                self.pos += if negated { 4 } else { 3 };
                if scoped {
                    let outer = self.ci;
                    self.ci = ci;
                    let inner = self.parse_alt()?;
                    if self.next() != Some(')') {
                        return Err("unmatched inline flag group".to_string());
                    }
                    self.ci = outer;
                    Ast::Case(Box::new(inner), ci)
                } else {
                    self.ci = ci;
                    Ast::Empty
                }
            }
            '(' if self.mode == Mode::Perl
                && self.peek() == Some('?')
                && self.chars.get(self.pos + 1) == Some(&':') =>
            {
                // (?:...) groups for matching but allocates no capture slot.
                self.pos += 2;
                let inner = self.parse_alt()?;
                if self.next() != Some(')') {
                    return Err("unmatched '(?:'".to_string());
                }
                inner
            }
            '(' if matches!(self.mode, Mode::Ere | Mode::Perl) => {
                self.groups += 1;
                let g = self.groups;
                let inner = self.parse_alt()?;
                if self.next() != Some(')') {
                    return Err("unmatched '('".to_string());
                }
                Ast::Group(g, Box::new(inner))
            }
            ')' if matches!(self.mode, Mode::Ere | Mode::Perl) => {
                return Err("unmatched ')'".to_string())
            }
            '\\' => self.parse_escape()?,
            other => Ast::Lit(other),
        };
        // Each Perl atom carries its own case-mode so `(?-i)` can undo an
        // earlier `(?i)`, including inside groups and lookaround sub-expressions.
        Ok(if self.mode == Mode::Perl {
            Ast::Case(Box::new(ast), self.ci)
        } else {
            ast
        })
    }

    fn parse_escape(&mut self) -> Result<Ast, String> {
        let c = self.next().ok_or("trailing backslash")?;
        let ast = match c {
            'd' => Ast::Class(CharClass {
                negate: false,
                items: vec![ClassItem::Posix(Posix::Digit)],
            }),
            'D' => Ast::Class(CharClass {
                negate: true,
                items: vec![ClassItem::Posix(Posix::Digit)],
            }),
            'w' => Ast::Class(CharClass {
                negate: false,
                items: vec![ClassItem::Char('_'), ClassItem::Posix(Posix::Alnum)],
            }),
            'W' => Ast::Class(CharClass {
                negate: true,
                items: vec![ClassItem::Char('_'), ClassItem::Posix(Posix::Alnum)],
            }),
            's' => Ast::Class(CharClass {
                negate: false,
                items: vec![ClassItem::Posix(Posix::Space)],
            }),
            'S' => Ast::Class(CharClass {
                negate: true,
                items: vec![ClassItem::Posix(Posix::Space)],
            }),
            'b' => Ast::WordBoundary(false),
            'B' => Ast::WordBoundary(true),
            'K' if self.mode == Mode::Perl => Ast::ResetStart,
            'n' => Ast::Lit('\n'),
            't' => Ast::Lit('\t'),
            'r' => Ast::Lit('\r'),
            'f' => Ast::Lit('\x0c'),
            'v' => Ast::Lit('\x0b'),
            '1'..='9' => Ast::Backref(c as usize - '0' as usize),
            '(' if self.mode == Mode::Bre => {
                self.groups += 1;
                let g = self.groups;
                let inner = self.parse_alt()?;
                if self.next() != Some('\\') || self.next() != Some(')') {
                    return Err("unmatched \\(".to_string());
                }
                Ast::Group(g, Box::new(inner))
            }
            ')' if self.mode == Mode::Bre => return Err("unmatched \\)".to_string()),
            other => Ast::Lit(other),
        };
        Ok(ast)
    }

    fn parse_class(&mut self) -> Result<CharClass, String> {
        let mut negate = false;
        if self.peek() == Some('^') {
            negate = true;
            self.pos += 1;
        }
        let mut items = Vec::new();
        if self.peek() == Some(']') {
            items.push(ClassItem::Char(']'));
            self.pos += 1;
        }
        while let Some(c) = self.peek() {
            if c == ']' {
                self.pos += 1;
                return Ok(CharClass { negate, items });
            }
            if c == '[' && self.chars.get(self.pos + 1) == Some(&':') {
                let rest: String = self.chars[self.pos + 2..].iter().collect();
                if let Some(end) = rest.find(":]") {
                    let name = &rest[..end];
                    let p = Posix::parse(name)
                        .ok_or_else(|| format!("invalid character class '{name}'"))?;
                    self.pos += 4 + end;
                    items.push(ClassItem::Posix(p));
                    continue;
                }
            }
            let start = self.class_char()?;
            if self.peek() == Some('-') && self.chars.get(self.pos + 1) != Some(&']') {
                self.pos += 1;
                let end = self.class_char()?;
                items.push(ClassItem::Range(start, end));
            } else {
                items.push(ClassItem::Char(start));
            }
        }
        Err("unterminated character class".to_string())
    }

    fn class_char(&mut self) -> Result<char, String> {
        let c = self.next().ok_or("unterminated character class")?;
        if c == '\\' {
            let e = self.next().ok_or("trailing backslash in class")?;
            Ok(match e {
                'n' => '\n',
                't' => '\t',
                'r' => '\r',
                other => other,
            })
        } else {
            Ok(c)
        }
    }
}

fn parse_interval(chars: &[char], mut pos: usize) -> Option<(usize, usize, Option<usize>)> {
    // chars[pos] == '{'
    pos += 1;
    let start = pos;
    while pos < chars.len() && chars[pos].is_ascii_digit() {
        pos += 1;
    }
    if pos == start {
        return None;
    }
    let min: usize = chars[start..pos].iter().collect::<String>().parse().ok()?;
    let max = if chars.get(pos) == Some(&',') {
        pos += 1;
        let s2 = pos;
        while pos < chars.len() && chars[pos].is_ascii_digit() {
            pos += 1;
        }
        if pos == s2 {
            None
        } else {
            Some(chars[s2..pos].iter().collect::<String>().parse().ok()?)
        }
    } else {
        Some(min)
    };
    // In BRE the closing brace of an interval is escaped (`\{2\}`); in ERE
    // and Perl mode it is a plain `}`.
    if chars.get(pos) == Some(&'}') {
        pos += 1;
    } else if chars.get(pos) == Some(&'\\') && chars.get(pos + 1) == Some(&'}') {
        pos += 2;
    } else {
        return None;
    }
    Some((pos, min, max))
}

struct Compiler {
    prog: Vec<Inst>,
    marks: usize,
    cap_base: usize,
    ci: bool,
}

impl Compiler {
    fn emit(&mut self, ast: &Ast) -> usize {
        match ast {
            Ast::Empty => self.prog.len(),
            Ast::Case(child, ci) => {
                let old = self.ci;
                self.ci = *ci;
                let p = self.emit(child);
                self.ci = old;
                p
            }
            Ast::Lit(c) => {
                let p = self.prog.len();
                let inst = if self.ci {
                    Inst::CharNoCase(*c)
                } else {
                    Inst::Char(*c)
                };
                self.prog.push(inst);
                p
            }
            Ast::Any => {
                let p = self.prog.len();
                self.prog.push(Inst::Any);
                p
            }
            Ast::Class(c) => {
                let p = self.prog.len();
                let inst = if self.ci {
                    Inst::ClassNoCase(c.clone())
                } else {
                    Inst::Class(c.clone())
                };
                self.prog.push(inst);
                p
            }
            Ast::Bol => {
                let p = self.prog.len();
                self.prog.push(Inst::Bol);
                p
            }
            Ast::Eol => {
                let p = self.prog.len();
                self.prog.push(Inst::Eol);
                p
            }
            Ast::WordBoundary(n) => {
                let p = self.prog.len();
                self.prog.push(Inst::WordBoundary(*n));
                p
            }
            Ast::Backref(n) => {
                let p = self.prog.len();
                let inst = if self.ci {
                    Inst::BackrefNoCase(*n)
                } else {
                    Inst::Backref(*n)
                };
                self.prog.push(inst);
                p
            }
            Ast::LookAhead(sub) => {
                let p = self.prog.len();
                self.prog.push(Inst::LookAhead(sub.clone()));
                p
            }
            Ast::LookBehind(sub) => {
                let p = self.prog.len();
                self.prog.push(Inst::LookBehind(sub.clone()));
                p
            }
            Ast::NegLookAhead(sub) => {
                let p = self.prog.len();
                self.prog.push(Inst::NegLookAhead(sub.clone()));
                p
            }
            Ast::NegLookBehind(sub) => {
                let p = self.prog.len();
                self.prog.push(Inst::NegLookBehind(sub.clone()));
                p
            }
            Ast::ResetStart => {
                let p = self.prog.len();
                self.prog.push(Inst::ResetStart);
                p
            }
            Ast::Concat(items) => {
                let mut first = self.prog.len();
                let mut started = false;
                for item in items {
                    let p = self.emit(item);
                    if !started {
                        first = p;
                        started = true;
                    }
                }
                first
            }
            Ast::Alt(branches) => self.emit_alt(branches),
            Ast::Repeat(child, min, max, greedy) => {
                let mut first = self.prog.len();
                let mut started = false;
                for _ in 0..*min {
                    let p = self.emit(child);
                    if !started {
                        first = p;
                        started = true;
                    }
                }
                match max {
                    Some(n) => {
                        for _ in *min..*n {
                            let sp = self.prog.len();
                            self.prog.push(Inst::Split(0, 0));
                            let body = self.emit(child);
                            if !started {
                                first = sp;
                                started = true;
                            }
                            let after = self.prog.len();
                            if *greedy {
                                self.prog[sp] = Inst::Split(body, after);
                            } else {
                                self.prog[sp] = Inst::Split(after, body);
                            }
                        }
                    }
                    None => {
                        let mark = self.cap_base + self.marks;
                        self.marks += 1;
                        let sp = self.prog.len();
                        self.prog.push(Inst::Loop(0, 0, mark, *greedy));
                        if !started {
                            first = sp;
                        }
                        let body = self.emit(child);
                        self.prog.push(Inst::Jump(sp));
                        let after = self.prog.len();
                        self.prog[sp] = Inst::Loop(body, after, mark, *greedy);
                    }
                }
                first
            }
            Ast::Group(g, child) => {
                let p = self.prog.len();
                self.prog.push(Inst::Save(2 * g));
                self.emit(child);
                self.prog.push(Inst::Save(2 * g + 1));
                p
            }
        }
    }

    fn emit_alt(&mut self, branches: &[Ast]) -> usize {
        if branches.len() == 1 {
            return self.emit(&branches[0]);
        }
        let first_split = self.prog.len();
        let mut jumps = Vec::new();
        let mut first = first_split;
        for (i, branch) in branches[..branches.len() - 1].iter().enumerate() {
            let sp = self.prog.len();
            self.prog.push(Inst::Split(0, 0));
            if i == 0 {
                first = sp;
            }
            let body = self.emit(branch);
            let j = self.prog.len();
            self.prog.push(Inst::Jump(0));
            self.prog[sp] = Inst::Split(body, j + 1);
            jumps.push(j);
        }
        self.emit(branches.last().unwrap());
        let end = self.prog.len();
        for j in jumps {
            self.prog[j] = Inst::Jump(end);
        }
        let _ = first_split;
        first
    }
}

/// Conservative upper bound on how many characters an expression can eat.
/// Lookaround is zero-width; unbounded repeats and back references are
/// treated as unbounded so lookbehind still tries every possible start.
fn ast_max_width(ast: &Ast) -> usize {
    match ast {
        Ast::Empty | Ast::Bol | Ast::Eol | Ast::WordBoundary(_)
        | Ast::LookAhead(_) | Ast::LookBehind(_)
        | Ast::NegLookAhead(_) | Ast::NegLookBehind(_) | Ast::ResetStart => 0,
        Ast::Lit(_) | Ast::Any | Ast::Class(_) => 1,
        Ast::Backref(_) => usize::MAX,
        Ast::Concat(items) => items
            .iter()
            .fold(0usize, |sum, item| sum.saturating_add(ast_max_width(item))),
        Ast::Alt(branches) => branches
            .iter()
            .map(ast_max_width)
            .max()
            .unwrap_or(0),
        Ast::Group(_, child) | Ast::Case(child, _) => ast_max_width(child),
        Ast::Repeat(child, _, max, _) => match max {
            Some(n) => ast_max_width(child).saturating_mul(*n),
            None => usize::MAX,
        },
    }
}

impl Regex {
    /// Compile `pattern`.  Invalid patterns return an error string.
    pub fn new(pattern: &str, mode: Mode) -> Result<Self, String> {
        let mut parser = Parser::new(pattern, mode);
        let ast = parser.parse()?;
        let cap_base = 2 * (parser.groups + 1);
        let mut re = Self::compile_ast(&ast, cap_base, mode);
        re.ngroups = parser.groups;
        Ok(re)
    }

    /// Compile an already parsed expression.  `cap_base` is large enough to
    /// cover all capture slots the expression may write; lookaround
    /// sub-expressions reuse their parent's numbering.
    fn compile_ast(ast: &Ast, cap_base: usize, mode: Mode) -> Self {
        let max_width = ast_max_width(ast);
        let mut compiler = Compiler {
            prog: Vec::new(),
            marks: 0,
            cap_base,
            ci: false,
        };
        compiler.prog.push(Inst::Save(0));
        compiler.emit(ast);
        compiler.prog.push(Inst::Save(1));
        compiler.prog.push(Inst::Match);
        Self {
            prog: compiler.prog,
            ngroups: 0,
            ncaps: compiler.cap_base + compiler.marks,
            max_width,
            posix: matches!(mode, Mode::Ere | Mode::Bre),
        }
    }

    /// Compile a fixed literal string as a regex that matches it exactly.
    pub fn literal(text: &str) -> Self {
        Self::compile_ast(
            &Ast::Concat(text.chars().map(Ast::Lit).collect()),
            2,
            Mode::Ere,
        )
    }

    pub fn group_count(&self) -> usize {
        self.ngroups
    }

    pub fn is_match(&self, text: &str) -> bool {
        self.find(text).is_some()
    }

    /// Find the leftmost match, trying positions in order.  POSIX modes
    /// return the longest match at that start; Perl mode returns the first.
    /// Returns capture slots: slot 0 is the whole match, then one pair per
    /// group.
    pub fn find(&self, text: &str) -> Option<Vec<Option<(usize, usize)>>> {
        self.find_at(text, 0)
    }

    pub fn find_at(&self, text: &str, start: usize) -> Option<Vec<Option<(usize, usize)>>> {
        let chars: Vec<char> = text.chars().collect();
        for pos in start.min(chars.len())..=chars.len() {
            if let Some(caps) = self.run(&chars, pos) {
                return Some(caps);
            }
        }
        None
    }

    fn run(&self, chars: &[char], start: usize) -> Option<Vec<Option<(usize, usize)>>> {
        self.run_to(chars, start, None)
    }

    /// Run the VM from `start`.  When `required_end` is set, only paths that
    /// finish exactly there succeed; this is how lookbehind anchors a match
    /// to the current position.
    ///
    /// POSIX ERE/BRE enumerate every path from `start` and keep the longest
    /// match; ties keep the path found first (alternation branch order).
    /// Perl mode returns the first match, preserving leftmost-first semantics.
    fn run_to(
        &self,
        chars: &[char],
        start: usize,
        required_end: Option<usize>,
    ) -> Option<Vec<Option<(usize, usize)>>> {
        let mut best: Option<(usize, Caps)> = None;
        let mut stack: Vec<(usize, usize, Caps)> = vec![(0, start, vec![None; self.ncaps])];
        let mut steps = 0usize;
        while let Some((pc, pos, mut c)) = stack.pop() {
            steps += 1;
            if steps > 4_000_000 {
                // Keep any match already found instead of losing it to the
                // step guard when a POSIX pattern has many equivalent paths.
                break;
            }
            match &self.prog[pc] {
                Inst::Char(ch) => {
                    if chars.get(pos) == Some(ch) {
                        stack.push((pc + 1, pos + 1, c));
                    }
                }
                Inst::CharNoCase(ch) => {
                    if chars
                        .get(pos)
                        .copied()
                        .is_some_and(|c| c.eq_ignore_ascii_case(ch))
                    {
                        stack.push((pc + 1, pos + 1, c));
                    }
                }
                Inst::Any => {
                    if pos < chars.len() && chars[pos] != '\n' {
                        stack.push((pc + 1, pos + 1, c));
                    }
                }
                Inst::Class(cls) => {
                    if chars.get(pos).copied().is_some_and(|ch| cls.matches(ch)) {
                        stack.push((pc + 1, pos + 1, c));
                    }
                }
                Inst::ClassNoCase(cls) => {
                    if chars.get(pos).copied().is_some_and(|ch| cls.matches_ci(ch)) {
                        stack.push((pc + 1, pos + 1, c));
                    }
                }
                Inst::Bol => {
                    if pos == 0 || chars.get(pos.wrapping_sub(1)) == Some(&'\n') {
                        stack.push((pc + 1, pos, c));
                    }
                }
                Inst::Eol => {
                    if pos == chars.len() || chars.get(pos) == Some(&'\n') {
                        stack.push((pc + 1, pos, c));
                    }
                }
                Inst::WordBoundary(neg) => {
                    let before = pos > 0 && is_word(chars[pos - 1]);
                    let after = pos < chars.len() && is_word(chars[pos]);
                    if (before != after) != *neg {
                        stack.push((pc + 1, pos, c));
                    }
                }
                Inst::Save(slot) => {
                    if *slot < c.len() {
                        c[*slot] = Some((pos, pos));
                    }
                    stack.push((pc + 1, pos, c));
                }
                Inst::Split(a, b) => {
                    stack.push((*b, pos, c.clone()));
                    stack.push((*a, pos, c));
                }
                Inst::Loop(body, exit, mark, greedy) => {
                    let stalled = c[*mark].map(|(p, _)| p) == Some(pos);
                    let mut body_caps = c.clone();
                    if !stalled {
                        body_caps[*mark] = Some((pos, pos));
                    }
                    if *greedy {
                        stack.push((*exit, pos, c));
                        if !stalled {
                            stack.push((*body, pos, body_caps));
                        }
                    } else {
                        if !stalled {
                            stack.push((*body, pos, body_caps));
                        }
                        stack.push((*exit, pos, c));
                    }
                }
                Inst::Jump(target) => {
                    stack.push((*target, pos, c));
                }
                Inst::LookAhead(sub) => {
                    if sub.run(chars, pos).is_some() {
                        stack.push((pc + 1, pos, c));
                    }
                }
                Inst::LookBehind(sub) => {
                    let earliest = pos.saturating_sub(sub.max_width);
                    let holds = (earliest..=pos)
                        .any(|start| sub.run_to(chars, start, Some(pos)).is_some());
                    if holds {
                        stack.push((pc + 1, pos, c));
                    }
                }
                Inst::NegLookAhead(sub) => {
                    if sub.run(chars, pos).is_none() {
                        stack.push((pc + 1, pos, c));
                    }
                }
                Inst::NegLookBehind(sub) => {
                    let earliest = pos.saturating_sub(sub.max_width);
                    let holds = (earliest..=pos)
                        .any(|start| sub.run_to(chars, start, Some(pos)).is_some());
                    if !holds {
                        stack.push((pc + 1, pos, c));
                    }
                }
                Inst::ResetStart => {
                    if !c.is_empty() {
                        c[0] = Some((pos, pos));
                    }
                    stack.push((pc + 1, pos, c));
                }
                Inst::Backref(n) | Inst::BackrefNoCase(n) => {
                    let no_case = matches!(self.prog[pc], Inst::BackrefNoCase(_));
                    let (Some((a, _)), Some((b, _))) = (
                        c.get(2 * n).copied().flatten(),
                        c.get(2 * n + 1).copied().flatten(),
                    ) else {
                        continue;
                    };
                    let len = b.saturating_sub(a);
                    let mut ok = true;
                    let mut k = 0;
                    while k < len {
                        let same = match (chars.get(a + k), chars.get(pos + k)) {
                            (Some(x), Some(y)) if no_case => x.eq_ignore_ascii_case(y),
                            (x, y) => x == y,
                        };
                        if !same {
                            ok = false;
                            break;
                        }
                        k += 1;
                    }
                    if ok {
                        stack.push((pc + 1, pos + len, c));
                    }
                }
                Inst::Match => {
                    if required_end.is_some_and(|end| end != pos) {
                        continue;
                    }
                    if !self.posix {
                        return Some(c);
                    }
                    let replace = match &best {
                        None => true,
                        Some((end, _)) => pos > *end,
                    };
                    if replace {
                        best = Some((pos, c));
                    }
                }
            }
        }
        best.map(|(_, caps)| caps)
    }
}

/// Return the byte ranges of a match and its groups in `text`.
pub fn char_ranges_to_bytes(text: &str, caps: &[Option<(usize, usize)>]) -> Vec<Option<(usize, usize)>> {
    let mut bounds: Vec<usize> = text.char_indices().map(|(i, _)| i).collect();
    bounds.push(text.len());
    (0..caps.len() / 2)
        .map(|g| match (caps[2 * g], caps[2 * g + 1]) {
            (Some((a, _)), Some((b, _))) if a <= b => Some((
                bounds.get(a).copied().unwrap_or(text.len()),
                bounds.get(b).copied().unwrap_or(text.len()),
            )),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basic_literal_and_anchors() {
        let re = Regex::new("hello", Mode::Bre).unwrap();
        assert!(re.is_match("hello world"), "literal failed");
        assert!(Regex::new("three$", Mode::Bre).unwrap().is_match("bar three"));
        assert!(Regex::new("^foo bar$", Mode::Bre).unwrap().is_match("foo bar"));
        let re = Regex::new("^hello$", Mode::Bre).unwrap();
        assert!(re.is_match("hello"));
        assert!(!re.is_match("hello world"));
    }

    #[test]
    fn groups_alternation_and_repeats() {
        for (pat, text) in [
            ("^(foo|bar)+$", "foobarfoo"),
            ("[[:digit:]]+", "abc123"),
            ("a{2,4}b", "aaaab"),
            ("a+?b", "aaab"),
            (r"(ab)\1", "abab"),
            (r"\bcat\b", "a cat here"),
        ] {
            let re = Regex::new(pat, Mode::Ere).unwrap_or_else(|e| panic!("{pat}: {e}"));
            assert!(re.is_match(text), "pattern {pat:?} should match {text:?}");
        }
        let caps = Regex::new("(foo|bar)", Mode::Ere).unwrap().find("bar").unwrap();
        assert_eq!(caps.len(), 4);
    }
}
