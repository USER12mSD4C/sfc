sc.true
// pkill - signal processes matching a substring pattern (Wand port,
// mirrors the former Rust sfc pkill).

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <mem>

sect.pkill
    u8 pbuf[4096];
    u8 dbuf[4096];
EOS

fn all_digits(u8* s) -> u64 {
    u64 i = 0;
    if (s[0] == 0) {
        return(0);
    }
    while (s[i] != 0) {
        if (s[i] < 48 || s[i] > 57) {
            return(0);
        }
        i = i + 1;
    }
    return(1);
}

fn dec_value(u8* s) -> u64 {
    u64 v = 0;
    u64 i = 0;
    while (s[i] >= 48 && s[i] <= 57) {
        v = v * 10 + (u64)(s[i] - 48);
        i = i + 1;
    }
    return(v);
}

fn read_all(u8* path, u8* buf, u64 cap) -> u64 {
    u64 fd = sys_open(path, 0, 0);
    u64 n = 0;
    if (syscall_error(fd) == 1) {
        buf[0] = 0;
        return(0);
    }
    while (n < cap) {
        u64 got = sys_read(fd, buf + n, cap - n);
        if (got == 0 || syscall_error(got) == 1) {
            break;
        }
        n = n + got;
    }
    sys_close(fd);
    buf[n] = 0;
    return(n);
}

fn is_space_byte(u8 c) -> u64 {
    if (c == 32 || c == 9 || c == 10 || c == 13 || c == 11 || c == 12) {
        return(1);
    }
    return(0);
}

fn trim_copy(u8* dst, u8* src, u64 len) -> u64 {
    u64 lo = 0;
    u64 hi = len;
    u64 o = 0;
    while (lo < hi && is_space_byte(src[lo]) == 1) {
        lo = lo + 1;
    }
    while (hi > lo && is_space_byte(src[hi - 1]) == 1) {
        hi = hi - 1;
    }
    while (lo < hi) {
        dst[o] = src[lo];
        o = o + 1;
        lo = lo + 1;
    }
    dst[o] = 0;
    return(o);
}

fn contains_bytes(u8* hay, u64 hlen, u8* needle) -> u64 {
    u64 nlen = strlen(needle);
    u64 i = 0;
    u64 ok = 0;
    u64 j = 0;
    if (nlen == 0) {
        return(1);
    }
    if (nlen > hlen) {
        return(0);
    }
    while (i + nlen <= hlen) {
        ok = 1;
        j = 0;
        while (j < nlen) {
            if (hay[i + j] != needle[j]) {
                ok = 0;
            }
            j = j + 1;
        }
        if (ok == 1) {
            return(1);
        }
        i = i + 1;
    }
    return(0);
}

fn build_proc_path(u8* name, u8* leaf) {
    u64 o = 0;
    u64 i = 0;
    u8* pre = "/proc/";
    while (i < 6) {
        pkill:pbuf[o] = pre[i];
        o = o + 1;
        i = i + 1;
    }
    i = 0;
    while (name[i] != 0) {
        pkill:pbuf[o] = name[i];
        o = o + 1;
        i = i + 1;
    }
    pkill:pbuf[o] = 47;
    o = o + 1;
    i = 0;
    while (leaf[i] != 0) {
        pkill:pbuf[o] = leaf[i];
        o = o + 1;
        i = i + 1;
    }
    pkill:pbuf[o] = 0;
}

fn upper_eq(u8* a, u8* b) -> u64 {
    u64 i = 0;
    while (b[i] != 0) {
        u8 c = a[i];
        if (c >= 97 && c <= 122) {
            c = (u8)(c - 32);
        }
        if (c != b[i]) {
            return(0);
        }
        i = i + 1;
    }
    if (a[i] != 0) {
        return(0);
    }
    return(1);
}

// Returns signal number, or -1 (as u64 max) when arg is not a signal spec.
fn parse_signal(u8* a) -> u64 {
    u64 i = 1;
    u64 v = 0;
    u64 any = 0;
    u64 ovf = 0;
    if (a[0] != 45 || a[1] == 0) {
        return(18446744073709551615);
    }
    if (a[i] == 43) {
        i = i + 1;
    }
    while (a[i] >= 48 && a[i] <= 57) {
        any = 1;
        if (v > (2147483647 - (u64)(a[i] - 48)) / 10) {
            ovf = 1;
        }
        v = v * 10 + (u64)(a[i] - 48);
        i = i + 1;
    }
    if (any == 1 && a[i] == 0 && ovf == 0) {
        return(v);
    }
    if (upper_eq(a + 1, "KILL") == 1 || upper_eq(a + 1, "SIGKILL") == 1) {
        return(9);
    }
    if (upper_eq(a + 1, "TERM") == 1 || upper_eq(a + 1, "SIGTERM") == 1) {
        return(15);
    }
    if (upper_eq(a + 1, "HUP") == 1 || upper_eq(a + 1, "SIGHUP") == 1) {
        return(1);
    }
    if (upper_eq(a + 1, "INT") == 1 || upper_eq(a + 1, "SIGINT") == 1) {
        return(2);
    }
    return(18446744073709551615);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 match_full = 0;
    u64 signal = 15;
    u64 sigval = 0;
    u64 npatterns = 0;
    u64 i = 1;
    u8* a = null;
    u64 matched_any = 0;
    u64 my_pid = sys_getpid();
    u8* raw = null;
    u8* comm = null;
    u8* cmdl = null;
    u8* text = null;
    u64 text_len = 0;
    u64 pidx = 0;
    u64 dfd = 0;
    i64 r = 0;
    u64 pos = 0;
    u64 reclen = 0;
    u8* ent = null;
    u8* ent_name = null;
    u64 pid = 0;
    u64 comm_len = 0;
    u64 cmdl_len = 0;
    u64 p = 0;
    u64 rawlen = 0;
    u64 t = 0;
    if (argc < 2) {
        eprint("Usage: pkill [-SIGNAL] [-f] <pattern>\n");
        return(1);
    }
    mem_init(8388608);
    raw = malloc(1048576);
    comm = malloc(1048576);
    cmdl = malloc(1048576);
    text = null;
    if (raw == null || comm == null || cmdl == null) {
        return(1);
    }
    text = comm;
    while (i < argc) {
        a = get_arg(argv, i);
        if (strcmp(a, "-f") == 0 || strcmp(a, "--full") == 0) {
            match_full = 1;
        } else {
            sigval = parse_signal(a);
            if (sigval != 18446744073709551615) {
                signal = sigval;
            } else {
                npatterns = npatterns + 1;
            }
        }
        i = i + 1;
    }
    if (npatterns == 0) {
        eprint("pkill: no pattern specified\n");
        return(1);
    }
    dfd = sys_open("/proc", 0, 0);
    if (syscall_error(dfd) == 1) {
        return(1);
    }
    while (1) {
        r = sys_getdents64(dfd, pkill:dbuf*adr, 4096);
        if (r <= 0) {
            break;
        }
        pos = 0;
        while (pos < (u64)r) {
            ent = pkill:dbuf*adr + pos;
            reclen = (u64)ent[16] + (u64)ent[17] * 256;
            ent_name = ent + 19;
            if (reclen == 0) {
                break;
            }
            if (all_digits(ent_name) == 1) {
                pid = dec_value(ent_name);
                if (pid != my_pid) {
                    if (match_full == 1) {
                        build_proc_path(ent_name, "cmdline");
                        rawlen = read_all(pkill:pbuf*adr, raw, 1048575);
                        t = 0;
                        while (t < rawlen) {
                            if (raw[t] == 0) {
                                raw[t] = 32;
                            }
                            cmdl[t] = raw[t];
                            t = t + 1;
                        }
                        cmdl[rawlen] = 0;
                        text = cmdl;
                        text_len = rawlen;
                    } else {
                        build_proc_path(ent_name, "comm");
                        comm_len = trim_copy(comm, raw, read_all(pkill:pbuf*adr, raw, 1048575));
                        text = comm;
                        text_len = comm_len;
                    }
                    if (text_len != 0) {
                        p = 1;
                        while (p < argc) {
                            a = get_arg(argv, p);
                            if (strcmp(a, "-f") != 0 && strcmp(a, "--full") != 0 && parse_signal(a) == 18446744073709551615) {
                                if (contains_bytes(text, text_len, a) == 1) {
                                    matched_any = 1;
                                    sys_kill(pid, signal);
                                }
                            }
                            p = p + 1;
                        }
                        pidx = pidx + 1;
                    }
                }
            }
            pos = pos + reclen;
        }
    }
    sys_close(dfd);
    pidx = pidx;
    if (matched_any == 1) {
        return(0);
    }
    return(1);
}
