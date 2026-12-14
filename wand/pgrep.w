sc.true
// pgrep - list processes matching a substring pattern (Wand port,
// mirrors the former Rust sfc pgrep).

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <mem>

sect.pgrep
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
        pgrep:pbuf[o] = pre[i];
        o = o + 1;
        i = i + 1;
    }
    i = 0;
    while (name[i] != 0) {
        pgrep:pbuf[o] = name[i];
        o = o + 1;
        i = i + 1;
    }
    pgrep:pbuf[o] = 47;
    o = o + 1;
    i = 0;
    while (leaf[i] != 0) {
        pgrep:pbuf[o] = leaf[i];
        o = o + 1;
        i = i + 1;
    }
    pgrep:pbuf[o] = 0;
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 match_full = 0;
    u64 list_name = 0;
    u64 invert = 0;
    u8* pattern = null;
    u64 i = 1;
    u8* a = null;
    u64 matched_any = 0;
    u64 my_pid = sys_getpid();
    u8* raw = null;
    u8* comm = null;
    u8* cmdt = null;
    u8 nb[32];
    u64 dfd = 0;
    i64 r = 0;
    u64 pos = 0;
    u64 reclen = 0;
    u8* ent_name = null;
    u64 pid = 0;
    u64 comm_len = 0;
    u64 cmdt_len = 0;
    u64 want = 0;
    u64 is_match = 0;
    u64 should = 0;
    u64 k = 0;
    u8* ent = null;
    u64 rawlen = 0;
    u64 t = 0;
    u8 chb[2];
    mem_init(8388608);
    raw = malloc(1048576);
    comm = malloc(1048576);
    cmdt = malloc(1048576);
    if (raw == null || comm == null || cmdt == null) {
        return(1);
    }
    while (i < argc) {
        a = get_arg(argv, i);
        if (a[0] == 45 && a[1] != 0) {
            k = 1;
            while (a[k] != 0) {
                if (a[k] == 102) {
                    match_full = 1;
                } else if (a[k] == 108) {
                    list_name = 1;
                } else if (a[k] == 118) {
                    invert = 1;
                } else {
                    eprint("pgrep: invalid option -- '");
                    chb[0] = a[k];
                    chb[1] = 0;
                    eprint(chb*adr);
                    eprint("'\n");
                    return(2);
                }
                k = k + 1;
            }
        } else if (pattern == null) {
            pattern = a;
        } else {
            eprint("pgrep: only one pattern can be provided\n");
            return(2);
        }
        i = i + 1;
    }
    if (pattern == null) {
        eprint("Usage: pgrep [-flv] <pattern>\n");
        return(2);
    }
    dfd = sys_open("/proc", 0, 0);
    if (syscall_error(dfd) == 1) {
        return(1);
    }
    while (1) {
        r = sys_getdents64(dfd, pgrep:dbuf*adr, 4096);
        if (r <= 0) {
            break;
        }
        pos = 0;
        while (pos < (u64)r) {
            ent = pgrep:dbuf*adr + pos;
            reclen = (u64)ent[16] + (u64)ent[17] * 256;
            ent_name = ent + 19;
            if (reclen == 0) {
                break;
            }
            if (all_digits(ent_name) == 1) {
                pid = dec_value(ent_name);
                if (pid != my_pid) {
                    build_proc_path(ent_name, "comm");
                    comm_len = trim_copy(comm, raw, read_all(pgrep:pbuf*adr, raw, 1048575));
                    build_proc_path(ent_name, "cmdline");
                    rawlen = read_all(pgrep:pbuf*adr, raw, 1048575);
                    t = 0;
                    while (t < rawlen) {
                        if (raw[t] == 0) {
                            raw[t] = 32;
                        }
                        t = t + 1;
                    }
                    cmdt_len = trim_copy(cmdt, raw, rawlen);
                    if (match_full == 1) {
                        want = cmdt_len;
                        is_match = contains_bytes(cmdt, cmdt_len, pattern);
                        should = is_match;
                        if (invert == 1) {
                            should = 1 - is_match;
                        }
                        if (should == 1 && want != 0) {
                            matched_any = 1;
                            utoa(pid, nb*adr);
                            out_str(nb*adr);
                            if (list_name == 1) {
                                out_char(32);
                                out_str(comm);
                            }
                            out_char(10);
                        }
                    } else {
                        want = comm_len;
                        is_match = contains_bytes(comm, comm_len, pattern);
                        should = is_match;
                        if (invert == 1) {
                            should = 1 - is_match;
                        }
                        if (should == 1 && want != 0) {
                            matched_any = 1;
                            utoa(pid, nb*adr);
                            out_str(nb*adr);
                            if (list_name == 1) {
                                out_char(32);
                                out_str(comm);
                            }
                            out_char(10);
                        }
                    }
                }
            }
            pos = pos + reclen;
        }
    }
    sys_close(dfd);
    out_flush();
    if (matched_any == 1) {
        return(0);
    }
    return(1);
}
