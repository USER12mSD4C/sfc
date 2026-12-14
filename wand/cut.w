sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <fileio>

fn parse_ranges(u8* spec, u64* rs, u64* re, u64 maxr) -> u64 {
    u64 n = 0;
    u64 i = 0;
    while (spec[i] != 0 && n < maxr) {
        u64 a = 0; u64 b = 0; u64 has_a = 0; u64 has_b = 0;
        if (spec[i] == 45) {
            i = i + 1;
            while (spec[i] >= 48 && spec[i] <= 57) { b = b * 10 + (u64)(spec[i] - 48); has_b = 1; i = i + 1; }
            a = 1; has_a = 1;
            if (has_b == 0) { b = 0xFFFFFFFF; }
        } else {
            while (spec[i] >= 48 && spec[i] <= 57) { a = a * 10 + (u64)(spec[i] - 48); has_a = 1; i = i + 1; }
            if (spec[i] == 45) {
                i = i + 1;
                if (spec[i] >= 48 && spec[i] <= 57) {
                    while (spec[i] >= 48 && spec[i] <= 57) { b = b * 10 + (u64)(spec[i] - 48); has_b = 1; i = i + 1; }
                } else { b = 0xFFFFFFFF; has_b = 1; }
            } else { b = a; has_b = 1; }
        }
        if (has_a == 1) { rs[n] = a; re[n] = b; n = n + 1; }
        if (spec[i] == 44) { i = i + 1; } else if (spec[i] != 0) { i = i + 1; }
    }
    return(n);
}

fn in_ranges(u64 idx1, u64* rs, u64* re, u64 nr) -> u64 {
    u64 i = 0;
    while (i < nr) {
        if (idx1 >= rs[i] && idx1 <= re[i]) { return(1); }
        i = i + 1;
    }
    return(0);
}

fn cut_fd(u64 fd, u64 mode, u8 delim, u64 only_delim, u64* rs, u64* re, u64 nr) {
    FileReader fr;
    file_reader_init(fr*adr, fd);
    u8 line[65536];
    while (1) {
        i64 got = file_reader_next_line(fr*adr, line*adr, 65536);
        if (got < 0) { break; }
        u64 len = (u64)got;
        if (mode == 0) {
            u64 i = 0;
            while (i < len) {
                if (in_ranges(i + 1, rs, re, nr) == 1) { out_char(line[i]); }
                i = i + 1;
            }
            out_char(10);
        } else {
            u64 has = 0; u64 k = 0;
            while (k < len) { if (line[k] == delim) { has = 1; } k = k + 1; }
            if (has == 0) {
                if (only_delim == 0) { out_write(line*adr, len); out_char(10); }
                continue;
            }
            u64 field = 1;
            u64 i = 0;
            u64 start = 0;
            u64 printed = 0;
            while (i <= len) {
                if (i == len || line[i] == delim) {
                    if (in_ranges(field, rs, re, nr) == 1) {
                        if (printed == 1) { out_char(delim); }
                        out_write(line*adr + start, i - start);
                        printed = 1;
                    }
                    field = field + 1;
                    start = i + 1;
                }
                i = i + 1;
            }
            out_char(10);
        }
    }
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 mode = 0;
    u8 delim = 9;
    u64 only_delim = 0;
    u64 rs[64];
    u64 re[64];
    u64 nr = 0;
    u64 i = 1;
    u64 first_file = argc;
    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "--") == 0) { i = i + 1; first_file = i; break; }
        if (strcmp(a, "-s") == 0) { only_delim = 1; i = i + 1; continue; }
        if (strcmp(a, "-b") == 0 || strcmp(a, "-c") == 0) { mode = 0; i = i + 1; if (i < argc) { nr = parse_ranges(get_arg(argv, i), rs*adr, re*adr, 64); i = i + 1; } continue; }
        if (strcmp(a, "-f") == 0) { mode = 1; i = i + 1; if (i < argc) { nr = parse_ranges(get_arg(argv, i), rs*adr, re*adr, 64); i = i + 1; } continue; }
        if (strcmp(a, "-d") == 0) { i = i + 1; if (i < argc) { u8* d = get_arg(argv, i); delim = d[0]; i = i + 1; } continue; }
        if (a[0] == 45 && a[1] != 0 && a[1] != 45) {
            if (a[1] == 100 && a[2] != 0) { delim = a[2]; i = i + 1; continue; }
            if (a[1] == 100 && a[2] == 0) { i = i + 1; if (i < argc) { u8* d = get_arg(argv, i); delim = d[0]; i = i + 1; } continue; }
            if (a[1] == 102 && a[2] != 0) { mode = 1; nr = parse_ranges(a + 2, rs*adr, re*adr, 64); i = i + 1; continue; }
            if (a[1] == 98 && a[2] != 0) { mode = 0; nr = parse_ranges(a + 2, rs*adr, re*adr, 64); i = i + 1; continue; }
            if (a[1] == 99 && a[2] != 0) { mode = 0; nr = parse_ranges(a + 2, rs*adr, re*adr, 64); i = i + 1; continue; }
            i = i + 1; continue;
        }
        first_file = i; break;
    }
    if (first_file >= argc) { cut_fd(0, mode, delim, only_delim, rs*adr, re*adr, nr); out_flush(); return(0); }
    while (first_file < argc) {
        u8* path = get_arg(argv, first_file);
        u64 fd = sys_open(path, O_RDONLY, 0);
        if (syscall_error(fd) == 1) { eprint("cut: cannot open\n"); out_flush(); return(1); }
        cut_fd(fd, mode, delim, only_delim, rs*adr, re*adr, nr);
        sys_close(fd);
        first_file = first_file + 1;
    }
    out_flush();
    return(0);
}
