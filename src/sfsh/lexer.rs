use crate::sfsh::ast::{ParamOp, Word, WordPart};

/// A zero-copy character scanner over the remaining input.
///
/// Lookahead is a slice prefix check instead of cloning a `Peekable<Chars>`
/// iterator, which was the hottest allocation/branch in word scanning.
#[derive(Clone)]
struct Scanner<'a> {
    rest: &'a str,
}

impl<'a> Scanner<'a> {
    fn new(input: &'a str) -> Self {
        Self { rest: input }
    }

    fn peek(&self) -> Option<char> {
        self.rest.chars().next()
    }

    fn as_str(&self) -> &'a str {
        self.rest
    }

    /// Advance by a byte count. Only called with ASCII operator lengths.
    fn advance(&mut self, bytes: usize) {
        self.rest = &self.rest[bytes..];
    }
}

impl Iterator for Scanner<'_> {
    type Item = char;

    fn next(&mut self) -> Option<char> {
        let c = self.rest.chars().next()?;
        self.rest = &self.rest[c.len_utf8()..];
        Some(c)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    Word(Word),
    IoNumber(u32),
    Op(String),
    HereBody(String),
    Newline,
    Eof,
}

pub fn lex(input: &str) -> Vec<Token> {
    lex_with_extglob(input, true)
}

pub fn lex_with_extglob(input: &str, extglob: bool) -> Vec<Token> {
    let mut t = Vec::new();
    let mut cs = Scanner::new(input);
    let mut pending_heredocs: Vec<(bool, String)> = Vec::new();
    let mut expect_heredoc: Option<bool> = None;
    let mut in_cond = false;

    while let Some(c) = cs.peek() {
        if c == '\r' {
            cs.next();
            continue;
        }
        if c == '\n' {
            cs.next();

            if pending_heredocs.is_empty() {
                t.push(Token::Newline);
            } else {
                let pendings = std::mem::take(&mut pending_heredocs);

                for (strip, delim) in pendings {
                    let body = read_heredoc_body(&mut cs, &delim, strip);
                    t.push(Token::HereBody(body));
                }

                t.push(Token::Newline);
            }

            continue;
        }

        if c.is_whitespace() {
            cs.next();
            continue;
        }

        if c == '#' {
            while let Some(x) = cs.peek() {
                if x == '\n' {
                    break;
                }
                cs.next();
            }
            continue;
        }

        if starts_with_arith_command(&mut cs) {
            let raw = read_raw_arith_command(&mut cs);
            t.push(Token::Word(Word(vec![WordPart::SQuote(raw)])));
            continue;
        }
        if starts_with_procsub(&mut cs) {
            let w = read_word(&mut cs, extglob || in_cond);
            if !w.is_empty() {
                if let Some(strip) = expect_heredoc.take() {
                    let (delim, _quoted) = parse_heredoc_delim(&w);
                    pending_heredocs.push((strip, delim));
                }
                let parsed = if in_cond {
                    parse_word_cond(&w)
                } else {
                    parse_word(&w)
                };
                if w == "[[" {
                    in_cond = true;
                }
                if w == "]]" {
                    in_cond = false;
                }
                t.push(Token::Word(parsed));
            }
            continue;
        }
        if let Some(op) = read_op(&mut cs) {
            if op == "<<" {
                expect_heredoc = Some(false);
            } else if op == "<<-" {
                expect_heredoc = Some(true);
            }

            t.push(Token::Op(op));
            continue;
        }

        let w = read_word(&mut cs, extglob || in_cond);

        if !w.is_empty() {
            if let Some(strip) = expect_heredoc.take() {
                let (delim, _quoted) = parse_heredoc_delim(&w);
                pending_heredocs.push((strip, delim));
            }

            if let Ok(n) = w.parse::<u32>() {
                if starts_with_procsub(&mut cs) {
                    let op_char = cs.peek().unwrap();
                    t.push(Token::IoNumber(n));
                    t.push(Token::Op(op_char.to_string()));
                    continue;
                }
                if let Some(op) = match_op(cs.as_str()) {
                    if is_redir_op(op) {
                        t.push(Token::IoNumber(n));
                        continue;
                    }
                }
            }

            let parsed = if in_cond {
                parse_word_cond(&w)
            } else {
                parse_word(&w)
            };

            if w == "[[" {
                in_cond = true;
            }

            if w == "]]" {
                in_cond = false;
            }

            t.push(Token::Word(parsed));
        }
    }

    t.push(Token::Eof);
    t
}

fn is_redir_op(s: &str) -> bool {
    matches!(
        s,
        "<<<" | "<" | ">" | ">|" | ">>" | "<<-" | "<<" | "<&" | ">&" | "<>" | "&>" | "&>>"
    )
}

const OPS: [&str; 25] = [
    "&&", "||", ";;&", ";;", ";&", "<<<", "<<-", ">>", "<<", "<&", ">&", "<>", "&>>", "&>",
    "|&", "&", "|", ";", "(", ")", "<", ">|", ">", "=~", "!~",
];

fn match_op(input: &str) -> Option<&'static str> {
    OPS.iter().copied().find(|op| input.starts_with(op))
}

fn read_op(cs: &mut Scanner<'_>) -> Option<String> {
    let op = match_op(cs.as_str())?;
    cs.advance(op.len());
    Some(op.to_string())
}

fn read_extglob(cs: &mut Scanner<'_>) -> String {
    let mut out = String::new();
    if let Some(op) = cs.next() {
        out.push(op);
    }
    if cs.peek() == Some('(') {
        cs.next();
        out.push('(');
        let mut depth = 1usize;
        while let Some(c) = cs.next() {
            out.push(c);
            match c {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                _ => {}
            }
        }
    }
    out
}

fn read_word(cs: &mut Scanner<'_>, extglob: bool) -> String {
    let mut s = String::new();

    while let Some(c) = cs.peek() {
        if c.is_whitespace() || c == '\n' {
            break;
        }

        if s.is_empty() && c == '#' {
            break;
        }

        if c == '<' || c == '>' {
            if cs.as_str().as_bytes().get(1) == Some(&b'(') {
                if !s.is_empty() && s.chars().all(|x| x.is_ascii_digit()) {
                    break;
                }
                s.push_str(&read_raw_procsub(cs));
                continue;
            }
        }
        if extglob
            && matches!(c, '@' | '!' | '+' | '?' | '*')
            && cs.as_str().as_bytes().get(1) == Some(&b'(')
        {
            s.push_str(&read_extglob(cs));
            continue;
        }
        if match_op(cs.as_str()).is_some() {
            break;
        }

        if c == '\\' {
            cs.next();

            if let Some(x) = cs.peek() {
                if x == '\n' {
                    cs.next();
                    continue;
                }

                if x == '\r' {
                    cs.next();

                    if let Some('\n') = cs.peek() {
                        cs.next();
                    }

                    continue;
                }

                cs.next();
                s.push('\\');
                s.push(x);
            } else {
                // A backslash at end of input is literal (there is no
                // following character or newline to escape). This matters
                // for eval strings, which need not end with a newline.
                s.push('\\');
            }
        } else if c == '\'' {
            s.push_str(&read_raw_squote(cs));
        } else if c == '"' {
            s.push_str(&read_raw_dquote(cs));
        } else if c == '`' {
            cs.next();
            s.push_str("$(");

            while let Some(x) = cs.peek() {
                if x == '\\' {
                    cs.next();

                    if let Some(y) = cs.peek() {
                        if y == '\n' {
                            cs.next();
                            continue;
                        }

                        if y == '\r' {
                            cs.next();

                            if let Some('\n') = cs.peek() {
                                cs.next();
                            }

                            continue;
                        }

                        cs.next();
                        s.push('\\');
                        s.push(y);
                    }
                } else if x == '`' {
                    cs.next();
                    break;
                } else {
                    s.push(x);
                    cs.next();
                }
            }

            s.push(')');
        } else if c == '$' {
            cs.next();
            s.push('$');

            if let Some('(') = cs.peek() {
                s.push_str(&read_dollar_paren(cs));
            } else if let Some('{') = cs.peek() {
                s.push_str(&read_dollar_brace(cs));
            }
        } else {
            s.push(c);
            cs.next();
        }
    }

    s
}

fn read_raw_squote(cs: &mut Scanner<'_>) -> String {
    cs.next();
    let mut s = String::from("'");
    while let Some(c) = cs.peek() {
        if c == '\'' {
            cs.next();
            s.push('\'');
            break;
        }
        s.push(c);
        cs.next();
    }
    s
}

fn read_raw_dquote(cs: &mut Scanner<'_>) -> String {
    cs.next();
    let mut s = String::from("\"");
    while let Some(c) = cs.peek() {
        if c == '\\' {
            cs.next();
            if let Some(x) = cs.peek() {
                if x == '\n' {
                    cs.next();
                    continue;
                }
                if x == '\r' {
                    cs.next();
                    if let Some('\n') = cs.peek() {
                        cs.next();
                    }
                    continue;
                }
                cs.next();
                s.push('\\');
                s.push(x);
            }
        } else if c == '"' {
            cs.next();
            s.push('"');
            break;
        } else if c == '$' {
            cs.next();
            s.push('$');
            if let Some('(') = cs.peek() {
                s.push_str(&read_dollar_paren(cs));
            } else if let Some('{') = cs.peek() {
                s.push_str(&read_dollar_brace(cs));
            }
        } else if c == '`' {
            cs.next();
            s.push_str("$(");
            while let Some(x) = cs.peek() {
                if x == '\\' {
                    cs.next();
                    if let Some(y) = cs.peek() {
                        if y == '\n' {
                            cs.next();
                            continue;
                        }
                        if y == '\r' {
                            cs.next();
                            if let Some('\n') = cs.peek() {
                                cs.next();
                            }
                            continue;
                        }
                        cs.next();
                        s.push('\\');
                        s.push(y);
                    }
                } else if x == '`' {
                    cs.next();
                    break;
                } else {
                    s.push(x);
                    cs.next();
                }
            }
            s.push(')');
        } else {
            s.push(c);
            cs.next();
        }
    }
    s
}

fn read_dollar_paren(cs: &mut Scanner<'_>) -> String {
    cs.next();
    let mut out = String::from("(");
    if let Some('(') = cs.peek() {
        cs.next();
        out.push('(');
        let mut depth = 2;
        while let Some(c) = cs.peek() {
            cs.next();
            out.push(c);
            if c == '(' {
                depth += 1;
            } else if c == ')' {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
        }
        return out;
    }

    let mut depth = 1;
    while let Some(c) = cs.peek() {
        match c {
            '\'' => {
                out.push_str(&read_raw_squote(cs));
            }
            '"' => {
                out.push_str(&read_raw_dquote(cs));
            }
            '\\' => {
                cs.next();
                out.push('\\');
                if let Some(x) = cs.peek() {
                    cs.next();
                    out.push(x);
                }
            }
            '$' => {
                cs.next();
                out.push('$');
                if let Some('(') = cs.peek() {
                    out.push_str(&read_dollar_paren(cs));
                } else if let Some('{') = cs.peek() {
                    out.push_str(&read_dollar_brace(cs));
                }
            }
            '(' => {
                cs.next();
                out.push('(');
                depth += 1;
            }
            ')' => {
                cs.next();
                out.push(')');
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            _ => {
                cs.next();
                out.push(c);
            }
        }
    }
    out
}

fn read_dollar_brace(cs: &mut Scanner<'_>) -> String {
    cs.next();
    let mut out = String::from("{");
    let mut depth = 1;
    while let Some(c) = cs.peek() {
        match c {
            '\'' => {
                out.push_str(&read_raw_squote(cs));
            }
            '"' => {
                out.push_str(&read_raw_dquote(cs));
            }
            '\\' => {
                cs.next();
                out.push('\\');
                if let Some(x) = cs.peek() {
                    cs.next();
                    out.push(x);
                }
            }
            '$' => {
                cs.next();
                out.push('$');
                if let Some('(') = cs.peek() {
                    out.push_str(&read_dollar_paren(cs));
                } else if let Some('{') = cs.peek() {
                    out.push_str(&read_dollar_brace(cs));
                }
            }
            '{' => {
                cs.next();
                out.push('{');
                depth += 1;
            }
            '}' => {
                cs.next();
                out.push('}');
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            _ => {
                cs.next();
                out.push(c);
            }
        }
    }
    out
}

fn parse_word_parts_inner(s: &str, tilde: bool, preserve_bs: bool) -> Vec<WordPart> {
    let mut parts = Vec::new();
    let mut cs = Scanner::new(s);

    while let Some(c) = cs.peek() {
        if c == '$' && cs.as_str().as_bytes().get(1) == Some(&b'\'') {
            parts.push(read_ansi_c_quote(&mut cs));
        } else if c == '$' && cs.as_str().as_bytes().get(1) == Some(&b'"') {
            // `$"..."` is a locale-translated double-quoted string. Without
            // locale catalogs, treat it as an ordinary double-quoted word.
            cs.next();
            parts.push(read_dquote(&mut cs));
        } else if c == '\'' {
            parts.push(read_squote(&mut cs));
        } else if c == '"' {
            parts.push(read_dquote(&mut cs));
        } else if tilde && c == '~' && parts.is_empty() {
            parts.push(read_tilde(&mut cs));
        } else if c == '$' {
            parts.push(read_dollar(&mut cs));
        } else if is_procsub_at(&mut cs) {
            parts.push(read_procsub_part(&mut cs));
        } else {
            let part = read_lit(&mut cs, preserve_bs);

            if let WordPart::Lit(ref text) = part {
                if text.is_empty() {
                    let ch = cs.next().unwrap();
                    parts.push(WordPart::Lit(ch.to_string()));
                    continue;
                }
            }

            parts.push(part);
        }
    }

    parts
}

pub fn parse_word(s: &str) -> Word {
    Word(parse_word_parts_inner(s, true, false))
}

pub fn parse_word_parts(s: &str) -> Vec<WordPart> {
    parse_word_parts_inner(s, true, false)
}

pub fn parse_param_word_parts(s: &str) -> Vec<WordPart> {
    parse_word_parts_inner(s, false, true)
}

fn parse_param_pattern(s: &str) -> Vec<WordPart> {
    parse_param_word_parts(s)
}

pub fn parse_word_cond(s: &str) -> Word {
    let mut parts = Vec::new();
    let mut cs = Scanner::new(s);

    while let Some(c) = cs.peek() {
        if c == '$' && cs.as_str().as_bytes().get(1) == Some(&b'\'') {
            parts.push(read_ansi_c_quote(&mut cs));
        } else if c == '$' && cs.as_str().as_bytes().get(1) == Some(&b'"') {
            cs.next();
            parts.push(read_dquote(&mut cs));
        } else if c == '\'' {
            parts.push(read_squote(&mut cs));
        } else if c == '"' {
            parts.push(read_dquote(&mut cs));
        } else if c == '$' {
            parts.push(read_dollar(&mut cs));
        } else if is_procsub_at(&mut cs) {
            parts.push(read_procsub_part(&mut cs));
        } else {
            parts.push(read_lit_cond(&mut cs));
        }
    }

    Word(parts)
}

fn read_lit(cs: &mut Scanner<'_>, preserve_bs: bool) -> WordPart {
    let mut s = String::new();

    while let Some(c) = cs.peek() {
        if c == '\'' || c == '"' || c == '$' || c == '`' {
            break;
        }

        if c == '\\' {
            cs.next();

            if let Some(x) = cs.peek() {
                if x == '\n' {
                    cs.next();
                    continue;
                }

                if x == '\r' {
                    cs.next();

                    if let Some('\n') = cs.peek() {
                        cs.next();
                    }

                    continue;
                }

                cs.next();
                if preserve_bs {
                    s.push('\\');
                    s.push(x);
                } else {
                    s.push(x);
                }
            } else {
                s.push('\\');
            }

            continue;
        }

        s.push(c);
        cs.next();
    }

    WordPart::Lit(s)
}

fn read_lit_cond(cs: &mut Scanner<'_>) -> WordPart {
    let mut s = String::new();

    while let Some(c) = cs.peek() {
        if c == '\'' || c == '"' || c == '$' || c == '`' {
            break;
        }

        if c == '\\' {
            cs.next();

            if let Some(x) = cs.peek() {
                if x == '\n' {
                    cs.next();
                    continue;
                }

                if x == '\r' {
                    cs.next();

                    if let Some('\n') = cs.peek() {
                        cs.next();
                    }

                    continue;
                }

                cs.next();
                s.push('\\');
                s.push(x);
            }

            continue;
        }

        s.push(c);
        cs.next();
    }

    WordPart::Lit(s)
}

fn read_squote(cs: &mut Scanner<'_>) -> WordPart {
    cs.next();
    let mut s = String::new();
    while let Some(c) = cs.peek() {
        if c == '\'' {
            cs.next();
            break;
        }
        s.push(c);
        cs.next();
    }
    WordPart::SQuote(s)
}

/// `$'...'` ANSI-C quoting: decode backslash escapes at lex time.
fn read_ansi_c_quote(cs: &mut Scanner<'_>) -> WordPart {
    cs.next(); // $
    cs.next(); // '
    let mut out = String::new();
    while let Some(c) = cs.next() {
        if c == '\'' {
            break;
        }
        if c != '\\' {
            out.push(c);
            continue;
        }
        let Some(x) = cs.next() else { break };
        match x {
            'a' => out.push('\x07'),
            'b' => out.push('\x08'),
            'e' | 'E' => out.push('\x1b'),
            'f' => out.push('\x0c'),
            'n' => out.push('\n'),
            'r' => out.push('\r'),
            't' => out.push('\t'),
            'v' => out.push('\x0b'),
            '\\' | '\'' | '"' => out.push(x),
            '\n' => {}
            '0'..='7' => {
                let mut digits = String::from(x);
                while digits.len() < 3 {
                    match cs.peek() {
                        Some(d @ '0'..='7') => {
                            digits.push(d);
                            cs.next();
                        }
                        _ => break,
                    }
                }
                if let Ok(byte) = u8::from_str_radix(&digits, 8) {
                    out.push(crate::sfsh::builtin::raw_byte_marker(byte));
                }
            }
            'x' => {
                let mut digits = String::new();
                while digits.len() < 2 {
                    match cs.peek().and_then(|d| d.to_digit(16)) {
                        Some(d) => {
                            digits.push(char::from_digit(d, 16).unwrap());
                            cs.next();
                        }
                        None => break,
                    }
                }
                if let Ok(byte) = u8::from_str_radix(&digits, 16) {
                    out.push(crate::sfsh::builtin::raw_byte_marker(byte));
                }
            }
            'u' | 'U' => {
                let count = if x == 'u' { 4 } else { 8 };
                let mut digits = String::new();
                for _ in 0..count {
                    match cs.peek().and_then(|d| d.to_digit(16)) {
                        Some(d) => {
                            digits.push(char::from_digit(d, 16).unwrap());
                            cs.next();
                        }
                        None => break,
                    }
                }
                if let Ok(value) = u32::from_str_radix(&digits, 16) {
                    if let Some(ch) = char::from_u32(value) {
                        out.push(ch);
                    }
                }
            }
            other => {
                out.push('\\');
                out.push(other);
            }
        }
    }
    WordPart::SQuote(crate::sfsh::builtin::decode_raw_byte_markers_to_string(&out))
}

fn read_dquote(cs: &mut Scanner<'_>) -> WordPart {
    cs.next();
    let mut parts = Vec::new();
    while let Some(c) = cs.peek() {
        if c == '"' {
            cs.next();
            break;
        }
        if c == '\\' {
            cs.next();
            if let Some(x) = cs.next() {
                match x {
                    '"' | '\\' | '`' | '$' | '\n' => {
                        if x != '\n' {
                            parts.push(WordPart::Lit(x.to_string()));
                        }
                    }
                    _ => {
                        parts.push(WordPart::Lit('\\'.to_string()));
                        parts.push(WordPart::Lit(x.to_string()));
                    }
                }
            }
        } else if c == '$' {
            parts.push(read_dollar(cs));
        } else if c == '`' {
            cs.next();
            let mut s = String::new();
            while let Some(x) = cs.peek() {
                if x == '`' {
                    cs.next();
                    break;
                }
                s.push(x);
                cs.next();
            }
            parts.push(WordPart::Cmd(s));
        } else {
            let x = cs.next().unwrap();
            parts.push(WordPart::Lit(x.to_string()));
        }
    }
    WordPart::DQuote(parts)
}

fn read_tilde(cs: &mut Scanner<'_>) -> WordPart {
    cs.next();
    let mut s = String::new();
    while let Some(c) = cs.peek() {
        if c.is_whitespace() || c == '/' || c == ':' {
            break;
        }
        s.push(c);
        cs.next();
    }
    WordPart::Tilde(s)
}

fn read_command_substitution(cs: &mut Scanner<'_>) -> String {
    cs.next();
    let mut out = String::new();
    let mut depth = 1;
    while let Some(c) = cs.peek() {
        match c {
            '\'' => out.push_str(&read_raw_squote(cs)),
            '"' => out.push_str(&read_raw_dquote(cs)),
            '\\' => {
                cs.next();
                if let Some(x) = cs.peek() {
                    if x == '\n' {
                        cs.next();
                        continue;
                    }
                    if x == '\r' {
                        cs.next();
                        if let Some('\n') = cs.peek() {
                            cs.next();
                        }
                        continue;
                    }
                    cs.next();
                    out.push('\\');
                    out.push(x);
                }
            }
            '`' => {
                cs.next();
                out.push_str("$(");
                while let Some(x) = cs.peek() {
                    if x == '\\' {
                        cs.next();
                        if let Some(y) = cs.peek() {
                            if y == '\n' {
                                cs.next();
                                continue;
                            }
                            if y == '\r' {
                                cs.next();
                                if let Some('\n') = cs.peek() {
                                    cs.next();
                                }
                                continue;
                            }
                            cs.next();
                            out.push('\\');
                            out.push(y);
                        }
                    } else if x == '`' {
                        cs.next();
                        break;
                    } else {
                        out.push(x);
                        cs.next();
                    }
                }
                out.push(')');
            }
            '$' => {
                cs.next();
                out.push('$');
                if let Some('(') = cs.peek() {
                    out.push('(');
                    out.push_str(&read_command_substitution(cs));
                    out.push(')');
                } else if let Some('{') = cs.peek() {
                    out.push_str(&read_dollar_brace(cs));
                }
            }
            '(' => {
                cs.next();
                out.push('(');
                depth += 1;
            }
            ')' => {
                cs.next();
                depth -= 1;
                if depth == 0 {
                    break;
                }
                out.push(')');
            }
            _ => {
                cs.next();
                out.push(c);
            }
        }
    }
    out
}

fn read_dollar(cs: &mut Scanner<'_>) -> WordPart {
    cs.next();
    if let Some('(') = cs.peek() {
        if cs.as_str().starts_with("((") {
            cs.next();
            cs.next();
            let mut s = String::new();
            let mut d = 0;
            while let Some(c) = cs.peek() {
                if c == '(' {
                    d += 1;
                }
                if c == ')' {
                    if d == 0 {
                        cs.next();
                        break;
                    }
                    d -= 1;
                }
                s.push(c);
                cs.next();
            }
            if let Some(')') = cs.peek() {
                cs.next();
            }
            return WordPart::Arith(s);
        }
        let s = read_command_substitution(cs);
        return WordPart::Cmd(s);
    }
    let mut name = String::new();
    if let Some('{') = cs.peek() {
        cs.next();
        let inner = read_braced_param(cs);
        let (name, op) = parse_param_expansion(&inner);
        return WordPart::Param(name, op);
    }
    if let Some(c) = cs.peek() {
        if "?$!#-@*".contains(c) || c.is_ascii_digit() {
            cs.next();
            name.push(c);
            return WordPart::Param(name, None);
        }
    }
    while let Some(c) = cs.peek() {
        if !c.is_alphanumeric() && c != '_' {
            break;
        }
        name.push(c);
        cs.next();
    }
    if name.is_empty() {
        return WordPart::Lit("$".to_string());
    }
    WordPart::Param(name, None)
}

fn split_replace_parts(s: &str) -> (String, String) {
    let mut pat = String::new();
    let mut rep = String::new();
    let mut in_rep = false;
    let mut chars = Scanner::new(s);

    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(x) = chars.peek() {
                chars.next();

                if x == '/' {
                    if in_rep {
                        rep.push('/');
                    } else {
                        pat.push('/');
                    }
                } else {
                    if in_rep {
                        rep.push(x);
                    } else {
                        pat.push(x);
                    }
                }

                continue;
            }
        }

        if c == '/' && !in_rep {
            in_rep = true;
            continue;
        }

        if in_rep {
            rep.push(c);
        } else {
            pat.push(c);
        }
    }

    (pat, rep)
}

// Read the inside of a braced parameter expansion. The terminating '}' is the
// one at nesting depth zero; nested ${...}, $(...), and quoted text must not
// end it early (e.g. ${AR-"${CROSS_PREFIX}ar"}).
fn read_braced_param(cs: &mut Scanner<'_>) -> String {
    let mut inner = String::new();
    let mut brace_depth = 0usize;
    let mut paren_depth = 0usize;
    let mut quote: Option<char> = None;
    let mut escaped = false;

    while let Some(c) = cs.next() {
        if let Some(q) = quote {
            inner.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' && q == '"' {
                escaped = true;
            } else if c == q {
                quote = None;
            }
            continue;
        }

        if c == '\\' {
            inner.push(c);
            if let Some(n) = cs.next() {
                inner.push(n);
            }
            continue;
        }

        if c == '\'' || c == '"' {
            quote = Some(c);
            inner.push(c);
            continue;
        }

        if c == '$' {
            inner.push(c);
            match cs.peek() {
                Some('{') => {
                    cs.next();
                    inner.push('{');
                    brace_depth += 1;
                }
                Some('(') => {
                    cs.next();
                    inner.push('(');
                    paren_depth += 1;
                }
                _ => {}
            }
            continue;
        }

        if c == '}' {
            if brace_depth == 0 && paren_depth == 0 {
                break;
            }
            inner.push(c);
            if brace_depth > 0 {
                brace_depth -= 1;
            }
            continue;
        }

        if c == ')' && paren_depth > 0 {
            paren_depth -= 1;
        }
        inner.push(c);
    }

    inner
}

pub(crate) fn parse_param_expansion(inner: &str) -> (String, Option<ParamOp>) {
    if let Some(name) = inner.strip_prefix('#') {
        if name.starts_with('!') {
            let expr = format!("${{{}}}", inner);
            return (name.to_string(), Some(ParamOp::BadSubstitution(expr)));
        }
        return (name.to_string(), Some(ParamOp::Len));
    }

    if let Some(rest) = inner.strip_prefix('!') {
        if let Some(base) = rest.strip_suffix("[@]") {
            return (base.to_string(), Some(ParamOp::Indices));
        }
        if let Some(base) = rest.strip_suffix("[*]") {
            return (base.to_string(), Some(ParamOp::IndicesStar));
        }
        if let Some(prefix) = rest.strip_suffix('*') {
            return (prefix.to_string(), Some(ParamOp::PrefixNames('*')));
        }
        if let Some(prefix) = rest.strip_suffix('@') {
            return (prefix.to_string(), Some(ParamOp::PrefixNames('@')));
        }
        let (name, op) = parse_param_expansion(rest);
        return match op {
            None => (name, Some(ParamOp::Indirect)),
            Some(op) => (name, Some(ParamOp::IndirectOp(Box::new(op)))),
        };
    }

    let chars: Vec<char> = inner.chars().collect();
    let mut idx = 0;
    let mut bracket = false;

    while idx < chars.len() {
        let c = chars[idx];

        if c == '[' && idx > 0 {
            bracket = true;
            idx += 1;
            continue;
        }

        if bracket {
            if c == ']' {
                bracket = false;
            }

            idx += 1;
            continue;
        }

        if idx > 0 && matches!(c, ':' | '-' | '=' | '?' | '+' | '#' | '%' | '/' | '^' | ',' | '@') {
            break;
        }

        idx += 1;
    }

    let name: String = chars[..idx].iter().collect();

    if idx == chars.len() {
        return (name, None);
    }

    let op_char = chars[idx];
    let rest: String = chars[idx + 1..].iter().collect();

    let op = match op_char {
        ':' => {
            if let Some(op2) = rest.chars().next() {
                let tail: String = rest.chars().skip(1).collect();

                match op2 {
                    '-' => Some(ParamOp::Def(tail, true)),
                    '=' => Some(ParamOp::Assign(tail, true)),
                    '?' => Some(ParamOp::Err(tail, true)),
                    '+' => Some(ParamOp::Alt(tail, true)),
                    _ => {
                        if let Some(pos) = rest.find(':') {
                            let offset = rest[..pos].to_string();
                            let length = rest[pos + 1..].to_string();
                            Some(ParamOp::OffLen(offset, length))
                        } else {
                            Some(ParamOp::Off(rest))
                        }
                    }
                }
            } else {
                Some(ParamOp::Off(String::new()))
            }
        }
        '-' => Some(ParamOp::Def(rest, false)),
        '=' => Some(ParamOp::Assign(rest, false)),
        '?' => Some(ParamOp::Err(rest, false)),
        '+' => Some(ParamOp::Alt(rest, false)),
        '#' => {
            if let Some(tail) = rest.strip_prefix('#') {
                Some(ParamOp::RemLF(tail.to_string()))
            } else {
                Some(ParamOp::RemSF(rest))
            }
        }
        '%' => {
            if let Some(tail) = rest.strip_prefix('%') {
                Some(ParamOp::RemLB(tail.to_string()))
            } else {
                Some(ParamOp::RemSB(rest))
            }
        }
        '/' => {
            let mut all = false;
            let mut tail = rest.as_str();

            if let Some(t) = tail.strip_prefix('/') {
                all = true;
                tail = t;
            }

            if let Some(t) = tail.strip_prefix('#') {
                let (pat, rep) = split_replace_parts(t);
                Some(ParamOp::ReplacePrefix(pat, rep))
            } else if let Some(t) = tail.strip_prefix('%') {
                let (pat, rep) = split_replace_parts(t);
                Some(ParamOp::ReplaceSuffix(pat, rep))
            } else {
                let (pat, rep) = split_replace_parts(tail);
                Some(ParamOp::Replace(pat, rep, all))
            }
        }
        '^' => {
            let (all, tail) = match rest.strip_prefix('^') {
                Some(t) => (true, t),
                None => (false, rest.as_str()),
            };
            match (all, tail.is_empty()) {
                (false, true) => Some(ParamOp::UpperFirst),
                (true, true) => Some(ParamOp::UpperAll),
                (false, false) => Some(ParamOp::UpperFirstPat(parse_param_pattern(tail))),
                (true, false) => Some(ParamOp::UpperAllPat(parse_param_pattern(tail))),
            }
        }
        ',' => {
            let (all, tail) = match rest.strip_prefix(',') {
                Some(t) => (true, t),
                None => (false, rest.as_str()),
            };
            match (all, tail.is_empty()) {
                (false, true) => Some(ParamOp::LowerFirst),
                (true, true) => Some(ParamOp::LowerAll),
                (false, false) => Some(ParamOp::LowerFirstPat(parse_param_pattern(tail))),
                (true, false) => Some(ParamOp::LowerAllPat(parse_param_pattern(tail))),
            }
        }
        '@' => {
            let kind = rest.chars().next().unwrap_or('\0');
            if matches!(kind, 'Q' | 'K' | 'A' | 'a' | 'E' | 'P' | 'U' | 'u' | 'L' | 'k') {
                Some(ParamOp::Transform(kind))
            } else {
                Some(ParamOp::BadTransform(format!("${{{}}}", inner)))
            }
        }
        _ => None,
    };

    (name, op)
}

fn parse_heredoc_delim(raw: &str) -> (String, bool) {
    if raw.len() >= 2 && raw.starts_with('\'') && raw.ends_with('\'') {
        return (raw[1..raw.len() - 1].to_string(), true);
    }
    if raw.len() >= 2 && raw.starts_with('"') && raw.ends_with('"') {
        return (raw[1..raw.len() - 1].to_string(), true);
    }
    (raw.to_string(), false)
}

fn read_heredoc_body(cs: &mut Scanner<'_>, delim: &str, strip: bool) -> String {
    let mut body = String::new();

    loop {
        let mut line = String::new();
        let mut ended = false;

        while let Some(c) = cs.peek() {
            cs.next();

            if c == '\n' {
                ended = true;
                break;
            }

            line.push(c);
        }

        if line.ends_with('\r') {
            line.pop();
        }

        let effective = if strip {
            line.trim_start_matches('\t').to_string()
        } else {
            line.clone()
        };

        if effective == delim {
            break;
        }

        body.push_str(&effective);
        body.push('\n');

        if !ended {
            break;
        }
    }

    body
}

fn starts_with_procsub(cs: &mut Scanner<'_>) -> bool {
    let rest = cs.as_str();
    rest.starts_with("<(") || rest.starts_with(">(")
}

fn is_procsub_at(cs: &mut Scanner<'_>) -> bool {
    starts_with_procsub(cs)
}

fn read_raw_procsub(cs: &mut Scanner<'_>) -> String {
    let mut out = String::new();
    let first = cs.next().unwrap();
    out.push(first);
    if let Some(second) = cs.next() {
        out.push(second);
    }
    let mut depth = 1;
    let mut in_s = false;
    let mut in_d = false;
    while let Some(c) = cs.peek() {
        cs.next();
        out.push(c);
        if in_s {
            if c == '\'' {
                in_s = false;
            }
            continue;
        }
        if in_d {
            if c == '"' {
                in_d = false;
            }
            continue;
        }
        match c {
            '\'' => in_s = true,
            '"' => in_d = true,
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            _ => {}
        }
    }
    out
}

fn read_procsub_part(cs: &mut Scanner<'_>) -> WordPart {
    let kind = cs.next().unwrap();
    let _ = cs.next();
    let mut inner = String::new();
    let mut depth = 1;
    let mut in_s = false;
    let mut in_d = false;
    while let Some(c) = cs.peek() {
        if in_s {
            cs.next();
            inner.push(c);
            if c == '\'' {
                in_s = false;
            }
            continue;
        }
        if in_d {
            if c == '\\' {
                cs.next();
                inner.push('\\');
                if let Some(x) = cs.peek() {
                    cs.next();
                    inner.push(x);
                }
                continue;
            }
            cs.next();
            inner.push(c);
            if c == '"' {
                in_d = false;
            }
            continue;
        }
        match c {
            '\'' => {
                cs.next();
                inner.push(c);
                in_s = true;
            }
            '"' => {
                cs.next();
                inner.push(c);
                in_d = true;
            }
            '(' => {
                cs.next();
                inner.push(c);
                depth += 1;
            }
            ')' => {
                cs.next();
                depth -= 1;
                if depth == 0 {
                    break;
                }
                inner.push(c);
            }
            _ => {
                cs.next();
                inner.push(c);
            }
        }
    }
    if kind == '<' {
        WordPart::ProcSubIn(inner)
    } else {
        WordPart::ProcSubOut(inner)
    }
}

fn starts_with_arith_command(cs: &mut Scanner<'_>) -> bool {
    cs.as_str().starts_with("((")
}

fn read_raw_arith_command(cs: &mut Scanner<'_>) -> String {
    let mut out = String::new();
    out.push(cs.next().unwrap());
    out.push(cs.next().unwrap());
    let mut depth = 2;
    while let Some(c) = cs.peek() {
        cs.next();
        out.push(c);
        if c == '(' {
            depth += 1;
        }
        if c == ')' {
            depth -= 1;
            if depth == 0 {
                break;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(input: &str) -> Vec<Word> {
        lex(input)
            .into_iter()
            .filter_map(|t| match t {
                Token::Word(w) => Some(w),
                _ => None,
            })
            .collect()
    }

    fn ops(input: &str) -> Vec<String> {
        lex(input)
            .into_iter()
            .filter_map(|t| match t {
                Token::Op(o) => Some(o),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn plain_words_and_operators() {
        assert_eq!(
            words("echo a | grep b && true"),
            vec![
                Word(vec![WordPart::Lit("echo".into())]),
                Word(vec![WordPart::Lit("a".into())]),
                Word(vec![WordPart::Lit("grep".into())]),
                Word(vec![WordPart::Lit("b".into())]),
                Word(vec![WordPart::Lit("true".into())]),
            ]
        );
        assert_eq!(ops("echo a | grep b && true"), vec!["|", "&&"]);
    }

    #[test]
    fn quotes_backticks_and_escapes() {
        assert_eq!(
            words("echo 'a b' \"c d\" `pwd` a\\ b"),
            vec![
                Word(vec![WordPart::Lit("echo".into())]),
                Word(vec![WordPart::SQuote("a b".into())]),
                Word(vec![WordPart::DQuote(vec![
                    WordPart::Lit("c".into()),
                    WordPart::Lit(" ".into()),
                    WordPart::Lit("d".into()),
                ])]),
                Word(vec![WordPart::Cmd("pwd".into())]),
                Word(vec![WordPart::Lit("a b".into())]),
            ]
        );
    }

    #[test]
    fn comments_are_skipped_but_not_inside_words() {
        assert_eq!(
            words("echo hi # ignored"),
            vec![
                Word(vec![WordPart::Lit("echo".into())]),
                Word(vec![WordPart::Lit("hi".into())]),
            ]
        );
        assert_eq!(
            words("echo 'a#b'"),
            vec![
                Word(vec![WordPart::Lit("echo".into())]),
                Word(vec![WordPart::SQuote("a#b".into())]),
            ]
        );
    }

    #[test]
    fn io_numbers_and_redirections() {
        let tokens = lex("2>out <(echo hi)");
        assert!(tokens.contains(&Token::IoNumber(2)));
        assert!(tokens.contains(&Token::Op(">".into())));
        assert_eq!(
            words("2>out <(echo hi)")[1],
            Word(vec![WordPart::ProcSubIn("echo hi".into())])
        );
    }

    #[test]
    fn arithmetic_and_param_expansions() {
        assert_eq!(
            words("((1+2)) ${FOO:-bar} $?"),
            vec![
                Word(vec![WordPart::SQuote("((1+2))".into())]),
                Word(vec![WordPart::Param(
                    "FOO".into(),
                    Some(ParamOp::Def("bar".into(), true))
                )]),
                Word(vec![WordPart::Param("?".into(), None)]),
            ]
        );
    }

    #[test]
    fn heredoc_body_is_captured() {
        let tokens = lex("cat <<EOF\nhello\nEOF\n");
        assert!(tokens.contains(&Token::HereBody("hello\n".into())));
        assert!(tokens.contains(&Token::Op("<<".into())));
    }

    #[test]
    fn unicode_word_survives_byte_based_lookahead() {
        assert_eq!(
            words("echo 日本 || true"),
            vec![
                Word(vec![WordPart::Lit("echo".into())]),
                Word(vec![WordPart::Lit("日本".into())]),
                Word(vec![WordPart::Lit("true".into())]),
            ]
        );
        assert_eq!(ops("echo 日本 || true"), vec!["||"]);
    }
}
