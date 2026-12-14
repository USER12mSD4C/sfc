sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>

fn b64v(u8 c) -> u64 {
    if (c >= 65 && c <= 90) { return((u64)(c - 65)); }
    if (c >= 97 && c <= 122) { return((u64)(c - 71)); }
    if (c >= 48 && c <= 57) { return((u64)(c + 4)); }
    if (c == 43) { return(62); }
    if (c == 47) { return(63); }
    return(64);
}

fn enc_fd(u64 fd, u64 wrap) -> u64 {
    u8 buf[32768];
    u8 ob[49152];
    u8 q[4];
    u8* tab = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    u64 on = 0;
    u64 col = 0;
    u64 car = 0;
    u64 qn = 0;
    u64 qq = 0;
    u8 c0 = 0;
    u8 c1 = 0;
    i64 n = 0;
    while (1) {
        n = sys_read(fd, buf*adr, 32768);
        if (n <= 0) { break; }
        u64 k = 0;
        while (k < (u64)n) {
            u8 b = buf[k];
            if (car == 0) { c0 = b; car = 1; }
            else if (car == 1) { c1 = b; car = 2; }
            else {
                q[0] = tab[c0 >> 2];
                q[1] = tab[((c0 & 3) << 4) | (c1 >> 4)];
                q[2] = tab[((c1 & 15) << 2) | (b >> 6)];
                q[3] = tab[b & 63];
                qn = 4;
                qq = 0;
                while (qq < qn) {
                    ob[on] = q[qq];
                    on = on + 1;
                    col = col + 1;
                    qq = qq + 1;
                    if (wrap > 0 && col == wrap) { ob[on] = 10; on = on + 1; col = 0; }
                    if (on >= 49152) { out_write(ob*adr, on); on = 0; }
                }
                car = 0;
            }
            k = k + 1;
        }
    }
    if (car == 1) {
        q[0] = tab[c0 >> 2];
        q[1] = tab[(c0 & 3) << 4];
        q[2] = 61;
        q[3] = 61;
        qn = 4;
    } else if (car == 2) {
        q[0] = tab[c0 >> 2];
        q[1] = tab[((c0 & 3) << 4) | (c1 >> 4)];
        q[2] = tab[(c1 & 15) << 2];
        q[3] = 61;
        qn = 4;
    } else {
        qn = 0;
    }
    qq = 0;
    while (qq < qn) {
        ob[on] = q[qq];
        on = on + 1;
        col = col + 1;
        qq = qq + 1;
        if (wrap > 0 && col == wrap) { ob[on] = 10; on = on + 1; col = 0; }
        if (on >= 49152) { out_write(ob*adr, on); on = 0; }
    }
    // GNU ends the last line with a newline unless wrapping is disabled.
    if (wrap > 0 && col != 0) { ob[on] = 10; on = on + 1; }
    if (on > 0) { out_write(ob*adr, on); }
    return(0);
}

fn dec_fd(u64 fd, u64 ignore) -> u64 {
    u8 buf[32768];
    u8 ob[49152];
    u8 q[4];
    u64 on = 0;
    u64 qn = 0;
    u64 pad = 0;
    u64 rc = 0;
    i64 n = 0;
    while (1) {
        n = sys_read(fd, buf*adr, 32768);
        if (n <= 0) { break; }
        u64 k = 0;
        while (k < (u64)n) {
            u8 c = buf[k];
            k = k + 1;
            if (c == 10 || c == 13 || c == 32 || c == 9) { continue; }
            if (c == 61) {
                if (qn == 2) {
                    ob[on] = (u8)((q[0] << 2) | (q[1] >> 4));
                    on = on + 1;
                } else if (qn == 3) {
                    ob[on] = (u8)((q[0] << 2) | (q[1] >> 4));
                    ob[on + 1] = (u8)((q[1] << 4) | (q[2] >> 2));
                    on = on + 2;
                }
                qn = 0;
                pad = pad + 1;
                continue;
            }
            u64 v = b64v(c);
            if (v > 63) {
                if (ignore == 0) {
                    if (on > 0) { out_write(ob*adr, on); on = 0; }
                    eprint("base64: invalid input\n");
                    return(1);
                }
                continue;
            }
            pad = 0;
            q[qn] = (u8)v;
            qn = qn + 1;
            if (qn == 4) {
                ob[on] = (u8)((q[0] << 2) | (q[1] >> 4));
                ob[on + 1] = (u8)((q[1] << 4) | (q[2] >> 2));
                ob[on + 2] = (u8)((q[2] << 6) | q[3]);
                on = on + 3;
                qn = 0;
            }
            if (on >= 49140) { out_write(ob*adr, on); on = 0; }
        }
    }
    if (qn == 2) {
        ob[on] = (u8)((q[0] << 2) | (q[1] >> 4));
        on = on + 1;
    } else if (qn == 3) {
        ob[on] = (u8)((q[0] << 2) | (q[1] >> 4));
        ob[on + 1] = (u8)((q[1] << 4) | (q[2] >> 2));
        on = on + 2;
    } else if (qn == 1) {
        rc = 1;
    }
    if (on > 0) { out_write(ob*adr, on); }
    return(rc);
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
        if (decode == 1) { rc = dec_fd(0, ignore); }
        else { rc = enc_fd(0, wrap); }
        out_flush();
        return(rc);
    }
    while (first < argc) {
        u64 fd = sys_open(get_arg(argv, first), O_RDONLY, 0);
        if (syscall_error(fd) == 1) { eprint("base64: cannot open\n"); rc = 1; }
        else {
            if (decode == 1) { rc = dec_fd(fd, ignore); }
            else { rc = enc_fd(fd, wrap); }
            sys_close(fd);
        }
        first = first + 1;
    }
    out_flush();
    return(rc);
}
