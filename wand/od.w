sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>

sect.ewil_od
    u8 block[65536];
    u8 prev[65536];
    u64 got = 0;
    u64 off = 0;
    u64 width = 16;
    u64 radix = 0;
    u64 nspec = 0;
    u64 skind[4];
    u64 ssize[4];
    u64 have_prev = 0;
    u64 star = 0;
EOS

fn num_str(u64 v, u64 base, u64 digits, u8* out) -> u64 {
    u8 tmp[32];
    u64 n = 0;
    u64 len = 0;
    u64 i = 0;
    if (v == 0) { tmp[0] = 48; n = 1; }
    while (v > 0) {
        u64 d = v % base;
        if (d < 10) { tmp[n] = (u8)(48 + d); } else { tmp[n] = (u8)(87 + d); }
        n = n + 1;
        v = v / base;
    }
    len = n;
    if (digits > n) { len = digits; }
    while (i < len - n) { out[i] = 48; i = i + 1; }
    while (n > 0) { n = n - 1; out[i] = tmp[n]; i = i + 1; }
    out[i] = 0;
    return(len);
}

fn field(u8* s, u64 w) {
    u64 n = strlen(s);
    while (n < w) { print_char(32); n = n + 1; }
    print_string(s);
}

fn get_unit(u64 k, u64 size) -> u64 {
    u64 v = 0;
    u64 j = 0;
    while (j < size) {
        if (k + j < ewil_od:got) { v = v | ((u64)ewil_od:block[k + j] << (j * 8)); }
        j = j + 1;
    }
    return(v);
}

fn print_offset(u64 v) {
    u8 s[32];
    if (ewil_od:radix == 3) { return; }
    if (ewil_od:radix == 0) { num_str(v, 8, 7, s*adr); }
    else if (ewil_od:radix == 1) { num_str(v, 10, 7, s*adr); }
    else { num_str(v, 16, 6, s*adr); }
    print_string(s*adr);
}

fn fld(u8* s) {
    field(s, 3);
}

fn print_char_field(u8 c, u64 named) {
    u8 s[8];
    u8 v[8];
    u64 i = 0;
    if (named == 1) {
        if (c == 0) { fld("nul"); return; }
        if (c == 1) { fld("soh"); return; }
        if (c == 2) { fld("stx"); return; }
        if (c == 3) { fld("etx"); return; }
        if (c == 4) { fld("eot"); return; }
        if (c == 5) { fld("enq"); return; }
        if (c == 6) { fld("ack"); return; }
        if (c == 7) { fld("bel"); return; }
        if (c == 8) { fld("bs"); return; }
        if (c == 9) { fld("ht"); return; }
        if (c == 10) { fld("nl"); return; }
        if (c == 11) { fld("vt"); return; }
        if (c == 12) { fld("ff"); return; }
        if (c == 13) { fld("cr"); return; }
        if (c == 14) { fld("so"); return; }
        if (c == 15) { fld("si"); return; }
        if (c == 16) { fld("dle"); return; }
        if (c == 17) { fld("dc1"); return; }
        if (c == 18) { fld("dc2"); return; }
        if (c == 19) { fld("dc3"); return; }
        if (c == 20) { fld("dc4"); return; }
        if (c == 21) { fld("nak"); return; }
        if (c == 22) { fld("syn"); return; }
        if (c == 23) { fld("etb"); return; }
        if (c == 24) { fld("can"); return; }
        if (c == 25) { fld("em"); return; }
        if (c == 26) { fld("sub"); return; }
        if (c == 27) { fld("esc"); return; }
        if (c == 28) { fld("fs"); return; }
        if (c == 29) { fld("gs"); return; }
        if (c == 30) { fld("rs"); return; }
        if (c == 31) { fld("us"); return; }
        if (c == 32) { fld("sp"); return; }
        if (c == 127) { fld("del"); return; }
        if (c >= 33 && c <= 126) { v[0] = c; v[1] = 0; fld(v*adr); return; }
    } else {
        if (c == 0) { fld("\\0"); return; }
        if (c == 7) { fld("\\a"); return; }
        if (c == 8) { fld("\\b"); return; }
        if (c == 9) { fld("\\t"); return; }
        if (c == 10) { fld("\\n"); return; }
        if (c == 11) { fld("\\v"); return; }
        if (c == 12) { fld("\\f"); return; }
        if (c == 13) { fld("\\r"); return; }
        if (c >= 32 && c <= 126) { v[0] = c; v[1] = 0; fld(v*adr); return; }
    }
    s[0] = 48 + (c >> 6);
    s[1] = 48 + ((c >> 3) & 7);
    s[2] = 48 + (c & 7);
    s[3] = 0;
    fld(s*adr);
}

fn print_spec_line(u64 sp) {
    u64 kind = ewil_od:skind[sp];
    u64 size = ewil_od:ssize[sp];
    u8 s[64];
    u64 k = 0;
    if (kind == 4 || kind == 5) {
        while (k < ewil_od:got) {
            print_char(32);
            print_char_field(ewil_od:block[k], kind - 4);
            k = k + 1;
        }
        print_char(10);
        return;
    }
    while (k < ewil_od:got) {
        u64 v = get_unit(k, size);
        print_char(32);
        if (kind == 0) {
            num_str(v, 16, size * 2, s*adr);
            print_string(s*adr);
        } else if (kind == 1) {
            num_str(v, 8, size * 3, s*adr);
            print_string(s*adr);
        } else if (kind == 2) {
            u64 neg = 0;
            u64 mask = 0xffffffffffffffff;
            if (size < 8) { mask = (1 << (size * 8)) - 1; }
            u64 sv = v;
            if (size < 8 && ((v >> (size * 8 - 1)) & 1) != 0) { neg = 1; sv = ((0 - v) & mask); }
            else if (size == 8 && (v >> 63) != 0) { neg = 1; sv = 0 - v; }
            u64 w = 20;
            if (size == 1) { w = 4; }
            else if (size == 2) { w = 6; }
            else if (size == 4) { w = 11; }
            if (neg == 1) { s[0] = 45; num_str(sv, 10, 0, s*adr + 1); }
            else { num_str(sv, 10, 0, s*adr); }
            field(s*adr, w);
        } else {
            u64 w = 20;
            if (size == 1) { w = 3; }
            else if (size == 2) { w = 5; }
            else if (size == 4) { w = 10; }
            num_str(v, 10, 0, s*adr);
            field(s*adr, w);
        }
        k = k + size;
    }
    print_char(10);
}

fn print_block() {
    u64 sp = 0;
    while (sp < ewil_od:nspec) {
        if (sp == 0) { print_offset(ewil_od:off - ewil_od:got); }
        print_spec_line(sp);
        sp = sp + 1;
    }
}

fn skip_input(u64 fd, u64 bytes) -> u64 {
    u64 r = sys_lseek(fd, bytes, 0);
    u8 tmp[4096];
    u64 left = bytes;
    if (syscall_error(r) == 0) { return(0); }
    while (left > 0) {
        u64 want = 4096;
        if (want > left) { want = left; }
        i64 got = sys_read(fd, tmp*adr, want);
        if (got <= 0) { break; }
        left = left - (u64)got;
    }
    return(0);
}

fn add_spec(u64 kind, u64 size) {
    if (ewil_od:nspec < 4) {
        ewil_od:skind[ewil_od:nspec] = kind;
        ewil_od:ssize[ewil_od:nspec] = size;
        ewil_od:nspec = ewil_od:nspec + 1;
    }
}

fn parse_spec(u8* t) {
    u64 i = 0;
    while (t[i] != 0) {
        u8 c = t[i];
        u64 kind = 0;
        if (c == 120) { kind = 0; }
        else if (c == 111) { kind = 1; }
        else if (c == 100) { kind = 2; }
        else if (c == 117) { kind = 3; }
        else if (c == 99) { kind = 4; }
        else if (c == 97) { kind = 5; }
        else { i = i + 1; continue; }
        i = i + 1;
        u64 size = 0;
        if (t[i] >= 49 && t[i] <= 56) { size = (u64)(t[i] - 48); i = i + 1; }
        if (kind >= 4) { size = 1; }
        if (size == 0) { size = 1; }
        add_spec(kind, size);
    }
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 i = 1;
    u64 first = argc;
    u64 skip = 0;
    u64 count = 18446744073709551615;
    u64 show_all = 0;
    u64 fd = 0;
    u64 remaining = 0;
    u64 want = 0;
    u64 rc = 0;
    u64 k = 0;
    i64 n = 0;

    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "--") == 0) { i = i + 1; first = i; break; }
        if (a[0] == 45 && a[1] == 65 && a[2] != 0) {
            u8* v = a + 2;
            if (v[0] == 100) { ewil_od:radix = 1; }
            else if (v[0] == 111) { ewil_od:radix = 0; }
            else if (v[0] == 120) { ewil_od:radix = 2; }
            else { ewil_od:radix = 3; }
            i = i + 1;
            continue;
        }
        if (strcmp(a, "-A") == 0 && i + 1 < argc) {
            u8* v = get_arg(argv, i + 1);
            if (v[0] == 100) { ewil_od:radix = 1; }
            else if (v[0] == 111) { ewil_od:radix = 0; }
            else if (v[0] == 120) { ewil_od:radix = 2; }
            else { ewil_od:radix = 3; }
            i = i + 2;
            continue;
        }
        if (strcmp(a, "-t") == 0 && i + 1 < argc) { parse_spec(get_arg(argv, i + 1)); i = i + 2; continue; }
        if (a[0] == 45 && a[1] == 116 && a[2] != 0) { parse_spec(a + 2); i = i + 1; continue; }
        if (strcmp(a, "-j") == 0 && i + 1 < argc) { skip = atoi(get_arg(argv, i + 1)); i = i + 2; continue; }
        if (a[0] == 45 && a[1] == 106 && a[2] != 0) { skip = atoi(a + 2); i = i + 1; continue; }
        if (strcmp(a, "-N") == 0 && i + 1 < argc) { count = atoi(get_arg(argv, i + 1)); i = i + 2; continue; }
        if (a[0] == 45 && a[1] == 78 && a[2] != 0) { count = atoi(a + 2); i = i + 1; continue; }
        if (strcmp(a, "-w") == 0 && i + 1 < argc) { ewil_od:width = atoi(get_arg(argv, i + 1)); i = i + 2; continue; }
        if (a[0] == 45 && a[1] == 119 && a[2] != 0) { ewil_od:width = atoi(a + 2); i = i + 1; continue; }
        if (strcmp(a, "-v") == 0) { show_all = 1; i = i + 1; continue; }
        if (strcmp(a, "-a") == 0) { add_spec(5, 1); i = i + 1; continue; }
        if (strcmp(a, "-b") == 0) { add_spec(1, 1); i = i + 1; continue; }
        if (strcmp(a, "-c") == 0) { add_spec(4, 1); i = i + 1; continue; }
        if (strcmp(a, "-d") == 0) { add_spec(3, 2); i = i + 1; continue; }
        if (strcmp(a, "-o") == 0) { add_spec(1, 2); i = i + 1; continue; }
        if (strcmp(a, "-x") == 0) { add_spec(0, 2); i = i + 1; continue; }
        if (strcmp(a, "-s") == 0) { add_spec(2, 2); i = i + 1; continue; }
        if (a[0] == 45 && a[1] != 0) { eprint("od: unsupported option\n"); return(1); }
        first = i;
        break;
    }
    if (ewil_od:nspec == 0) { add_spec(1, 2); }
    if (ewil_od:width == 0 || ewil_od:width > 65536) { ewil_od:width = 16; }

    if (first < argc && strcmp(get_arg(argv, first), "-") != 0) {
        fd = sys_open(get_arg(argv, first), O_RDONLY, 0);
        if (syscall_error(fd) == 1) { eprint("od: cannot open\n"); return(1); }
    }
    if (skip > 0) { skip_input(fd, skip); }
    ewil_od:off = skip;
    remaining = count;

    while (remaining > 0) {
        want = ewil_od:width;
        if (want > remaining) { want = remaining; }
        ewil_od:got = 0;
        while (ewil_od:got < want) {
            n = sys_read(fd, ewil_od:block*adr + ewil_od:got, want - ewil_od:got);
            if (n < 0) { rc = 1; break; }
            if (n == 0) { break; }
            ewil_od:got = ewil_od:got + (u64)n;
        }
        if (rc != 0 || ewil_od:got == 0) { break; }
        ewil_od:off = ewil_od:off + ewil_od:got;
        remaining = remaining - ewil_od:got;
        u64 same = 0;
        if (show_all == 0 && ewil_od:have_prev == 1 && ewil_od:got > 0) {
            same = 1;
            k = 0;
            while (k < ewil_od:got) {
                if (ewil_od:block[k] != ewil_od:prev[k]) { same = 0; break; }
                k = k + 1;
            }
        }
        if (same == 1) {
            if (ewil_od:star == 0) { print_string("*\n"); ewil_od:star = 1; }
        } else {
            ewil_od:star = 0;
            print_block();
            k = 0;
            while (k < ewil_od:got) { ewil_od:prev[k] = ewil_od:block[k]; k = k + 1; }
            ewil_od:have_prev = 1;
        }
        if (ewil_od:got < want) { break; }
    }
    if (ewil_od:radix != 3) {
        print_offset(ewil_od:off);
        print_char(10);
    }
    if (fd != 0) { sys_close(fd); }
    out_flush();
    return(rc);
}
