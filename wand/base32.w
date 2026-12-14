sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>

fn enc_fd(u64 fd, u64 wrap) -> u64 {
    u8 buf[32768];
    u8 ob[49152];
    u8* tab = "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    u64 on = 0;
    u64 col = 0;
    u64 acc = 0;
    u64 bits = 0;
    u64 qn = 0;
    u64 i = 0;
    u64 v = 0;
    u64 mask = 0;
    i64 n = 0;
    while (1) {
        n = sys_read(fd, buf*adr, 32768);
        if (n <= 0) { break; }
        i = 0;
        while (i < (u64)n) {
            acc = ((acc << 8) | (u64)buf[i]) & 0xffffffffffffffff;
            bits = bits + 8;
            while (bits >= 5) {
                bits = bits - 5;
                v = (acc >> bits) & 31;
                ob[on] = tab[v];
                on = on + 1;
                col = col + 1;
                qn = qn + 1;
                if (wrap > 0 && col == wrap) { ob[on] = 10; on = on + 1; col = 0; }
                if (on >= 49152) { out_write(ob*adr, on); on = 0; }
            }
            mask = (1 << bits) - 1;
            if (bits == 0) { mask = 0; }
            acc = acc & mask;
            i = i + 1;
        }
    }
    if (bits > 0) {
        v = (acc << (5 - bits)) & 31;
        ob[on] = tab[v];
        on = on + 1;
        col = col + 1;
        qn = qn + 1;
        if (wrap > 0 && col == wrap) { ob[on] = 10; on = on + 1; col = 0; }
    }
    while ((qn % 8) != 0) {
        ob[on] = 61;
        on = on + 1;
        col = col + 1;
        qn = qn + 1;
        if (wrap > 0 && col == wrap) { ob[on] = 10; on = on + 1; col = 0; }
        if (on >= 49152) { out_write(ob*adr, on); on = 0; }
    }
    if (wrap > 0 && col != 0) { ob[on] = 10; on = on + 1; }
    if (on > 0) { out_write(ob*adr, on); }
    return(0);
}

fn dec_fd(u64 fd, u64 ignore) -> u64 {
    u8 buf[32768];
    u8 ob[49152];
    u64 on = 0;
    u64 acc = 0;
    u64 bits = 0;
    u64 v = 0;
    u64 i = 0;
    u64 mask = 0;
    i64 n = 0;
    while (1) {
        n = sys_read(fd, buf*adr, 32768);
        if (n <= 0) { break; }
        i = 0;
        while (i < (u64)n) {
            u8 c = buf[i];
            i = i + 1;
            if (c == 10 || c == 13 || c == 32 || c == 9 || c == 61) { continue; }
            if (c >= 65 && c <= 90) { v = (u64)(c - 65); }
            else if (c >= 97 && c <= 122) { v = (u64)(c - 97); }
            else if (c >= 50 && c <= 55) { v = (u64)(c - 24); }
            else {
                if (ignore == 0) {
                    if (on > 0) { out_write(ob*adr, on); on = 0; }
                    eprint("base32: invalid input\n");
                    return(1);
                }
                continue;
            }
            acc = ((acc << 5) | v) & 0xffffffffffffffff;
            bits = bits + 5;
            while (bits >= 8) {
                bits = bits - 8;
                ob[on] = (u8)((acc >> bits) & 255);
                on = on + 1;
                if (on >= 49152) { out_write(ob*adr, on); on = 0; }
            }
            mask = (1 << bits) - 1;
            if (bits == 0) { mask = 0; }
            acc = acc & mask;
            i = i;
        }
    }
    if (bits > 0) {
        if (acc != 0 && ignore == 0) {
            if (on > 0) { out_write(ob*adr, on); on = 0; }
            eprint("base32: invalid input\n");
            return(1);
        }
    }
    if (on > 0) { out_write(ob*adr, on); }
    return(0);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 decode = 0;
    u64 ignore = 0;
    u64 wrap = 76;
    u64 i = 1;
    u64 first = argc;
    u64 rc = 0;
    u64 j = 0;
    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "--") == 0) { i = i + 1; first = i; break; }
        if (strcmp(a, "--decode") == 0) { decode = 1; i = i + 1; continue; }
        if (strcmp(a, "--ignore-garbage") == 0) { ignore = 1; i = i + 1; continue; }
        if (strcmp(a, "--wrap") == 0 && i + 1 < argc) { wrap = atoi(get_arg(argv, i + 1)); i = i + 2; continue; }
        if (a[0] == 45 && a[1] == 45) { i = i + 1; continue; }
        if (a[0] == 45 && a[1] != 0) {
            j = 1;
            while (a[j] != 0) {
                if (a[j] == 'd') { decode = 1; }
                else if (a[j] == 'i') { ignore = 1; }
                else if (a[j] == 'w') {
                    if (a[j + 1] != 0) { wrap = atoi(a + j + 1); j = strlen(a); }
                    else if (i + 1 < argc) { wrap = atoi(get_arg(argv, i + 1)); i = i + 1; }
                }
                j = j + 1;
            }
            i = i + 1;
            continue;
        }
        first = i;
        break;
    }
    if (first >= argc) {
        if (decode == 1) { rc = dec_fd(0, ignore); } else { rc = enc_fd(0, wrap); }
        out_flush();
        return(rc);
    }
    while (first < argc) {
        u64 fd = sys_open(get_arg(argv, first), O_RDONLY, 0);
        if (syscall_error(fd) == 1) { eprint("base32: cannot open\n"); rc = 1; }
        else {
            if (decode == 1) { rc = dec_fd(fd, ignore); } else { rc = enc_fd(fd, wrap); }
            sys_close(fd);
        }
        first = first + 1;
    }
    out_flush();
    return(rc);
}
