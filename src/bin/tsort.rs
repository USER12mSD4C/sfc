use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::fs;
use std::io::{self, Read, Write};

const VERSION: &str = "tsort (sfc coreutils) 1.6.0";
const HELP: &str = "Usage: tsort [OPTION] [FILE]\n\
Write totally ordered list consistent with the partial ordering in FILE.\n\
\n\
With no FILE, or when FILE is -, read standard input.\n\
\n\
      --help     display this help and exit\n\
      --version  output version information and exit";

fn tsort(tokens: &[String], label: &str) -> i32 {
    // Build graph: edges a -> b for each pair (a,b)
    let mut nodes: BTreeMap<String, usize> = BTreeMap::new();
    let mut names: Vec<String> = Vec::new();
    let mut adj: Vec<BTreeSet<usize>> = Vec::new();
    let mut indeg: Vec<usize> = Vec::new();

    let get_id = |name: String, nodes: &mut BTreeMap<String, usize>, names: &mut Vec<String>, adj: &mut Vec<BTreeSet<usize>>, indeg: &mut Vec<usize>| -> usize {
        if let Some(&id) = nodes.get(&name) {
            return id;
        }
        let id = names.len();
        nodes.insert(name.clone(), id);
        names.push(name);
        adj.push(BTreeSet::new());
        indeg.push(0);
        id
    };

    let mut i = 0;
    while i + 1 < tokens.len() {
        let a = tokens[i].clone();
        let b = tokens[i + 1].clone();
        let u = get_id(a, &mut nodes, &mut names, &mut adj, &mut indeg);
        let v = get_id(b, &mut nodes, &mut names, &mut adj, &mut indeg);
        if u != v && adj[u].insert(v) {
            indeg[v] += 1;
        }
        i += 2;
    }
    if i < tokens.len() {
        // Odd token: GNU tsort treats as error
        eprintln!("tsort: {}: input contains an odd number of tokens", label);
        return 1;
    }

    // Kahn's algorithm with deterministic choice: smallest name among zero-indegree.
    // BTreeSet gives lexicographic order of names by storing (name,id)? Easier: use BTreeSet of (name,id) via indices.
    let mut ready: BTreeSet<(String, usize)> = BTreeSet::new();
    for id in 0..names.len() {
        if indeg[id] == 0 {
            ready.insert((names[id].clone(), id));
        }
    }

    let mut out: Vec<usize> = Vec::with_capacity(names.len());
    let mut indeg_mut = indeg.clone();
    let mut adj_mut = adj.clone();

    while let Some((_, u)) = ready.iter().next().cloned() {
        ready.remove(&(names[u].clone(), u));
        out.push(u);
        let neighbors: Vec<usize> = adj_mut[u].iter().copied().collect();
        for v in neighbors {
            if indeg_mut[v] > 0 {
                indeg_mut[v] -= 1;
                if indeg_mut[v] == 0 {
                    ready.insert((names[v].clone(), v));
                }
            }
        }
        adj_mut[u].clear();
    }

    let mut exit_code = 0;
    if out.len() != names.len() {
        // Cycle detected. GNU tsort reports cycles to stderr and breaks them by
        // picking a remaining node (smallest by its ordering) to proceed.
        // We'll emit a diagnostic per cycle break attempt.
        let mut emitted = vec![false; names.len()];
        for &u in &out { emitted[u] = true; }
        while out.len() != names.len() {
            // find cycle: pick remaining node with smallest name that is in a cycle
            // Simple approach: pick smallest-name remaining node, report cycle, force it out.
            let mut candidate: Option<usize> = None;
            for id in 0..names.len() {
                if !emitted[id] {
                    if candidate.map_or(true, |c| names[id] < names[c]) {
                        candidate = Some(id);
                    }
                }
            }
            let Some(u) = candidate else { break };
            eprintln!("tsort: {}: input contains a loop:", label);
            // Try to show a cycle path starting at u
            if let Some(cycle) = find_cycle(&adj, &emitted) {
                for node in &cycle {
                    eprintln!("tsort: {}", names[*node]);
                }
            } else {
                eprintln!("tsort: {}", names[u]);
            }
            exit_code = 1;
            // break cycle by forcing u
            emitted[u] = true;
            out.push(u);
            let neighbors: Vec<usize> = adj[u].iter().copied().collect();
            for v in neighbors {
                if !emitted[v] && indeg_mut[v] > 0 {
                    indeg_mut[v] -= 1;
                }
            }
            // Continue Kahn from newly freed nodes
            let mut ready2: BTreeSet<(String, usize)> = BTreeSet::new();
            for id in 0..names.len() {
                if !emitted[id] && indeg_mut[id] == 0 {
                    ready2.insert((names[id].clone(), id));
                }
            }
            while let Some((_, n)) = ready2.iter().next().cloned() {
                ready2.remove(&(names[n].clone(), n));
                if emitted[n] { continue; }
                emitted[n] = true;
                out.push(n);
                let ns: Vec<usize> = adj[n].iter().copied().collect();
                for v in ns {
                    if !emitted[v] && indeg_mut[v] > 0 {
                        indeg_mut[v] -= 1;
                        if indeg_mut[v] == 0 {
                            ready2.insert((names[v].clone(), v));
                        }
                    }
                }
            }
        }
    }

    let stdout = io::stdout();
    let mut outw = io::BufWriter::new(stdout.lock());
    for id in out {
        let _ = writeln!(outw, "{}", names[id]);
    }
    exit_code
}

fn find_cycle(adj: &[BTreeSet<usize>], emitted: &[bool]) -> Option<Vec<usize>> {
    let n = adj.len();
    let mut color = vec![0u8; n]; // 0=unseen,1=stack,2=done
    let mut stack: Vec<(usize, std::collections::btree_set::IntoIter<usize>)> = Vec::new();
    let mut path: Vec<usize> = Vec::new();
    for start in 0..n {
        if emitted[start] || color[start] != 0 { continue; }
        color[start] = 1;
        path.push(start);
        stack.push((start, adj[start].clone().into_iter()));
        while let Some((u, it)) = stack.last_mut() {
            let u = *u;
            let mut found = None;
            for v in it.by_ref() {
                if emitted[v] { continue; }
                if color[v] == 1 {
                    found = Some((v, true));
                    break;
                }
                if color[v] == 0 {
                    found = Some((v, false));
                    break;
                }
            }
            match found {
                Some((v, true)) => {
                    // cycle found: slice path from v
                    if let Some(pos) = path.iter().position(|&x| x == v) {
                        let cyc: Vec<usize> = path[pos..].to_vec();
                        return Some(cyc);
                    }
                    return Some(vec![v, v]);
                }
                Some((v, false)) => {
                    color[v] = 1;
                    path.push(v);
                    stack.push((v, adj[v].clone().into_iter()));
                }
                None => {
                    color[u] = 2;
                    path.pop();
                    stack.pop();
                }
            }
        }
    }
    None
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut files: Vec<String> = Vec::new();
    for arg in &args {
        match arg.as_str() {
            "--help" => { println!("{}", HELP); return; }
            "--version" => { println!("{}", VERSION); return; }
            "--" => {}
            s if s.starts_with('-') && s.len() > 1 && s != "-" => {
                eprintln!("tsort: unrecognized option '{}'", s);
                eprintln!("Try 'tsort --help' for more information.");
                std::process::exit(1);
            }
            _ => files.push(arg.clone()),
        }
    }

    let mut input = String::new();
    if files.is_empty() || (files.len() == 1 && files[0] == "-") {
        if let Err(e) = io::stdin().read_to_string(&mut input) {
            eprintln!("tsort: -: {}", e);
            std::process::exit(1);
        }
    } else {
        for name in &files {
            if name == "-" {
                if let Err(e) = io::stdin().read_to_string(&mut input) {
                    eprintln!("tsort: -: {}", e);
                    std::process::exit(1);
                }
            } else {
                match fs::read_to_string(name) {
                    Ok(s) => { input.push_str(&s); input.push('\n'); }
                    Err(e) => { eprintln!("tsort: {}: {}", name, e); std::process::exit(1); }
                }
            }
        }
    }

    let label = files.first().map(|s| s.as_str()).unwrap_or("-");
    let tokens: Vec<String> = input.split_whitespace().map(|s| s.to_string()).collect();
    let code = tsort(&tokens, label);
    std::process::exit(code);
}
