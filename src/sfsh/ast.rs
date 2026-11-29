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
    UpperFirstPat(String),
    UpperAllPat(String),
    LowerFirstPat(String),
    LowerAllPat(String),
    Indirect,
    /// `${!name<op>}`: apply `<op>` to the value reached by indirect expansion.
    IndirectOp(Box<ParamOp>),
    /// An invalid braced parameter expansion; carries the original expression.
    BadSubstitution(String),
    Indices,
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
