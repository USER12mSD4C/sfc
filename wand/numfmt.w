sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <fileio>

sect.numfmt
    u64 ok = 0;
EOS

fn p10(u64 n) -> u64 {
    u64 v = 1;
    while (n > 0) { v = v * 10; n = n - 1; }
    return(v);
}

fn suf_mult(u8 c, u64 base) -> u64 {
    if (c == 75 || c == 107) { return(base); }
    u64 m = base * base;
    if (c == 77) { return(m); }
    m = m * base;
    if (c == 71) { return(m); }
    m = m * base;
    if (c == 84) { return(m); }
    m = m * base;
    if (c == 80) { return(m); }
    m = m * base;
    if (c == 69) { return(m); }
    m = m * base;
    if (c == 90) { return(m); }
    m = m * base;
    if (c == 89) { return(m); }
    return(0);
}

fn parse_val(u8* s, u64 base, u64 from_unit) -> u64 {
    u64 i = 0;
    u64 v = 0;
    u64 frac = 0;
    u64 fd = 0;
    u64 digits = 0;
    u64 mult = 1;
    u64 scale = 1;
    numfmt:ok = 0;
    if (s[i] == 43) { i = i + 1; }
    while (s[i] >= 48 && s[i] <= 57) { v = v * 10 + (u64)(s[i] - 48); i = i + 1; digits = digits + 1; }
    if (s[i] == 46) {
        i = i + 1;
        while (s[i] >= 48 && s[i] <= 57) {
            frac = frac * 10 + (u64)(s[i] - 48);
            i = i + 1;
            fd = fd + 1;
            digits = digits + 1;
        }
    }
    if (digits == 0) { return(0); }
    if (s[i] != 0) {
        u8 c = s[i];
        i = i + 1;
        if (base == 0) { return(0); }
        mult = suf_mult(c, base);
        if (mult == 0) { return(0); }
        if (s[i] == 105) { i = i + 1; }
        if (s[i] != 0) { return(0); }
    }
    scale = p10(fd);
    v = (v * scale + frac) * mult / scale * from_unit;
    numfmt:ok = 1;
    return(v);
}

fn print_grouped(u64 v, u64 grouping) {
    u8 d[24];
    u64 n = 0;
    if (v == 0) { print_char(48); return; }
    while (v > 0) { d[n] = (u8)(48 + v % 10); n = n + 1; v = v / 10; }
    while (n > 0) {
        n = n - 1;
        print_char(d[n]);
        if (grouping == 1 && n > 0 && n % 3 == 0) { print_char(44); }
    }
}

fn suf_char(u64 e, u64 iec) -> u8 {
    if (e == 1) { if (iec == 1) { return(75); } return(107); }
    if (e == 2) { return(77); }
    if (e == 3) { return(71); }
    if (e == 4) { return(84); }
    if (e == 5) { return(80); }
    if (e == 6) { return(69); }
    if (e == 7) { return(90); }
    return(89);
}

fn emit_val(u64 v, u64 base, u64 iec_i, u64 grouping, u8* suffix, u64 round_mode) {
    u64 e = 0;
    u64 div = 1;
    u64 iec = 0;
    u64 whole = 0;
    u64 rem = 0;
    u64 tenth = 0;
    if (base == 0) {
        print_grouped(v, grouping);
        if (suffix != null) { print_string(suffix); }
        print_char(10);
        return;
    }
    if (base == 1024) { iec = 1; }
    while (e < 8 && v / div >= base) { div = div * base; e = e + 1; }
    if (e == 0) {
        print_grouped(v, grouping);
        if (suffix != null) { print_string(suffix); }
        print_char(10);
        return;
    }
    whole = v / div;
    rem = v % div;
    tenth = rem * 10 / div;
    if (round_mode == 0) { if (rem * 10 % div != 0) { tenth = tenth + 1; } }
    else if (round_mode == 1) { }
    else { if (rem * 10 % div >= div / 2) { tenth = tenth + 1; } }
    whole = whole + tenth / 10;
    tenth = tenth % 10;
    print_grouped(whole, grouping);
    print_char(46);
    print_char((u8)(48 + tenth));
    print_char(suf_char(e, iec));
    if (iec_i == 1) { print_char(105); }
    if (suffix != null) { print_string(suffix); }
    print_char(10);
}

// Compare an option name (a[0..eq)) with a known long option.
fn opt_is(u8* a, u64 eq, u8* name) -> u64 {
    u64 i = 0;
    while (i < eq) {
        if (name[i] == 0 || a[i] != name[i]) { return(0); }
        i = i + 1;
    }
    return(name[i] == 0);
}

fn scale_base(u8* v, u64* iec_i) -> u64 {
    if (strcmp(v, "si") == 0) { return(1000); }
    if (strcmp(v, "iec") == 0) { return(1024); }
    if (strcmp(v, "iec-i") == 0) { iec_i[0] = 1; return(1024); }
    return(0);
}

fn process_token(u8* tok, u64 from_base, u64 from_unit, u64 to_base, u64 to_iec_i, u64 to_unit, u64 grouping, u8* suffix, u64 round_mode, u64 invalid_ignore) -> u64 {
    u64 v = parse_val(tok, from_base, from_unit);
    if (numfmt:ok == 0) {
        if (invalid_ignore == 1) { print_string(tok); print_char(10); return(0); }
        eprint("numfmt: invalid number: '");
        eprint(tok);
        eprint("'\n");
        return(2);
    }
    v = v / to_unit;
    emit_val(v, to_base, to_iec_i, grouping, suffix, round_mode);
    return(0);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 to_base = 0;
    u64 from_base = 0;
    u64 to_unit = 1;
    u64 from_unit = 1;
    u64 to_iec_i = 0;
    u64 grouping = 0;
    u64 round_mode = 0;
    u64 invalid_ignore = 0;
    u8* suffix = null;
    u64 i = 1;
    u64 eq = 0;
    u8* a = null;
    u8* val = null;
    u64 rc = 0;
    u64 dummy = 0;
    u64 r = 0;
    u64 tn = 0;
    i64 n = 0;
    u8 line[65536];
    FileReader r;

    while (i < argc) {
        a = get_arg(argv, i);
        if (strcmp(a, "--") == 0) { i = i + 1; break; }
        if (a[0] != 45 || a[1] == 0) { break; }
        if (a[1] != 45) { eprint("numfmt: unsupported option\n"); return(1); }
        eq = 0;
        while (a[eq] != 0 && a[eq] != 61) { eq = eq + 1; }
        val = null;
        if (a[eq] == 61) { val = a + eq + 1; }
        if (opt_is(a, eq, "--grouping") == 1) { grouping = 1; i = i + 1; continue; }
        if (opt_is(a, eq, "--to") == 1 || opt_is(a, eq, "--from") == 1
            || opt_is(a, eq, "--to-unit") == 1 || opt_is(a, eq, "--from-unit") == 1
            || opt_is(a, eq, "--suffix") == 1 || opt_is(a, eq, "--round") == 1
            || opt_is(a, eq, "--invalid") == 1) {
            if (val == null) {
                i = i + 1;
                if (i >= argc) { eprint("numfmt: option requires an argument\n"); return(1); }
                val = get_arg(argv, i);
            }
            if (opt_is(a, eq, "--to") == 1) { to_base = scale_base(val, to_iec_i*adr); }
            else if (opt_is(a, eq, "--from") == 1) { from_base = scale_base(val, dummy*adr); }
            else if (opt_is(a, eq, "--to-unit") == 1) { to_unit = atoi(val); if (to_unit == 0) { to_unit = 1; } }
            else if (opt_is(a, eq, "--from-unit") == 1) { from_unit = atoi(val); if (from_unit == 0) { from_unit = 1; } }
            else if (opt_is(a, eq, "--suffix") == 1) { suffix = val; }
            else if (opt_is(a, eq, "--round") == 1) {
                if (strcmp(val, "down") == 0 || strcmp(val, "towards-zero") == 0) { round_mode = 1; }
                else if (strcmp(val, "nearest") == 0) { round_mode = 2; }
                else { round_mode = 0; }
            }
            else if (opt_is(a, eq, "--invalid") == 1) {
                if (strcmp(val, "ignore") == 0) { invalid_ignore = 1; }
            }
            i = i + 1;
            continue;
        }
        // Accepted but ignored: field/header/padding/delimiter handling.
        if (opt_is(a, eq, "--field") == 1 || opt_is(a, eq, "--header") == 1
            || opt_is(a, eq, "--padding") == 1 || opt_is(a, eq, "--delimiter") == 1) {
            if (val == null && opt_is(a, eq, "--field") == 1) { i = i + 1; }
            else if (val == null && opt_is(a, eq, "--delimiter") == 1) { i = i + 1; }
            else if (val == null && opt_is(a, eq, "--padding") == 1) { i = i + 1; }
            i = i + 1;
            continue;
        }
        eprint("numfmt: unrecognized option\n");
        return(1);
    }

    if (i < argc) {
        while (i < argc) {
            r = process_token(get_arg(argv, i), from_base, from_unit, to_base, to_iec_i,
                              to_unit, grouping, suffix, round_mode, invalid_ignore);
            if (r != 0) { rc = r; }
            i = i + 1;
        }
        out_flush();
        return(rc);
    }
    file_reader_init(r*adr, 0);
    while (1) {
        n = file_reader_next_line(r*adr, line*adr, 65536);
        if (n < 0) { break; }
        tn = (u64)n;
        if (tn > 0 && line[tn - 1] == 13) { tn = tn - 1; }
        line[tn] = 0;
        if (tn == 0) { continue; }
        r = process_token(line*adr, from_base, from_unit, to_base, to_iec_i,
                          to_unit, grouping, suffix, round_mode, invalid_ignore);
        if (r != 0) { rc = r; }
    }
    out_flush();
    return(rc);
}
