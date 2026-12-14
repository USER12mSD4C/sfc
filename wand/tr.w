sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>

fn nm_eq(u8* p, u64 n, u8* name) -> u64 {
    u64 i = 0;
    while (name[i] != 0) {
        if (i >= n || p[i] != name[i]) { return(0); }
        i = i + 1;
    }
    return(i == n);
}

fn class_has(u8* p, u64 n, u8 c) -> u64 {
    if (nm_eq(p, n, "digit") == 1) { return(c >= 48 && c <= 57); }
    if (nm_eq(p, n, "xdigit") == 1) {
        return((c >= 48 && c <= 57) || (c >= 97 && c <= 102) || (c >= 65 && c <= 70));
    }
    if (nm_eq(p, n, "lower") == 1) { return(c >= 97 && c <= 122); }
    if (nm_eq(p, n, "upper") == 1) { return(c >= 65 && c <= 90); }
    if (nm_eq(p, n, "alpha") == 1) { return((c >= 97 && c <= 122) || (c >= 65 && c <= 90)); }
    if (nm_eq(p, n, "alnum") == 1) {
        return((c >= 48 && c <= 57) || (c >= 97 && c <= 122) || (c >= 65 && c <= 90));
    }
    if (nm_eq(p, n, "space") == 1) {
        return(c == 32 || (c >= 9 && c <= 13));
    }
    if (nm_eq(p, n, "blank") == 1) { return(c == 32 || c == 9); }
    if (nm_eq(p, n, "cntrl") == 1) { return(c < 32 || c == 127); }
    if (nm_eq(p, n, "print") == 1) { return(c >= 32 && c <= 126); }
    if (nm_eq(p, n, "graph") == 1) { return(c >= 33 && c <= 126); }
    if (nm_eq(p, n, "punct") == 1) {
        if (c < 33 || c > 126) { return(0); }
        if ((c >= 48 && c <= 57) || (c >= 97 && c <= 122) || (c >= 65 && c <= 90)) { return(0); }
        return(1);
    }
    return(0);
}

fn expand_class(u8* p, u64 n, u8* out) -> u64 {
    u64 cnt = 0;
    u64 i = 0;
    while (i < 256) {
        if (class_has(p, n, (u8)i) == 1) { out[cnt] = (u8)i; cnt = cnt + 1; }
        i = i + 1;
    }
    return(cnt);
}

fn build_set(u8* spec, u8* out, u64* len*o) {
    u64 i = 0;
    u64 n = 0;
    while (spec[i] != 0 && n < 256) {
        // Backslash escapes.
        if (spec[i] == 92 && spec[i + 1] != 0) {
            u8 e = spec[i + 1];
            if (e == 'n') { e = 10; }
            else if (e == 't') { e = 9; }
            else if (e == 'r') { e = 13; }
            else if (e == 'a') { e = 7; }
            else if (e == 'b') { e = 8; }
            else if (e == 'f') { e = 12; }
            else if (e == 'v') { e = 11; }
            out[n] = e;
            n = n + 1;
            i = i + 2;
            continue;
        }
        // [:class:]
        if (spec[i] == '[' && spec[i + 1] == ':') {
            u64 j = i + 2;
            while (spec[j] != 0 && (spec[j] != ':' || spec[j + 1] != ']')) { j = j + 1; }
            if (spec[j] == ':') {
                u64 got = expand_class(spec + i + 2, j - (i + 2), out + n);
                n = n + got;
                i = j + 2;
                continue;
            }
        }
        // [c*] or [c*n] repeat.
        if (spec[i] == '[' && spec[i + 1] != 0 && spec[i + 2] == '*') {
            u8 rc = spec[i + 1];
            u64 j = i + 3;
            u64 cnt = 0;
            u64 digits = 0;
            while (spec[j] >= 48 && spec[j] <= 57) {
                cnt = cnt * 10 + (u64)(spec[j] - 48);
                j = j + 1;
                digits = digits + 1;
            }
            if (digits == 0) { cnt = 256; }
            while (spec[j] != 0 && spec[j] != ']') { j = j + 1; }
            while (cnt > 0 && n < 256) { out[n] = rc; n = n + 1; cnt = cnt - 1; }
            if (spec[j] == ']') { j = j + 1; }
            i = j;
            continue;
        }
        u8 c = spec[i];
        if (spec[i + 1] == 45 && spec[i + 2] != 0) {
            u8 e = spec[i + 2];
            u8 k = c;
            while (k <= e && n < 256) { out[n] = k; n = n + 1; k = k + 1; }
            i = i + 3;
            continue;
        }
        out[n] = c;
        n = n + 1;
        i = i + 1;
    }
    len = n;
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 del = 0;
    u64 sq = 0;
    u64 comp = 0;
    u64 trunc = 0;
    u64 i = 1;
    u64 j = 0;
    u64 z = 0;
    u64 nops = 0;
    u64 l1 = 0;
    u64 l2 = 0;
    u64 leff = 0;
    u64 on = 0;
    u64 have_last = 0;
    u64 k = 0;
    u64 drop = 0;
    u64 skip = 0;
    i64 n = 0;
    u8 last = 0;
    u8 c = 0;
    u8 o = 0;
    u8 set1[256];
    u8 set2[256];
    u8 in1[256];
    u8 in2[256];
    u8 eff[256];
    u8 map[256];
    u8 insq[256];
    u8 buf[32768];
    u8 obuf[32768];

    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (a[0] != 45 || a[1] == 0) { break; }
        if (a[1] == 45 && a[2] == 0) { i = i + 1; break; }
        j = 1;
        while (a[j] != 0) {
            if (a[j] == 'd') { del = 1; }
            else if (a[j] == 's') { sq = 1; }
            else if (a[j] == 'c' || a[j] == 'C') { comp = 1; }
            else if (a[j] == 't') { trunc = 1; }
            else { eprint("tr: invalid option\n"); return(1); }
            j = j + 1;
        }
        i = i + 1;
    }
    nops = argc - i;
    if (nops < 1 || (del == 0 && sq == 0 && nops < 2)) {
        eprint("tr: missing operand\n");
        return(1);
    }
    build_set(get_arg(argv, i), set1*adr, l1*adr);
    if (nops >= 2) { build_set(get_arg(argv, i + 1), set2*adr, l2*adr); }
    if (trunc == 1 && l2 > l1) { l2 = l1; }

    z = 0;
    while (z < 256) { in1[z] = 0; in2[z] = 0; z = z + 1; }
    z = 0;
    while (z < l1) { in1[set1[z]] = 1; z = z + 1; }
    z = 0;
    while (z < l2) { in2[set2[z]] = 1; z = z + 1; }

    // Effective SET1: the complement when -c is given.
    leff = 0;
    if (comp == 1) {
        z = 0;
        while (z < 256) {
            if (in1[z] == 0) { eff[leff] = (u8)z; leff = leff + 1; }
            z = z + 1;
        }
        z = 0;
        while (z < 256) { in1[z] = in1[z] ^ 1; z = z + 1; }
    } else {
        z = 0;
        while (z < l1) { eff[leff] = set1[z]; leff = leff + 1; z = z + 1; }
    }

    z = 0;
    while (z < 256) { map[z] = (u8)z; z = z + 1; }
    if (del == 0 && nops >= 2) {
        z = 0;
        while (z < leff) {
            j = z;
            if (l2 > 0 && j >= l2) { j = l2 - 1; }
            if (l2 > 0) { map[eff[z]] = set2[j]; }
            z = z + 1;
        }
    }

    // Squeeze set: the last specified set.
    z = 0;
    while (z < 256) { insq[z] = 0; z = z + 1; }
    if (sq == 1) {
        if (l2 > 0) { z = 0; while (z < l2) { insq[set2[z]] = 1; z = z + 1; } }
        else { z = 0; while (z < l1) { insq[set1[z]] = 1; z = z + 1; } }
    }

    while (1) {
        n = sys_read(0, buf*adr, 32768);
        if (n == 0) { break; }
        if (n < 0) { return(1); }
        k = 0;
        while (k < (u64)n) {
            c = buf[k];
            o = c;
            drop = 0;
            if (del == 1) {
                if (in1[c] == 1) { drop = 1; }
            } else {
                o = map[c];
            }
            if (drop == 0) {
                skip = 0;
                if (sq == 1 && insq[o] == 1 && have_last == 1 && last == o) { skip = 1; }
                if (skip == 0) {
                    obuf[on] = o;
                    on = on + 1;
                    last = o;
                    have_last = 1;
                    if (on == 32768) { out_write(obuf*adr, on); on = 0; }
                }
            }
            k = k + 1;
        }
    }
    if (on > 0) { out_write(obuf*adr, on); }
    out_flush();
    return(0);
}
