sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <path>
#import <mem>
#import <time>

sect.lsstate
    u8 tzraw[131072];
    u64 tz_loaded = 0;
    u64 tz_fixed = 0;
    u64 tz_gmtoff = 0;
    u64 tz_ntrans = 0;
    u64 tz_ntypes = 0;
    u64 tz_trans[512];
    u64 tz_tidx[512];
    u64 tz_gmtoffx[64];
    u64 tz_isdst[64];
    u64 envp_g = 0;
EOS


sect.lscol
    u8 lsbuf[65536];
    u64 ent_key[256];
    u64 ent_val[256];
    u64 ent_count = 0;
    u64 ls_broken = 0;
    u64 lc_set = 0;
    u64 rc_set = 0;
    u64 ec_set = 0;
    u64 color_started = 0;
    u64 color_enabled = 0;
    u8 lc_buf[64];
    u8 rc_buf[64];
    u8 ec_buf[64];
    u8 rs_buf[64];
EOS

struct LsEntry {
    u8 name[256];
    u8 link[256];
    u32 mode;
    u32 uid;
    u32 gid;
    u64 size;
    u64 mtime;
    u64 nlink;
    u64 blocks;
    u8 is_dir;
    u8 is_lnk;
    u8 is_exec;
    u8 is_sock;
    u8 is_fifo;
    u8 is_chr;
    u8 is_blk;
    u32 mnsec;
    u32 tmode;
    u32 tnlink;
    u8 t_valid;
    u8 is_orphan;
    u8 has_cap;
}

fn entry_at(u8* base, u64 idx) -> u64 {
    return(base + idx * 592);
}

fn next_cp(u8* s, u64* at) -> u64 {
    u64 i = at[0];
    u8 c = s[i];
    u64 cp = 0;
    u64 cont = 0;
    if (c < 128) {
        at[0] = i + 1;
        return((u64)c);
    }
    if (c >= 194 && c <= 223) { cont = 1; cp = (u64)(c & 31); }
    else if (c >= 224 && c <= 239) { cont = 2; cp = (u64)(c & 15); }
    else if (c >= 240 && c <= 244) { cont = 3; cp = (u64)(c & 7); }
    else {
        at[0] = i + 1;
        return((u64)c);
    }
    i = i + 1;
    while (cont > 0) {
        if ((s[i] & 192) != 128) {
            return((u64)s[at[0]]);
        }
        cp = (cp << 6) | (u64)(s[i] & 63);
        i = i + 1;
        cont = cont - 1;
    }
    at[0] = i;
    return(cp);
}

fn fold_cp(u64 cp) -> u64 {
    if (cp >= 65 && cp <= 90) {
        return(cp + 32);
    }
    if (cp >= 192 && cp <= 197) { return(97); }
    if (cp == 198) { return(97); }
    if (cp == 199) { return(99); }
    if (cp >= 200 && cp <= 203) { return(101); }
    if (cp >= 204 && cp <= 207) { return(105); }
    if (cp == 209) { return(110); }
    if (cp >= 210 && cp <= 214) { return(111); }
    if (cp == 216) { return(111); }
    if (cp >= 217 && cp <= 220) { return(117); }
    if (cp == 221) { return(121); }
    if (cp == 223) { return(115); }
    if (cp >= 224 && cp <= 229) { return(97); }
    if (cp == 230) { return(97); }
    if (cp == 231) { return(99); }
    if (cp >= 232 && cp <= 235) { return(101); }
    if (cp >= 236 && cp <= 239) { return(105); }
    if (cp == 241) { return(110); }
    if (cp >= 242 && cp <= 246) { return(111); }
    if (cp == 248) { return(111); }
    if (cp >= 249 && cp <= 252) { return(117); }
    if (cp == 253 || cp == 255) { return(121); }
    return(cp);
}

fn cp_significant(u64 cp) -> u64 {
    if (cp == 0) {
        return(1);
    }
    if (cp >= 128) {
        return(1);
    }
    if ((cp >= 48 && cp <= 57) || (cp >= 65 && cp <= 90) || (cp >= 97 && cp <= 122)) {
        return(1);
    }
    return(0);
}

fn name_cmp(u8* a, u8* b) -> i64 {
    u64 ia = 0;
    u64 ib = 0;
    u64 ca = 0;
    u64 cb = 0;
    u8 ba = 0;
    u8 bb = 0;
    // primary: significant codepoints only, folded (locale-style)
    while (1) {
        ca = next_cp(a, ia*adr);
        while (ca != 0 && cp_significant(ca) == 0) {
            ca = next_cp(a, ia*adr);
        }
        cb = next_cp(b, ib*adr);
        while (cb != 0 && cp_significant(cb) == 0) {
            cb = next_cp(b, ib*adr);
        }
        ca = fold_cp(ca);
        cb = fold_cp(cb);
        if (ca != cb) {
            if (ca < cb) { return(-1); }
            return(1);
        }
        if (ca == 0) {
            break;
        }
    }
    // secondary: bytewise, lowercase before uppercase on case ties
    ia = 0;
    ib = 0;
    while (1) {
        ba = a[ia];
        bb = b[ib];
        if (ba != bb) {
            u8 fa = ba;
            u8 fb = bb;
            if (fa >= 65 && fa <= 90) { fa = fa + 32; }
            if (fb >= 65 && fb <= 90) { fb = fb + 32; }
            if (fa == fb) {
                if (ba >= 97 && ba <= 122) { return(-1); }
                return(1);
            }
            if (ba < bb) { return(-1); }
            return(1);
        }
        if (ba == 0) {
            return(0);
        }
        ia = ia + 1;
        ib = ib + 1;
    }
}

fn should_show(u8* name, u64 show_all, u64 almost_all) -> u64 {
    if (show_all == 1) { return(1); }
    if (name[0] != 46) { return(1); }
    if (almost_all == 1) {
        if (name[1] == 0) { return(0); }
        if (name[1] == 46 && name[2] == 0) { return(0); }
        return(1);
    }
    return(0);
}

fn fill_entry(LsEntry* e, u8* dir, u8* name, u8 dtype, u64 deref) {
    memset(e, 0, 592);
    u64 nl = strlen(name);
    if (nl > 255) { nl = 255; }
    memcpy(e->name*adr, name, nl);
    e->name[nl] = 0;

    u8 full[4096];
    if (dir == null) {
        u64 fl = strlen(name);
        if (fl > 4095) { fl = 4095; }
        memcpy(full*adr, name, fl);
        full[fl] = 0;
    } else {
        path_join(full*adr, dir, name);
    }

    Stat st;
    Stat tst;
    u32 tfmt = 0;
    u64 sr = sys_lstat(full*adr, st*adr);
    if (sr == 0) {
        e->mode = st.mode;
        e->size = st.size;
        e->mtime = st.mtime_sec;
        e->mnsec = (u32)st.mtime_nsec;
        e->nlink = st.nlink;
        e->uid = st.uid;
        e->gid = st.gid;
        e->blocks = st.blocks;
        u32 fmt = st.mode & S_IFMT;
        if (fmt == S_IFDIR) { e->is_dir = 1; }
        if (fmt == S_IFLNK) { e->is_lnk = 1; }
        if (fmt == S_IFSOCK) { e->is_sock = 1; }
        if (fmt == S_IFIFO) { e->is_fifo = 1; }
        if (fmt == S_IFCHR) { e->is_chr = 1; }
        if (fmt == S_IFBLK) { e->is_blk = 1; }
        if ((st.mode & 73) != 0) { e->is_exec = 1; }
        if (e->is_lnk == 1) {
            u8 lb[256];
            i64 lr = sys_readlink(full*adr, lb*adr, 255);
            if (syscall_error(lr) == 0) {
                lb[lr] = 0;
                memcpy(e->link*adr, lb*adr, (u64)lr + 1);
            }
            u64 tr = sys_stat(full*adr, tst*adr);
                if (syscall_error(tr) == 0) {
                    e->t_valid = 1;
                    e->tmode = tst.mode;
                    e->tnlink = tst.nlink;
                    if (deref == 1) {
                        e->mode = tst.mode;
                        e->size = tst.size;
                        e->mtime = tst.mtime_sec;
                        e->mnsec = (u32)tst.mtime_nsec;
                        e->nlink = tst.nlink;
                        e->uid = tst.uid;
                        e->gid = tst.gid;
                        e->blocks = tst.blocks;
                        e->is_lnk = 0;
                        e->link[0] = 0;
                        e->is_dir = 0;
                        e->is_sock = 0;
                        e->is_fifo = 0;
                        e->is_chr = 0;
                        e->is_blk = 0;
                        tfmt = tst.mode & S_IFMT;
                            if (tfmt == S_IFDIR) { e->is_dir = 1; }
                            if (tfmt == S_IFSOCK) { e->is_sock = 1; }
                            if (tfmt == S_IFIFO) { e->is_fifo = 1; }
                            if (tfmt == S_IFCHR) { e->is_chr = 1; }
                        if (tfmt == S_IFBLK) { e->is_blk = 1; }
                        e->is_exec = 0;
                        if ((tst.mode & 73) != 0) { e->is_exec = 1; }
                    }
            } else {
                e->is_orphan = 1;
            }
        }
        if (e->is_lnk == 0 && (e->mode & S_IFMT) == S_IFREG) {
            u8 cab[64];
            if (color_lookup_ls_only("ca", cab*adr) == 1) {
                if (has_capability(full*adr) == 1) {
                    e->has_cap = 1;
                }
            }
        }
    } else {
        e->mode = S_IFREG;
        if (dtype == 4) { e->is_dir = 1; e->mode = S_IFDIR; }
        else if (dtype == 10) { e->is_lnk = 1; e->mode = S_IFLNK; }
        else if (dtype == 12) { e->is_sock = 1; e->mode = S_IFSOCK; }
        else if (dtype == 1) { e->is_fifo = 1; e->mode = S_IFIFO; }
        else if (dtype == 2) { e->is_chr = 1; e->mode = S_IFCHR; }
        else if (dtype == 6) { e->is_blk = 1; e->mode = S_IFBLK; }
    }
}

fn sort_entries(u8* base, u64 n, u64 sort_time, u64 sort_size, u64 rev) {
    u64 i = 1;
    while (i < n) {
        u8 tmp[592];
        memcpy(tmp*adr, base + i * 592, 592);
        u64 te_addr = tmp*adr;
        LsEntry* te = te_addr;
        u64 j = i;
        while (j > 0) {
            u64 prev_addr = entry_at(base, j - 1);
            LsEntry* prev = prev_addr;
            i64 cmp = 0;
            if (sort_time == 1) {
                if (prev->mtime < te->mtime || (prev->mtime == te->mtime && prev->mnsec < te->mnsec)) { cmp = 1; }
                else if (prev->mtime > te->mtime || (prev->mtime == te->mtime && prev->mnsec > te->mnsec)) { cmp = -1; }
                else { cmp = name_cmp(prev->name*adr, te->name*adr); }
            } else if (sort_size == 1) {
                if (prev->size < te->size) { cmp = 1; }
                else if (prev->size > te->size) { cmp = -1; }
                else { cmp = name_cmp(prev->name*adr, te->name*adr); }
            } else {
                cmp = name_cmp(prev->name*adr, te->name*adr);
            }
            if (rev == 1) { cmp = 0 - cmp; }
            if (cmp <= 0) { break; }
            memcpy(base + j * 592, base + (j - 1) * 592, 592);
            j = j - 1;
        }
        memcpy(base + j * 592, tmp*adr, 592);
        i = i + 1;
    }
}

fn fmt_size(u64 sz, u64 human, u8* out) {
    u64 unit = 1024;
    u64 suf = 75;
    u64 tenths = 0;
    u64 whole = 0;
    u64 i = 0;
    if (human == 0 || sz < 1024) {
        utoa(sz, out);
        return;
    }
    while (sz >= unit * 1024 && suf < 69) {
        unit = unit * 1024;
        suf = suf + 1;
    }
    // tenths with overflow-safe scaling for very large sizes
    if (sz / unit > 1844674407370955161) {
        whole = sz / unit;
        utoa(whole, out);
    } else {
        tenths = (sz * 10 + unit - 1) / unit;
        if (tenths >= 10240 && suf < 69) {
            unit = unit * 1024;
            suf = suf + 1;
            tenths = (sz * 10 + unit - 1) / unit;
        }
        whole = tenths / 10;
        utoa(whole, out);
        if (whole < 10) {
            u64 l = strlen(out);
            out[l] = 46;
            out[l + 1] = (u8)(48 + (tenths % 10));
            out[l + 2] = 0;
        }
    }
    i = strlen(out);
    out[i] = (u8)suf;
    out[i + 1] = 0;
}

fn pad_left(u8* s, u64 width) {
    u64 l = strlen(s);
    while (l < width) { out_char(32); l = l + 1; }
    out_str(s);
}

fn pad_right(u8* s, u64 width) {
    out_str(s);
    u64 l = strlen(s);
    while (l < width) { out_char(32); l = l + 1; }
}

fn indicator(LsEntry* e, u64 classify) -> u8 {
    if (classify == 0) { return(0); }
    if (e->is_dir == 1) { return(47); }
    if (e->is_lnk == 1) { return(64); }
    if (e->is_sock == 1) { return(61); }
    if (e->is_fifo == 1) { return(124); }
    if (e->is_exec == 1) { return(42); }
    return(0);
}


// Quoting modes: 0 literal, 1 escape (-b), 2 question (-q), 3 c, 4 shell
fn wcwidth_cp(u64 cp) -> u64 {
    if (cp == 0) {
        return(0);
    }
    if (cp >= 768 && cp <= 879) {
        return(0);
    }
    if (cp >= 8448 && cp <= 8703) {
        return(0);
    }
    if (cp >= 65024 && cp <= 65039) {
        return(0);
    }
    if (cp >= 4352 && cp <= 4607) {
        return(2);
    }
    if (cp >= 11904 && cp <= 40959) {
        return(2);
    }
    if (cp >= 44032 && cp <= 55215) {
        return(2);
    }
    if (cp >= 63744 && cp <= 64255) {
        return(2);
    }
    if (cp >= 65072 && cp <= 65103) {
        return(2);
    }
    if (cp >= 65280 && cp <= 65376) {
        return(2);
    }
    if (cp >= 131072 && cp <= 196605) {
        return(2);
    }
    return(1);
}

fn str_disp_width(u8* s) -> u64 {
    u64 n = 0;
    u64 at = 0;
    while (s[at] != 0) {
        u64 cp = next_cp(s, at*adr);
        n = n + wcwidth_cp(cp);
    }
    return(n);
}

fn quote_escape_len(u8* s) -> u64 {
    u64 n = 0;
    u64 at = 0;
    u64 cp = 0;
    while (s[at] != 0) {
        cp = next_cp(s, at*adr);
        if (cp == 32 || cp == 92 || cp == 7 || cp == 8 || cp == 9 || cp == 10 || cp == 11 || cp == 12 || cp == 13) {
            n = n + 2;
        } else if (cp < 32 || cp == 127) {
            n = n + 4;
        } else {
            n = n + wcwidth_cp(cp);
        }
    }
    return(n);
}

fn print_escaped(u8* s) {
    u64 i = 0;
    u8 c = 0;
    while (s[i] != 0) {
        c = s[i];
        if (c == 32) { out_str("\\ "); }
        else if (c == 92) { out_str("\\\\"); }
        else if (c == 7) { out_str("\\a"); }
        else if (c == 8) { out_str("\\b"); }
        else if (c == 9) { out_str("\\t"); }
        else if (c == 10) { out_str("\\n"); }
        else if (c == 11) { out_str("\\v"); }
        else if (c == 12) { out_str("\\f"); }
        else if (c == 13) { out_str("\\r"); }
        else if (c < 32 || c == 127) {
            u8 ob[5];
            ob[0] = 92;
            ob[1] = (u8)(48 + ((c >> 6) & 7));
            ob[2] = (u8)(48 + ((c >> 3) & 7));
            ob[3] = (u8)(48 + (c & 7));
            ob[4] = 0;
            out_str(ob*adr);
        } else {
            out_char(c);
        }
        i = i + 1;
    }
}

fn needs_shell_quote(u8* s) -> u64 {
    u64 i = 0;
    u8 c = 0;
    while (s[i] != 0) {
        c = s[i];
        if (c < 33 || c == 127) { return(1); }
        if (c == 34 || c == 36 || c == 38 || c == 39 || c == 40 || c == 41 || c == 42 || c == 59 || c == 60 || c == 61 || c == 62 || c == 63 || c == 91 || c == 92 || c == 93 || c == 94 || c == 96 || c == 123 || c == 124 || c == 125 || c == 126) { return(1); }
        i = i + 1;
    }
    return(0);
}

fn print_quoted(u8* s, u64 mode) {
    u64 i = 0;
    u8 c = 0;
    if (mode == 1) {
        print_escaped(s);
        return;
    }
    if (mode == 2) {
        while (s[i] != 0) {
            c = s[i];
            if (c < 32 || c == 127) {
                out_char(63);
            } else {
                out_char(c);
            }
            i = i + 1;
        }
        return;
    }
    if (mode == 3) {
        out_char(34);
        while (s[i] != 0) {
            c = s[i];
            if (c == 34 || c == 92) {
                out_char(92);
                out_char(c);
            } else if (c == 7) { out_str("\\a"); }
            else if (c == 8) { out_str("\\b"); }
            else if (c == 9) { out_str("\\t"); }
            else if (c == 10) { out_str("\\n"); }
            else if (c == 11) { out_str("\\v"); }
            else if (c == 12) { out_str("\\f"); }
            else if (c == 13) { out_str("\\r"); }
            else if (c < 32 || c == 127) {
                u8 ob[5];
                ob[0] = 92;
                ob[1] = (u8)(48 + ((c >> 6) & 7));
                ob[2] = (u8)(48 + ((c >> 3) & 7));
                ob[3] = (u8)(48 + (c & 7));
                ob[4] = 0;
                out_str(ob*adr);
            } else {
                out_char(c);
            }
            i = i + 1;
        }
        out_char(34);
        return;
    }
    if (mode == 4) {
        u64 has_sq = 0;
        u64 has_dq_bad = 0;
        while (s[i] != 0) {
            c = s[i];
            if (c == 39) { has_sq = 1; }
            if (c == 36 || c == 96 || c == 34 || c == 92 || c == 33) { has_dq_bad = 1; }
            i = i + 1;
        }
        if (needs_shell_quote(s) == 0) {
            out_str(s);
            return;
        }
        if (has_sq == 1 && has_dq_bad == 0) {
            out_char(34);
            i = 0;
            while (s[i] != 0) {
                c = s[i];
                if (c == 36 || c == 96 || c == 34 || c == 92) {
                    out_char(92);
                }
                out_char(c);
                i = i + 1;
            }
            out_char(34);
            return;
        }
        out_char(39);
        i = 0;
        while (s[i] != 0) {
            c = s[i];
            if (c == 39) {
                out_str("'\\''");
            } else {
                out_char(c);
            }
            i = i + 1;
        }
        out_char(39);
        return;
    }
    out_str(s);
}

fn quote_len(u8* s, u64 mode) -> u64 {
    u64 i = 0;
    u8 c = 0;
    u64 n = 0;
    if (mode == 1) {
        return(quote_escape_len(s));
    }
    if (mode == 3) {
        n = 2;
        i = 0;
        while (s[i] != 0) {
            c = s[i];
            if (c == 34 || c == 92 || c == 7 || c == 8 || c == 9 || c == 10 || c == 11 || c == 12 || c == 13) {
                n = n + 2;
            } else if (c < 32 || c == 127) {
                n = n + 4;
            } else if ((c & 192) != 128) {
                n = n + 1;
            }
            i = i + 1;
        }
        return(n);
    }
    if (mode == 4) {
        u64 has_sq = 0;
        u64 has_dq_bad = 0;
        while (s[i] != 0) {
            c = s[i];
            if (c == 39) { has_sq = 1; }
            if (c == 36 || c == 96 || c == 34 || c == 92 || c == 33) { has_dq_bad = 1; }
            i = i + 1;
        }
        if (needs_shell_quote(s) == 0) {
            return(strlen(s));
        }
        if (has_sq == 1 && has_dq_bad == 0) {
            n = 2;
            i = 0;
            while (s[i] != 0) {
                c = s[i];
                n = n + 1;
                if (c == 36 || c == 96 || c == 34 || c == 92) { n = n + 1; }
                i = i + 1;
            }
            return(n);
        }
        n = 2;
        i = 0;
        while (s[i] != 0) {
            if (s[i] == 39) {
                n = n + 4;
            } else {
                n = n + 1;
            }
            i = i + 1;
        }
        return(n);
    }
    return(str_disp_width(s));
}



fn be32(u8* b, u64 off) -> u64 {
    return((((u64)b[off]) << 24) | (((u64)b[off + 1]) << 16) | (((u64)b[off + 2]) << 8) | (u64)b[off + 3]);
}

fn be64s(u8* b, u64 off) -> u64 {
    u64 v = 0;
    u64 i = 0;
    while (i < 8) {
        v = (v << 8) | (u64)b[off + i];
        i = i + 1;
    }
    return(v);
}

// Minimal TZif parser (v1/v2/v3/v4). Falls back to a fixed offset
// parsed from a POSIX-style TZ string, else UTC.
fn tz_parse_block(u64 off, u64 tsize) -> u64 {
    u8* raw = lsstate:tzraw*adr;
    u64 timecnt = be32(raw, off + 32);
    u64 typecnt = be32(raw, off + 36);
    u64 charcnt = be32(raw, off + 40);
    u64 dat = off + 44;
    u64 i = 0;
    u64 gm = 0;
    if (timecnt > 512) { timecnt = 512; }
    if (typecnt > 64) { typecnt = 64; }
    lsstate:tz_ntrans = timecnt;
    lsstate:tz_ntypes = typecnt;
    while (i < timecnt) {
        if (tsize == 8) {
            lsstate:tz_trans[i] = be64s(raw, dat + i * 8);
        } else {
            lsstate:tz_trans[i] = (u64)(i64)(i32)be32(raw, dat + i * 4);
        }
        i = i + 1;
    }
    dat = dat + timecnt * tsize;
    i = 0;
    while (i < timecnt) {
        lsstate:tz_tidx[i] = (u64)raw[dat + i];
        i = i + 1;
    }
    dat = dat + timecnt;
    i = 0;
    while (i < typecnt) {
        gm = be32(raw, dat + i * 6);
        lsstate:tz_gmtoffx[i] = (u64)(i64)(i32)gm;
        lsstate:tz_isdst[i] = (u64)raw[dat + i * 6 + 4];
        i = i + 1;
    }
    charcnt = charcnt;
    return(1);
}

fn tz_block_size(u64 off) -> u64 {
    u64 leapcnt = be32(lsstate:tzraw*adr, off + 28);
    u64 timecnt = be32(lsstate:tzraw*adr, off + 32);
    u64 typecnt = be32(lsstate:tzraw*adr, off + 36);
    u64 charcnt = be32(lsstate:tzraw*adr, off + 40);
    u64 isstdcnt = be32(lsstate:tzraw*adr, off + 24);
    u64 isutcnt = be32(lsstate:tzraw*adr, off + 20);
    return(44 + timecnt * 5 + typecnt * 6 + charcnt + leapcnt * 8 + isstdcnt + isutcnt);
}

fn tz_try_file(u8* path) -> u64 {
    u8* data = lsstate:tzraw*adr;
    i64 fd = sys_open(path, O_RDONLY, 0);
    u64 n = 0;
    if (syscall_error(fd) == 1) {
        return(0);
    }
    while (n < 131072) {
        i64 r = sys_read(fd, data + n, 131072 - n);
        if (r <= 0 || syscall_error(r) == 1) {
            break;
        }
        n = n + (u64)r;
    }
    sys_close(fd);
    if (n == 0) {
        return(0);
    }
    if (n < 44 || data[0] != 84 || data[1] != 90 || data[2] != 105 || data[3] != 102) {
        return(0);
    }
    if (data[4] == 0) {
        tz_parse_block(0, 4);
    } else {
        u64 v2off = tz_block_size(0);
        if (v2off + 44 > n) {
            tz_parse_block(0, 4);
        } else {
            tz_parse_block(v2off, 8);
        }
    }
    lsstate:tz_loaded = 1;
    lsstate:tz_fixed = 0;
    return(1);
}

fn tz_parse_posix_offset(u8* s) -> u64 {
    u64 i = 0;
    u64 sign = 1;
    u64 v = 0;
    u64 any = 0;
    u64 total = 0;
    while (s[i] != 0) {
        u8 c = s[i];
        if ((c >= 48 && c <= 57) || c == 45 || c == 43) {
            break;
        }
        i = i + 1;
    }
    if (s[i] == 45) {
        sign = (0 - 1);
        i = i + 1;
    } else if (s[i] == 43) {
        i = i + 1;
    }
    while (s[i] >= 48 && s[i] <= 57) {
        v = v * 10 + (u64)(s[i] - 48);
        any = 1;
        i = i + 1;
    }
    if (any == 0) {
        return(0);
    }
    total = v * 3600;
    if (s[i] == 58) {
        u64 m = 0;
        i = i + 1;
        while (s[i] >= 48 && s[i] <= 57) {
            m = m * 10 + (u64)(s[i] - 48);
            i = i + 1;
        }
        total = total + m * 60;
    }
    if (s[i] == 58) {
        u64 sec = 0;
        i = i + 1;
        while (s[i] >= 48 && s[i] <= 57) {
            sec = sec * 10 + (u64)(s[i] - 48);
            i = i + 1;
        }
        total = total + sec;
    }
    // POSIX offset is the value added to local time to get UTC,
    // so gmtoff = -sign*total where sign=-1 encoded as huge; handle:
    if (sign == 1) {
        return(0 - total);
    }
    return(total);
}

fn tz_load() {
    u8* tz = getenv(lsstate:envp_g, "TZ");
    u8* pre = "/usr/share/zoneinfo/";
    u8 path[512];
    u64 i = 0;
    u64 j = 0;
    if (lsstate:tz_loaded == 1) {
        return;
    }
    lsstate:tz_loaded = 1;
    lsstate:tz_fixed = 1;
    lsstate:tz_gmtoff = 0;
    if (tz != null && tz[0] != 0) {
        u8* p = tz;
        if (p[0] == 58) {
            p = p + 1;
        }
        if (tz_try_file(p) == 1) {
            return;
        }
        // try zoneinfo/<name>
        path[0] = 0;
        j = 0;
        while (pre[j] != 0) {
            path[j] = pre[j];
            j = j + 1;
        }
        i = 0;
        while (p[i] != 0 && j < 511) {
            path[j] = p[i];
            j = j + 1;
            i = i + 1;
        }
        path[j] = 0;
        if (tz_try_file(path*adr) == 1) {
            return;
        }
        lsstate:tz_gmtoff = tz_parse_posix_offset(p);
        return;
    }
    if (tz_try_file("/etc/localtime") == 1) {
        return;
    }
}

fn tz_offset_for(u64 ts) -> u64 {
    i64 best = -1;
    u64 i = 0;
    u64 ty = 0;
    if (lsstate:tz_loaded == 0) {
        tz_load();
    }
    if (lsstate:tz_fixed == 1) {
        return(lsstate:tz_gmtoff);
    }
    while (i < lsstate:tz_ntrans) {
        if ((i64)lsstate:tz_trans[i] <= (i64)ts) {
            best = (i64)i;
        } else {
            break;
        }
        i = i + 1;
    }
    if (best >= 0) {
        ty = lsstate:tz_tidx[(u64)best];
        if (ty < lsstate:tz_ntypes) {
            return(lsstate:tz_gmtoffx[ty]);
        }
        return(0);
    }
    i = 0;
    while (i < lsstate:tz_ntypes) {
        if (lsstate:tz_isdst[i] == 0) {
            return(lsstate:tz_gmtoffx[i]);
        }
        i = i + 1;
    }
    if (lsstate:tz_ntypes > 0) {
        return(lsstate:tz_gmtoffx[0]);
    }
    return(0);
}

fn fmt_ls_local_time(u64 t, u8* out) {
    u8* months = "JanFebMarAprMayJunJulAugSepOctNovDec";
    u64 off = tz_offset_for(t);
    i64 lt = (i64)t + (i64)off;
    i64 days = lt / 86400;
    i64 rem = lt % 86400;
    i64 z = 0;
    i64 era = 0;
    u64 doe = 0;
    u64 yoe = 0;
    u64 y = 0;
    u64 doy = 0;
    u64 mp = 0;
    u64 d = 0;
    u64 mo = 0;
    u64 hh = 0;
    u64 mm = 0;
    u64 nowbuf[2];
    u64 now = 0;
    u64 mi3 = 0;
    if (rem < 0) {
        days = days - 1;
        rem = rem + 86400;
    }
    hh = (u64)(rem / 3600);
    mm = (u64)((rem % 3600) / 60);
    z = days + 719468;
    if (z >= 0) {
        era = z / 146097;
    } else {
        era = (z - 146096) / 146097;
    }
    doe = (u64)(z - era * 146097);
    yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    y = yoe + (u64)(era * 400);
    doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    mp = (5 * doy + 2) / 153;
    d = doy - (153 * mp + 2) / 5 + 1;
    if (mp < 10) {
        mo = mp + 3;
    } else {
        mo = mp - 9;
    }
    if (mo <= 2) {
        y = y + 1;
    }
    mi3 = (mo - 1) * 3;
    out[0] = months[mi3];
    out[1] = months[mi3 + 1];
    out[2] = months[mi3 + 2];
    out[3] = 32;
    if (d < 10) {
        out[4] = 32;
        out[5] = (u8)(48 + d);
    } else {
        out[4] = (u8)(48 + d / 10);
        out[5] = (u8)(48 + d % 10);
    }
    out[6] = 32;
    sys_gettimeofday(nowbuf*adr, null);
    now = nowbuf[0];
    if ((i64)t <= (i64)now + 3600 && (i64)t >= (i64)now - 15778476) {
        out[7] = (u8)(48 + hh / 10);
        out[8] = (u8)(48 + hh % 10);
        out[9] = 58;
        out[10] = (u8)(48 + mm / 10);
        out[11] = (u8)(48 + mm % 10);
        out[12] = 0;
    } else {
        u8 yb[24];
        u64 yl = 0;
        u64 pad = 0;
        u64 k = 0;
        utoa(y, yb*adr);
        yl = strlen(yb*adr);
        if (yl < 5) {
            pad = 5 - yl;
        }
        while (k < pad) {
            out[7 + k] = 32;
            k = k + 1;
        }
        memcpy(out + 7 + pad, yb*adr, yl);
        out[7 + pad + yl] = 0;
    }
}

fn lookup_user_name(u64 uid, u8* buf) {
    u64 fd = sys_open("/etc/passwd", O_RDONLY, 0);
    u8 line[1024];
    u64 field = 0;
    u64 start = 0;
    u64 i = 0;
    u64 v = 0;
    u64 any = 0;
    u8 c = 0;
    buf[0] = 0;
    if (syscall_error(fd) == 1) {
        utoa(uid, buf);
        return;
    }
    while (1) {
        // read one line manually
        u64 got = 0;
        while (got < 1023) {
            u64 r = sys_read(fd, line*adr + got, 1);
            if (r == 0 || syscall_error(r) == 1) {
                break;
            }
            if (line[got] == 10) {
                break;
            }
            got = got + 1;
        }
        if (got == 0) {
            break;
        }
        line[got] = 0;
        field = 0;
        start = 0;
        v = 0;
        any = 0;
        i = 0;
        while (1) {
            c = line[i];
            if (c == 58 || c == 0) {
                if (field == 0) {
                    // name field [start, i)
                    if (any == 1 || start == i) {
                        // fallthrough handled below via saved name
                    }
                }
                if (field == 2) {
                    if (any == 1 && v == uid) {
                        u64 k = 0;
                        while (k < i && k < 1000) {
                            // name is before first colon; find it
                            k = k + 1;
                        }
                        // extract name field (recompute)
                        u64 ne = 0;
                        while (line[ne] != 58 && line[ne] != 0) {
                            buf[ne] = line[ne];
                            ne = ne + 1;
                        }
                        buf[ne] = 0;
                        sys_close(fd);
                        return;
                    }
                }
                if (c == 0) {
                    break;
                }
                field = field + 1;
                start = i + 1;
                v = 0;
                any = 0;
            } else if (field == 2) {
                if (c >= 48 && c <= 57) {
                    v = v * 10 + (u64)(c - 48);
                    any = 1;
                }
            }
            i = i + 1;
        }
    }
    sys_close(fd);
    utoa(uid, buf);
}

fn lookup_group_name(u64 gid, u8* buf) {
    u64 fd = sys_open("/etc/group", O_RDONLY, 0);
    u8 line[1024];
    u64 field = 0;
    u64 i = 0;
    u64 v = 0;
    u64 any = 0;
    u8 c = 0;
    buf[0] = 0;
    if (syscall_error(fd) == 1) {
        utoa(gid, buf);
        return;
    }
    while (1) {
        u64 got = 0;
        while (got < 1023) {
            u64 r = sys_read(fd, line*adr + got, 1);
            if (r == 0 || syscall_error(r) == 1) {
                break;
            }
            if (line[got] == 10) {
                break;
            }
            got = got + 1;
        }
        if (got == 0) {
            break;
        }
        line[got] = 0;
        field = 0;
        v = 0;
        any = 0;
        i = 0;
        while (1) {
            c = line[i];
            if (c == 58 || c == 0) {
                if (field == 2 && any == 1 && v == gid) {
                    u64 ne = 0;
                    while (line[ne] != 58 && line[ne] != 0) {
                        buf[ne] = line[ne];
                        ne = ne + 1;
                    }
                    buf[ne] = 0;
                    sys_close(fd);
                    return;
                }
                if (c == 0) {
                    break;
                }
                field = field + 1;
                v = 0;
                any = 0;
            } else if (field == 2) {
                if (c >= 48 && c <= 57) {
                    v = v * 10 + (u64)(c - 48);
                    any = 1;
                }
            }
            i = i + 1;
        }
    }
    sys_close(fd);
    utoa(gid, buf);
}


fn copy_code(u8* dst, u8* src) {
    u64 i = 0;
    while (src[i] != 0 && i < 63) {
        dst[i] = src[i];
        i = i + 1;
    }
    dst[i] = 0;
}

fn color_default(u8* key, u8* buf) -> u64 {
    u8* d = null;
    if (strcmp(key, "di") == 0) { d = "01;34"; }
    else if (strcmp(key, "ln") == 0) { d = "01;36"; }
    else if (strcmp(key, "pi") == 0) { d = "33"; }
    else if (strcmp(key, "so") == 0) { d = "01;35"; }
    else if (strcmp(key, "bd") == 0) { d = "01;33"; }
    else if (strcmp(key, "cd") == 0) { d = "01;33"; }
    else if (strcmp(key, "ex") == 0) { d = "01;32"; }
    else if (strcmp(key, "su") == 0) { d = "37;41"; }
    else if (strcmp(key, "sg") == 0) { d = "30;43"; }
    else if (strcmp(key, "st") == 0) { d = "37;44"; }
    else if (strcmp(key, "tw") == 0) { d = "30;42"; }
    else if (strcmp(key, "ow") == 0) { d = "34;42"; }
    else if (strcmp(key, "rs") == 0) { d = "0"; }
    if (d == null) {
        return(0);
    }
    copy_code(buf, d);
    return(1);
}

fn color_key_known(u8* key) -> u64 {
    u8* names[23];
    u64 i = 0;
    names[0] = "rs";
    names[1] = "no";
    names[2] = "fi";
    names[3] = "di";
    names[4] = "ln";
    names[5] = "mh";
    names[6] = "pi";
    names[7] = "so";
    names[8] = "do";
    names[9] = "bd";
    names[10] = "cd";
    names[11] = "or";
    names[12] = "mi";
    names[13] = "su";
    names[14] = "sg";
    names[15] = "ca";
    names[16] = "tw";
    names[17] = "ow";
    names[18] = "st";
    names[19] = "ex";
    names[20] = "lc";
    names[21] = "rc";
    names[22] = "ec";
    while (i < 23) {
        if (strcmp(key, names[i]) == 0) {
            return(1);
        }
        i = i + 1;
    }
    return(0);
}

fn parse_ls_colors(u64 envp) {
    u8* v = getenv(envp, "LS_COLORS");
    u64 i = 0;
    u64 start = 0;
    u64 eq = 0;
    u64 has_eq = 0;
    u64 klen = 0;
    u8* key = null;
    lscol:ent_count = 0;
    lscol:ls_broken = 0;
    lscol:lc_set = 0;
    lscol:rc_set = 0;
    lscol:ec_set = 0;
    if (v == null) {
        return;
    }
    while (v[i] != 0 && i < 65535) {
        lscol:lsbuf[i] = v[i];
        i = i + 1;
    }
    lscol:lsbuf[i] = 0;
    start = 0;
    i = 0;
    while (1) {
        if (lscol:lsbuf[i] == 58 || lscol:lsbuf[i] == 0) {
            u64 last = lscol:lsbuf[i] == 0;
            lscol:lsbuf[i] = 0;
            if (i > start) {
                u64 j = start;
                eq = 0;
                has_eq = 0;
                while (j < i) {
                    if (lscol:lsbuf[j] == 61) {
                        eq = j;
                        has_eq = 1;
                        break;
                    }
                    j = j + 1;
                }
                if (has_eq == 0) {
                    eprint("ls: unparsable value for LS_COLORS environment variable\n");
                    lscol:ls_broken = 1;
                    lscol:ent_count = 0;
                    return;
                }
                lscol:lsbuf[eq] = 0;
                key = lscol:lsbuf*adr + start;
                klen = eq - start;
                if (key[0] != 42 && color_key_known(key) == 0) {
                    if (klen == 2) {
                        eprint("ls: unrecognized prefix: ");
                        eprint_char_ls(226);
                        eprint_char_ls(128);
                        eprint_char_ls(152);
                        eprint(key);
                        eprint_char_ls(226);
                        eprint_char_ls(128);
                        eprint_char_ls(153);
                        eprint("\n");
                    }
                    eprint("ls: unparsable value for LS_COLORS environment variable\n");
                    lscol:ls_broken = 1;
                    lscol:ent_count = 0;
                    return;
                }
                if (lscol:ent_count < 256) {
                    lscol:ent_key[lscol:ent_count] = (u64)key;
                    lscol:ent_val[lscol:ent_count] = (u64)(lscol:lsbuf*adr + eq + 1);
                    lscol:ent_count = lscol:ent_count + 1;
                }
                if (strcmp(key, "lc") == 0) { lscol:lc_set = 1; }
                if (strcmp(key, "rc") == 0) { lscol:rc_set = 1; }
                if (strcmp(key, "ec") == 0) { lscol:ec_set = 1; }
            }
            if (last == 1) {
                break;
            }
            start = i + 1;
        }
        i = i + 1;
        if (i >= 65535) {
            break;
        }
    }
}

fn eprint_char_ls(u8 c) {
    u8 b[1];
    b[0] = c;
    write_all(2, b*adr, 1);
}

// Look up indicator key. Returns 1 if found (val copied, may be empty),
// 0 if unset everywhere. LS_COLORS wins over hardcoded defaults;
// a parse error discards the whole palette including defaults.
fn color_lookup(u8* key, u8* buf) -> u64 {
    u64 i = 0;
    if (lscol:ls_broken == 1) {
        return(0);
    }
    while (i < lscol:ent_count) {
        if (strcmp((u8*)lscol:ent_key[i], key) == 0) {
            copy_code(buf, (u8*)lscol:ent_val[i]);
            return(1);
        }
        i = i + 1;
    }
    return(color_default(key, buf));
}

fn color_lookup_ls_only(u8* key, u8* buf) -> u64 {
    u64 i = 0;
    if (lscol:ls_broken == 1) {
        return(0);
    }
    while (i < lscol:ent_count) {
        if (strcmp((u8*)lscol:ent_key[i], key) == 0) {
            copy_code(buf, (u8*)lscol:ent_val[i]);
            return(1);
        }
        i = i + 1;
    }
    return(0);
}

fn glob_match_ci(u8* pat, u8* s) -> u64 {
    u64 pi = 0;
    u64 si = 0;
    u64 star = 0;
    u64 star_s = 0;
    u64 has_star = 0;
    u8 pc = 0;
    u8 sc = 0;
    while (s[si] != 0) {
        if (pat[pi] == 42) {
            star = pi;
            star_s = si;
            has_star = 1;
            pi = pi + 1;
        } else if (pat[pi] == 63 || (pat[pi] != 0 && lower_ls(pat[pi]) == lower_ls(s[si]))) {
            pi = pi + 1;
            si = si + 1;
        } else if (has_star == 1) {
            pi = star + 1;
            star_s = star_s + 1;
            si = star_s;
        } else {
            return(0);
        }
    }
    while (pat[pi] == 42) { pi = pi + 1; }
    if (pat[pi] == 0) {
        return(1);
    }
    pc = pat[pi];
    sc = s[si];
    pc = pc;
    sc = sc;
    return(0);
}

fn lower_ls(u8 c) -> u8 {
    if (c >= 65 && c <= 90) {
        return((u8)(c + 32));
    }
    return(c);
}

fn color_pattern_code(u8* name, u8* buf) -> u64 {
    u64 i = 0;
    if (lscol:ls_broken == 1) {
        return(0);
    }
    while (i < lscol:ent_count) {
        u8* key = (u8*)lscol:ent_key[i];
        if (key[0] == 42 && glob_match_ci(key, name) == 1) {
            copy_code(buf, (u8*)lscol:ent_val[i]);
            return(1);
        }
        i = i + 1;
    }
    return(0);
}

fn color_lc_str() -> u8* {
    u8 dummy[8];
    dummy[0] = 0;
    if (color_lookup_ls_only("lc", lscol:lc_buf*adr) == 1 && lscol:lc_buf[0] != 0) {
        return(lscol:lc_buf*adr);
    }
    lscol:lc_buf[0] = 27;
    lscol:lc_buf[1] = 91;
    lscol:lc_buf[2] = 0;
    return(lscol:lc_buf*adr);
}

fn color_rc_str() -> u8* {
    if (color_lookup_ls_only("rc", lscol:rc_buf*adr) == 1 && lscol:rc_buf[0] != 0) {
        return(lscol:rc_buf*adr);
    }
    lscol:rc_buf[0] = 109;
    lscol:rc_buf[1] = 0;
    return(lscol:rc_buf*adr);
}

fn print_color_reset() {
    u8 rsb[64];
    if (color_lookup_ls_only("ec", lscol:ec_buf*adr) == 1) {
        out_str(lscol:ec_buf*adr);
        return;
    }
    out_str(color_lc_str());
    if (color_lookup("rs", rsb*adr) == 1) {
        out_str(rsb*adr);
    } else {
        out_str("0");
    }
    out_str(color_rc_str());
}

fn print_with_code(u8* code) {
    if (lscol:color_started == 0) {
        print_color_reset();
        lscol:color_started = 1;
    }
    out_str(color_lc_str());
    out_str(code);
    out_str(color_rc_str());
}

fn print_after_colored_name() {
    print_color_reset();
}

fn has_capability(u8* path) -> u64 {
    u8 xname[32];
    u64 r = 0;
    strcpy(xname*adr, "security.capability");
    r = syscall4(191, (u64)path, (u64)(xname*adr), 0, 0);
    if (r != 0 && r < 18446744073709549568) {
        return(1);
    }
    return(0);
}


fn color_for_mode(u64 mode, u64 nlink, u64 has_cap, u8* name, u8* buf) -> u64 {
    u64 is_mh = 0;
    u64 fmt = mode & 61440;
    u8 cb[64];
    if (fmt == 16384) {
        u64 sticky = 0;
        u64 ow = 0;
        if ((mode & 512) != 0) { sticky = 1; }
        if ((mode & 2) != 0) { ow = 1; }
        u8* chain[4];
        u64 nchain = 0;
        u64 i = 0;
        if (sticky == 1 && ow == 1) {
            chain[0] = "tw";
            chain[1] = "ow";
            chain[2] = "st";
            chain[3] = "di";
            nchain = 4;
        } else if (ow == 1) {
            chain[0] = "ow";
            chain[1] = "di";
            nchain = 2;
        } else if (sticky == 1) {
            chain[0] = "st";
            chain[1] = "di";
            nchain = 2;
        } else {
            chain[0] = "di";
            nchain = 1;
        }
        while (i < nchain) {
            if (color_lookup(chain[i], cb*adr) == 1 && cb[0] != 0) {
                copy_code(buf, cb*adr);
                return(1);
            }
            i = i + 1;
        }
        return(0);
    }
    if (fmt == 4096) {
        if (color_lookup("pi", buf) == 1) {
            return(2);
        }
        buf[0] = 0;
        return(2);
    }
    if (fmt == 49152) {
        if (color_lookup("so", buf) == 1) { return(1); }
        return(0);
    }
    if (fmt == 24576) {
        if (color_lookup("bd", buf) == 1) { return(1); }
        return(0);
    }
    if (fmt == 8192) {
        if (color_lookup("cd", buf) == 1) { return(1); }
        return(0);
    }
    if (fmt == 16384 || fmt == 4096) {
        return(0);
    }
    // regular file (and anything else)
    if ((mode & 2048) != 0) {
        if (color_lookup("su", buf) == 1) { return(1); }
        return(0);
    }
    if ((mode & 1024) != 0) {
        if (color_lookup("sg", buf) == 1) { return(1); }
        return(0);
    }
    if (has_cap == 1 && color_lookup_ls_only("ca", cb*adr) == 1 && cb[0] != 0) {
        copy_code(buf, cb*adr);
        return(1);
    }
    if ((mode & 73) != 0) {
        if (color_lookup("ex", buf) == 1) { return(1); }
        return(0);
    }
    is_mh = 0;
    if (nlink > 1 && color_lookup_ls_only("mh", cb*adr) == 1 && cb[0] != 0) {
        is_mh = 1;
        if (cb[0] == 48 && cb[1] == 0) { is_mh = 0; }
        if (cb[0] == 48 && cb[1] == 48 && cb[2] == 0) { is_mh = 0; }
    }
    if (is_mh == 1) {
        copy_code(buf, cb*adr);
        return(1);
    }
    if (color_pattern_code(name, buf) == 1) {
        return(1);
    }
    if (color_lookup("fi", buf) == 1) {
        return(1);
    }
    if (color_lookup("no", buf) == 1) {
        return(1);
    }
    buf[0] = 0;
    return(0);
}

fn entry_color_code(LsEntry* e, u64 deref, u8* buf) -> u64 {
    u8 lnb[64];
    if (e->is_lnk == 1 && deref == 0) {
        if (color_lookup_ls_only("ln", lnb*adr) == 1 && strcmp(lnb*adr, "target") == 0) {
            if (e->t_valid == 0) {
                u8 orb[64];
                if (color_lookup_ls_only("or", orb*adr) == 1 && orb[0] != 0) {
                    copy_code(buf, orb*adr);
                    return(1);
                }
                buf[0] = 0;
                return(0);
            }
            return(color_for_mode((u64)e->tmode, (u64)e->tnlink, 0, e->name*adr, buf));
        }
        if (e->is_orphan == 1) {
            u8 orb[64];
            if (color_lookup_ls_only("or", orb*adr) == 1 && orb[0] != 0) {
                copy_code(buf, orb*adr);
                return(1);
            }
        }
        if (color_lookup("ln", buf) == 1) {
            return(1);
        }
        buf[0] = 0;
        return(0);
    }
    return(color_for_mode((u64)e->mode, e->nlink, (u64)e->has_cap, e->name*adr, buf));
}

fn target_color_code(LsEntry* e, u8* buf) -> u64 {
    u8 cb[64];
    if (e->t_valid == 0) {
        if (color_lookup_ls_only("mi", cb*adr) == 1 && cb[0] != 0) {
            copy_code(buf, cb*adr);
            return(1);
        }
        if (color_lookup_ls_only("or", cb*adr) == 1 && cb[0] != 0) {
            copy_code(buf, cb*adr);
            return(1);
        }
        buf[0] = 0;
        return(0);
    }
    return(color_for_mode((u64)e->tmode, (u64)e->tnlink, 0, e->link*adr, buf));
}

fn print_long_w(LsEntry* e, u64 human, u64 classify, u64 quoting, u64 w_nlink, u64 w_owner, u64 w_group, u64 w_size, u64 deref) {
    u8 ind = 0;
    u8 code[64];
    u8 tcode[64];
    u64 kind = 0;
    u64 tkind = 0;
    u8 mbuf[11];
    u8 nbuf[32];
    u8 sbuf[32];
    u8 obuf[256];
    u8 gbuf[256];
    u8 tbuf[32];
    strmode(e->mode, mbuf*adr);
    out_str(mbuf*adr);
    out_char(32);
    utoa(e->nlink, nbuf*adr);
    pad_left(nbuf*adr, w_nlink);
    out_char(32);
    lookup_user_name((u64)e->uid, obuf*adr);
    pad_right(obuf*adr, w_owner);
    out_char(32);
    lookup_group_name((u64)e->gid, gbuf*adr);
    pad_right(gbuf*adr, w_group);
    out_char(32);
    fmt_size(e->size, human, sbuf*adr);
    pad_left(sbuf*adr, w_size);
    out_char(32);
    fmt_ls_local_time(e->mtime, tbuf*adr);
    out_str(tbuf*adr);
    out_char(32);
    kind = 0;
    if (lscol:color_enabled == 1) {
        kind = entry_color_code(e, deref, code*adr);
    }
    if (kind != 0) {
        print_with_code(code*adr);
        print_quoted(e->name*adr, quoting);
        print_after_colored_name();
    } else {
        print_quoted(e->name*adr, quoting);
    }
    ind = indicator(e, classify);
    if (ind != 0) { out_char(ind); }
    if (e->is_lnk == 1 && deref == 0) {
        tkind = 0;
        out_str(" -> ");
        if (lscol:color_enabled == 1) {
            tkind = target_color_code(e, tcode*adr);
        }
        if (tkind != 0) {
            print_with_code(tcode*adr);
            print_quoted(e->link*adr, quoting);
            print_after_colored_name();
        } else {
            print_quoted(e->link*adr, quoting);
        }
    }
    out_char(10);
}

fn entry_dlen(LsEntry* e, u64 classify, u64 quoting) -> u64 {
    u64 n = 0;
    n = quote_len(e->name*adr, quoting);
    if (indicator(e, classify) != 0) {
        n = n + 1;
    }
    return(n);
}

fn print_name_entry(LsEntry* e, u64 classify, u64 quoting, u64 deref) {
    u8 ind = 0;
    u8 code[64];
    u64 kind = 0;
    if (lscol:color_enabled == 1) {
        kind = entry_color_code(e, deref, code*adr);
        if (kind != 0) {
            print_with_code(code*adr);
            print_quoted(e->name*adr, quoting);
            print_after_colored_name();
            ind = indicator(e, classify);
            if (ind != 0) {
                out_char(ind);
            }
            return;
        }
    }
    print_quoted(e->name*adr, quoting);
    ind = indicator(e, classify);
    if (ind != 0) {
        out_char(ind);
    }
}

fn ff_isatty_ls(u64 fd) -> u64 {
    u8 tbuf[64];
    u64 r = sys_ioctl(fd, 0x5401, tbuf*adr);
    if (syscall_error(r) == 1) {
        return(0);
    }
    return(1);
}

fn term_width_ls(u64 envp) -> u64 {
    u8 ws[8];
    u64 r = sys_ioctl(1, 21523, ws*adr);
    u8* cols_env = null;
    u64 v = 0;
    u64 i = 0;
    u64 any = 0;
    if (ff_isatty_ls(1) == 1 && syscall_error(r) == 0) {
        u64 c = (u64)ws[2] | ((u64)ws[3] << 8);
        if (c > 0) {
            return(c);
        }
    }
    cols_env = getenv(envp, "COLUMNS");
    if (cols_env != null) {
        while (cols_env[i] >= 48 && cols_env[i] <= 57) {
            v = v * 10 + (u64)(cols_env[i] - 48);
            any = 1;
            i = i + 1;
        }
        if (any == 1 && v > 0) {
            return(v);
        }
    }
    return(80);
}

fn print_pad_to(u64 cur, u64 dest) {
    while (cur < dest) {
        u64 nxt = ((cur / 8) + 1) * 8;
        if (nxt <= dest && (nxt - cur >= 2 || dest - cur >= 9)) {
            out_char(9);
            cur = nxt;
        } else {
            out_char(32);
            cur = cur + 1;
        }
    }
}

fn print_columns(u64 base, u64 count, u64 classify, u64 quoting, u64 horiz, u64 envp, u64 deref) {
    u64* dlens = malloc(count * 8);
    u64* widths = malloc(count * 8);
    u64 width = term_width_ls(envp);
    u64 maxlen = 0;
    u64 midx = 0;
    u64 i = 0;
    u64 lines = 1;
    u64 cols = 1;
    u64 total = 0;
    u64 r = 0;
    u64 j = 0;
    u64 idx = 0;
    u64 cur = 0;
    u64 dest = 0;
    u64 tt = 0;
    u64 mx = 0;
    u64 k = 0;
    u64 end = 0;
    u64 est_max = 0;
    u64 mc = 0;
    u64 first = 1;
    u64 fits = 0;
    u64 pos_ok = 0;
    LsEntry* e = null;
    if (count == 0) {
        return;
    }
    while (i < count) {
        e = entry_at(base, i);
        dlens[i] = entry_dlen(e, classify, quoting);
        if (dlens[i] > maxlen) {
            maxlen = dlens[i];
            midx = i;
        }
        i = i + 1;
    }
    if (horiz == 1) {
        cols = count;
        while (cols > 1) {
            lines = (count + cols - 1) / cols;
            j = 0;
            while (j < cols) {
                mx = 0;
                k = j;
                while (k < count) {
                    if (dlens[k] > mx) { mx = dlens[k]; }
                    k = k + cols;
                }
                widths[j] = mx + 2;
                j = j + 1;
            }
            total = 0;
            j = 0;
            while (j + 1 < cols) {
                total = total + widths[j];
                j = j + 1;
            }
            total = total + widths[cols - 1] - 2;
            if (total < width) {
                break;
            }
            cols = cols - 1;
        }
        lines = (count + cols - 1) / cols;
        j = 0;
        while (j < cols) {
            mx = 0;
            k = j;
            while (k < count) {
                if (dlens[k] > mx) { mx = dlens[k]; }
                k = k + cols;
            }
            widths[j] = mx + 2;
            j = j + 1;
        }
    } else {
        est_max = maxlen;
        i = midx + 1;
        if (i < count) {
            est_max = 0;
            while (i < count) {
                if (dlens[i] > est_max) { est_max = dlens[i]; }
                i = i + 1;
            }
        }
        mc = (width + 2) / (est_max + 2);
        if (mc < 1) { mc = 1; }
        if (mc > count) { mc = count; }
        lines = (count + mc - 1) / mc;
        first = 1;
        while (1) {
            cols = (count + lines - 1) / lines;
            j = 0;
            while (j < cols) {
                mx = 0;
                k = j * lines;
                end = k + lines;
                if (end > count) { end = count; }
                while (k < end) {
                    if (dlens[k] > mx) { mx = dlens[k]; }
                    k = k + 1;
                }
                widths[j] = mx + 2;
                j = j + 1;
            }
            total = 0;
            j = 0;
            while (j + 1 < cols) {
                total = total + widths[j];
                j = j + 1;
            }
            total = total + widths[cols - 1] - 2;
            fits = 0;
            if (total < width || cols == 1) { fits = 1; }
            pos_ok = 0;
            if (first == 1 || cols == 1 || midx >= lines) { pos_ok = 1; }
            if (fits == 1 && pos_ok == 1) {
                break;
            }
            lines = lines + 1;
            first = 0;
            if (lines > count) {
                lines = count;
                cols = 1;
                widths[0] = maxlen + 2;
                break;
            }
        }
    }
    if (horiz == 1) {
        r = 0;
        while (r < lines) {
            cur = 0;
            j = 0;
            while (j < cols) {
                idx = r * cols + j;
                if (idx >= count) {
                    break;
                }
                e = entry_at(base, idx);
                print_name_entry(e, classify, quoting, deref);
                cur = cur + dlens[idx];
                if (idx + 1 < count && j + 1 < cols) {
                    dest = 0;
                    tt = 0;
                    while (tt <= j) {
                        dest = dest + widths[tt];
                        tt = tt + 1;
                    }
                    print_pad_to(cur, dest);
                    cur = dest;
                }
                j = j + 1;
            }
            out_char(10);
            r = r + 1;
        }
    } else {
        r = 0;
        while (r < lines) {
            cur = 0;
            j = 0;
            while (j < cols) {
                idx = j * lines + r;
                if (idx >= count) {
                    break;
                }
                e = entry_at(base, idx);
                print_name_entry(e, classify, quoting, deref);
                cur = cur + dlens[idx];
                if ((j + 1) * lines + r < count) {
                    dest = 0;
                    tt = 0;
                    while (tt <= j) {
                        dest = dest + widths[tt];
                        tt = tt + 1;
                    }
                    print_pad_to(cur, dest);
                    cur = dest;
                }
                j = j + 1;
            }
            out_char(10);
            r = r + 1;
        }
    }
}

fn print_entry_list(u64 base, u64 count, u64 format, u64 human, u64 classify, u64 quoting, u64 envp, u64 deref) {
    u64 i = 0;
    LsEntry* e = null;
    if (format == 4) {
        u64 w_nlink = 0;
        u64 w_owner = 0;
        u64 w_group = 0;
        u64 w_size = 0;
        u8 obuf[256];
        u8 sbuf[32];
        u8 nbuf[32];
        while (i < count) {
            e = entry_at(base, i);
            utoa(e->nlink, nbuf*adr);
            if (strlen(nbuf*adr) > w_nlink) { w_nlink = strlen(nbuf*adr); }
            lookup_user_name((u64)e->uid, obuf*adr);
            if (strlen(obuf*adr) > w_owner) { w_owner = strlen(obuf*adr); }
            lookup_group_name((u64)e->gid, obuf*adr);
            if (strlen(obuf*adr) > w_group) { w_group = strlen(obuf*adr); }
            fmt_size(e->size, human, sbuf*adr);
            if (strlen(sbuf*adr) > w_size) { w_size = strlen(sbuf*adr); }
            i = i + 1;
        }
        i = 0;
        while (i < count) {
            e = entry_at(base, i);
            print_long_w(e, human, classify, quoting, w_nlink, w_owner, w_group, w_size, deref);
            i = i + 1;
        }
        return;
    }
    if (format == 2 || format == 3) {
        print_columns(base, count, classify, quoting, format == 3, envp, deref);
        return;
    }
    if (format == 0) {
        if (ff_isatty_ls(1) == 1) {
            print_columns(base, count, classify, quoting, 0, envp, deref);
            return;
        }
    }
    i = 0;
    while (i < count) {
        e = entry_at(base, i);
        print_name_entry(e, classify, quoting, deref);
        out_char(10);
        i = i + 1;
    }
}

fn collect_dir(u8* path, u64 show_all, u64 almost_all, u64 deref, u64* count*o, u64* base_out*o) -> u64 {
    u64 fd = sys_open(path, O_RDONLY | O_DIRECTORY, 0);
    if (syscall_error(fd) == 1) {
        count = 0; base_out = 0;
        return(0 - fd);
    }

    mem_init(8 * 1024 * 1024);
    u64 cap = 64;
    u64 n = 0;
    u64 base_addr = malloc(cap * 592);
    u8* base = base_addr;
    if (base == null) { sys_close(fd); count = 0; base_out = 0; return(ENOMEM); }

    u8 buf[4096];
    while (1) {
        i64 r = sys_getdents64(fd, buf*adr, 4096);
        if (r == 0) { break; }
        if (r < 0) { break; }
        u64 pos = 0;
        while (pos < (u64)r) {
            u8* ent = buf*adr + pos;
            u64 reclen = (u64)ent[16] + (u64)ent[17] * 256;
            u8 dtype = ent[18];
            u8* name = ent + 19;
            if (should_show(name, show_all, almost_all) == 1) {
                if (n >= cap) {
                    u64 ncap = cap * 2;
                    u64 ne_addr = malloc(ncap * 592);
                    u8* ne = ne_addr;
                    if (ne == null) { break; }
                    memcpy(ne, base, n * 592);
                    base = ne;
                    cap = ncap;
                }
                u64 e_addr = base + n * 592;
                LsEntry* e = e_addr;
                fill_entry(e, path, name, dtype, deref);
                n = n + 1;
            }
            pos = pos + reclen;
        }
    }
    sys_close(fd);
    count = n;
    base_out = base;
    return(0);
}

fn list_dir(u8* path, u64 show_all, u64 almost_all, u64 format, u64 human, u64 classify, u64 quoting, u64 sort_time, u64 sort_size, u64 rev, u64 recursive, u64 print_name, u64 envp, u64 deref) -> u64 {
    u64 count = 0;
    u64 base_addr = 0;
    u64 err = collect_dir(path, show_all, almost_all, deref, count*adr, base_addr*adr);
    if (err != 0) {
        eprint("ls: cannot access '"); eprint(path); eprint("': "); eprint(strerror(err)); eprint("\n");
        return(1);
    }
    u8* base = base_addr;
    sort_entries(base, count, sort_time, sort_size, rev);

    if (print_name == 1) {
        out_str(path);
        out_str(":\n");
    }

    u64 total_blocks = 0;
    if (format == 4) {
        u64 k = 0;
        while (k < count) {
            LsEntry* e = entry_at(base, k);
            total_blocks = total_blocks + e->blocks;
            k = k + 1;
        }
        out_str("total ");
        if (human == 1) {
            u8 tb[32];
            fmt_size(total_blocks * 512, 1, tb*adr);
            out_str(tb*adr);
        } else {
            out_num(total_blocks / 2);
        }
        out_char(10);
    }

    print_entry_list(base, count, format, human, classify, quoting, envp, deref);

    u64 rc = 0;
    if (recursive == 1) {
        u64 j = 0;
        while (j < count) {
            LsEntry* e = entry_at(base, j);
            if (e->is_dir == 1) {
                if (strcmp(e->name*adr, ".") != 0 && strcmp(e->name*adr, "..") != 0) {
                    u8 full[4096];
                    path_join(full*adr, path, e->name*adr);
                    out_char(10);
                    rc = list_dir(full*adr, show_all, almost_all, format, human, classify, quoting, sort_time, sort_size, rev, recursive, 1, envp, deref);
                }
            }
            j = j + 1;
        }
    }
    return(rc);
}

fn print_help() {
    out_str("Usage: ls [OPTION]... [FILE]...\n");
    out_str("  -a, --all                  do not ignore entries starting with .\n");
    out_str("  -A, --almost-all           do not list implied . and ..\n");
    out_str("  -d, --directory            list directories themselves, not their contents\n");
    out_str("  -F, --classify             append indicator to entries\n");
    out_str("  -h, --human-readable       with -l, print human readable sizes\n");
    out_str("  -l                         use a long listing format\n");
    out_str("  -r, --reverse              reverse order while sorting\n");
    out_str("  -R, --recursive            list subdirectories recursively\n");
    out_str("  -S                         sort by file size\n");
    out_str("  -t                         sort by time\n");
    out_str("  -1                         list one file per line\n");
    out_str("      --help                 display this help and exit\n");
}

fn is_option(u8* a, u8* long, u8 shortc) -> u64 {
    if (strcmp(a, long) == 0) { return(1); }
    if (a[0] == 45 && a[1] == shortc && a[2] == 0) { return(1); }
    return(0);
}

fn color_finish() {
    if (lscol:color_enabled == 1 && lscol:color_started == 1 && (lscol:lc_set == 1 || lscol:rc_set == 1)) {
        out_str(color_lc_str());
        out_str(color_rc_str());
    }
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 show_all = 0;
    u64 almost_all = 0;
    u64 format = 0;
    u64 human = 0;
    u64 classify = 0;
    u64 sort_time = 0;
    u64 sort_size = 0;
    u64 rev = 0;
    u64 recursive = 0;
    u64 dir_only = 0;
    u64 quoting = 0;
    u64 deref = 0;
    u64 color_mode = 0;
    u64 i = 1;
    u64 first = argc;
    u8* prog = null;
    u8* pbase = null;
    u8 ccbuf[2];
    LsEntry* fe = null;
    u64 dcap = 64;
    u64 dcount = 0;
    u64 q = 0;
    u64 di = 0;
    u64 dx = 0;
    u64 dy = 0;
    u8* dtmp = null;
    u64* dbase = null;
    u64* dna = null;
    lsstate:envp_g = envp;
    prog = get_arg(argv, 0);
    pbase = prog;
    i = 0;
    while (prog[i] != 0) {
        if (prog[i] == 47) {
            pbase = prog + i + 1;
        }
        i = i + 1;
    }
    if (strcmp(pbase, "dir") == 0) {
        format = 2;
        quoting = 1;
    }
    if (strcmp(pbase, "vdir") == 0) {
        format = 4;
        quoting = 1;
    }
    i = 1;
    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "--") == 0) { i = i + 1; first = i; break; }
        if (strcmp(a, "--help") == 0) { print_help(); out_flush(); return(0); }
        if (strcmp(a, "--all") == 0) { show_all = 1; i = i + 1; continue; }
        if (strcmp(a, "--almost-all") == 0) { almost_all = 1; i = i + 1; continue; }
        if (strcmp(a, "--directory") == 0) { dir_only = 1; i = i + 1; continue; }
        if (strcmp(a, "--classify") == 0) { classify = 1; i = i + 1; continue; }
        if (strcmp(a, "--human-readable") == 0) { human = 1; i = i + 1; continue; }
        if (strcmp(a, "--reverse") == 0) { rev = 1; i = i + 1; continue; }
        if (strcmp(a, "--recursive") == 0) { recursive = 1; i = i + 1; continue; }
        if (strcmp(a, "--dereference") == 0) { deref = 1; i = i + 1; continue; }
        if (strcmp(a, "--color") == 0) { color_mode = 2; i = i + 1; continue; }
        if (strncmp(a, "--color=", 8) == 0) {
            u8* cv = a + 8;
            if (strcmp(cv, "always") == 0 || strcmp(cv, "yes") == 0 || strcmp(cv, "force") == 0) { color_mode = 2; }
            else if (strcmp(cv, "never") == 0 || strcmp(cv, "no") == 0 || strcmp(cv, "none") == 0) { color_mode = 0; }
            else if (strcmp(cv, "auto") == 0 || strcmp(cv, "tty") == 0 || strcmp(cv, "if-tty") == 0) { color_mode = 1; }
            else {
                eprint("ls: invalid argument ");
                eprint_char_ls(226);
                eprint_char_ls(128);
                eprint_char_ls(152);
                eprint(cv);
                eprint_char_ls(226);
                eprint_char_ls(128);
                eprint_char_ls(153);
                eprint(" for ");
                eprint_char_ls(226);
                eprint_char_ls(128);
                eprint_char_ls(152);
                eprint("--color");
                eprint_char_ls(226);
                eprint_char_ls(128);
                eprint_char_ls(153);
                eprint("\nValid arguments are:\n  - ");
                eprint_char_ls(226);
                eprint_char_ls(128);
                eprint_char_ls(152);
                eprint("always");
                eprint_char_ls(226);
                eprint_char_ls(128);
                eprint_char_ls(153);
                eprint(", ");
                eprint_char_ls(226);
                eprint_char_ls(128);
                eprint_char_ls(152);
                eprint("yes");
                eprint_char_ls(226);
                eprint_char_ls(128);
                eprint_char_ls(153);
                eprint(", ");
                eprint_char_ls(226);
                eprint_char_ls(128);
                eprint_char_ls(152);
                eprint("force");
                eprint_char_ls(226);
                eprint_char_ls(128);
                eprint_char_ls(153);
                eprint("\n  - ");
                eprint_char_ls(226);
                eprint_char_ls(128);
                eprint_char_ls(152);
                eprint("never");
                eprint_char_ls(226);
                eprint_char_ls(128);
                eprint_char_ls(153);
                eprint(", ");
                eprint_char_ls(226);
                eprint_char_ls(128);
                eprint_char_ls(152);
                eprint("no");
                eprint_char_ls(226);
                eprint_char_ls(128);
                eprint_char_ls(153);
                eprint(", ");
                eprint_char_ls(226);
                eprint_char_ls(128);
                eprint_char_ls(152);
                eprint("none");
                eprint_char_ls(226);
                eprint_char_ls(128);
                eprint_char_ls(153);
                eprint("\n  - ");
                eprint_char_ls(226);
                eprint_char_ls(128);
                eprint_char_ls(152);
                eprint("auto");
                eprint_char_ls(226);
                eprint_char_ls(128);
                eprint_char_ls(153);
                eprint(", ");
                eprint_char_ls(226);
                eprint_char_ls(128);
                eprint_char_ls(152);
                eprint("tty");
                eprint_char_ls(226);
                eprint_char_ls(128);
                eprint_char_ls(153);
                eprint(", ");
                eprint_char_ls(226);
                eprint_char_ls(128);
                eprint_char_ls(152);
                eprint("if-tty");
                eprint_char_ls(226);
                eprint_char_ls(128);
                eprint_char_ls(153);
                eprint("\nTry '");
                eprint(prog);
                eprint(" --help' for more information.\n");
                return(1);
            }
            i = i + 1;
            continue;
        }
        if (strncmp(a, "--format=", 9) == 0) {
            u8* fv = a + 9;
            if (strcmp(fv, "vertical") == 0) { format = 2; }
            else if (strcmp(fv, "horizontal") == 0) { format = 3; }
            else if (strcmp(fv, "long") == 0) { format = 4; }
            else if (strcmp(fv, "one-line") == 0 || strcmp(fv, "single-column") == 0) { format = 1; }
            else {
                eprint("ls: invalid argument '");
                eprint(a);
                eprint("'\nTry 'ls --help' for more information.\n");
                return(2);
            }
            i = i + 1;
            continue;
        }
        if (strncmp(a, "--quoting-style=", 16) == 0) {
            u8* qv = a + 16;
            if (strcmp(qv, "escape") == 0) { quoting = 1; }
            else if (strcmp(qv, "literal") == 0) { quoting = 0; }
            else if (strcmp(qv, "c") == 0) { quoting = 3; }
            else if (strcmp(qv, "shell") == 0 || strcmp(qv, "shell-escape") == 0) { quoting = 4; }
            else if (strcmp(qv, "locale") == 0 || strcmp(qv, "clocale") == 0) { quoting = 0; }
            else {
                eprint("ls: invalid quoting style '");
                eprint(qv);
                eprint("'\nTry 'ls --help' for more information.\n");
                return(2);
            }
            i = i + 1;
            continue;
        }
        if (a[0] == 45 && a[1] != 0 && a[1] != 45) {
            u64 j = 1;
            while (a[j] != 0) {
                u8 c = a[j];
                if (c == 97) { show_all = 1; }
                else if (c == 65) { almost_all = 1; }
                else if (c == 108) { format = 4; }
                else if (c == 104) { human = 1; }
                else if (c == 70) { classify = 1; }
                else if (c == 112) { classify = 1; }
                else if (c == 98) { quoting = 1; }
                else if (c == 113) { quoting = 2; }
                else if (c == 114) { rev = 1; }
                else if (c == 82) { recursive = 1; }
                else if (c == 116) { sort_time = 1; }
                else if (c == 83) { sort_size = 1; }
                else if (c == 100) { dir_only = 1; }
                else if (c == 76) { deref = 1; }
                else if (c == 49) { format = 1; }
                else if (c == 67) { format = 2; }
                else if (c == 120) { format = 3; }
                else {
                    eprint("ls: invalid option -- '");
                    ccbuf[0] = c;
                    ccbuf[1] = 0;
                    eprint(ccbuf*adr);
                    eprint("'\n");
                    return(2);
                }
                j = j + 1;
            }
            i = i + 1;
            continue;
        }
        first = i;
        break;
    }
    if (first > argc) { first = argc; }
    if (color_mode == 2 || (color_mode == 1 && ff_isatty_ls(1) == 1)) {
        lscol:color_enabled = 1;
    }
    if (lscol:color_enabled == 1) {
        parse_ls_colors(envp);
        if (lscol:ls_broken == 1) {
            lscol:color_enabled = 0;
        }
    }

    u64 rc = 0;
    if (first >= argc) {
        u64 dr0 = list_dir(".", show_all, almost_all, format, human, classify, quoting, sort_time, sort_size, rev, recursive, recursive, envp, deref);
        color_finish();
        out_flush();
        return(dr0);
    }

    u64 npaths = argc - first;
    u64 fcap = 64;
    u64 fcount = 0;
    u64 fbase_addr = malloc(fcap * 592);
    u8* fbase = fbase_addr;
    u64 p = first;
    while (p < argc) {
        u8* path = get_arg(argv, p);
        Stat st;
        u64 sr = 0;
        if (deref == 1) {
            sr = path_stat(path, st*adr);
        } else {
            sr = path_lstat(path, st*adr);
        }
        if (sr != 0) {
            eprint("ls: cannot access '"); eprint(path); eprint("': "); eprint(strerror(sr)); eprint("\n");
            rc = 2; p = p + 1; continue;
        }
        u32 fmt = st.mode & S_IFMT;
        if (dir_only == 0 && fmt == S_IFDIR) {
            p = p + 1;
            continue;
        }
        if (fcount >= fcap) {
            u64 ncap = fcap * 2;
            u64 na_addr = malloc(ncap * 592);
            u8* na = na_addr;
            memcpy(na, fbase, fcount * 592);
            fbase = na;
            fcap = ncap;
        }
        fe = entry_at(fbase, fcount);
        fill_entry(fe, null, path, 0, deref);
        fcount = fcount + 1;
        p = p + 1;
    }
    sort_entries(fbase, fcount, sort_time, sort_size, rev);
    print_entry_list(fbase, fcount, format, human, classify, quoting, envp, deref);
    u64 printed_any = 0;
    if (fcount > 0) {
        printed_any = 1;
    }

    // directory operands, sorted by name like GNU ls
        u64 dbase_addr = malloc(dcap * 8);
        dbase = dbase_addr;
        q = first;
        while (q < argc) {
            u8* path = get_arg(argv, q);
            Stat st;
            u64 sr = 0;
            if (deref == 1) {
                sr = path_stat(path, st*adr);
            } else {
                sr = path_lstat(path, st*adr);
            }
            if (sr == 0 && dir_only == 0 && (st.mode & S_IFMT) == S_IFDIR) {
                if (dcount >= dcap) {
                    u64 ncap = dcap * 2;
                    dna = malloc(ncap * 8);
                    memcpy((u8*)dna, (u8*)dbase, dcount * 8);
                    dbase = dna;
                    dcap = ncap;
                }
                dbase[dcount] = (u64)path;
                dcount = dcount + 1;
            }
            q = q + 1;
        }
        dx = 1;
        while (dx < dcount) {
            dtmp = (u8*)dbase[dx];
            dy = dx;
            while (dy > 0 && name_cmp(dbase[dy - 1], dtmp) > 0) {
                dbase[dy] = dbase[dy - 1];
                dy = dy - 1;
            }
            dbase[dy] = dtmp;
            dx = dx + 1;
        }
        di = 0;
        while (di < dcount) {
                u8* path = (u8*)dbase[di];
                if (printed_any == 1 || npaths > 1) {
                    if (printed_any == 1) { out_char(10); }
                    out_str(path); out_str(":\n");
                }
                u64 dr = list_dir(path, show_all, almost_all, format, human, classify, quoting, sort_time, sort_size, rev, recursive, 0, envp, deref);
                if (dr != 0) { rc = 2; }
            printed_any = 1;
            di = di + 1;
        }
    color_finish();
    out_flush();
    if (rc != 0) { return(2); }
    return(0);
}
