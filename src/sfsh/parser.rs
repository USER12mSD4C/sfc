use crate::sfsh::ast::*;
use crate::sfsh::lexer::Token;

/// Attach here-document bodies to unfilled `<<` redirections in a pipeline,
/// walking nested compound commands as needed.
fn fill_here_bodies(cmd: &mut Command, bodies: &mut std::vec::IntoIter<String>) {
    match cmd {
        Command::Simple(_, _, redirs) | Command::Redirect(_, redirs) => {
            for r in redirs.iter_mut() {
                if let Redirect::Here(_, _, _, _, body) = r {
                    if body.is_none() {
                        if let Some(b) = bodies.next() {
                            *body = Some(b);
                        }
                    }
                }
            }
        }
        Command::Pipeline(cmds) => {
            for c in cmds {
                fill_here_bodies(c, bodies);
            }
        }
        Command::Not(inner)
        | Command::Subshell(inner)
        | Command::Brace(inner)
        | Command::If(inner, _, _)
        | Command::While(inner, _)
        | Command::Until(inner, _)
        | Command::Function(_, inner)
        | Command::Coproc(_, inner) => fill_here_bodies(inner, bodies),
        _ => {}
    }
}

pub struct Parser {
    toks: Vec<Token>,
    pos: usize,
    error: Option<String>,
    /// Pipeline commands must leave here-bodies in the token stream so they
    /// can be attached after the whole pipeline has been parsed.
    defer_here_bodies: bool,
}

impl Parser {
    pub fn new(toks: Vec<Token>) -> Self {
        Self {
            toks,
            pos: 0,
            error: None,
            defer_here_bodies: false,
        }
    }

    pub fn error(&self) -> Option<String> {
        self.error.clone()
    }

    fn syntax_error(&mut self, msg: String) {
        if self.error.is_none() {
            self.error = Some(msg);
        }
        self.pos = self.toks.len();
    }

    fn peek(&self) -> &Token {
        self.toks.get(self.pos).unwrap_or(&Token::Eof)
    }

    fn next(&mut self) -> Token {
        let t = self.toks.get(self.pos).cloned().unwrap_or(Token::Eof);
        self.pos += 1;
        t
    }

    fn at(&self, s: &str) -> bool {
        match self.peek() {
            Token::Op(ref x) => x == s,
            Token::Word(ref w) => w.0.len() == 1 && matches!(&w.0[0], WordPart::Lit(x) if x == s),
            _ => false,
        }
    }

    fn at_word(&self) -> bool {
        matches!(self.peek(), Token::Word(_))
    }

    fn at_word_str(&self, s: &str) -> bool {
        matches!(self.peek(), Token::Word(w) if word_str(w) == s)
    }

    fn consume(&mut self, s: &str) -> bool {
        if self.at(s) {
            self.next();
            true
        } else {
            false
        }
    }

    fn consume_word_str(&mut self, s: &str) -> bool {
        if self.at_word_str(s) {
            self.next();
            true
        } else {
            false
        }
    }

    pub fn parse(&mut self) -> Command {
        self.parse_list()
    }

    fn parse_list(&mut self) -> Command {
        let mut cmds = Vec::new();
        loop {
            while self.consume_newline() {}
            if self.at_list_terminator() {
                break;
            }
            let p = self.parse_pipeline();
            if let Command::Empty = p {
                break;
            }
            let op = if self.consume("&&") {
                Some("&&".to_string())
            } else if self.consume("||") {
                Some("||".to_string())
            } else if self.consume("&") {
                Some("&".to_string())
            } else if self.consume(";") {
                Some(";".to_string())
            } else if self.consume_newline() {
                Some(";".to_string())
            } else {
                None
            };
            let done = op.is_none();
            cmds.push((p, op));
            if done {
                break;
            }
        }
        if cmds.is_empty() {
            Command::Empty
        } else {
            Command::List(cmds)
        }
    }

    fn at_list_terminator(&self) -> bool {
        self.at(")")
            || self.at("}")
            || self.at("fi")
            || self.at("done")
            || self.at("esac")
            || self.at("else")
            || self.at("elif")
            || self.at("then")
            || self.at("do")
            || matches!(self.peek(), Token::Eof)
    }

    fn parse_pipeline(&mut self) -> Command {
        let negated = self.consume_word_str("!");

        let saved_defer = self.defer_here_bodies;
        self.defer_here_bodies = true;
        let mut cmds = Vec::new();
        let c = self.parse_command();

        if let Command::Empty = c {
            self.defer_here_bodies = saved_defer;
            if negated {
                self.syntax_error("expected command after '!'".to_string());
            }
            return Command::Empty;
        }

        cmds.push(c);

        while self.consume("|") {
            while self.consume_newline() {}

            let c = self.parse_command();
            if let Command::Empty = c {
                break;
            }

            cmds.push(c);
        }

        // The lexer emits here-document bodies at the end of the physical
        // line, i.e. after every command of a pipeline. Collect them here and
        // attach them to the pipeline's outstanding `<<` redirections in
        // source order instead of letting the last simple command swallow
        // them.
        let mut bodies = Vec::new();
        loop {
            match self.peek() {
                Token::HereBody(body) => {
                    bodies.push(body.clone());
                    self.next();
                }
                // Leave the line-ending newline for `parse_list` so it can
                // separate this pipeline from the following command.
                _ => break,
            }
        }
        if !bodies.is_empty() {
            let mut bodies = bodies.into_iter();
            for cmd in &mut cmds {
                fill_here_bodies(cmd, &mut bodies);
            }
        }
        self.defer_here_bodies = saved_defer;

        let pipeline = if cmds.len() == 1 {
            cmds.into_iter().next().unwrap()
        } else {
            Command::Pipeline(cmds)
        };

        if negated {
            Command::Not(Box::new(pipeline))
        } else {
            pipeline
        }
    }

    fn parse_command(&mut self) -> Command {
        let cmd = self.parse_command_inner();
        // Simple commands consume their own redirections in parse_simple().
        // Compound commands can also carry them after their terminator, as in
        // `while ... done < file` or `{ ...; } > out`.
        match cmd {
            Command::Simple(..) | Command::Empty => cmd,
            other => self.attach_compound_redirs(other),
        }
    }

    fn attach_compound_redirs(&mut self, cmd: Command) -> Command {
        let mut redirs = Vec::new();
        loop {
            match self.peek() {
                Token::IoNumber(n) => {
                    let n = *n;
                    self.next();
                    if let Some(r) = self.parse_redir(Some(n)) {
                        redirs.push(r);
                    }
                }
                Token::Op(ref s) if is_redir_op(s) => {
                    if let Some(r) = self.parse_redir(None) {
                        redirs.push(r);
                    } else {
                        self.next();
                    }
                }
                Token::HereBody(body) => {
                    let body = body.clone();
                    self.next();
                    for r in redirs.iter_mut() {
                        if let Redirect::Here(_, _, _, _, ref mut b) = r {
                            if b.is_none() {
                                *b = Some(body.clone());
                                break;
                            }
                        }
                    }
                }
                _ => break,
            }
        }
        if redirs.is_empty() {
            cmd
        } else {
            Command::Redirect(Box::new(cmd), redirs)
        }
    }

    fn parse_command_inner(&mut self) -> Command {
        if self.consume("(") {
            let c = self.parse_list();
            self.expect(")");
            return Command::Subshell(Box::new(c));
        }

        if self.at("{") {
            self.next();
            let c = self.parse_list();
            self.expect("}");
            return Command::Brace(Box::new(c));
        }

        if self.at_word() {
            if let Token::Word(w) = self.peek().clone() {
                let s = word_str(&w);

                match s.as_str() {
                    "if" => return self.parse_if(),
                    "for" => return self.parse_for(),
                    "select" => return self.parse_select(),
                    "while" => return self.parse_while(),
                    "until" => return self.parse_until(),
                    "case" => return self.parse_case(),
                    "coproc" => return self.parse_coproc(),
                    "function" => return self.parse_function_keyword(),
                    "[[" => return self.parse_double_bracket(),
                    _ => {}
                }

                // `a=()` is an empty array assignment, not a function named
                // `a=` (bash rejects `=` in function names).
                if !s.contains('=')
                    && self
                        .toks
                        .get(self.pos + 1)
                        .map(|t| matches!(t, Token::Op(ref x) if x == "("))
                        .unwrap_or(false)
                    && self
                        .toks
                        .get(self.pos + 2)
                        .map(|t| matches!(t, Token::Op(ref x) if x == ")"))
                        .unwrap_or(false)
                {
                    return self.parse_function(s);
                }

                if self
                    .toks
                    .get(self.pos + 1)
                    .map(|t| {
                        matches!(t, Token::Word(ref w2) if {
                            w2.0.len() == 1
                                && matches!(&w2.0[0], WordPart::Lit(x) if x == "{")
                        })
                    })
                    .unwrap_or(false)
                {
                    return self.parse_function_no_paren(s);
                }
            }
        }

        self.parse_simple()
    }

    fn parse_if(&mut self) -> Command {
        self.next();
        let cond = self.parse_list();
        self.expect("then");
        while self.consume_newline() {}
        let then_ = self.parse_list();
        let else_ = self.parse_else();
        self.expect("fi");
        Command::If(Box::new(cond), Box::new(then_), else_)
    }

    fn parse_else(&mut self) -> Option<Box<Command>> {
        if self.consume("elif") {
            let cond = self.parse_list();
            self.expect("then");
            while self.consume_newline() {}
            let then_ = self.parse_list();
            let else_ = self.parse_else();
            return Some(Box::new(Command::If(
                Box::new(cond),
                Box::new(then_),
                else_,
            )));
        }
        if self.consume("else") {
            while self.consume_newline() {}
            return Some(Box::new(self.parse_list()));
        }
        None
    }

    fn parse_coproc(&mut self) -> Command {
        self.next();

        let name = if matches!(self.peek(), Token::Word(w) if word_str(w) != "{") {
            Some(self.expect_word())
        } else {
            None
        };

        if self.at("{") {
            self.next();
            while self.consume_newline() {}
            let body = self.parse_list();
            self.expect("}");
            return Command::Coproc(name, Box::new(body));
        }

        let mut words = Vec::new();
        while self.at_word() {
            if let Token::Word(w) = self.peek().clone() {
                words.push(w);
                self.next();
            } else {
                break;
            }
        }
        Command::Coproc(name, Box::new(Command::Simple(Vec::new(), words, Vec::new())))
    }

    fn parse_for(&mut self) -> Command {
        self.next();

        if let Token::Word(w) = self.peek() {
            let raw = word_str(w);
            if raw.starts_with("((") && raw.ends_with("))") && raw.len() >= 4 {
                self.next();
                let inner = &raw[2..raw.len() - 2];
                let parts = split_top_level_semicolons(inner);
                self.consume(";");
                while self.consume_newline() {}
                self.expect("do");
                let body = self.parse_list();
                self.expect("done");
                // An omitted arithmetic-for clause (e.g. `for ((i=0;;i++))`)
                // must stay omitted: an empty condition means "loop forever",
                // not the arithmetic value 0.
                let part = |idx: usize| {
                    parts
                        .get(idx)
                        .map(|s| s.as_str())
                        .filter(|s| !s.trim().is_empty())
                        .map(str::to_owned)
                };
                return Command::CFor(
                    part(0),
                    part(1),
                    part(2),
                    Box::new(body),
                );
            }
        }

        let var = self.expect_word();
        while self.consume_newline() {}
        let mut words = Vec::new();
        if self.consume("in") {
            while self.at_word() && !self.at("do") {
                words.push(self.expect_word_obj());
            }
            self.consume(";");
            while self.consume_newline() {}
        }
        self.expect("do");
        let body = self.parse_list();
        self.expect("done");
        Command::For(var, words, Box::new(body))
    }

    fn parse_select(&mut self) -> Command {
        self.next();
        let var = self.expect_word();
        while self.consume_newline() {}
        let mut words = Vec::new();
        if self.consume("in") {
            while self.at_word() && !self.at("do") {
                words.push(self.expect_word_obj());
            }
            self.consume(";");
            while self.consume_newline() {}
        }
        self.expect("do");
        let body = self.parse_list();
        self.expect("done");
        Command::Select(var, words, Box::new(body))
    }

    fn parse_while(&mut self) -> Command {
        self.next();
        let cond = self.parse_list();
        self.expect("do");
        let body = self.parse_list();
        self.expect("done");
        Command::While(Box::new(cond), Box::new(body))
    }

    fn parse_until(&mut self) -> Command {
        self.next();
        let cond = self.parse_list();
        self.expect("do");
        let body = self.parse_list();
        self.expect("done");
        Command::Until(Box::new(cond), Box::new(body))
    }

    fn parse_case(&mut self) -> Command {
        self.next();
        let word = self.expect_word_obj();

        while self.consume_newline() {}

        self.expect("in");

        while self.consume_newline() {}

        let mut arms = Vec::new();

        while !self.at("esac") && !matches!(self.peek(), Token::Eof) {
            self.consume("(");

            let mut pats = Vec::new();
            pats.push(self.expect_word_obj());

            while self.consume("|") {
                pats.push(self.expect_word_obj());
            }

            self.expect(")");

            while self.consume_newline() {}

            let cmd = self.parse_list();

            let sep = if self.consume(";;&") {
                CaseSep::TestNext
            } else if self.consume(";&") {
                CaseSep::Fallthrough
            } else {
                self.consume(";;");
                CaseSep::Break
            };

            while self.consume_newline() {}

            arms.push((pats, cmd, sep));
        }

        self.next();

        Command::Case(word, arms)
    }

    fn parse_function(&mut self, name: String) -> Command {
        self.next();
        self.next();
        self.next();
        while self.consume_newline() {}
        let body = self.parse_command();
        Command::Function(name, Box::new(body))
    }

    fn parse_function_no_paren(&mut self, name: String) -> Command {
        self.next();
        let body = self.parse_command();
        Command::Function(name, Box::new(body))
    }

    fn parse_function_keyword(&mut self) -> Command {
        self.next();
        let name = self.expect_word();
        if self.consume("(") {
            self.expect(")");
        }
        while self.consume_newline() {}
        let body = self.parse_command();
        Command::Function(name, Box::new(body))
    }

    fn consume_newline(&mut self) -> bool {
        if matches!(self.peek(), Token::Newline) {
            self.next();
            true
        } else {
            false
        }
    }

    fn parse_simple(&mut self) -> Command {
        let mut assignments = Vec::new();
        let mut words = Vec::new();
        let mut redirs = Vec::new();
        loop {
            match self.peek() {
                Token::Word(w) => {
                    let w = w.clone();
                    self.next();

                    if is_declaration_prefix(&words) && self.at("(") {
                        // `local -a a=(x y)` — keep the array assignment as a builtin argument.
                        self.next();
                        while self.consume_newline() {}
                        let mut elems = Vec::new();
                        while !self.at(")") && !matches!(self.peek(), Token::Eof) {
                            if let Token::Word(e) = self.peek().clone() {
                                elems.push(word_str(&e));
                            }
                            self.next();
                        }
                        self.expect(")");
                        let first = word_str(&w);
                        let name = first.trim_end_matches('=').to_string();
                        let text = format!("{}=({})", name, elems.join(" "));
                        words.push(Word(vec![WordPart::Lit(text)]));
                        continue;
                    }

                    if words.is_empty() {
                        if let Some(assign) = assignment_word(&w) {
                            match assign {
                                Assignment::Scalar(name, value)
                                    if value.0.is_empty() && self.at("(") =>
                                {
                                    self.next();

                                    while self.consume_newline() {}

                                    let mut elems = Vec::new();

                                    while !self.at(")") && !matches!(self.peek(), Token::Eof) {
                                        elems.push(self.expect_word_obj());

                                        while self.consume_newline() {}
                                    }

                                    self.expect(")");

                                    assignments.push(Assignment::Array(name, elems));
                                    continue;
                                }
                                Assignment::ScalarAppend(name, value)
                                    if value.0.is_empty() && self.at("(") =>
                                {
                                    self.next();

                                    while self.consume_newline() {}

                                    let mut elems = Vec::new();

                                    while !self.at(")") && !matches!(self.peek(), Token::Eof) {
                                        elems.push(self.expect_word_obj());

                                        while self.consume_newline() {}
                                    }

                                    self.expect(")");

                                    assignments.push(Assignment::ArrayAppend(name, elems));
                                    continue;
                                }
                                other => {
                                    assignments.push(other);
                                    continue;
                                }
                            }
                        }
                    }

                    words.push(w);
                }
                Token::IoNumber(n) => {
                    let n = *n;
                    self.next();
                    if let Some(r) = self.parse_redir(Some(n)) {
                        redirs.push(r);
                    }
                }
                Token::Op(ref s) if is_redir_op(s) => {
                    if let Some(r) = self.parse_redir(None) {
                        redirs.push(r);
                    } else {
                        self.next();
                    }
                }
                Token::HereBody(body) => {
                    if self.defer_here_bodies {
                        break;
                    }
                    let body = body.clone();
                    self.next();
                    for r in redirs.iter_mut() {
                        if let Redirect::Here(_, _, _, _, ref mut b) = r {
                            if b.is_none() {
                                *b = Some(body.clone());
                                break;
                            }
                        }
                    }
                }
                _ => break,
            }
        }
        if assignments.is_empty() && words.is_empty() && redirs.is_empty() {
            Command::Empty
        } else {
            Command::Simple(assignments, words, redirs)
        }
    }

    fn parse_redir(&mut self, fd: Option<u32>) -> Option<Redirect> {
        match self.peek() {
            Token::Op(ref s) if s == "<" => {
                self.next();
                Some(Redirect::In(fd, self.expect_word_obj()))
            }
            Token::Op(ref s) if s == ">" => {
                self.next();
                Some(Redirect::Out(fd, self.expect_word_obj()))
            }
            Token::Op(ref s) if s == ">|" => {
                self.next();
                Some(Redirect::Clobber(fd, self.expect_word_obj()))
            }
            Token::Op(ref s) if s == ">>" => {
                self.next();
                Some(Redirect::Append(fd, self.expect_word_obj()))
            }
            Token::Op(ref s) if s == "<<" => {
                self.next();
                let w = self.expect_word_obj();
                let quoted = word_is_quoted(&w);
                Some(Redirect::Here(fd, w, false, quoted, None))
            }
            Token::Op(ref s) if s == "<<-" => {
                self.next();
                let w = self.expect_word_obj();
                let quoted = word_is_quoted(&w);
                Some(Redirect::Here(fd, w, true, quoted, None))
            }
            Token::Op(ref s) if s == "<<<" => {
                self.next();
                Some(Redirect::HereString(fd, self.expect_word_obj()))
            }
            Token::Op(ref s) if s == "<&" => {
                self.next();
                Some(Redirect::DupIn(fd, self.expect_word_obj()))
            }
            Token::Op(ref s) if s == ">&" => {
                self.next();
                Some(Redirect::DupOut(fd, self.expect_word_obj()))
            }
            Token::Op(ref s) if s == "<>" => {
                self.next();
                Some(Redirect::ReadWrite(fd, self.expect_word_obj()))
            }
            Token::Op(ref s) if s == "&>>" => {
                self.next();
                Some(Redirect::OutErrAppend(self.expect_word_obj()))
            }
            Token::Op(ref s) if s == "&>" => {
                self.next();
                Some(Redirect::OutErr(self.expect_word_obj()))
            }
            _ => None,
        }
    }

    fn expect(&mut self, s: &str) {
        if !self.consume(s) {
            self.syntax_error(format!("expected '{}' but found {:?}", s, self.peek()));
        }
    }

    fn expect_word(&mut self) -> String {
        match self.next() {
            Token::Word(w) => word_str(&w),
            _ => {
                self.syntax_error("expected word".to_string());
                String::new()
            }
        }
    }

    fn expect_word_obj(&mut self) -> Word {
        match self.next() {
            Token::Word(w) => w,
            _ => {
                self.syntax_error("expected word".to_string());
                Word(Vec::new())
            }
        }
    }

    fn parse_double_bracket(&mut self) -> Command {
        self.next();

        while self.consume_newline() {}

        let expr = self.parse_cond_or();

        while self.consume_newline() {}

        if !self.consume_word_str("]]") {
            self.syntax_error("expected ']]'".to_string());
        }

        Command::Cond(Box::new(expr))
    }

    fn parse_cond_or(&mut self) -> CondExpr {
        let mut left = self.parse_cond_and();

        loop {
            while self.consume_newline() {}

            if !self.consume("||") {
                break;
            }

            while self.consume_newline() {}

            let right = self.parse_cond_and();
            left = CondExpr::Or(Box::new(left), Box::new(right));
        }

        left
    }

    fn parse_cond_and(&mut self) -> CondExpr {
        let mut left = self.parse_cond_primary();

        loop {
            while self.consume_newline() {}

            if !self.consume("&&") {
                break;
            }

            while self.consume_newline() {}

            let right = self.parse_cond_primary();
            left = CondExpr::And(Box::new(left), Box::new(right));
        }

        left
    }

    fn parse_cond_primary(&mut self) -> CondExpr {
        if self.consume_word_str("!") {
            while self.consume_newline() {}

            let expr = self.parse_cond_primary();
            return CondExpr::Not(Box::new(expr));
        }

        while self.consume_newline() {}
        if self.consume("(") {
            while self.consume_newline() {}
            let expr = self.parse_cond_or();
            while self.consume_newline() {}
            if !self.consume(")") {
                self.syntax_error("expected ')' inside [[ condition".to_string());
            }
            return CondExpr::Paren(Box::new(expr));
        }
        self.parse_cond_test()
    }

    fn parse_cond_test(&mut self) -> CondExpr {
        while self.consume_newline() {}
        let lhs = self.expect_word_obj();
        loop {
            if self.at_word_str("]]") || self.at("&&") || self.at("||") || self.at(")") {
                return CondExpr::Unary("-n".to_string(), lhs);
            }
            if self.consume_newline() {
                continue;
            }
            break;
        }
        let lhs_str = word_str(&lhs);
        if self.is_cond_unary_op(&lhs_str) {
            while self.consume_newline() {}
            let rhs = self.expect_word_obj();
            return CondExpr::Unary(lhs_str, rhs);
        }
        let op = if self.consume("<") {
            "<".to_string()
        } else if self.consume(">") {
            ">".to_string()
        } else if self.consume_word_str("==") {
            "==".to_string()
        } else if self.consume_word_str("=") {
            "=".to_string()
        } else if self.consume_word_str("!=") {
            "!=".to_string()
        } else if self.consume_word_str("=~") || self.consume("=~") {
            "=~".to_string()
        } else if self.consume_word_str("-eq") {
            "-eq".to_string()
        } else if self.consume_word_str("-ne") {
            "-ne".to_string()
        } else if self.consume_word_str("-lt") {
            "-lt".to_string()
        } else if self.consume_word_str("-le") {
            "-le".to_string()
        } else if self.consume_word_str("-gt") {
            "-gt".to_string()
        } else if self.consume_word_str("-ge") {
            "-ge".to_string()
        } else if self.consume_word_str("-nt") {
            "-nt".to_string()
        } else if self.consume_word_str("-ot") {
            "-ot".to_string()
        } else if self.consume_word_str("-ef") {
            "-ef".to_string()
        } else {
            self.syntax_error("expected operator inside [[ condition".to_string());
            return CondExpr::Unary("-n".to_string(), lhs);
        };
        while self.consume_newline() {}
        let rhs = if op == "=~" {
            // In bash, the unquoted RHS of =~ is a regex. Keep the word parts
            // intact so parameter/command expansions still happen, and turn
            // regex operator tokens (e.g. the parentheses in `([a-z]+)`) into
            // literal pattern pieces. Quoting information is retained too, so
            // quoted parts can be matched as literal text.
            let mut parts = Vec::new();
            loop {
                match self.peek().clone() {
                    Token::Word(w) if word_str(&w) == "]]" => break,
                    Token::Word(w) => {
                        parts.extend(w.0);
                        self.next();
                    }
                    Token::Op(s) if !matches!(s.as_str(), "&&" | "||" | ";") => {
                        parts.push(WordPart::Lit(s));
                        self.next();
                    }
                    _ => break,
                }
            }
            Word(parts)
        } else {
            self.expect_word_obj()
        };
        while self.consume_newline() {}
        CondExpr::Binary(op, lhs, rhs)
    }

    fn is_cond_unary_op(&self, s: &str) -> bool {
        matches!(
            s,
            "-z" | "-n"
                | "-e"
                | "-f"
                | "-d"
                | "-h"
                | "-L"
                | "-s"
                | "-r"
                | "-w"
                | "-x"
                | "-b"
                | "-c"
                | "-p"
                | "-S"
                | "-t"
                | "-u"
                | "-g"
                | "-k"
                | "-G"
                | "-N"
                | "-O"
                | "-v"
                | "-R"
                | "-o"
        )
    }
}

fn is_redir_op(s: &str) -> bool {
    matches!(
        s,
        "<<<" | "<" | ">" | ">|" | ">>" | "<<" | "<<-" | "<&" | ">&" | "<>" | "&>" | "&>>"
    )
}

pub fn word_str(w: &Word) -> String {
    let mut s = String::new();
    for p in &w.0 {
        match p {
            WordPart::Lit(x) | WordPart::SQuote(x) => s.push_str(x),
            WordPart::Tilde(x) => {
                s.push('~');
                s.push_str(x);
            }
            WordPart::Param(n, _) => {
                s.push('$');
                s.push_str(n);
            }
            WordPart::Cmd(c) => {
                s.push_str("$(");
                s.push_str(c);
                s.push(')');
            }
            WordPart::Arith(c) => {
                s.push_str("$((");
                s.push_str(c);
                s.push_str("))");
            }
            WordPart::ProcSubIn(c) => {
                s.push_str("<(");
                s.push_str(c);
                s.push(')');
            }
            WordPart::ProcSubOut(c) => {
                s.push_str(">(");
                s.push_str(c);
                s.push(')');
            }
            WordPart::DQuote(parts) => {
                s.push('"');
                for p in parts {
                    match p {
                        WordPart::Lit(x) | WordPart::SQuote(x) => s.push_str(x),
                        WordPart::Param(n, _) => {
                            s.push('$');
                            s.push_str(n);
                        }
                        WordPart::Cmd(c) => {
                            s.push_str("$(");
                            s.push_str(c);
                            s.push(')');
                        }
                        WordPart::Arith(c) => {
                            s.push_str("$((");
                            s.push_str(c);
                            s.push_str("))");
                        }
                        WordPart::ProcSubIn(c) => {
                            s.push_str("<(");
                            s.push_str(c);
                            s.push(')');
                        }
                        WordPart::ProcSubOut(c) => {
                            s.push_str(">(");
                            s.push_str(c);
                            s.push(')');
                        }
                        WordPart::DQuote(inner) => {
                            let inner_word = Word(inner.clone());
                            s.push_str(&word_str(&inner_word));
                        }
                        WordPart::Tilde(x) => {
                            s.push('~');
                            s.push_str(x);
                        }
                    }
                }
                s.push('"');
            }
        }
    }
    s
}

// `local -a x=(...)`, `declare -A m=([k]=v)`, etc. carry assignments after flags.
fn is_declaration_prefix(words: &[Word]) -> bool {
    let first = match words.first() {
        Some(w) if w.0.len() == 1 => match &w.0[0] {
            WordPart::Lit(s) => s.as_str(),
            _ => return false,
        },
        _ => return false,
    };
    if !matches!(first, "local" | "declare" | "typeset" | "export" | "readonly") {
        return false;
    }
    words[1..].iter().all(|w| {
        w.0.len() == 1
            && matches!(&w.0[0], WordPart::Lit(s) if s.starts_with('-') && !s.contains('='))
    })
}

fn assignment_word(w: &Word) -> Option<Assignment> {
    // The name may contain a subscript whose text is an expansion, as in
    // `a[$k]=v`. Rebuild source fragments per part so the `=` can be found
    // even when it follows a dynamic subscript, while keeping the value's
    // original expansion parts intact.
    let mut name_source = String::new();
    let mut eq_at = None;
    for (idx, part) in w.0.iter().enumerate() {
        let frag = word_source(&Word(vec![part.clone()]));
        if let Some(pos) = frag.find('=') {
            name_source.push_str(&frag[..pos]);
            eq_at = Some((idx, pos + 1));
            break;
        }
        name_source.push_str(&frag);
    }
    let (eq_part, eq_off) = eq_at?;
    let (name, append) = match name_source.strip_suffix('+') {
        Some(base) => (base, true),
        None => (name_source.as_str(), false),
    };
    if !is_valid_assign_name(name) {
        return None;
    }
    let eq_frag = word_source(&Word(vec![w.0[eq_part].clone()]));
    let rest = &eq_frag[eq_off..];
    let mut parts = Vec::new();
    if !rest.is_empty() {
        parts.push(WordPart::Lit(rest.to_string()));
    }
    parts.extend(w.0.iter().skip(eq_part + 1).cloned());
    let value = Word(parts);
    Some(if append {
        Assignment::ScalarAppend(name.to_string(), value)
    } else {
        Assignment::Scalar(name.to_string(), value)
    })
}

fn split_top_level_semicolons(s: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    for c in s.chars() {
        if let Some(q) = quote {
            current.push(c);
            if c == q {
                quote = None;
            }
            continue;
        }
        match c {
            '\'' | '"' | '`' => {
                quote = Some(c);
                current.push(c);
            }
            '(' | '[' | '{' => {
                depth += 1;
                current.push(c);
            }
            ')' | ']' | '}' => {
                depth -= 1;
                current.push(c);
            }
            ';' if depth == 0 => {
                parts.push(std::mem::take(&mut current));
            }
            _ => current.push(c),
        }
    }
    parts.push(current);
    parts
}

fn is_valid_assign_name(s: &str) -> bool {
    if let Some(start) = s.find('[') {
        if !s.ends_with(']') {
            return false;
        }

        let base = &s[..start];
        let idx = &s[start + 1..s.len() - 1];

        return is_valid_var_name(base) && !idx.is_empty();
    }

    is_valid_var_name(s)
}

fn is_valid_var_name(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn word_is_quoted(w: &Word) -> bool {
    w.0.iter()
        .any(|p| matches!(p, WordPart::SQuote(_) | WordPart::DQuote(_)))
}
