#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParamOp {
    Def(String, bool),
    Assign(String, bool),
    Err(String, bool),
    Alt(String, bool),
    Len,
    Off(String),
    OffLen(String, String),
    RemSF(String),
    RemLF(String),
    RemSB(String),
    RemLB(String),
    Replace(String, String, bool),
    ReplacePrefix(String, String),
    ReplaceSuffix(String, String),
    UpperFirst,
    UpperAll,
    LowerFirst,
    LowerAll,
    /// Case modifiers with a pattern, applied to each matching character.
    /// Pattern parts preserve quoting so quoted glob metacharacters stay literal.
    UpperFirstPat(Vec<WordPart>),
    UpperAllPat(Vec<WordPart>),
    LowerFirstPat(Vec<WordPart>),
    LowerAllPat(Vec<WordPart>),
    Indirect,
    /// `${!name<op>}`: apply `<op>` to the value reached by indirect expansion.
    IndirectOp(Box<ParamOp>),
    /// An invalid braced parameter expansion; carries the original expression.
    BadSubstitution(String),
    /// An unsupported `${parameter@X}` transform; bash exits with 127.
    BadTransform(String),
    /// `${!name[@]}`: array keys as separate words.
    Indices,
    /// `${!name[*]}`: array keys joined with the first IFS character.
    IndicesStar,
    PrefixNames(char),
    Transform(char),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WordPart {
    Lit(String),
    SQuote(String),
    DQuote(Vec<WordPart>),
    Tilde(String),
    Param(String, Option<ParamOp>),
    Cmd(String),
    Arith(String),
    ProcSubIn(String),
    ProcSubOut(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Word(pub Vec<WordPart>);

#[derive(Debug, Clone)]
pub enum Redirect {
    Out(Option<u32>, Word),
    /// Explicit clobber (`>|`): truncates even when noclobber is set.
    Clobber(Option<u32>, Word),
    In(Option<u32>, Word),
    Append(Option<u32>, Word),
    Here(Option<u32>, Word, bool, bool, Option<String>),
    DupOut(Option<u32>, Word),
    DupIn(Option<u32>, Word),
    ReadWrite(Option<u32>, Word),
    OutErr(Word),
    OutErrAppend(Word),
    HereString(Option<u32>, Word),
}

#[derive(Debug, Clone)]
pub enum CondExpr {
    Or(Box<CondExpr>, Box<CondExpr>),
    And(Box<CondExpr>, Box<CondExpr>),
    Not(Box<CondExpr>),
    Paren(Box<CondExpr>),
    Unary(String, Word),
    Binary(String, Word, Word),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaseSep {
    Break,
    Fallthrough,
    TestNext,
}

#[derive(Debug, Clone)]
pub enum Assignment {
    Scalar(String, Word),
    ScalarAppend(String, Word),
    Array(String, Vec<Word>),
    ArrayAppend(String, Vec<Word>),
}

#[derive(Debug, Clone)]
pub enum Command {
    Simple(Vec<Assignment>, Vec<Word>, Vec<Redirect>),
    Pipeline(Vec<Command>),
    List(Vec<(Command, Option<String>)>),
    If(Box<Command>, Box<Command>, Option<Box<Command>>),
    For(String, Vec<Word>, Box<Command>),
    Select(String, Vec<Word>, Box<Command>),
    CFor(Option<String>, Option<String>, Option<String>, Box<Command>),
    While(Box<Command>, Box<Command>),
    Until(Box<Command>, Box<Command>),
    Case(Word, Vec<(Vec<Word>, Command, CaseSep)>),
    Function(String, Box<Command>),
    Subshell(Box<Command>),
    Brace(Box<Command>),
    Not(Box<Command>),
    Cond(Box<CondExpr>),
    Coproc(Option<String>, Box<Command>),
    /// Redirections applied to a compound command, e.g. `while ... done < f`.
    Redirect(Box<Command>, Vec<Redirect>),
    Empty,
}

/// Escape a literal word fragment so it can be read back as shell source.
/// The lexer stores the decoded text, so characters that would change the
/// token structure have to be quoted again.
fn escape_lit(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '\\' | '\'' | '"' | '$' | '`' | ' ' | '\t' | '\n' | '|' | '&' | ';' | '<' | '>'
            | '(' | ')' => {
                out.push('\\');
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    out
}

fn word_parts_source(parts: &[WordPart]) -> String {
    let mut out = String::new();
    for part in parts {
        match part {
            WordPart::Lit(s) => out.push_str(&escape_lit(s)),
            WordPart::SQuote(s) => {
                out.push('\'');
                out.push_str(s);
                out.push('\'');
            }
            WordPart::DQuote(inner) => {
                out.push('"');
                for p in inner {
                    match p {
                        WordPart::Lit(s) | WordPart::SQuote(s) => out.push_str(s),
                        WordPart::Param(n, op) => out.push_str(&param_source(n, op)),
                        WordPart::Cmd(c) => {
                            out.push_str("$(");
                            out.push_str(c);
                            out.push(')');
                        }
                        WordPart::Arith(c) => {
                            out.push_str("$((");
                            out.push_str(c);
                            out.push_str("))");
                        }
                        WordPart::Tilde(s) => {
                            out.push('~');
                            out.push_str(s);
                        }
                        WordPart::ProcSubIn(c) => {
                            out.push_str("<(");
                            out.push_str(c);
                            out.push(')');
                        }
                        WordPart::ProcSubOut(c) => {
                            out.push_str(">(");
                            out.push_str(c);
                            out.push(')');
                        }
                        WordPart::DQuote(_) => {}
                    }
                }
                out.push('"');
            }
            WordPart::Tilde(s) => {
                out.push('~');
                out.push_str(s);
            }
            WordPart::Param(n, op) => out.push_str(&param_source(n, op)),
            WordPart::Cmd(c) => {
                out.push_str("$(");
                out.push_str(c);
                out.push(')');
            }
            WordPart::Arith(c) => {
                out.push_str("$((");
                out.push_str(c);
                out.push_str("))");
            }
            WordPart::ProcSubIn(c) => {
                out.push_str("<(");
                out.push_str(c);
                out.push(')');
            }
            WordPart::ProcSubOut(c) => {
                out.push_str(">(");
                out.push_str(c);
                out.push(')');
            }
        }
    }
    out
}

fn param_op_source(op: &ParamOp) -> String {
    match op {
        ParamOp::Def(s, col) => format!("{}-{}", if *col { ":" } else { "" }, s),
        ParamOp::Assign(s, col) => format!("{}={}", if *col { ":" } else { "" }, s),
        ParamOp::Err(s, col) => format!("{}?{}", if *col { ":" } else { "" }, s),
        ParamOp::Alt(s, col) => format!("{}+{}", if *col { ":" } else { "" }, s),
        ParamOp::Len => "#".to_string(),
        ParamOp::Off(s) => format!(":{}", s),
        ParamOp::OffLen(a, b) => format!(":{}:{}", a, b),
        ParamOp::RemSF(s) => format!("#{}", s),
        ParamOp::RemLF(s) => format!("##{}", s),
        ParamOp::RemSB(s) => format!("%{}", s),
        ParamOp::RemLB(s) => format!("%%{}", s),
        ParamOp::Replace(p, r, all) => format!("{}/{}/{}", if *all { "/" } else { "" }, p, r),
        ParamOp::ReplacePrefix(p, r) => format!("/#{}/{}", p, r),
        ParamOp::ReplaceSuffix(p, r) => format!("/%{}/{}", p, r),
        ParamOp::UpperFirst => "^".to_string(),
        ParamOp::UpperAll => "^^".to_string(),
        ParamOp::LowerFirst => ",".to_string(),
        ParamOp::LowerAll => ",,".to_string(),
        ParamOp::UpperFirstPat(p) => format!("^{}", word_parts_source(p)),
        ParamOp::UpperAllPat(p) => format!("^^{}", word_parts_source(p)),
        ParamOp::LowerFirstPat(p) => format!(",{}", word_parts_source(p)),
        ParamOp::LowerAllPat(p) => format!(",,{}", word_parts_source(p)),
        ParamOp::Indices => "[@]".to_string(),
        ParamOp::IndicesStar => "[*]".to_string(),
        ParamOp::PrefixNames(c) => c.to_string(),
        ParamOp::Transform(c) => format!("@{}", c),
        ParamOp::Indirect => "!".to_string(),
        ParamOp::IndirectOp(op) => format!("!{}", param_op_source(op)),
        ParamOp::BadSubstitution(expr) | ParamOp::BadTransform(expr) => expr.clone(),
    }
}

fn param_source(name: &str, op: &Option<ParamOp>) -> String {
    if let Some(ParamOp::BadSubstitution(expr) | ParamOp::BadTransform(expr)) = op {
        return expr.clone();
    }
    if op.is_none() {
        return format!("${}", name);
    }
    let prefix = match op {
        Some(ParamOp::Indirect)
        | Some(ParamOp::IndirectOp(_))
        | Some(ParamOp::Indices)
        | Some(ParamOp::IndicesStar) => "!",
        _ => "",
    };
    let mut out = format!("${{{}{}", prefix, name);
    if let Some(op) = op {
        if !matches!(op, ParamOp::Indirect) {
            out.push_str(&param_op_source(op));
        }
    }
    out.push('}');
    out
}

/// Rebuild the source spelling of a word from its parsed parts. Used for
/// `$BASH_COMMAND`, which must report the unexpanded command text.
pub fn word_source(w: &Word) -> String {
    let mut out = String::new();
    for part in &w.0 {
        match part {
            // The lexer represents a standalone arithmetic command as an
            // SQuote holding `((...))`; spell it back without quotes.
            WordPart::SQuote(s)
                if s.starts_with("((") && s.ends_with("))") && s.len() >= 4 =>
            {
                out.push_str(s)
            }
            _ => out.push_str(&word_parts_source(std::slice::from_ref(part))),
        }
    }
    out
}

fn assignment_source(a: &Assignment) -> String {
    match a {
        Assignment::Scalar(name, w) => format!("{}={}", name, word_source(w)),
        Assignment::ScalarAppend(name, w) => format!("{}+={}", name, word_source(w)),
        Assignment::Array(name, ws) => {
            let vals: Vec<String> = ws.iter().map(word_source).collect();
            format!("{}=({})", name, vals.join(" "))
        }
        Assignment::ArrayAppend(name, ws) => {
            let vals: Vec<String> = ws.iter().map(word_source).collect();
            format!("{}+=({})", name, vals.join(" "))
        }
    }
}

fn fd_prefix(fd: &Option<u32>) -> String {
    fd.map(|n| n.to_string()).unwrap_or_default()
}

fn redirect_source(r: &Redirect) -> String {
    match r {
        Redirect::Out(fd, w) => format!("{}> {}", fd_prefix(fd), word_source(w)),
        Redirect::Clobber(fd, w) => format!("{}>| {}", fd_prefix(fd), word_source(w)),
        Redirect::In(fd, w) => format!("{}< {}", fd_prefix(fd), word_source(w)),
        Redirect::Append(fd, w) => format!("{}>> {}", fd_prefix(fd), word_source(w)),
        Redirect::Here(fd, w, strip, _, _) => format!(
            "{}<<{} {}",
            fd_prefix(fd),
            if *strip { "-" } else { "" },
            word_source(w)
        ),
        Redirect::DupOut(fd, w) => format!("{}>& {}", fd_prefix(fd), word_source(w)),
        Redirect::DupIn(fd, w) => format!("{}<& {}", fd_prefix(fd), word_source(w)),
        Redirect::ReadWrite(fd, w) => format!("{}<> {}", fd_prefix(fd), word_source(w)),
        Redirect::OutErr(w) => format!("&> {}", word_source(w)),
        Redirect::OutErrAppend(w) => format!("&>> {}", word_source(w)),
        Redirect::HereString(fd, w) => format!("{}<<< {}", fd_prefix(fd), word_source(w)),
    }
}

/// Source text of a simple command, before expansions are applied.
pub fn simple_command_source(
    assignments: &[Assignment],
    words: &[Word],
    redirs: &[Redirect],
) -> String {
    let mut parts: Vec<String> = assignments.iter().map(assignment_source).collect();
    parts.extend(words.iter().map(word_source));
    let mut out = parts.join(" ");
    for r in redirs {
        out.push(' ');
        out.push_str(&redirect_source(r));
    }
    out
}
