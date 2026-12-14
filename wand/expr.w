sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>
#import "bre"

sect.ewil_expr
    u8 val[8192];
    u64 vlen = 0;
    u64 is_int = 0;
    i64 ival = 0;
    u64 pos = 0;
    u64 argc = 0;
    u64 argv = 0;
    u64 err = 0;
    u64 cap_start = 0;
    u64 cap_end = 0;
    u64 cap_ok = 0;
    u8 arg1[8192];
    u64 arg1len = 0;
EOS

fn v_int(i64 v) {
    u8 tmp[32];
    u8 d[24];
    u64 n = 0;
    u64 m = 0;
    u64 k = 0;
    u64 j = 0;
    if (v < 0) { tmp[n] = 45; n = n + 1; m = (u64)(0 - v); } else { m = (u64)v; }
    if (m == 0) { d[0] = 48; k = 1; }
    while (m > 0) { d[k] = (u8)(48 + m % 10); k = k + 1; m = m / 10; }
    while (k > 0) { k = k - 1; tmp[n] = d[k]; n = n + 1; }
    while (j < n) { ewil_expr:val[j] = tmp[j]; j = j + 1; }
    ewil_expr:val[n] = 0;
    ewil_expr:vlen = n;
    ewil_expr:is_int = 1;
    ewil_expr:ival = v;
}

fn v_str(u8* s, u64 n) {
    u64 i = 0;
    while (i < n && i < 8191) { ewil_expr:val[i] = s[i]; i = i + 1; }
    ewil_expr:val[i] = 0;
    ewil_expr:vlen = i;
    ewil_expr:is_int = 0;
    ewil_expr:ival = 0;
}

fn tok() -> u8* {
    if (ewil_expr:pos < ewil_expr:argc) { return(get_arg(ewil_expr:argv, ewil_expr:pos)); }
    return(null);
}

fn tok_is(u8* s) -> u64 {
    u8* t = tok();
    if (t == null) { return(0); }
    if (strcmp(t, s) == 0) { return(1); }
    return(0);
}

fn advance() {
    ewil_expr:pos = ewil_expr:pos + 1;
}

fn is_number(u8* s) -> u64 {
    u64 i = 0;
    if (s == null) { return(0); }
    if (s[0] == 45) { i = 1; }
    if (s[i] == 0) { return(0); }
    while (s[i] != 0) {
        if (s[i] < 48 || s[i] > 57) { return(0); }
        i = i + 1;
    }
    return(1);
}

fn parse_i64(u8* s) -> i64 {
    u64 i = 0;
    u64 neg = 0;
    u64 v = 0;
    if (s[0] == 45) { neg = 1; i = 1; }
    while (s[i] != 0) { v = v * 10 + (u64)(s[i] - 48); i = i + 1; }
    if (neg == 1) { return(0 - (i64)v); }
    return((i64)v);
}

fn cmp_str(u8* a, u64 al, u8* b, u64 bl) -> i64 {
    u64 i = 0;
    while (i < al && i < bl) {
        if (a[i] != b[i]) { if (a[i] < b[i]) { return(-1); } return(1); }
        i = i + 1;
    }
    if (al < bl) { return(-1); }
    if (al > bl) { return(1); }
    return(0);
}

fn truth() -> u64 {
    if (ewil_expr:is_int == 1) {
        if (ewil_expr:ival != 0) { return(1); }
        return(0);
    }
    if (ewil_expr:vlen != 0) { return(1); }
    return(0);
}

// ---- BRE matcher -------------------------------------------------------
// Supports: literals, '.', '*', '^', '$', '[...]', escaped literals,
// \\+ and \\? quantifiers, and one capturing \\( ... \\) group.

fn do_match(u8* str, u64 slen, u8* pat, u64 plen) {
    u64 has_group = 0;
    u64 pi = 0;
    i64 end = 0;
    while (pi < plen) {
        if (pat[pi] == 92 && pi + 1 < plen && pat[pi + 1] == 40) { has_group = 1; }
        pi = pi + 1;
    }
    end = bre_match(str, slen, pat, plen);
    if (end >= 0) {
        if (ewil_bre:cap_ok == 1) {
            v_str(str + ewil_bre:cap_start, ewil_bre:cap_end - ewil_bre:cap_start);
        } else {
            v_int(end);
        }
        return;
    }
    if (has_group == 1) { v_str("", 0); }
    else { v_int(0); }
}

// ---- expression grammar -------------------------------------------------
// Precedence low to high: | & comparisons +- */% :

fn p_or() {
    u8 lstr[8192];
    u64 llen = 0;
    u64 ltruth = 0;
    u64 k = 0;
    p_and();
    while (tok_is("|") == 1) {
        llen = ewil_expr:vlen;
        ltruth = truth();
        k = 0;
        while (k < llen) { lstr[k] = ewil_expr:val[k]; k = k + 1; }
        advance();
        p_and();
        if (ltruth == 1) { v_str(lstr*adr, llen); }
    }
}

fn p_and() {
    u8 lstr[8192];
    u64 llen = 0;
    u64 ltruth = 0;
    u64 rtruth = 0;
    u64 k = 0;
    p_cmp();
    while (tok_is("&") == 1) {
        llen = ewil_expr:vlen;
        ltruth = truth();
        k = 0;
        while (k < llen) { lstr[k] = ewil_expr:val[k]; k = k + 1; }
        advance();
        p_cmp();
        rtruth = truth();
        if (ltruth == 1 && rtruth == 1) { v_str(lstr*adr, llen); }
        else { v_int(0); }
    }
}

fn p_cmp() {
    u8 lstr[8192];
    u64 llen = 0;
    u64 lint = 0;
    i64 lval = 0;
    u64 rint = 0;
    i64 rval = 0;
    u64 op = 0;
    i64 cv = 0;
    u64 res = 0;
    u64 k = 0;
    p_add();
    while (1) {
        u8* t = tok();
        op = 0;
        if (t == null) { return; }
        if (strcmp(t, "=") == 0 || strcmp(t, "==") == 0) { op = 1; }
        else if (strcmp(t, "!=") == 0) { op = 2; }
        else if (strcmp(t, "<") == 0) { op = 3; }
        else if (strcmp(t, "<=") == 0) { op = 4; }
        else if (strcmp(t, ">") == 0) { op = 5; }
        else if (strcmp(t, ">=") == 0) { op = 6; }
        if (op == 0) { return; }
        llen = ewil_expr:vlen;
        lint = ewil_expr:is_int;
        lval = ewil_expr:ival;
        k = 0;
        while (k < llen) { lstr[k] = ewil_expr:val[k]; k = k + 1; }
        advance();
        p_add();
        rint = ewil_expr:is_int;
        rval = ewil_expr:ival;
        if (lint == 1 && rint == 1) {
            cv = 0;
            if (lval < rval) { cv = -1; }
            else if (lval > rval) { cv = 1; }
        } else {
            cv = cmp_str(lstr*adr, llen, ewil_expr:val*adr, ewil_expr:vlen);
        }
        res = 0;
        if (op == 1 && cv == 0) { res = 1; }
        if (op == 2 && cv != 0) { res = 1; }
        if (op == 3 && cv < 0) { res = 1; }
        if (op == 4 && cv <= 0) { res = 1; }
        if (op == 5 && cv > 0) { res = 1; }
        if (op == 6 && cv >= 0) { res = 1; }
        v_int((i64)res);
    }
}

fn p_add() {
    i64 lval = 0;
    u64 lint = 0;
    u8 op = 0;
    u8* tt = null;
    p_mul();
    while (tok_is("+") == 1 || tok_is("-") == 1) {
        tt = tok();
        op = tt[0];
        lval = ewil_expr:ival;
        lint = ewil_expr:is_int;
        advance();
        p_mul();
        if (lint == 0 || ewil_expr:is_int == 0) { ewil_expr:err = 2; v_int(0); return; }
        if (op == 43) { v_int(lval + ewil_expr:ival); }
        else { v_int(lval - ewil_expr:ival); }
    }
}

fn p_mul() {
    i64 lval = 0;
    u64 lint = 0;
    u8 op = 0;
    u8* tt = null;
    p_match();
    while (tok_is("*") == 1 || tok_is("/") == 1 || tok_is("%") == 1) {
        tt = tok();
        op = tt[0];
        lval = ewil_expr:ival;
        lint = ewil_expr:is_int;
        advance();
        p_match();
        if (lint == 0 || ewil_expr:is_int == 0) { ewil_expr:err = 2; v_int(0); return; }
        if (op == 42) { v_int(lval * ewil_expr:ival); }
        else if (op == 47) {
            if (ewil_expr:ival == 0) { eprint("expr: division by zero\n"); ewil_expr:err = 3; v_int(0); return; }
            v_int(lval / ewil_expr:ival);
        } else {
            if (ewil_expr:ival == 0) { eprint("expr: division by zero\n"); ewil_expr:err = 3; v_int(0); return; }
            v_int(lval % ewil_expr:ival);
        }
    }
}

fn p_match() {
    u8 lstr[8192];
    u64 llen = 0;
    u64 k = 0;
    p_prim();
    if (tok_is(":") == 0) { return; }
    llen = ewil_expr:vlen;
    k = 0;
    while (k < llen) { lstr[k] = ewil_expr:val[k]; k = k + 1; }
    advance();
    p_prim();
    do_match(lstr*adr, llen, ewil_expr:val*adr, ewil_expr:vlen);
}

fn p_prim() {
    u8* t = null;
    u64 n = 0;
    u64 pos = 0;
    u64 lenv = 0;
    u8 ch = 0;
    t = tok();
    if (t == null) { ewil_expr:err = 2; v_int(0); return; }
    if (strcmp(t, "(") == 0) {
        advance();
        p_or();
        if (tok_is(")") == 1) { advance(); }
        else { ewil_expr:err = 2; }
        return;
    }
    if (strcmp(t, "+") == 0) {
        advance();
        t = tok();
        if (t == null) { ewil_expr:err = 2; v_int(0); return; }
        v_str(t, strlen(t));
        advance();
        return;
    }
    if (strcmp(t, "length") == 0) {
        advance();
        p_prim();
        v_int((i64)ewil_expr:vlen);
        return;
    }
    if (strcmp(t, "quote") == 0) {
        advance();
        t = tok();
        if (t == null) { ewil_expr:err = 2; v_int(0); return; }
        v_str(t, strlen(t));
        advance();
        return;
    }
    if (strcmp(t, "substr") == 0) {
        advance();
        p_prim();
        ewil_expr:arg1len = ewil_expr:vlen;
        n = 0;
        while (n < ewil_expr:arg1len) { ewil_expr:arg1[n] = ewil_expr:val[n]; n = n + 1; }
        p_prim();
        pos = (u64)ewil_expr:ival;
        p_prim();
        lenv = (u64)ewil_expr:ival;
        if (pos < 1 || lenv < 1 || pos > ewil_expr:arg1len) { v_str("", 0); return; }
        if (pos - 1 + lenv > ewil_expr:arg1len) { lenv = ewil_expr:arg1len - (pos - 1); }
        v_str(ewil_expr:arg1*adr + pos - 1, lenv);
        return;
    }
    if (strcmp(t, "index") == 0) {
        advance();
        p_prim();
        ewil_expr:arg1len = ewil_expr:vlen;
        n = 0;
        while (n < ewil_expr:arg1len) { ewil_expr:arg1[n] = ewil_expr:val[n]; n = n + 1; }
        p_prim();
        n = 0;
        pos = 0;
        while (n < ewil_expr:arg1len && pos == 0) {
            u64 j = 0;
            while (j < ewil_expr:vlen) {
                if (ewil_expr:arg1[n] == ewil_expr:val[j]) { pos = n + 1; }
                j = j + 1;
            }
            n = n + 1;
        }
        v_int((i64)pos);
        return;
    }
    if (strcmp(t, "match") == 0) {
        advance();
        p_prim();
        ewil_expr:arg1len = ewil_expr:vlen;
        n = 0;
        while (n < ewil_expr:arg1len) { ewil_expr:arg1[n] = ewil_expr:val[n]; n = n + 1; }
        p_prim();
        do_match(ewil_expr:arg1*adr, ewil_expr:arg1len, ewil_expr:val*adr, ewil_expr:vlen);
        return;
    }
    if (is_number(t) == 1) {
        v_int(parse_i64(t));
        advance();
        return;
    }
    v_str(t, strlen(t));
    advance();
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    ewil_expr:argc = argc;
    ewil_expr:argv = argv;
    ewil_expr:pos = 1;
    ewil_expr:err = 0;
    if (argc < 2) {
        eprint("expr: missing operand\n");
        return(2);
    }
    p_or();
    if (ewil_expr:err != 0 || ewil_expr:pos < argc) {
        eprint("expr: syntax error\n");
        return(2);
    }
    print_string(ewil_expr:val*adr);
    print_char(10);
    out_flush();
    if (ewil_expr:is_int == 1) {
        if (ewil_expr:ival == 0) { return(1); }
        return(0);
    }
    if (ewil_expr:vlen == 0) { return(1); }
    return(0);
}
