sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <fileio>
#import <mem>
#import <path>
#import "regex"

fn tolower(u8 c) -> u8 {
    if (c >= 65 && c <= 90) { return(c + 32); }
    return(c);
}

sect.grepct
    u8 lowtab[256];
    u64 low_ready = 0;
    u64 mode_fixed = 1;
    u64 mode_ere = 0;
    u64 re_handle = 0;
    u64 icase_g = 0;
    u64 matches_g = 0;
    u64 lineno_g = 0;
    u64 bin_pending = 0;
    u64 err_g = 0;
EOS

fn grep_low_init() {
    u64 i = 0;
    if (grepct:low_ready == 1) { return; }
    grepct:low_ready = 1;
    while (i < 256) {
        grepct:lowtab[i] = (u8)i;
        i = i + 1;
    }
    i = 65;
    while (i < 91) {
        grepct:lowtab[i] = (u8)(i + 32);
        i = i + 1;
    }
}

fn memmem_simple(u8* hay, u64 hlen, u8* needle, u64 nlen, u64 icase) -> i64 {
    u8* nlow = null;
    u64 i = 0;
    u64 last = 0;
    u8 first = 0;
    if (nlen == 0) { return(0); }
    if (nlen > hlen) { return(-1); }
    grep_low_init();
    if (icase == 1) {
        u8* nb = malloc(nlen + 1);
        u64 j = 0;
        while (j < nlen) {
            nb[j] = grepct:lowtab[needle[j]];
            j = j + 1;
        }
        nb[nlen] = 0;
        nlow = nb;
        needle = nb;
    }
    first = needle[0];
    last = hlen - nlen;
    while (i <= last) {
        if (icase == 1) {
            if (grepct:lowtab[hay[i]] != first) {
                i = i + 1;
                continue;
            }
        } else if (hay[i] != first) {
            i = i + 1;
            continue;
        }
        if (1) {
            u64 j = 1;
            u64 ok = 1;
            while (j < nlen) {
                u8 hc = hay[i + j];
                if (icase == 1) { hc = grepct:lowtab[hc]; }
                if (hc != needle[j]) { ok = 0; break; }
                j = j + 1;
            }
            if (ok == 1) { return((i64)i); }
        }
        i = i + 1;
    }
    return(-1);
}

fn grep_re_match(u8* line, u64 len) -> i64 {
    u8* buf = line;
    if (grepct:icase_g == 1) {
        u64 i = 0;
        buf = malloc(len + 1);
        if (buf == null) { return(-1); }
        grep_low_init();
        while (i < len) {
            buf[i] = grepct:lowtab[line[i]];
            i = i + 1;
        }
        buf[len] = 0;
    }
    if (re_is_match(grepct:re_handle, buf, len) == 1) {
        if (grepct:icase_g == 1) { mfree(buf); }
        return(0);
    }
    if (grepct:icase_g == 1) { mfree(buf); }
    return(-1);
}

fn load_u64_at(u8* base, u64 idx) -> u64 {
    u64* p*i = base + idx * 8;
    return(p);
}

fn swar_find_first(u8* bp, u64 from, u64 to, u64 fbyte, u64 bc) -> i64 {
    u64 pos = from;
    u64 wv = 0;
    u64 mx = 0;
    u64 mt = 0;
    u64 mask = 0;
    u64 t = 0;
    u64 bit = 0;
    while (pos + 8 <= to) {
        wv = load_u64_at(bp + pos, 0);
        mx = wv ^ bc;
        mt = (mx & 0x7f7f7f7f7f7f7f7f) + 0x7f7f7f7f7f7f7f7f;
        mask = ~(mt | mx) & 0x8080808080808080;
        if (mask != 0) {
            t = mask;
            bit = 0;
            while ((t & 1) == 0) {
                t = t >> 1;
                bit = bit + 1;
            }
            return((i64)(pos + bit / 8));
        }
        pos = pos + 8;
    }
    while (pos < to) {
        if ((u64)bp[pos] == fbyte) { return((i64)pos); }
        pos = pos + 1;
    }
    return(-1);
}

fn swar_has_zero(u8* bp, u64 from, u64 to) -> u64 {
    u64 pos = from;
    u64 wv = 0;
    u64 mt = 0;
    u64 mask = 0;
    while (pos + 8 <= to) {
        wv = load_u64_at(bp + pos, 0);
        mt = (wv & 0x7f7f7f7f7f7f7f7f) + 0x7f7f7f7f7f7f7f7f;
        mask = ~(mt | wv) & 0x8080808080808080;
        if (mask != 0) { return(1); }
        pos = pos + 8;
    }
    while (pos < to) {
        if (bp[pos] == 0) { return(1); }
        pos = pos + 1;
    }
    return(0);
}

fn memmem_fast(u8* bp, u64 ls, u64 le, u8* pat, u64 plen) -> i64 {
    u64 last = 0;
    u64 from = ls;
    u64 bc = 0;
    i64 hit = -1;
    u64 p = 0;
    u64 k = 0;
    u64 ok = 1;
    if (plen == 0) { return((i64)ls); }
    if (le < ls) { return(-1); }
    if (plen > le - ls) { return(-1); }
    last = le - plen;
    bc = 0x0101010101010101 * (u64)pat[0];
    while (from <= last) {
        hit = swar_find_first(bp, from, last + 1, (u64)pat[0], bc);
        if (hit < 0) { return(-1); }
        p = (u64)hit;
        ok = 1;
        k = 1;
        while (k < plen) {
            if (bp[p + k] != pat[k]) { ok = 0; break; }
            k = k + 1;
        }
        if (ok == 1) { return(hit); }
        from = p + 1;
    }
    return(-1);
}

fn grep_process_line(u8* bp, u64 ls, u64 le, u8* label, u8* pat, u64 plen, u64 icase, u64 invert, u64 show_num, u64 show_name, u64 only_name, u64 quiet, u64 count_only, u64 suppress) -> u64 {
    i64 pos = 0;
    u64 hit = 0;
    grepct:lineno_g = grepct:lineno_g + 1;
    if (grepct:mode_fixed == 1) {
        if (icase == 1) {
            pos = memmem_simple(bp + ls, le - ls, pat, plen, 1);
        } else {
            pos = memmem_fast(bp, ls, le, pat, plen);
        }
    } else {
        pos = grep_re_match(bp + ls, le - ls);
    }
    if (pos >= 0) { hit = 1; }
    if (invert == 1) { if (hit == 0) { hit = 1; } else { hit = 0; } }
    if (hit == 1) {
        grepct:matches_g = grepct:matches_g + 1;
        if (quiet == 1) { return(1); }
        if (only_name == 1) { out_str(label); out_char(10); return(1); }
        if (count_only == 0) {
            if (suppress == 1) {
                grepct:bin_pending = 1;
            } else {
                if (show_name == 1) { out_str(label); out_char(58); }
                if (show_num == 1) { out_num(grepct:lineno_g); out_char(58); }
                out_write(bp + ls, le - ls);
                out_char(10);
            }
        }
    }
    return(0);
}

fn grep_fd(u64 fd, u8* label, u8* pat, u64 plen, u64 icase, u64 invert, u64 show_num, u64 show_name, u64 only_name, u64 quiet, u64 count_only, u64 binary_text) -> u64 {
    u64 capb = 65536;
    u64* buf = malloc(capb);
    u8* bp = (u8*)buf;
    u64 total = 0;
    u64 lstart = 0;
    u64 eof = 0;
    u64 wi = 0;
    u64 ti = 0;
    u64 wv = 0;
    u64 mx = 0;
    u64 mt = 0;
    u64 mask = 0;
    u64 t = 0;
    u64 bit = 0;
    u64 nlpos = 0;
    u64 suppress = 0;
    u64 stop = 0;
    i64 mpos = 0;
    u64 mhit = 0;
    u64 from2 = 0;
    u64 last2 = 0;
    u64 bcv = 0;
    u64 pp2 = 0;
    u64 kk = 0;
    u64 ok2 = 0;
    i64 fh = -1;
    i64 nr = 0;
    u64* nbuf = null;
    grepct:matches_g = 0;
    grepct:lineno_g = 0;
    grepct:bin_pending = 0;
    if (buf == null) { return(0); }
    while (eof == 0) {
        while (total < capb && eof == 0) {
            nr = sys_read(fd, bp + total, capb - total);
            if (nr < 0) {
                u64 err = 0 - nr;
                if (err == EINTR) { continue; }
                eof = 1;
            } else if (nr == 0) {
                eof = 1;
            } else {
                total = total + (u64)nr;
            }
        }
        suppress = 0;
        if (binary_text == 0 && count_only == 0 && only_name == 0 && quiet == 0) {
            if (swar_has_zero(bp, 0, total) == 1) { suppress = 1; }
        }
        wi = lstart / 8;
        while (wi * 8 + 8 <= total) {
            wv = buf[wi];
            mx = wv ^ 0x0a0a0a0a0a0a0a0a;
            mt = (mx & 0x7f7f7f7f7f7f7f7f) + 0x7f7f7f7f7f7f7f7f;
            mask = ~(mt | mx) & 0x8080808080808080;
            while (mask != 0) {
                t = mask;
                bit = 0;
                while ((t & 1) == 0) {
                    t = t >> 1;
                    bit = bit + 1;
                }
                nlpos = wi * 8 + bit / 8;
                mask = mask & (mask - 1);
                if (nlpos < lstart) { continue; }
                if (grepct:mode_fixed == 1 && icase == 0 && quiet == 0 && only_name == 0) {
                    grepct:lineno_g = grepct:lineno_g + 1;
                    mhit = 0;
                    if (plen == 0) {
                        mhit = 1;
                    } else if (plen <= nlpos - lstart) {
                        bcv = 0x0101010101010101 * (u64)pat[0];
                        from2 = lstart;
                        last2 = nlpos - plen;
                        while (from2 <= last2) {
                            fh = swar_find_first(bp, from2, last2 + 1, (u64)pat[0], bcv);
                            if (fh < 0) { break; }
                            pp2 = (u64)fh;
                            ok2 = 1;
                            kk = 1;
                            while (kk < plen) {
                                if (bp[pp2 + kk] != pat[kk]) { ok2 = 0; break; }
                                kk = kk + 1;
                            }
                            if (ok2 == 1) { mhit = 1; break; }
                            from2 = pp2 + 1;
                        }
                    }
                    if (invert == 1) { if (mhit == 0) { mhit = 1; } else { mhit = 0; } }
                    if (mhit == 1) {
                        grepct:matches_g = grepct:matches_g + 1;
                        if (count_only == 0) {
                            if (suppress == 1) {
                                grepct:bin_pending = 1;
                            } else {
                                if (show_name == 1) { out_str(label); out_char(58); }
                                if (show_num == 1) { out_num(grepct:lineno_g); out_char(58); }
                                out_write(bp + lstart, nlpos - lstart);
                                out_char(10);
                            }
                        }
                    }
                    lstart = nlpos + 1;
                } else {
                    stop = grep_process_line(bp, lstart, nlpos, label, pat, plen, icase, invert, show_num, show_name, only_name, quiet, count_only, suppress);
                    lstart = nlpos + 1;
                    if (stop == 1) { return(1); }
                }
            }
            wi = wi + 1;
        }
        ti = wi * 8;
        while (ti < total) {
            if (bp[ti] == 10 && ti >= lstart) {
                stop = grep_process_line(bp, lstart, ti, label, pat, plen, icase, invert, show_num, show_name, only_name, quiet, count_only, suppress);
                lstart = ti + 1;
                if (stop == 1) { return(1); }
            }
            ti = ti + 1;
        }
        if (eof == 1) { break; }
        if (lstart > 0) {
            memcpy(bp, bp + lstart, total - lstart);
            total = total - lstart;
            lstart = 0;
        }
        if (total >= capb) {
            u64 ncapb = capb * 2;
            nbuf = malloc(ncapb);
            if (nbuf == null) { break; }
            memcpy((u8*)nbuf, bp, total);
            buf = nbuf;
            bp = (u8*)buf;
            capb = ncapb;
        }
    }
    if (lstart < total) {
        grep_process_line(bp, lstart, total, label, pat, plen, icase, invert, show_num, show_name, only_name, quiet, count_only, suppress);
    }
    if (grepct:bin_pending == 1) {
        eprint("grep: ");
        eprint(label);
        eprint(": binary file matches\n");
    }
    if (count_only == 1) {
        if (show_name == 1) { out_str(label); out_char(58); }
        out_num(grepct:matches_g);
        out_char(10);
    }
    if (grepct:matches_g > 0) { return(1); }
    return(0);
}

fn grep_path(u8* path, u8* pat, u64 plen, u64 icase, u64 invert, u64 show_num, u64 show_name, u64 only_name, u64 quiet, u64 count_only, u64 recursive, u64 binary_text) -> u64 {
    Stat st;
    if (strcmp(path, "-") == 0) {
        return(grep_fd(0, (u8*)"(standard input)", pat, plen, icase, invert, show_num, show_name, only_name, quiet, count_only, binary_text));
    }
    u64 lr = sys_lstat(path, st*adr);
    if (syscall_error(lr) == 1) {
        grepct:err_g = 1;
        eprint("grep: "); eprint(path); eprint(": "); eprint(strerror(0 - lr)); eprint("\n");
        return(0);
    }
    u64 fmt = st.mode & S_IFMT;
    if (fmt == S_IFDIR) {
        if (recursive == 0) {
            grepct:err_g = 1;
            eprint("grep: "); eprint(path); eprint(": Is a directory\n");
            return(0);
        }
        u64 fd = sys_open(path, O_RDONLY | O_DIRECTORY, 0);
        if (syscall_error(fd) == 1) {
            grepct:err_g = 1;
            eprint("grep: "); eprint(path); eprint(": "); eprint(strerror(0 - fd)); eprint("\n");
            return(0);
        }
        u8 buf[4096];
        u64 found = 0;
        while (1) {
            i64 nread = sys_getdents64(fd, buf*adr, 4096);
            if (nread <= 0) { break; }
            u64 bpos = 0;
            while (bpos < (u64)nread) {
                u8* entry = buf*adr + bpos;
                u16* p_reclen*i = entry + 16;
                u16 reclen = p_reclen;
                u8* name = entry + 19;
                if (strcmp(name, ".") != 0 && strcmp(name, "..") != 0) {
                    u64 plen2 = strlen(path);
                    u64 nlen = strlen(name);
                    u8* child = malloc(plen2 + 1 + nlen + 1);
                    memcpy(child, path, plen2);
                    if (plen2 > 0 && path[plen2 - 1] != 47) { child[plen2] = 47; memcpy(child + plen2 + 1, name, nlen + 1); }
                    else { memcpy(child + plen2, name, nlen + 1); }
                    if (grep_path(child, pat, plen, icase, invert, show_num, 1, only_name, quiet, count_only, recursive, binary_text) == 1) { found = 1; if (quiet == 1) { sys_close(fd); return(1); } }
                }
                bpos = bpos + (u64)reclen;
            }
        }
        sys_close(fd);
        return(found);
    }
    u64 fd = sys_open(path, O_RDONLY, 0);
    if (syscall_error(fd) == 1) {
        grepct:err_g = 1;
        eprint("grep: "); eprint(path); eprint(": "); eprint(strerror(0 - fd)); eprint("\n");
        return(0);
    }
    u64 r = grep_fd(fd, path, pat, plen, icase, invert, show_num, show_name, only_name, quiet, count_only, binary_text);
    sys_close(fd);
    return(r);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    mem_init(1073741824);
    u64 icase = 0; u64 invert = 0; u64 show_num = 0; u64 only_name = 0; u64 quiet = 0; u64 count_only = 0; u64 recursive = 0; u64 fixed = 0; u64 ere = 0; u64 binary_text = 0;
    u64 i = 1;
    u8* pat = null;
    u64 first = argc;
    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "--text") == 0 && pat == null) { binary_text = 1; i = i + 1; continue; }
        if (strcmp(a, "--") == 0) { i = i + 1; if (pat == null && i < argc) { pat = get_arg(argv, i); i = i + 1; } first = i; break; }
        if (strcmp(a, "-e") == 0 && i + 1 < argc) { pat = get_arg(argv, i + 1); i = i + 2; continue; }
        if (a[0] == 45 && a[1] != 0 && a[1] != 45) {
            u64 j = 1;
            while (a[j] != 0) {
                u8 c = a[j];
                if (c == 105) { icase = 1; }
                else if (c == 118) { invert = 1; }
                else if (c == 110) { show_num = 1; }
                else if (c == 108) { only_name = 1; }
                else if (c == 113) { quiet = 1; }
                else if (c == 99) { count_only = 1; }
                else if (c == 114 || c == 82) { recursive = 1; }
                else if (c == 70) { fixed = 1; }
                else if (c == 69) { fixed = 0; ere = 1; }
                else if (c == 71) { fixed = 0; ere = 0; }
                else if (c == 97) { binary_text = 1; }
                else if (c == 72) { }
                else if (c == 104) { }
                j = j + 1;
            }
            i = i + 1; continue;
        }
        if (pat == null) { pat = a; i = i + 1; continue; }
        first = i; break;
    }
    if (pat == null) { eprint("grep: missing pattern\n"); return(2); }
    u64 plen = strlen(pat);
    if (fixed == 0) {
        u64 lit = 1;
        u64 ci = 0;
        while (ci < plen) {
            u8 c = pat[ci];
            if (c == 46 || c == 91 || c == 92 || c == 42 || c == 94 || c == 36) { lit = 0; break; }
            if (ere == 1 && (c == 40 || c == 41 || c == 124 || c == 123 || c == 125 || c == 63 || c == 43)) { lit = 0; break; }
            ci = ci + 1;
        }
        if (lit == 1) { fixed = 1; }
    }
    grepct:mode_fixed = fixed;
    grepct:mode_ere = ere;
    grepct:icase_g = icase;
    if (fixed == 0) {
        u8 errb[256];
        u8* cpat = pat;
        u64 cplen = plen;
        if (icase == 1) {
            u64 ci = 0;
            u8* nb = malloc(plen + 1);
            grep_low_init();
            while (ci < plen) {
                nb[ci] = grepct:lowtab[pat[ci]];
                ci = ci + 1;
            }
            nb[plen] = 0;
            cpat = nb;
            cplen = plen;
        }
        grepct:re_handle = re_new(cpat, cplen, ere, errb*adr, 256);
        if (grepct:re_handle == 0) {
            eprint("grep: ");
            eprint(errb*adr);
            eprint("\n");
            out_flush();
            return(2);
        }
    }
    u64 nfiles = 0;
    if (first < argc) { nfiles = argc - first; }
    u64 show_name = 0;
    if (nfiles > 1 || recursive == 1) { show_name = 1; }

    u64 found = 0;
    if (first >= argc) {
        if (grep_fd(0, "(standard input)", pat, plen, icase, invert, show_num, 0, only_name, quiet, count_only, binary_text) == 1) { found = 1; }
    } else {
        while (first < argc) {
            u8* path = get_arg(argv, first);
            if (grep_path(path, pat, plen, icase, invert, show_num, show_name, only_name, quiet, count_only, recursive, binary_text) == 1) { found = 1; if (quiet == 1) { out_flush(); return(0); } }
            first = first + 1;
        }
    }
    out_flush();
    if (grepct:err_g == 1) { return(2); }
    if (found == 1) { return(0); }
    return(1);
}
