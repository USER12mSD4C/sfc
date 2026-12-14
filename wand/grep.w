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

fn grep_fd(u64 fd, u8* label, u8* pat, u64 plen, u64 icase, u64 invert, u64 show_num, u64 show_name, u64 only_name, u64 quiet, u64 count_only) -> u64 {
    FileReader r; file_reader_init(r*adr, fd);
    u8 line[65536];
    u64 lineno = 0;
    u64 matches = 0;
    while (1) {
        i64 got = file_reader_next_line(r*adr, line*adr, 65536);
        if (got < 0) { break; }
        lineno = lineno + 1;
        u64 len = (u64)got;
        i64 pos = 0;
        if (grepct:mode_fixed == 1) {
            pos = memmem_simple(line*adr, len, pat, plen, icase);
        } else {
            pos = grep_re_match(line*adr, len);
        }
        u64 hit = 0;
        if (pos >= 0) { hit = 1; }
        if (invert == 1) { if (hit == 0) { hit = 1; } else { hit = 0; } }
        if (hit == 1) {
            matches = matches + 1;
            if (quiet == 1) { return(1); }
            if (only_name == 1) { out_str(label); out_char(10); return(1); }
            if (count_only == 0) {
                if (show_name == 1) { out_str(label); out_char(58); }
                if (show_num == 1) { out_num(lineno); out_char(58); }
                out_write(line*adr, len); out_char(10);
            }
        }
    }
    if (count_only == 1) {
        if (show_name == 1) { out_str(label); out_char(58); }
        out_num(matches); out_char(10);
    }
    if (matches > 0) { return(1); }
    return(0);
}

fn grep_path(u8* path, u8* pat, u64 plen, u64 icase, u64 invert, u64 show_num, u64 show_name, u64 only_name, u64 quiet, u64 count_only, u64 recursive) -> u64 {
    Stat st;
    if (path_lstat(path, st*adr) != 0) { eprint("grep: "); eprint(path); eprint(": cannot stat\n"); return(0); }
    u64 fmt = st.mode & S_IFMT;
    if (fmt == S_IFDIR) {
        if (recursive == 0) { eprint("grep: "); eprint(path); eprint(": Is a directory\n"); return(0); }
        u64 fd = sys_open(path, O_RDONLY | O_DIRECTORY, 0);
        if (syscall_error(fd) == 1) { return(0); }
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
                    if (grep_path(child, pat, plen, icase, invert, show_num, 1, only_name, quiet, count_only, recursive) == 1) { found = 1; if (quiet == 1) { sys_close(fd); return(1); } }
                }
                bpos = bpos + (u64)reclen;
            }
        }
        sys_close(fd);
        return(found);
    }
    u64 fd = sys_open(path, O_RDONLY, 0);
    if (syscall_error(fd) == 1) { eprint("grep: "); eprint(path); eprint(": cannot open\n"); return(0); }
    u64 r = grep_fd(fd, path, pat, plen, icase, invert, show_num, show_name, only_name, quiet, count_only);
    sys_close(fd);
    return(r);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    mem_init(1073741824);
    u64 icase = 0; u64 invert = 0; u64 show_num = 0; u64 only_name = 0; u64 quiet = 0; u64 count_only = 0; u64 recursive = 0; u64 fixed = 0; u64 ere = 0;
    u64 i = 1;
    u8* pat = null;
    u64 first = argc;
    while (i < argc) {
        u8* a = get_arg(argv, i);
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
        if (grep_fd(0, "(standard input)", pat, plen, icase, invert, show_num, 0, 0, quiet, count_only) == 1) { found = 1; }
    } else {
        while (first < argc) {
            u8* path = get_arg(argv, first);
            if (grep_path(path, pat, plen, icase, invert, show_num, show_name, only_name, quiet, count_only, recursive) == 1) { found = 1; if (quiet == 1) { out_flush(); return(0); } }
            first = first + 1;
        }
    }
    out_flush();
    if (found == 1) { return(0); }
    return(1);
}
