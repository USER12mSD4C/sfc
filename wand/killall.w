sc.true
// killall - kill processes by (case-insensitive) name (Wand port,
// mirrors the former Rust sfc killall).

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <mem>

sect.killall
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

fn build_proc_path(u8* name, u8* leaf) {
    u64 o = 0;
    u64 i = 0;
    u8* pre = "/proc/";
    while (i < 6) {
        killall:pbuf[o] = pre[i];
        o = o + 1;
        i = i + 1;
    }
    i = 0;
    while (name[i] != 0) {
        killall:pbuf[o] = name[i];
        o = o + 1;
        i = i + 1;
    }
    killall:pbuf[o] = 47;
    o = o + 1;
    i = 0;
    while (leaf[i] != 0) {
        killall:pbuf[o] = leaf[i];
        o = o + 1;
        i = i + 1;
    }
    killall:pbuf[o] = 0;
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

// Returns signal number, or u64 max when arg is not a signal spec.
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

fn fold_byte(u8 c) -> u8 {
    if (c >= 65 && c <= 90) {
        return((u8)(c + 32));
    }
    return(c);
}

// Case-insensitive equality of s[0..slen) with NUL-terminated t.
fn eq_fold_range(u8* s, u64 slen, u8* t) -> u64 {
    u64 i = 0;
    while (i < slen) {
        if (t[i] == 0) {
            return(0);
        }
        if (fold_byte(s[i]) != fold_byte(t[i])) {
            return(0);
        }
        i = i + 1;
    }
    if (t[i] != 0) {
        return(0);
    }
    return(1);
}

// Case-sensitive equality of s[0..slen) with NUL-terminated t.
fn eq_range(u8* s, u64 slen, u8* t) -> u64 {
    u64 i = 0;
    while (i < slen) {
        if (t[i] == 0) {
            return(0);
        }
        if (s[i] != t[i]) {
            return(0);
        }
        i = i + 1;
    }
    if (t[i] != 0) {
        return(0);
    }
    return(1);
}

// Offset just past the last '/' in s[0..slen); 0 when there is none.
fn basename_off(u8* s, u64 slen) -> u64 {
    u64 i = 0;
    u64 off = 0;
    while (i < slen) {
        if (s[i] == 47) {
            off = i + 1;
        }
        i = i + 1;
    }
    return(off);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 signal = 15;
    u64 sigval = 0;
    u64 ntargets = 0;
    u64 i = 1;
    u8* a = null;
    u64 matched_any = 0;
    u64 my_pid = sys_getpid();
    u8* raw = null;
    u8* comm = null;
    u8 nb[32];
    u8 nb2[32];
    u64 dfd = 0;
    i64 r = 0;
    u64 pos = 0;
    u64 reclen = 0;
    u8* ent = null;
    u8* ent_name = null;
    u64 pid = 0;
    u64 comm_len = 0;
    u64 rawlen = 0;
    u64 p = 0;
    u64 matched = 0;
    u64 seg0_end = 0;
    u64 seg1_start = 0;
    u64 seg1_end = 0;
    u64 boff = 0;
    u64 blen = 0;
    u64 kr = 0;
    u64 t = 0;
    u64 boff2 = 0;
    if (argc < 2) {
        eprint("Usage: killall [-SIGNAL] <name> ...\n");
        return(1);
    }
    mem_init(8388608);
    raw = malloc(1048576);
    comm = malloc(1048576);
    if (raw == null || comm == null) {
        return(1);
    }
    while (i < argc) {
        a = get_arg(argv, i);
        sigval = parse_signal(a);
        if (sigval != 18446744073709551615) {
            signal = sigval;
        } else {
            ntargets = ntargets + 1;
        }
        i = i + 1;
    }
    if (ntargets == 0) {
        eprint("killall: no process name specified\n");
        return(1);
    }
    dfd = sys_open("/proc", 0, 0);
    if (syscall_error(dfd) == 1) {
        eprint("killall: no process found\n");
        return(1);
    }
    while (1) {
        r = sys_getdents64(dfd, killall:dbuf*adr, 4096);
        if (r <= 0) {
            break;
        }
        pos = 0;
        while (pos < (u64)r) {
            ent = killall:dbuf*adr + pos;
            reclen = (u64)ent[16] + (u64)ent[17] * 256;
            ent_name = ent + 19;
            if (reclen == 0) {
                break;
            }
            if (all_digits(ent_name) == 1) {
                pid = dec_value(ent_name);
                if (pid != my_pid) {
                    build_proc_path(ent_name, "comm");
                    comm_len = trim_copy(comm, raw, read_all(killall:pbuf*adr, raw, 1048575));
                    build_proc_path(ent_name, "cmdline");
                    rawlen = read_all(killall:pbuf*adr, raw, 1048575);
                    seg0_end = 0;
                    while (seg0_end < rawlen && raw[seg0_end] != 0) {
                        seg0_end = seg0_end + 1;
                    }
                    seg1_start = seg0_end + 1;
                    seg1_end = seg1_start;
                    while (seg1_end < rawlen && raw[seg1_end] != 0) {
                        seg1_end = seg1_end + 1;
                    }
                    p = 1;
                    while (p < argc) {
                        a = get_arg(argv, p);
                        if (parse_signal(a) == 18446744073709551615) {
                            matched = 0;
                            if (eq_fold_range(comm, comm_len, a) == 1) {
                                matched = 1;
                            }
                            if (matched == 0 && seg0_end != 0) {
                                boff = basename_off(raw, seg0_end);
                                blen = seg0_end - boff;
                                if (eq_fold_range(raw + boff, blen, a) == 1) {
                                    matched = 1;
                                } else if (eq_range(raw + boff, blen, "python") == 1 || eq_range(raw + boff, blen, "python3") == 1 || eq_range(raw + boff, blen, "bash") == 1 || eq_range(raw + boff, blen, "sh") == 1 || eq_range(raw + boff, blen, "node") == 1 || eq_range(raw + boff, blen, "appimage-run") == 1) {
                                    if (seg1_start < rawlen) {
                                        boff2 = basename_off(raw + seg1_start, seg1_end - seg1_start);
                                        if (eq_fold_range(raw + seg1_start + boff2, seg1_end - seg1_start - boff2, a) == 1) {
                                            matched = 1;
                                        }
                                        t = t;
                                    }
                                }
                            }
                            if (matched == 1) {
                                matched_any = 1;
                                kr = sys_kill(pid, signal);
                                if (syscall_error(kr) == 1) {
                                    u64 ev = 0 - kr;
                                    eprint("killall: ");
                                    eprint(a);
                                    eprint("(");
                                    utoa(pid, nb*adr);
                                    eprint(nb*adr);
                                    eprint("): ");
                                    eprint(strerror(ev));
                                    eprint(" (os error ");
                                    utoa(ev, nb2*adr);
                                    eprint(nb2*adr);
                                    eprint(")\n");
                                }
                            }
                        }
                        p = p + 1;
                    }
                }
            }
            pos = pos + reclen;
        }
    }
    sys_close(dfd);
    if (matched_any == 1) {
        return(0);
    }
    eprint("killall: no process found\n");
    return(1);
}
