sc.true
// port - find the process bound to a TCP/UDP port (Wand port, mirrors
// the former Rust sfc port).

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <mem>

sect.port
    u8 pbuf[4096];
    u8 dbuf[4096];
    u8 fbuf[1048576];
    u8 fdbuf[4096];
EOS

fn store_u64(u8* base, u64 idx, u64 v) {
    u64* p*o = base + idx * 8;
    p = v;
}

fn load_u64(u8* base, u64 idx) -> u64 {
    u64* p*i = base + idx * 8;
    return(p);
}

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

fn is_space_byte(u8 c) -> u64 {
    if (c == 32 || c == 9 || c == 10 || c == 13 || c == 11 || c == 12) {
        return(1);
    }
    return(0);
}

// Returns length, or u64 max when the file cannot be opened.
fn read_all2(u8* path, u8* buf, u64 cap) -> u64 {
    u64 fd = sys_open(path, 0, 0);
    u64 n = 0;
    if (syscall_error(fd) == 1) {
        buf[0] = 0;
        return(18446744073709551615);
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

fn is_blank_byte(u8 c) -> u64 {
    if (c == 32 || c == 9 || c == 13) {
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

// Rust u16 parse: optional '+', decimal digits, must fit u16.
fn parse_port(u8* s, u64* out*o) -> u64 {
    u64 i = 0;
    u64 v = 0;
    u64 any = 0;
    if (s[i] == 43) {
        i = i + 1;
    }
    if (s[i] == 0) {
        return(0);
    }
    while (s[i] != 0) {
        if (s[i] < 48 || s[i] > 57) {
            return(0);
        }
        any = 1;
        v = v * 10 + (u64)(s[i] - 48);
        if (v > 65535) {
            return(0);
        }
        i = i + 1;
    }
    if (any == 0) {
        return(0);
    }
    out = v;
    return(1);
}

// Parse hex u16 from s[0..len); returns u64 max on error.
fn parse_hex16(u8* s, u64 len) -> u64 {
    u64 i = 0;
    u64 v = 0;
    u64 d = 0;
    if (i < len && s[i] == 43) {
        i = i + 1;
    }
    if (i >= len) {
        return(18446744073709551615);
    }
    while (i < len) {
        if (s[i] >= 48 && s[i] <= 57) {
            d = (u64)(s[i] - 48);
        } else if (s[i] >= 97 && s[i] <= 102) {
            d = (u64)(s[i] - 87);
        } else if (s[i] >= 65 && s[i] <= 70) {
            d = (u64)(s[i] - 55);
        } else {
            return(18446744073709551615);
        }
        v = v * 16 + d;
        if (v > 65535) {
            return(18446744073709551615);
        }
        i = i + 1;
    }
    return(v);
}

fn build_path2(u8* a, u8* b) {
    u64 o = 0;
    u64 i = 0;
    u8* pre = "/proc/";
    while (i < 6) {
        port:pbuf[o] = pre[i];
        o = o + 1;
        i = i + 1;
    }
    i = 0;
    while (a[i] != 0) {
        port:pbuf[o] = a[i];
        o = o + 1;
        i = i + 1;
    }
    if (b != null) {
        port:pbuf[o] = 47;
        o = o + 1;
        i = 0;
        while (b[i] != 0) {
            port:pbuf[o] = b[i];
            o = o + 1;
            i = i + 1;
        }
    }
    port:pbuf[o] = 0;
}

fn dup_range(u8* s, u64 off, u64 len) -> u8* {
    u8* copy = malloc(len + 1);
    u64 i = 0;
    if (copy == null) {
        return(null);
    }
    while (i < len) {
        copy[i] = s[off + i];
        i = i + 1;
    }
    copy[len] = 0;
    return(copy);
}

fn print_padded(u8* s, u64 width) {
    u64 n = strlen(s);
    out_str(s);
    while (n < width) {
        out_char(32);
        n = n + 1;
    }
}

fn print_padded_dec(u64 v, u64 width) {
    u8 nb[32];
    utoa(v, nb*adr);
    print_padded(nb*adr, width);
}

fn o_build_path3(u8* pidname, u8* fname) {
    u64 o = 0;
    u64 i = 0;
    u8* pre = "/proc/";
    while (i < 6) {
        port:pbuf[o] = pre[i];
        o = o + 1;
        i = i + 1;
    }
    i = 0;
    while (pidname[i] != 0) {
        port:pbuf[o] = pidname[i];
        o = o + 1;
        i = i + 1;
    }
    port:pbuf[o] = 47;
    o = o + 1;
    port:pbuf[o] = 102;
    o = o + 1;
    port:pbuf[o] = 100;
    o = o + 1;
    port:pbuf[o] = 47;
    o = o + 1;
    i = 0;
    while (fname[i] != 0) {
        port:pbuf[o] = fname[i];
        o = o + 1;
        i = i + 1;
    }
    port:pbuf[o] = 0;
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 target_port = 0;
    u64 parsed = 0;
    u8* arg0 = null;
    u8* inodes = null;
    u64 inodes_cap = 64;
    u64 inodes_len = 0;
    u8* results = null;
    u64 results_cap = 64;
    u64 results_len = 0;
    u8* files[4];
    u64 fi = 0;
    u64 flen = 0;
    u64 pos = 0;
    u64 tok_start = 0;
    u64 tok_idx = 0;
    u64 local_start = 0;
    u64 local_len = 0;
    u64 inode_start = 0;
    u64 inode_len = 0;
    u64 colon = 0;
    u64 pv = 0;
    u64 dfd = 0;
    i64 r = 0;
    u64 reclen = 0;
    u8* ent = null;
    u8* ent_name = null;
    u64 pid = 0;
    u64 ffd = 0;
    u64 fpos = 0;
    u64 freclen = 0;
    i64 fr = 0;
    u8* fent = null;
    u8* fname = null;
    u8 linkbuf[4096];
    u64 linklen = 0;
    u64 ii = 0;
    u8* inode_s = null;
    u64 need = 0;
    u8 sockpat[64];
    u64 so = 0;
    u8* commbuf = null;
    u64 commlen = 0;
    u8* comm_copy = null;
    u64 k = 0;
    u64 m = 0;
    if (argc < 2) {
        eprint("Usage: port <port_number>\n");
        return(1);
    }
    arg0 = get_arg(argv, 1);
    if (parse_port(arg0, parsed*adr) == 0) {
        eprint("port: invalid port number '");
        eprint(arg0);
        eprint("'\n");
        return(1);
    }
    target_port = parsed;
    mem_init(16777216);
    inodes = malloc(inodes_cap * 8);
    results = malloc(results_cap * 16);
    commbuf = malloc(65536);
    if (inodes == null || results == null || commbuf == null) {
        return(1);
    }
    files[0] = "/proc/net/tcp";
    files[1] = "/proc/net/tcp6";
    files[2] = "/proc/net/udp";
    files[3] = "/proc/net/udp6";
    fi = 0;
    while (fi < 4) {
        flen = read_all2(files[fi], port:fbuf*adr, 1048575);
        if (flen != 18446744073709551615) {
            pos = 0;
            // skip first line (header)
            while (pos < flen && port:fbuf[pos] != 10) {
                pos = pos + 1;
            }
            if (pos < flen) {
                pos = pos + 1;
            }
            while (pos < flen) {
                tok_idx = 0;
                local_start = 0;
                local_len = 0;
                inode_start = 0;
                inode_len = 0;
                while (pos < flen && port:fbuf[pos] != 10) {
                    while (pos < flen && is_blank_byte(port:fbuf[pos]) == 1) {
                        pos = pos + 1;
                    }
                    if (pos >= flen || port:fbuf[pos] == 10) {
                        break;
                    }
                    tok_start = pos;
                    while (pos < flen && is_blank_byte(port:fbuf[pos]) == 0 && port:fbuf[pos] != 10) {
                        pos = pos + 1;
                    }
                    if (tok_idx == 1) {
                        local_start = tok_start;
                        local_len = pos - tok_start;
                    }
                    if (tok_idx == 9) {
                        inode_start = tok_start;
                        inode_len = pos - tok_start;
                    }
                    tok_idx = tok_idx + 1;
                }
                if (pos < flen && port:fbuf[pos] == 10) {
                    pos = pos + 1;
                }
                if (local_len != 0 && inode_len != 0) {
                    colon = 18446744073709551615;
                    k = 0;
                    while (k < local_len) {
                        if (port:fbuf[local_start + k] == 58 && colon == 18446744073709551615) {
                            colon = k;
                        }
                        k = k + 1;
                    }
                    if (colon != 18446744073709551615) {
                        pv = parse_hex16(port:fbuf*adr + local_start + colon + 1, local_len - colon - 1);
                        if (pv == target_port) {
                            if (inodes_len >= inodes_cap) {
                                u8* ninodes = malloc(inodes_cap * 2 * 8);
                                if (ninodes == null) {
                                    break;
                                }
                                memcpy(ninodes, inodes, inodes_len * 8);
                                inodes = ninodes;
                                inodes_cap = inodes_cap * 2;
                            }
                            store_u64(inodes, inodes_len, (u64)dup_range(port:fbuf*adr, inode_start, inode_len));
                            inodes_len = inodes_len + 1;
                        }
                    }
                }
            }
        }
        fi = fi + 1;
    }
    if (inodes_len == 0) {
        out_str("No active socket found on port ");
        print_padded_dec(target_port, 0);
        out_str(".\n");
        out_flush();
        return(0);
    }
    dfd = sys_open("/proc", 0, 0);
    if (syscall_error(dfd) == 1) {
        out_str("Socket found on port ");
        print_padded_dec(target_port, 0);
        out_str(", but couldn't resolve PID (maybe permission denied).\n");
        out_flush();
        return(0);
    }
    while (1) {
        r = sys_getdents64(dfd, port:dbuf*adr, 4096);
        if (r <= 0) {
            break;
        }
        pos = 0;
        while (pos < (u64)r) {
            ent = port:dbuf*adr + pos;
            reclen = (u64)ent[16] + (u64)ent[17] * 256;
            ent_name = ent + 19;
            if (reclen == 0) {
                break;
            }
            if (all_digits(ent_name) == 1) {
                pid = dec_value(ent_name);
                build_path2(ent_name, "fd");
                ffd = sys_open(port:pbuf*adr, 0, 0);
                if (syscall_error(ffd) != 1) {
                    while (1) {
                        fr = sys_getdents64(ffd, port:fdbuf*adr, 4096);
                        if (fr <= 0) {
                            break;
                        }
                        fpos = 0;
                        while (fpos < (u64)fr) {
                            fent = port:fdbuf*adr + fpos;
                            freclen = (u64)fent[16] + (u64)fent[17] * 256;
                            fname = fent + 19;
                            if (freclen == 0) {
                                break;
                            }
                            o_build_path3(ent_name, fname);
                            linklen = sys_readlink(port:pbuf*adr, linkbuf*adr, 4095);
                            if (syscall_error(linklen) == 0) {
                                linkbuf[linklen] = 0;
                                ii = 0;
                                while (ii < inodes_len) {
                                    inode_s = (u8*)load_u64(inodes, ii);
                                    need = strlen(inode_s) + 9;
                                    if (need == linklen) {
                                        so = 0;
                                        sockpat[so] = 115;
                                        so = so + 1;
                                        sockpat[so] = 111;
                                        so = so + 1;
                                        sockpat[so] = 99;
                                        so = so + 1;
                                        sockpat[so] = 107;
                                        so = so + 1;
                                        sockpat[so] = 101;
                                        so = so + 1;
                                        sockpat[so] = 116;
                                        so = so + 1;
                                        sockpat[so] = 58;
                                        so = so + 1;
                                        sockpat[so] = 91;
                                        so = so + 1;
                                        k = 0;
                                        while (inode_s[k] != 0) {
                                            sockpat[so] = inode_s[k];
                                            so = so + 1;
                                            k = k + 1;
                                        }
                                        sockpat[so] = 93;
                                        so = so + 1;
                                        sockpat[so] = 0;
                                        if (strcmp(linkbuf*adr, sockpat*adr) == 0) {
                                            build_path2(ent_name, "comm");
                                            commlen = read_all2(port:pbuf*adr, commbuf, 65535);
                                            if (commlen == 18446744073709551615) {
                                                comm_copy = dup_range((u8*)"unknown", 0, 7);
                                            } else {
                                                commlen = trim_copy(commbuf, commbuf, commlen);
                                                comm_copy = dup_range(commbuf, 0, commlen);
                                            }
                                            if (results_len >= results_cap) {
                                                u8* nresults = malloc(results_cap * 2 * 16);
                                                if (nresults != null) {
                                                    memcpy(nresults, results, results_len * 16);
                                                    results = nresults;
                                                    results_cap = results_cap * 2;
                                                }
                                            }
                                            store_u64(results, results_len * 2, pid);
                                            store_u64(results, results_len * 2 + 1, (u64)comm_copy);
                                            results_len = results_len + 1;
                                        }
                                    }
                                    ii = ii + 1;
                                }
                            }
                            fpos = fpos + freclen;
                        }
                    }
                    sys_close(ffd);
                }
            }
            pos = pos + reclen;
        }
    }
    sys_close(dfd);
    if (results_len == 0) {
        out_str("Socket found on port ");
        print_padded_dec(target_port, 0);
        out_str(", but couldn't resolve PID (maybe permission denied).\n");
        out_flush();
        return(0);
    }
    out_str("[1;38;2;166;227;161m");
    print_padded("PID", 10);
    out_char(32);
    print_padded("COMMAND", 10);
    out_str("[0m\n");
    m = 0;
    while (m < results_len) {
        print_padded_dec(load_u64(results, m * 2), 10);
        out_char(32);
        print_padded((u8*)load_u64(results, m * 2 + 1), 10);
        out_char(10);
        m = m + 1;
    }
    out_flush();
    return(0);
}

