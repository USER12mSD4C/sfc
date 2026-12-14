sc.true
// Shared POSIX basic-regex matcher for Wand utilities (expr, csplit, ...).
// Supports literals, '.', '*', '^', '$', '[...]' with ranges and negation,
// escaped literals, \+ and \? quantifiers, and one capturing \( ... \) group.
// A match is anchored at the start of the string, like expr's ':' operator.

#import <io>

sect.ewil_bre
    u64 cap_start = 0;
    u64 cap_end = 0;
    u64 cap_ok = 0;
EOS

fn atom_len(u8* pat, u64 pi, u64 plen) -> u64 {
    u64 j = 0;
    if (pi >= plen) { return(0); }
    if (pat[pi] == 92) {
        if (pi + 1 < plen) { return(2); }
        return(1);
    }
    if (pat[pi] == 91) {
        j = pi + 1;
        if (j < plen && pat[j] == 94) { j = j + 1; }
        if (j < plen && pat[j] == 93) { j = j + 1; }
        while (j < plen && pat[j] != 93) { j = j + 1; }
        if (j < plen) { return(j - pi + 1); }
        return(plen - pi);
    }
    return(1);
}

fn atom_match(u8* pat, u64 pi, u64 plen, u8 ch) -> u64 {
    u64 j = 0;
    u64 neg = 0;
    u64 hit = 0;
    if (pat[pi] == 92) {
        if (pi + 1 < plen) { if (pat[pi + 1] == ch) { return(1); } return(0); }
        if (pat[pi] == ch) { return(1); }
        return(0);
    }
    if (pat[pi] == 46) { return(1); }
    if (pat[pi] == 91) {
        j = pi + 1;
        if (j < plen && pat[j] == 94) { neg = 1; j = j + 1; }
        if (j < plen && pat[j] == 93) { if (ch == 93) { hit = 1; } j = j + 1; }
        while (j < plen && pat[j] != 93) {
            if (j + 2 < plen && pat[j + 1] == 45 && pat[j + 2] != 93) {
                if (ch >= pat[j] && ch <= pat[j + 2]) { hit = 1; }
                j = j + 3;
            } else {
                if (ch == pat[j]) { hit = 1; }
                j = j + 1;
            }
        }
        if (neg == 1) { hit = hit ^ 1; }
        return(hit);
    }
    if (pat[pi] == ch) { return(1); }
    return(0);
}

fn re_here(u8* pat, u64 pi, u64 plen, u8* str, u64 slen, u64 si) -> i64 {
    u8 c = 0;
    u64 al = 0;
    u64 q = 0;
    u64 qlen = 0;
    u64 k = 0;
    u64 e = 0;
    u64 j = 0;
    u64 depth = 0;
    i64 r = 0;
    if (pi >= plen) { return((i64)si); }
    c = pat[pi];
    if (c == 36 && pi + 1 >= plen) {
        if (si == slen) { return((i64)si); }
        return(-1);
    }
    if (c == 92 && pi + 1 < plen && pat[pi + 1] == 40) {
        depth = 1;
        j = pi + 2;
        while (j < plen && depth > 0) {
            if (pat[j] == 92 && j + 1 < plen) {
                if (pat[j + 1] == 40) { depth = depth + 1; }
                else if (pat[j + 1] == 41) { depth = depth - 1; }
                j = j + 2;
            } else { j = j + 1; }
        }
        if (depth != 0) { return(-1); }
        e = slen;
        while (1) {
            r = re_here(pat, pi + 2, j - 2, str, e, si);
            if (r == (i64)e) {
                r = re_here(pat, j, plen, str, slen, e);
                if (r >= 0) {
                    ewil_bre:cap_start = si;
                    ewil_bre:cap_end = e;
                    ewil_bre:cap_ok = 1;
                    return(r);
                }
            }
            if (e == si) { break; }
            e = e - 1;
        }
        return(-1);
    }
    al = atom_len(pat, pi, plen);
    if (al == 0) { return(-1); }
    if (pi + al < plen) {
        if (pat[pi + al] == 42) { q = 1; qlen = 1; }
        else if (pat[pi + al] == 92 && pi + al + 1 < plen && pat[pi + al + 1] == 43) { q = 2; qlen = 2; }
        else if (pat[pi + al] == 92 && pi + al + 1 < plen && pat[pi + al + 1] == 63) { q = 3; qlen = 2; }
    }
    if (q == 0) {
        if (si < slen && atom_match(pat, pi, plen, str[si]) == 1) {
            return(re_here(pat, pi + al, plen, str, slen, si + 1));
        }
        return(-1);
    }
    k = 0;
    while (si + k < slen && atom_match(pat, pi, plen, str[si + k]) == 1) { k = k + 1; }
    if (q == 2 && k == 0) { return(-1); }
    if (q == 3 && k > 1) { k = 1; }
    while (1) {
        r = re_here(pat, pi + al + qlen, plen, str, slen, si + k);
        if (r >= 0) { return(r); }
        if (k == 0) { break; }
        k = k - 1;
    }
    return(-1);
}

fn bre_match(u8* str, u64 slen, u8* pat, u64 plen) -> i64 {
    u64 anchor = 0;
    u64 pi = 0;
    if (plen > 0 && pat[0] == 94) { anchor = 1; pi = 1; }
    ewil_bre:cap_ok = 0;
    return(re_here(pat, pi, plen, str, slen, 0));
}
