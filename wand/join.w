sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <fileio>

sect.ewil_jn
    u8 l1[65536];
    u8 l2[65536];
    u64 o1[64];
    u64 n1[64];
    u64 o2[64];
    u64 n2[64];
    u64 c1 = 0;
    u64 c2 = 0;
    u8 k1[512];
    u8 k2[512];
    u64 ofile[64];
    u64 ofld[64];
    u64 ocount = 0;
    u8* empty = null;
EOS

fn split_fields(u8* line, u64 len, u64 delim, u64* offs, u64* lens) -> u64 {
    u64 n = 0;
    u64 i = 0;
    u64 st = 0;
    if (delim == 0) {
        while (i < len) {
            while (i < len && (line[i] == 32 || line[i] == 9)) { i = i + 1; }
            if (i >= len) { break; }
            st = i;
            while (i < len && line[i] != 32 && line[i] != 9) { i = i + 1; }
            if (n < 64) { offs[n] = st; lens[n] = i - st; n = n + 1; }
        }
    } else {
        st = 0;
        while (i <= len) {
            if (i == len || line[i] == delim) {
                if (n < 64) { offs[n] = st; lens[n] = i - st; n = n + 1; }
                st = i + 1;
            }
            i = i + 1;
        }
    }
    return(n);
}

fn get_key(u8* line, u64 nf, u64* offs, u64* lens, u64 fno, u8* key) -> u64 {
    u64 i = 0;
    if (fno == 0 || fno > nf) { key[0] = 0; return(0); }
    u64 o = offs[fno - 1];
    u64 n = lens[fno - 1];
    while (i < n && i < 511) { key[i] = line[o + i]; i = i + 1; }
    key[i] = 0;
    return(i);
}

fn lower(u8 c) -> u8 {
    if (c >= 65 && c <= 90) { return((u8)(c + 32)); }
    return(c);
}

fn key_cmp(u64 icase) -> i64 {
    u64 i = 0;
    while (ewil_jn:k1[i] != 0 || ewil_jn:k2[i] != 0) {
        u8 a = ewil_jn:k1[i];
        u8 b = ewil_jn:k2[i];
        if (icase == 1) { a = lower(a); b = lower(b); }
        if (a != b) {
            if (a < b) { return(-1); }
            return(1);
        }
        i = i + 1;
    }
    return(0);
}

fn print_sep(u64 delim) {
    if (delim == 0) { out_char(32); }
    else { out_char((u8)delim); }
}

fn print_rest(u8* line, u64 nf, u64* offs, u64* lens, u64 fno, u64 delim) {
    u64 i = 0;
    while (i < nf) {
        if (i != fno - 1) {
            print_sep(delim);
            out_write(line + offs[i], lens[i]);
        }
        i = i + 1;
    }
}

// Append one -o format token ("0", "1.N", "2.N", comma separated).
// Returns 1 when the whole token parsed.
fn add_ofmt(u8* t) -> u64 {
    u64 i = 0;
    u64 f = 0;
    u64 n = 0;
    u64 digits = 0;
    while (t[i] != 0) {
        n = 0;
        digits = 0;
        if (t[i] >= 48 && t[i] <= 57) { f = (u64)(t[i] - 48); i = i + 1; }
        else { return(0); }
        if (f == 0) {
            if (t[i] != 0 && t[i] != 44) { return(0); }
        } else {
            if (t[i] != 46) { return(0); }
            i = i + 1;
            while (t[i] >= 48 && t[i] <= 57) { n = n * 10 + (u64)(t[i] - 48); i = i + 1; digits = digits + 1; }
            if (digits == 0) { return(0); }
        }
        if (ewil_jn:ocount < 64) {
            ewil_jn:ofile[ewil_jn:ocount] = f;
            ewil_jn:ofld[ewil_jn:ocount] = n;
            ewil_jn:ocount = ewil_jn:ocount + 1;
        }
        if (t[i] == 44) { i = i + 1; }
        else if (t[i] != 0) { return(0); }
    }
    return(1);
}

fn emit_side(u64 file, u64 fld, u64 have, u64 delim) {
    u64 idx = fld - 1;
    if (file == 1) {
        if (have == 1 && fld >= 1 && fld <= ewil_jn:c1) {
            out_write(ewil_jn:l1*adr + ewil_jn:o1[idx], ewil_jn:n1[idx]);
            return;
        }
    } else {
        if (have == 1 && fld >= 1 && fld <= ewil_jn:c2) {
            out_write(ewil_jn:l2*adr + ewil_jn:o2[idx], ewil_jn:n2[idx]);
            return;
        }
    }
    if (ewil_jn:empty != null) { out_str(ewil_jn:empty); }
}

fn emit_ofmt(u64 delim, u64 have1, u64 have2, u64 key2) {
    u64 s = 0;
    while (s < ewil_jn:ocount) {
        if (s > 0) { print_sep(delim); }
        u64 f = ewil_jn:ofile[s];
        u64 n = ewil_jn:ofld[s];
        if (f == 0) {
            if (key2 == 1) { out_str(ewil_jn:k2*adr); }
            else { out_str(ewil_jn:k1*adr); }
        } else if (f == 1) { emit_side(1, n, have1, delim); }
        else { emit_side(2, n, have2, delim); }
        s = s + 1;
    }
    out_char(10);
}

fn emit_joined(u64 delim, u64 f1, u64 f2) {
    if (ewil_jn:ocount > 0) { emit_ofmt(delim, 1, 1, 0); return; }
    out_str(ewil_jn:k1);
    print_rest(ewil_jn:l1*adr, ewil_jn:c1, ewil_jn:o1*adr, ewil_jn:n1*adr, f1, delim);
    print_rest(ewil_jn:l2*adr, ewil_jn:c2, ewil_jn:o2*adr, ewil_jn:n2*adr, f2, delim);
    out_char(10);
}

fn emit_unpaired(u64 which, u64 delim, u64 fno) {
    if (ewil_jn:ocount > 0) {
        if (which == 1) { emit_ofmt(delim, 1, 0, 0); }
        else { emit_ofmt(delim, 0, 1, 1); }
        return;
    }
    if (which == 1) {
        out_str(ewil_jn:k1);
        print_rest(ewil_jn:l1*adr, ewil_jn:c1, ewil_jn:o1*adr, ewil_jn:n1*adr, fno, delim);
    } else {
        out_str(ewil_jn:k2);
        print_rest(ewil_jn:l2*adr, ewil_jn:c2, ewil_jn:o2*adr, ewil_jn:n2*adr, fno, delim);
    }
    out_char(10);
}

fn read_split(FileReader* r, u8* line, u64* offs, u64* lens, u64* cnt, u64 delim) -> i64 {
    i64 g = file_reader_next_line(r, line, 65536);
    if (g >= 0) { cnt[0] = split_fields(line, (u64)g, delim, offs, lens); }
    return(g);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 f1 = 1;
    u64 f2 = 1;
    u64 delim = 0;
    u64 icase = 0;
    u64 a1 = 0;
    u64 a2 = 0;
    u64 v1 = 0;
    u64 v2 = 0;
    u64 i = 1;
    u64 rc = 0;
    i64 g1 = 0;
    i64 g2 = 0;
    i64 c = 0;
    FileReader r1;
    FileReader r2;

    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "--") == 0) { i = i + 1; break; }
        if (a[0] != 45 || a[1] == 0) { break; }
        if (strcmp(a, "-i") == 0 || strcmp(a, "--ignore-case") == 0) { icase = 1; i = i + 1; continue; }
        if (strcmp(a, "--check-order") == 0 || strcmp(a, "--nocheck-order") == 0
            || strcmp(a, "--header") == 0) { i = i + 1; continue; }
        if (strcmp(a, "-o") == 0 || strcmp(a, "--output") == 0) {
            i = i + 1;
            while (i < argc) {
                if (add_ofmt(get_arg(argv, i)) == 0) { break; }
                i = i + 1;
            }
            continue;
        }
        if ((strcmp(a, "-e") == 0 || strcmp(a, "--empty") == 0) && i + 1 < argc) {
            ewil_jn:empty = get_arg(argv, i + 1);
            i = i + 2;
            continue;
        }
        if (a[1] == 'a' || a[1] == 'v') {
            u64 n = 0;
            if (a[2] != 0) { n = atoi(a + 2); }
            else if (i + 1 < argc) { n = atoi(get_arg(argv, i + 1)); i = i + 1; }
            if (a[1] == 'a') { if (n == 1) { a1 = 1; } else if (n == 2) { a2 = 1; } }
            else { if (n == 1) { v1 = 1; } else if (n == 2) { v2 = 1; } }
            i = i + 1;
            continue;
        }
        if (a[1] == '1' || a[1] == '2') {
            u64 n = 0;
            if (a[2] != 0) { n = atoi(a + 2); }
            else if (i + 1 < argc) { n = atoi(get_arg(argv, i + 1)); i = i + 1; }
            if (a[1] == '1') { f1 = n; } else { f2 = n; }
            i = i + 1;
            continue;
        }
        if (strcmp(a, "-t") == 0 && i + 1 < argc) {
            u8* t = get_arg(argv, i + 1);
            delim = (u64)t[0];
            i = i + 2;
            continue;
        }
        if (a[1] == 't' && a[2] != 0) { delim = (u64)a[2]; i = i + 1; continue; }
        eprint("join: unsupported option\n");
        return(1);
    }
    if (i + 1 >= argc) { eprint("join: missing operand\n"); return(1); }
    u64 fd1 = sys_open(get_arg(argv, i), O_RDONLY, 0);
    u64 fd2 = sys_open(get_arg(argv, i + 1), O_RDONLY, 0);
    if (syscall_error(fd1) == 1 || syscall_error(fd2) == 1) {
        eprint("join: cannot open\n");
        return(1);
    }
    file_reader_init(r1*adr, fd1);
    file_reader_init(r2*adr, fd2);

    g1 = read_split(r1*adr, ewil_jn:l1*adr, ewil_jn:o1*adr, ewil_jn:n1*adr, ewil_jn:c1*adr, delim);
    if (g1 >= 0) { get_key(ewil_jn:l1*adr, ewil_jn:c1, ewil_jn:o1*adr, ewil_jn:n1*adr, f1, ewil_jn:k1*adr); }
    g2 = read_split(r2*adr, ewil_jn:l2*adr, ewil_jn:o2*adr, ewil_jn:n2*adr, ewil_jn:c2*adr, delim);
    if (g2 >= 0) { get_key(ewil_jn:l2*adr, ewil_jn:c2, ewil_jn:o2*adr, ewil_jn:n2*adr, f2, ewil_jn:k2*adr); }

    while (g1 >= 0 || g2 >= 0) {
        u64 take1 = 0;
        u64 take2 = 0;
        u64 unpaired = 0;
        if (g1 >= 0 && g2 >= 0) {
            c = key_cmp(icase);
            if (c == 0) { take1 = 1; take2 = 1; }
            else if (c < 0) { take1 = 1; unpaired = 1; }
            else { take2 = 1; unpaired = 2; }
        } else if (g1 >= 0) { take1 = 1; unpaired = 1; }
        else { take2 = 1; unpaired = 2; }

        if (unpaired == 0) {
            if (v1 == 0 && v2 == 0) { emit_joined(delim, f1, f2); }
        } else if (unpaired == 1) {
            if (a1 == 1 || v1 == 1) { emit_unpaired(1, delim, f1); }
        } else {
            if (a2 == 1 || v2 == 1) { emit_unpaired(2, delim, f2); }
        }

        if (take1 == 1) {
            g1 = read_split(r1*adr, ewil_jn:l1*adr, ewil_jn:o1*adr, ewil_jn:n1*adr, ewil_jn:c1*adr, delim);
            if (g1 >= 0) { get_key(ewil_jn:l1*adr, ewil_jn:c1, ewil_jn:o1*adr, ewil_jn:n1*adr, f1, ewil_jn:k1*adr); }
        }
        if (take2 == 1) {
            g2 = read_split(r2*adr, ewil_jn:l2*adr, ewil_jn:o2*adr, ewil_jn:n2*adr, ewil_jn:c2*adr, delim);
            if (g2 >= 0) { get_key(ewil_jn:l2*adr, ewil_jn:c2, ewil_jn:o2*adr, ewil_jn:n2*adr, f2, ewil_jn:k2*adr); }
        }
    }
    sys_close(fd1);
    sys_close(fd2);
    out_flush();
    return(rc);
}
