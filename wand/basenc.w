sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>

sect.ewil_basenc
    u8* alpha = null;
    u64 bits_per = 6;
    u64 pad_to = 4;
    u8 ob[49152];
    u64 on = 0;
    u64 col = 0;
EOS

fn set_mode(u8* name) {
    if (strcmp(name, "--base64") == 0) {
        ewil_basenc:alpha = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        ewil_basenc:bits_per = 6;
        ewil_basenc:pad_to = 4;
    } else if (strcmp(name, "--base64url") == 0) {
        ewil_basenc:alpha = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
        ewil_basenc:bits_per = 6;
        ewil_basenc:pad_to = 4;
    } else if (strcmp(name, "--base32") == 0) {
        ewil_basenc:alpha = "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
        ewil_basenc:bits_per = 5;
        ewil_basenc:pad_to = 8;
    } else if (strcmp(name, "--base32hex") == 0) {
        ewil_basenc:alpha = "0123456789ABCDEFGHIJKLMNOPQRSTUV";
        ewil_basenc:bits_per = 5;
        ewil_basenc:pad_to = 8;
    } else if (strcmp(name, "--base16") == 0) {
        ewil_basenc:alpha = "0123456789ABCDEF";
        ewil_basenc:bits_per = 4;
        ewil_basenc:pad_to = 0;
    } else if (strcmp(name, "--base2msbf") == 0) {
        ewil_basenc:alpha = "01";
        ewil_basenc:bits_per = 1;
        ewil_basenc:pad_to = 0;
    } else {
        eprint("basenc: unsupported encoding\n");
    }
}

fn val(u8 c) -> u64 {
    u64 i = 0;
    while (ewil_basenc:alpha[i] != 0) {
        if (ewil_basenc:alpha[i] == c) { return(i); }
        i = i + 1;
    }
    return(64);
}

fn put_enc(u8 c, u64 wrap) {
    ewil_basenc:ob[ewil_basenc:on] = c;
    ewil_basenc:on = ewil_basenc:on + 1;
    ewil_basenc:col = ewil_basenc:col + 1;
    if (wrap > 0 && ewil_basenc:col == wrap) {
        ewil_basenc:ob[ewil_basenc:on] = 10;
        ewil_basenc:on = ewil_basenc:on + 1;
        ewil_basenc:col = 0;
    }
    if (ewil_basenc:on >= 49150) {
        out_write(ewil_basenc:ob*adr, ewil_basenc:on);
        ewil_basenc:on = 0;
    }
}

fn enc_fd(u64 fd, u64 wrap) -> u64 {
    u8 buf[32768];
    u64 acc = 0;
    u64 bits = 0;
    u64 mask = 0;
    u64 v = 0;
    u64 qn = 0;
    u64 i = 0;
    i64 n = 0;
    ewil_basenc:on = 0;
    ewil_basenc:col = 0;
    while (1) {
        n = sys_read(fd, buf*adr, 32768);
        if (n <= 0) { break; }
        i = 0;
        while (i < (u64)n) {
            acc = ((acc << 8) | (u64)buf[i]) & 0xffffffffffffffff;
            bits = bits + 8;
            while (bits >= ewil_basenc:bits_per) {
                bits = bits - ewil_basenc:bits_per;
                v = (acc >> bits) & ((1 << ewil_basenc:bits_per) - 1);
                put_enc(ewil_basenc:alpha[v], wrap);
                qn = qn + 1;
            }
            mask = (1 << bits) - 1;
            if (bits == 0) { mask = 0; }
            acc = acc & mask;
            i = i + 1;
        }
    }
    if (bits > 0) {
        v = (acc << (ewil_basenc:bits_per - bits)) & ((1 << ewil_basenc:bits_per) - 1);
        put_enc(ewil_basenc:alpha[v], wrap);
        qn = qn + 1;
    }
    while (ewil_basenc:pad_to > 0 && (qn % ewil_basenc:pad_to) != 0) {
        put_enc(61, wrap);
        qn = qn + 1;
    }
    if (wrap > 0 && ewil_basenc:col != 0) { put_enc(10, 0); ewil_basenc:col = 0; }
    if (ewil_basenc:on > 0) { out_write(ewil_basenc:ob*adr, ewil_basenc:on); ewil_basenc:on = 0; }
    return(0);
}

fn dec_fd(u64 fd, u64 ignore) -> u64 {
    u8 buf[32768];
    u64 acc = 0;
    u64 bits = 0;
    u64 v = 0;
    u64 mask = 0;
    u64 i = 0;
    i64 n = 0;
    ewil_basenc:on = 0;
    while (1) {
        n = sys_read(fd, buf*adr, 32768);
        if (n <= 0) { break; }
        i = 0;
        while (i < (u64)n) {
            u8 c = buf[i];
            i = i + 1;
            if (c == 10 || c == 13 || c == 32 || c == 9 || c == 61) { continue; }
            v = val(c);
            if (v > 63 || v >= (1 << ewil_basenc:bits_per)) {
                if (ignore == 1) { continue; }
                if (ewil_basenc:on > 0) { out_write(ewil_basenc:ob*adr, ewil_basenc:on); ewil_basenc:on = 0; }
                eprint("basenc: invalid input\n");
                return(1);
            }
            acc = ((acc << ewil_basenc:bits_per) | v) & 0xffffffffffffffff;
            bits = bits + ewil_basenc:bits_per;
            while (bits >= 8) {
                bits = bits - 8;
                ewil_basenc:ob[ewil_basenc:on] = (u8)((acc >> bits) & 255);
                ewil_basenc:on = ewil_basenc:on + 1;
                if (ewil_basenc:on >= 49150) {
                    out_write(ewil_basenc:ob*adr, ewil_basenc:on);
                    ewil_basenc:on = 0;
                }
            }
            mask = (1 << bits) - 1;
            if (bits == 0) { mask = 0; }
            acc = acc & mask;
        }
    }
    if (bits > 0 && acc != 0 && ignore == 0) {
        if (ewil_basenc:on > 0) { out_write(ewil_basenc:ob*adr, ewil_basenc:on); ewil_basenc:on = 0; }
        eprint("basenc: invalid input\n");
        return(1);
    }
    if (ewil_basenc:on > 0) { out_write(ewil_basenc:ob*adr, ewil_basenc:on); ewil_basenc:on = 0; }
    return(0);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 decode = 0;
    u64 ignore = 0;
    u64 wrap = 76;
    u64 mode = 0;
    u64 i = 1;
    u64 first = argc;
    u64 rc = 0;
    u64 j = 0;
    set_mode("--base64");
    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "--") == 0) { i = i + 1; first = i; break; }
        if (strcmp(a, "-d") == 0 || strcmp(a, "--decode") == 0) { decode = 1; i = i + 1; continue; }
        if (strcmp(a, "-i") == 0 || strcmp(a, "--ignore-garbage") == 0) { ignore = 1; i = i + 1; continue; }
        if (strcmp(a, "-w") == 0 && i + 1 < argc) { wrap = atoi(get_arg(argv, i + 1)); i = i + 2; continue; }
        if (a[0] == 45 && a[1] == 'w' && a[2] != 0) { wrap = atoi(a + 2); i = i + 1; continue; }
        if (a[0] == 45 && a[1] == 45) { set_mode(a); i = i + 1; continue; }
        if (a[0] == 45 && a[1] != 0) {
            j = 1;
            while (a[j] != 0) {
                if (a[j] == 'd') { decode = 1; }
                else if (a[j] == 'i') { ignore = 1; }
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
        if (syscall_error(fd) == 1) { eprint("basenc: cannot open\n"); rc = 1; }
        else {
            if (decode == 1) { rc = rc | dec_fd(fd, ignore); } else { rc = rc | enc_fd(fd, wrap); }
            sys_close(fd);
        }
        first = first + 1;
    }
    out_flush();
    return(rc);
}
