use std::env;

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!("expr: missing operand");
        std::process::exit(2);
    }

    if args[0] == "length" && args.len() == 2 {
        let n = args[1].chars().count();
        println!("{}", n);
        std::process::exit(if n == 0 { 1 } else { 0 });
    }

    if args[0] == "substr" && args.len() == 4 {
        let s = &args[1];
        let pos = args[2].parse::<i64>().unwrap_or(0);
        let len = args[3].parse::<i64>().unwrap_or(0);
        let out = substr_chars(s, pos, len);
        println!("{}", out);
        std::process::exit(if out.is_empty() { 1 } else { 0 });
    }

    if args[0] == "index" && args.len() == 3 {
        let s = &args[1];
        let chars = &args[2];
        let idx = index_chars(s, chars);
        println!("{}", idx);
        std::process::exit(if idx == 0 { 1 } else { 0 });
    }

    if args[0] == "match" && args.len() == 3 {
        let s = &args[1];
        let re = &args[2];
        let (matched_len, capture) = regex_match_anchored(s, re);
        if let Some(cap) = capture {
            println!("{}", cap);
            // GNU expr: numeric-looking 0 or empty string gives exit 1
            let numeric_zero = cap.parse::<i64>().map(|n| n == 0).unwrap_or(false);
            std::process::exit(if cap.is_empty() || numeric_zero { 1 } else { 0 });
        } else {
            println!("{}", matched_len);
            std::process::exit(if matched_len == 0 { 1 } else { 0 });
        }
    }

    if args.len() == 3 {
        let left = &args[0];
        let op = &args[1];
        let right = &args[2];

        let left_num = left.parse::<i64>();
        let right_num = right.parse::<i64>();

        match (left_num, right_num) {
            (Ok(l), Ok(r)) => {
                let result = match op.as_str() {
                    "+" => Some(l.wrapping_add(r)),
                    "-" => Some(l.wrapping_sub(r)),
                    "*" => Some(l.wrapping_mul(r)),
                    "/" => {
                        if r == 0 {
                            eprintln!("expr: division by zero");
                            std::process::exit(3);
                        }
                        Some(l / r)
                    }
                    "%" => {
                        if r == 0 {
                            eprintln!("expr: division by zero");
                            std::process::exit(3);
                        }
                        Some(l % r)
                    }
                    "=" | "==" => Some(if l == r { 1 } else { 0 }),
                    "!=" => Some(if l != r { 1 } else { 0 }),
                    "<" => Some(if l < r { 1 } else { 0 }),
                    "<=" => Some(if l <= r { 1 } else { 0 }),
                    ">" => Some(if l > r { 1 } else { 0 }),
                    ">=" => Some(if l >= r { 1 } else { 0 }),
                    _ => None,
                };

                if let Some(val) = result {
                    println!("{}", val);
                    std::process::exit(if val == 0 { 1 } else { 0 });
                }
            }
            _ => {
                let val = match op.as_str() {
                    "=" | "==" => if left == right { 1 } else { 0 },
                    "!=" => if left != right { 1 } else { 0 },
                    "<" => if left < right { 1 } else { 0 },
                    "<=" => if left <= right { 1 } else { 0 },
                    ">" => if left > right { 1 } else { 0 },
                    ">=" => if left >= right { 1 } else { 0 },
                    _ => {
                        eprintln!("expr: non-integer argument");
                        std::process::exit(2);
                    }
                };
                println!("{}", val);
                std::process::exit(if val == 0 { 1 } else { 0 });
            }
        }
    }

    // Fallback: print first arg (GNU expr ARG returns ARG; exit 1 if null/0)
    println!("{}", args[0]);
    let v = &args[0];
    let is_zero = v.parse::<i64>().map(|n| n == 0).unwrap_or(false);
    std::process::exit(if v.is_empty() || is_zero { 1 } else { 0 });
}

fn substr_chars(s: &str, pos: i64, len: i64) -> String {
    if pos <= 0 || len <= 0 {
        return String::new();
    }
    let start = (pos - 1) as usize;
    let take = len as usize;
    s.chars().skip(start).take(take).collect()
}

fn index_chars(s: &str, chars: &str) -> usize {
    let set: Vec<char> = chars.chars().collect();
    for (i, c) in s.chars().enumerate() {
        if set.contains(&c) {
            return i + 1;
        }
    }
    0
}

// Simple anchored regex matcher for GNU expr match.
// Supports: literals, ., *, \( \) capture (first), character classes [...], ^ ignored at start.
// Returns (match_length_in_chars, optional_capture).
fn regex_match_anchored(s: &str, re: &str) -> (usize, Option<String>) {
    let s_chars: Vec<char> = s.chars().collect();
    let re_chars: Vec<char> = re.chars().collect();
    let mut ri = 0;
    // GNU expr match implicitly anchors at start; allow optional '^'
    if ri < re_chars.len() && re_chars[ri] == '^' {
        ri += 1;
    }
    let mut cap_start: Option<usize> = None;
    let mut cap_end: Option<usize> = None;
    let mut group_stack: Vec<usize> = Vec::new();
    let result = match_here(&s_chars, 0, &re_chars, ri, &mut cap_start, &mut cap_end, &mut group_stack);
    match result {
        Some(si) => {
            let cap = if let (Some(a), Some(b)) = (cap_start, cap_end) {
                Some(s_chars[a..b].iter().collect())
            } else {
                None
            };
            (si, cap)
        }
        None => (0, None),
    }
}

#[derive(Clone)]
enum Atom {
    Any,
    Literal(char),
    Class { chars: Vec<char>, negated: bool },
}

fn parse_atom(re: &[char], ri: usize) -> Option<(Atom, usize)> {
    if ri >= re.len() {
        return None;
    }
    let c = re[ri];
    if c == '.' {
        Some((Atom::Any, ri + 1))
    } else if c == '[' {
        let mut j = ri + 1;
        let negated = if j < re.len() && re[j] == '^' {
            j += 1;
            true
        } else {
            false
        };
        let mut chars = Vec::new();
        if j < re.len() && re[j] == ']' {
            chars.push(']');
            j += 1;
        }
        while j < re.len() && re[j] != ']' {
            if j + 2 < re.len() && re[j + 1] == '-' && re[j + 2] != ']' {
                let start = re[j] as u32;
                let end = re[j + 2] as u32;
                let (lo, hi) = if start <= end { (start, end) } else { (end, start) };
                for v in lo..=hi {
                    if let Some(ch) = char::from_u32(v) {
                        chars.push(ch);
                    }
                }
                j += 3;
            } else {
                chars.push(re[j]);
                j += 1;
            }
        }
        if j < re.len() && re[j] == ']' {
            j += 1;
        }
        Some((Atom::Class { chars, negated }, j))
    } else if c == '\\' && ri + 1 < re.len() {
        let next = re[ri + 1];
        // \( and \) handled at higher level, but if escaped literal
        Some((Atom::Literal(next), ri + 2))
    } else {
        Some((Atom::Literal(c), ri + 1))
    }
}

fn atom_matches(atom: &Atom, c: char) -> bool {
    match atom {
        Atom::Any => true,
        Atom::Literal(l) => c == *l,
        Atom::Class { chars, negated } => {
            let found = chars.contains(&c);
            if *negated { !found } else { found }
        }
    }
}

fn match_here(
    s: &[char],
    si: usize,
    re: &[char],
    ri: usize,
    cap_start: &mut Option<usize>,
    cap_end: &mut Option<usize>,
    group_stack: &mut Vec<usize>,
) -> Option<usize> {
    let mut si = si;
    let mut ri = ri;
    loop {
        // Handle group open \(
        if ri + 1 < re.len() && re[ri] == '\\' && re[ri + 1] == '(' {
            let stack_pos = group_stack.len();
            group_stack.push(si);
            let saved_start = *cap_start;
            let saved_end = *cap_end;
            let res = match_here(s, si, re, ri + 2, cap_start, cap_end, group_stack);
            if let Some(end_si) = res {
                // match_here consumed until \) and beyond - already handled
                return Some(end_si);
            }
            // backtrack
            group_stack.truncate(stack_pos);
            *cap_start = saved_start;
            *cap_end = saved_end;
            return None;
        }
        // Handle group close \)
        if ri + 1 < re.len() && re[ri] == '\\' && re[ri + 1] == ')' {
            if let Some(start) = group_stack.pop() {
                let saved_start = *cap_start;
                let saved_end = *cap_end;
                if cap_start.is_none() {
                    *cap_start = Some(start);
                    *cap_end = Some(si);
                }
                let res = match_here(s, si, re, ri + 2, cap_start, cap_end, group_stack);
                if res.is_some() {
                    return res;
                }
                *cap_start = saved_start;
                *cap_end = saved_end;
                group_stack.push(start);
                return None;
            } else {
                // unmatched close, treat as literal
            }
        }

        if ri >= re.len() || (ri + 1 == re.len() && re[ri] == '$') {
            // Allow trailing $ as end anchor
            if ri < re.len() && re[ri] == '$' {
                if si == s.len() { return Some(si); } else { return None; }
            }
            return Some(si);
        }
        if re[ri] == '$' && ri + 1 == re.len() {
            return if si == s.len() { Some(si) } else { None };
        }

        // Parse atom
        if ri + 1 < re.len() && re[ri] == '\\' && (re[ri + 1] == '(' || re[ri + 1] == ')') {
            // should have been handled above
            return None;
        }
        let (atom, next_ri) = match parse_atom(re, ri) {
            Some(x) => x,
            None => return Some(si),
        };

        // Check for * repetition
        if next_ri < re.len() && re[next_ri] == '*' {
            let after_star = next_ri + 1;
            // Greedy: try longest first
            let mut k = si;
            while k < s.len() && atom_matches(&atom, s[k]) {
                k += 1;
            }
            loop {
                let saved_start = *cap_start;
                let saved_end = *cap_end;
                let saved_stack = group_stack.clone();
                if let Some(res) = match_here(s, k, re, after_star, cap_start, cap_end, group_stack) {
                    return Some(res);
                }
                *cap_start = saved_start;
                *cap_end = saved_end;
                *group_stack = saved_stack;
                if k == si {
                    break;
                }
                k -= 1;
            }
            return None;
        }

        // Single atom match
        if si < s.len() && atom_matches(&atom, s[si]) {
            si += 1;
            ri = next_ri;
            continue;
        } else {
            return None;
        }
    }
}
