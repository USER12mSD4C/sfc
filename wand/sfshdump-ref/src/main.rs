use std::collections::HashMap;
use std::io::Read;
fn main() {
    let mode = std::env::args().nth(1).unwrap_or_else(|| "ast".to_string());
    let mut input = String::new();
    let _ = std::io::stdin().read_to_string(&mut input);
    if mode == "expand" {
        let mut setup = input.as_str();
        let mut owned: Vec<String> = Vec::new();
        if let Some(pos) = input.find("\n%%%\n") {
            setup = &input[..pos];
            owned = input[pos + 5..].lines().map(|s| s.to_string()).collect();
        } else if let Some(rest) = input.strip_prefix("%%%\n") {
            setup = "";
            owned = rest.lines().map(|s| s.to_string()).collect();
        } else if input == "%%%" {
            setup = "";
        }
        let mut vars = sfc::sfsh::vars::ShellVars::new();
        let mut aliases: HashMap<String, String> = HashMap::new();
        let mut funcs: HashMap<String, sfc::sfsh::ast::Command> = HashMap::new();
        let mut jobs = sfc::sfsh::job::JobTable::new();
        let pgid = 0;
        if !setup.trim().is_empty() {
            sfc::sfsh::exec::execute_script(setup, &mut vars, &mut aliases, &mut funcs, &mut jobs, pgid);
        }
        for line in &owned {
            let w = sfc::sfsh::lexer::parse_word(line);
            let fields = sfc::sfsh::expand::expand_word(&w, &mut vars, &aliases, &funcs);
            println!("{:?}", fields);
        }
        return;
    }
    let toks = sfc::sfsh::lexer::lex(&input);
    if mode == "tokens" {
        for t in &toks {
            println!("{:?}", t);
        }
        return;
    }
    let mut p = sfc::sfsh::parser::Parser::new(toks);
    let cmd = p.parse();
    println!("{:?}", cmd);
    if let Some(e) = p.error() {
        eprintln!("ERROR: {}", e);
    }
}
