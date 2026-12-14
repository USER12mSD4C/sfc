sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <fileio>
#import <mem>

fn out_count(u64 c) {
    u8 d[24];
    u64 n = 0;
    if (c == 0) { d[0] = 48; n = 1; }
    while (c > 0) { d[n] = (u8)(48 + c % 10); n = n + 1; c = c / 10; }
    u64 pad = 0;
    if (n < 7) { pad = 7 - n; }
    while (pad > 0) { out_char(32); pad = pad - 1; }
    while (n > 0) { n = n - 1; out_char(d[n]); }
}

fn emit_line(u8* prev, u64 prev_len, u64 count, u64 mode_count, u64 mode_dup, u64 mode_uniq) {
    u64 emit = 1;
    if (mode_dup == 1 && count < 2) { emit = 0; }
    if (mode_uniq == 1 && count != 1) { emit = 0; }
    if (emit == 0) { return; }
    if (mode_count == 1) { out_count(count); out_char(32); }
    out_write(prev, prev_len);
    out_char(10);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    mem_init(1048576);
    u64 mode_count = 0;
    u64 mode_dup = 0;
    u64 mode_uniq = 0;
    u64 i = 1;
    u64 first = argc;
    u64 fd = 0;
    u64 prev_len = 0;
    u64 have_prev = 0;
    u64 count = 0;
    u64 len = 0;
    i64 got = 0;
    FileReader r;
    u8 prev[65536];
    u8 line[65536];
    prev[0] = 0;

    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "-c") == 0) { mode_count = 1; i = i + 1; continue; }
        if (strcmp(a, "-d") == 0) { mode_dup = 1; i = i + 1; continue; }
        if (strcmp(a, "-u") == 0) { mode_uniq = 1; i = i + 1; continue; }
        if (strcmp(a, "--") == 0) { i = i + 1; first = i; break; }
        if (a[0] == 45 && a[1] != 0) { i = i + 1; continue; }
        first = i; break;
    }
    if (first < argc) {
        u8* path = get_arg(argv, first);
        if (strcmp(path, "-") != 0) {
            fd = sys_open(path, O_RDONLY, 0);
            if (syscall_error(fd) == 1) { eprint("uniq: open failed\n"); return(1); }
        }
    }

    file_reader_init(r*adr, fd);
    while (1) {
        got = file_reader_next_line(r*adr, line*adr, 65536);
        if (got < 0) { break; }
        len = (u64)got;
        if (have_prev == 0) {
            memcpy(prev*adr, line*adr, len);
            prev[len] = 0;
            prev_len = len;
            have_prev = 1;
            count = 1;
            continue;
        }
        if (len == prev_len && memcmp(prev*adr, line*adr, len) == 0) { count = count + 1; continue; }
        emit_line(prev*adr, prev_len, count, mode_count, mode_dup, mode_uniq);
        memcpy(prev*adr, line*adr, len);
        prev[len] = 0;
        prev_len = len;
        count = 1;
    }
    if (have_prev == 1) { emit_line(prev*adr, prev_len, count, mode_count, mode_dup, mode_uniq); }
    if (fd != 0) { sys_close(fd); }
    out_flush();
    return(0);
}
