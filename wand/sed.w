sc.true
// sed - stream editor (Wand port, mirrors the former Rust sfc sed).

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <mem>
#import "regex"

sect.sed
    u8 errmsg[256];
    u64 ad_kind = 0;
    u64 ad_x = 0;
    u64 ad_y = 0;
    u64 inst_ptr = 0;
    u64 inst_len = 0;
    u64 inst_cap = 0;
    u64 scripts_ptr = 0;
    u64 scripts_len = 0;
    u64 scripts_cap = 0;
    u64 sfiles_ptr = 0;
    u64 sfiles_len = 0;
    u64 sfiles_cap = 0;
    u64 opt_quiet = 0;
    u64 opt_inplace = 0;
    u64 opt_suffix_present = 0;
    u64 opt_suffix = 0;
    u64 opt_separate = 0;
    u64 opt_extended = 0;
    u64 opt_nulldata = 0;
    u64 files_ptr = 0;
    u64 files_len = 0;
    u64 files_cap = 0;
    u64 pat = 0;
    u64 hold = 0;
    u64 outb = 0;
    u64 editb = 0;
    u64 cur_out = 0;
    u64 appended = 0;
    u64 readq = 0;
    u64 wfiles = 0;
    u64 st_line = 0;
    u64 st_last_re = 0;
    u64 st_subst = 0;
    u64 st_quit = 0;
    u64 st_exit = 0;
    u64 st_auto = 0;
    u64 st_restart = 0;
    u64 st_fatal = 0;
    u64 run_last = 0;
    u64 run_idx = 0;
    u64 run_delim = 10;
    u64 run_quiet = 0;
    u64 run_filename = 0;
    u64 run_lines = 0;
    u64 run_nlines = 0;
    u64 st_envp = 0;
    u64 epipe[8];
    u8* av[4];
EOS

fn load_u64_at(u8* base, u64 idx) -> u64 {
    u64* p*i = base + idx * 8;
    return(p);
}

fn store_u64_at(u8* base, u64 idx, u64 v) {
    u64* p*o = base + idx * 8;
    p = v;
}

fn grow_arr(u8* base, u64 cap, u64 need, u64 stride) -> u64 {
    u8* nb = null;
    u64 ncap = cap;
    if (need <= cap) {
        return((u64)base);
    }
    while (ncap < need) {
        ncap = ncap * 2;
    }
    nb = malloc(ncap * stride);
    if (nb == null) {
        return((u64)base);
    }
    if (base != null) {
        memcpy(nb, base, cap * stride);
        mfree(base);
    }
    return((u64)nb);
}

fn set_err(u8* msg) {
    u64 i = 0;
    while (msg[i] != 0 && i < 250) {
        sed:errmsg[i] = msg[i];
        i = i + 1;
    }
    sed:errmsg[i] = 0;
}

fn set_err2(u8* a, u8* b) {
    u64 o = 0;
    u64 i = 0;
    while (a[i] != 0 && o < 240) {
        sed:errmsg[o] = a[i];
        o = o + 1;
        i = i + 1;
    }
    i = 0;
    while (b[i] != 0 && o < 250) {
        sed:errmsg[o] = b[i];
        o = o + 1;
        i = i + 1;
    }
    sed:errmsg[o] = 0;
}

fn usage_exit(u8* msg) {
    eprint("sed: ");
    eprint(msg);
    eprint("\nTry 'sed --help' for more information.\n");
    sys_exit_group(1);
}

fn print_os_error(u8* what, u64 e) {
    u8 nb[32];
    eprint("sed: ");
    eprint(what);
    eprint(": ");
    eprint(strerror(e));
    eprint(" (os error ");
    utoa(e, nb*adr);
    eprint(nb*adr);
    eprint(")\n");
}

// ---------- dynamic byte buffer: [ptr, len, cap] ----------
fn db_new() -> u64 {
    u8* b = malloc(24);
    u8* p = malloc(4096);
    if (b == null || p == null) {
        return(0);
    }
    store_u64_at(b, 0, (u64)p);
    store_u64_at(b, 1, 0);
    store_u64_at(b, 2, 4096);
    return((u64)b);
}

fn db_len(u64 base) -> u64 {
    return(load_u64_at((u8*)base, 1));
}

fn db_ptr(u64 base) -> u8* {
    return((u8*)load_u64_at((u8*)base, 0));
}

fn db_reserve(u64 base, u64 need) {
    u64 cap = load_u64_at((u8*)base, 2);
    u64 len = load_u64_at((u8*)base, 1);
    u8* p = null;
    u64 ncap = cap;
    if (need <= cap) {
        return;
    }
    while (ncap < need) {
        ncap = ncap * 2;
    }
    p = malloc(ncap);
    if (p == null) {
        return;
    }
    memcpy(p, (u8*)load_u64_at((u8*)base, 0), len);
    store_u64_at((u8*)base, 0, (u64)p);
    store_u64_at((u8*)base, 2, ncap);
}

fn db_append(u64 base, u8* data, u64 len) {
    u64 cur = load_u64_at((u8*)base, 1);
    db_reserve(base, cur + len);
    memcpy((u8*)load_u64_at((u8*)base, 0) + cur, data, len);
    store_u64_at((u8*)base, 1, cur + len);
}

fn db_append_ch(u64 base, u8 ch) {
    u64 cur = load_u64_at((u8*)base, 1);
    u8* p = null;
    db_reserve(base, cur + 1);
    p = (u8*)load_u64_at((u8*)base, 0);
    p[cur] = ch;
    store_u64_at((u8*)base, 1, cur + 1);
}

fn db_set(u64 base, u8* data, u64 len) {
    store_u64_at((u8*)base, 1, 0);
    db_append(base, data, len);
}

fn db_clear(u64 base) {
    store_u64_at((u8*)base, 1, 0);
}

// ---------- string ptr queue ----------
fn q_new() -> u64 {
    u8* b = malloc(24);
    u8* p = malloc(16 * 8);
    if (b == null || p == null) {
        return(0);
    }
    store_u64_at(b, 0, (u64)p);
    store_u64_at(b, 1, 0);
    store_u64_at(b, 2, 16);
    return((u64)b);
}

fn q_push(u64 base, u64 v) {
    u64 len = load_u64_at((u8*)base, 1);
    u64 cap = load_u64_at((u8*)base, 2);
    if (len >= cap) {
        u64 nb = grow_arr((u8*)load_u64_at((u8*)base, 0), cap, len + 1, 8);
        store_u64_at((u8*)base, 0, nb);
        store_u64_at((u8*)base, 2, cap * 2);
    }
    store_u64_at((u8*)load_u64_at((u8*)base, 0), len, v);
    store_u64_at((u8*)base, 1, len + 1);
}

fn str_dup(u8* s, u64 len) -> u8* {
    u8* c = malloc(len + 1);
    if (c == null) {
        return(null);
    }
    memcpy(c, s, len);
    c[len] = 0;
    return(c);
}

fn is_ws_byte(u8 c) -> u64 {
    if (c == 32 || c == 9 || c == 10 || c == 11 || c == 12 || c == 13) {
        return(1);
    }
    return(0);
}

fn trim_range(u8* s, u64 len, u64* start_out*o, u64* len_out*o) {
    u64 a = 0;
    u64 b = len;
    while (a < b && is_ws_byte(s[a]) == 1) {
        a = a + 1;
    }
    while (b > a && is_ws_byte(s[b - 1]) == 1) {
        b = b - 1;
    }
    start_out = a;
    len_out = b - a;
}

fn parse_usize_bytes(u8* s, u64 len) -> u64 {
    u64 i = 0;
    u64 v = 0;
    u64 any = 0;
    if (i < len && s[i] == 43) {
        i = i + 1;
    }
    if (i >= len) {
        return(18446744073709551615);
    }
    while (i < len) {
        if (s[i] < 48 || s[i] > 57) {
            return(18446744073709551615);
        }
        any = 1;
        if (v > (18446744073709551615 - (u64)(s[i] - 48)) / 10) {
            return(18446744073709551615);
        }
        v = v * 10 + (u64)(s[i] - 48);
        i = i + 1;
    }
    if (any == 0) {
        return(18446744073709551615);
    }
    return(v);
}

fn is_cont_b(u8 c) -> u64 {
    if (c >= 128 && c <= 191) {
        return(1);
    }
    return(0);
}

fn utf8_valid_bytes(u8* s, u64 len) -> u64 {
    u64 i = 0;
    u8 c = 0;
    u8 c2 = 0;
    while (i < len) {
        c = s[i];
        if (c < 128) {
            i = i + 1;
        } else if (c >= 194 && c <= 223) {
            if (i + 1 >= len || is_cont_b(s[i + 1]) == 0) {
                return(0);
            }
            i = i + 2;
        } else if (c == 224) {
            if (i + 2 >= len) {
                return(0);
            }
            c2 = s[i + 1];
            if (c2 < 160 || c2 > 191 || is_cont_b(s[i + 2]) == 0) {
                return(0);
            }
            i = i + 3;
        } else if ((c >= 225 && c <= 236) || c == 238 || c == 239) {
            if (i + 2 >= len || is_cont_b(s[i + 1]) == 0 || is_cont_b(s[i + 2]) == 0) {
                return(0);
            }
            i = i + 3;
        } else if (c == 237) {
            if (i + 2 >= len) {
                return(0);
            }
            c2 = s[i + 1];
            if (c2 < 128 || c2 > 159 || is_cont_b(s[i + 2]) == 0) {
                return(0);
            }
            i = i + 3;
        } else if (c == 240) {
            if (i + 3 >= len) {
                return(0);
            }
            c2 = s[i + 1];
            if (c2 < 144 || c2 > 191 || is_cont_b(s[i + 2]) == 0 || is_cont_b(s[i + 3]) == 0) {
                return(0);
            }
            i = i + 4;
        } else if (c >= 241 && c <= 243) {
            if (i + 3 >= len || is_cont_b(s[i + 1]) == 0 || is_cont_b(s[i + 2]) == 0 || is_cont_b(s[i + 3]) == 0) {
                return(0);
            }
            i = i + 4;
        } else if (c == 244) {
            if (i + 3 >= len) {
                return(0);
            }
            c2 = s[i + 1];
            if (c2 < 128 || c2 > 143 || is_cont_b(s[i + 2]) == 0 || is_cont_b(s[i + 3]) == 0) {
                return(0);
            }
            i = i + 4;
        } else {
            return(0);
        }
    }
    return(1);
}

// Lossy UTF-8 conversion (Rust from_utf8_lossy approximation: each
// invalid sequence becomes one U+FFFD).
fn lossy_to_buf(u64 base, u8* s, u64 len) {
    u64 i = 0;
    u8 c = 0;
    u64 need = 1;
    u64 ok = 1;
    u64 k = 0;
    db_clear(base);
    while (i < len) {
        c = s[i];
        need = 1;
        ok = 1;
        if (c >= 194 && c <= 223) {
            need = 2;
        } else if (c >= 224 && c <= 239) {
            need = 3;
        } else if (c >= 240 && c <= 244) {
            need = 4;
        } else if (c >= 128) {
            ok = 0;
        }
        if (ok == 1 && need > 1) {
            if (i + need > len) {
                ok = 0;
            } else {
                k = 1;
                while (k < need) {
                    if ((s[i + k] & 192) != 128) {
                        ok = 0;
                    }
                    k = k + 1;
                }
            }
        }
        if (ok == 1) {
            db_append(base, s + i, need);
            i = i + need;
        } else {
            db_append(base, "\357\277\275", 3);
            i = i + 1;
        }
    }
}

fn find_delim(u8* s, u64 len, u64 from, u8 delim) -> u64 {
    u64 i = from;
    u64 in_class = 0;
    u8 c = 0;
    while (i < len) {
        c = s[i];
        if (c == 92) {
            i = i + 2;
        } else if (c == 91 && in_class == 0) {
            in_class = 1;
            i = i + 1;
        } else if (c == 93 && in_class == 1) {
            in_class = 0;
            i = i + 1;
        } else if (c == delim && in_class == 0) {
            return(i);
        } else {
            i = i + 1;
        }
    }
    return(18446744073709551615);
}

fn skip_address(u8* s, u64 len, u64 i) -> u64 {
    u8 c = 0;
    u64 e = 0;
    if (i >= len) {
        return(18446744073709551615);
    }
    c = s[i];
    if (c == 47) {
        e = find_delim(s, len, i + 1, 47);
        if (e == 18446744073709551615) {
            return(18446744073709551615);
        }
        return(e + 1);
    }
    if (c == 36) {
        return(i + 1);
    }
    if (c == 43 || c == 126) {
        i = i + 1;
        while (i < len && s[i] >= 48 && s[i] <= 57) {
            i = i + 1;
        }
        return(i);
    }
    if (c >= 48 && c <= 57) {
        while (i < len && ((s[i] >= 48 && s[i] <= 57) || s[i] == 126)) {
            i = i + 1;
        }
        return(i);
    }
    return(i);
}

fn leading_command(u8* s, u64 len) -> u64 {
    u64 i = 0;
    u64 r = 0;
    u8 c = 0;
    while (i < len && (s[i] == 33 || s[i] == 32 || s[i] == 9)) {
        i = i + 1;
    }
    r = skip_address(s, len, i);
    if (r == 18446744073709551615) {
        return(18446744073709551615);
    }
    i = r;
    if (i < len && s[i] == 44) {
        r = skip_address(s, len, i + 1);
        if (r == 18446744073709551615) {
            return(18446744073709551615);
        }
        i = r;
    }
    while (i < len && (s[i] == 33 || s[i] == 32 || s[i] == 9)) {
        i = i + 1;
    }
    if (i >= len) {
        return(18446744073709551615);
    }
    c = s[i];
    if ((c >= 48 && c <= 57) || c == 47 || c == 36) {
        return(18446744073709551615);
    }
    return((u64)c);
}

fn skip_fields(u8* s, u64 len, u64 from, u8 delim, u64 fields) -> u64 {
    u64 pos = from;
    u64 k = 0;
    u64 e = 0;
    while (k < fields) {
        e = find_delim(s, len, pos + 1, delim);
        if (e == 18446744073709551615) {
            return(len);
        }
        pos = e;
        k = k + 1;
    }
    return(pos + 1);
}

fn push_token(u64 base, u8* s, u64 start, u64 end) {
    u64 ts = 0;
    u64 tl = 0;
    trim_range(s + start, end - start, ts*adr, tl*adr);
    if (tl > 0) {
        q_push(base, (u64)str_dup(s + start + ts, tl));
    }
}

fn split_script(u8* s, u64 len) -> u64 {
    u64 tokens = q_new();
    u64 start = 0;
    u64 i = 0;
    u64 skipped_sy = 0;
    u64 lc = 0;
    u64 fields = 0;
    u8 b = 0;
    while (i < len) {
        b = s[i];
        if (b == 92) {
            i = i + 2;
        } else if (b == 123) {
            push_token(tokens, s, start, i + 1);
            start = i + 1;
            skipped_sy = 0;
            i = i + 1;
        } else if (b == 10 || b == 59 || b == 125) {
            push_token(tokens, s, start, i);
            if (b == 125) {
                q_push(tokens, (u64)str_dup("}", 1));
            }
            start = i + 1;
            skipped_sy = 0;
            i = i + 1;
        } else {
            lc = leading_command(s + start, i - start);
            fields = 0;
            if ((lc == 115 || lc == 121) && skipped_sy == 0) {
                skipped_sy = 1;
                fields = 2;
            } else if (lc == 18446744073709551615 && b == 47) {
                fields = 1;
            }
            if (fields > 0) {
                i = skip_fields(s, len, i, b, fields);
            } else {
                i = i + 1;
            }
        }
    }
    push_token(tokens, s, start, len);
    return(tokens);
}

fn unescape_text(u8* s, u64 len, u64 out_base) {
    u64 i = 0;
    u8 c = 0;
    db_clear(out_base);
    while (i < len) {
        c = s[i];
        if (c == 92 && i + 1 < len) {
            i = i + 1;
            c = s[i];
            if (c == 110) {
                db_append_ch(out_base, 10);
            } else if (c == 116) {
                db_append_ch(out_base, 9);
            } else if (c == 114) {
                db_append_ch(out_base, 13);
            } else {
                db_append_ch(out_base, c);
            }
            i = i + 1;
        } else if (c == 92) {
            db_append_ch(out_base, 92);
            i = i + 1;
        } else {
            db_append_ch(out_base, c);
            i = i + 1;
        }
    }
}

fn inst_at(u64 idx) -> u8* {
    return((u8*)sed:inst_ptr + idx * 128);
}

fn inst_new() -> u64 {
    u64 idx = sed:inst_len;
    u8* base = (u8*)sed:inst_ptr;
    u64 k = 0;
    if (idx >= sed:inst_cap) {
        u64 nb = grow_arr(base, sed:inst_cap, idx + 1, 128);
        sed:inst_ptr = nb;
        sed:inst_cap = sed:inst_cap * 2;
        if (sed:inst_cap < idx + 1) {
            sed:inst_cap = idx + 1;
        }
        base = (u8*)nb;
    }
    while (k < 16) {
        store_u64_at(base, idx * 16 + k, 0);
        k = k + 1;
    }
    sed:inst_len = idx + 1;
    return(idx);
}

fn parse_address_slice(u8* s, u64 len) -> u64 {
    u8 nb[256];
    u64 cl = 0;
    u64 kk = 0;
    u64 oo = 0;
    u64 ts = 0;
    u64 tl = 0;
    u64 v = 0;
    u64 tilde = 18446744073709551615;
    u64 i = 0;
    u8 errb[256];
    u64 h = 0;
    trim_range(s, len, ts*adr, tl*adr);
    s = s + ts;
    len = tl;
    sed:ad_kind = 0;
    sed:ad_x = 0;
    sed:ad_y = 0;
    if (len == 1 && s[0] == 36) {
        sed:ad_kind = 3;
        return(1);
    }
    if (len > 0 && s[0] == 126) {
        v = parse_usize_bytes(s + 1, len - 1);
        if (v == 18446744073709551615) {
            set_err("invalid address");
            return(0);
        }
        if (v < 1) {
            v = 1;
        }
        sed:ad_kind = 8;
        sed:ad_x = v;
        return(1);
    }
    i = 0;
    while (i < len) {
        if (s[i] == 126) {
            tilde = i;
            break;
        }
        i = i + 1;
    }
    if (tilde != 18446744073709551615) {
        u64 a = parse_usize_bytes(s, tilde);
        u64 b = parse_usize_bytes(s + tilde + 1, len - tilde - 1);
        if (a == 18446744073709551615 || b == 18446744073709551615) {
            set_err("invalid address");
            return(0);
        }
        if (b < 1) {
            b = 1;
        }
        sed:ad_kind = 6;
        sed:ad_x = a;
        sed:ad_y = b;
        return(1);
    }
    if (len > 0 && s[0] == 43) {
        v = parse_usize_bytes(s + 1, len - 1);
        if (v == 18446744073709551615) {
            set_err("invalid address");
            return(0);
        }
        sed:ad_kind = 7;
        sed:ad_x = v;
        return(1);
    }
    v = parse_usize_bytes(s, len);
    if (v != 18446744073709551615) {
        sed:ad_kind = 1;
        sed:ad_x = v;
        return(1);
    }
    if (len >= 2 && s[0] == 47 && s[len - 1] == 47) {
        if (len == 2) {
            sed:ad_kind = 5;
            return(1);
        }
        h = re_new(s + 1, len - 2, sed:opt_extended, errb*adr, 256);
        if (h == 0) {
            set_err2("invalid regex: ", errb*adr);
            return(0);
        }
        sed:ad_kind = 4;
        sed:ad_x = h;
        return(1);
    }
    cl = len;
    if (cl > 240) {
        cl = 240;
    }
    kk = 0;
    while (kk < cl) {
        nb[kk] = s[kk];
        kk = kk + 1;
    }
    nb[cl] = 0;
    set_err2("invalid address '", nb*adr);
    oo = strlen(sed:errmsg*adr);
    sed:errmsg[oo] = 39;
    sed:errmsg[oo + 1] = 0;
    return(0);
}

fn decode_cps(u8* s, u64 len) -> u64 {
    u64 n = utf8_decode(s, len);
    u64* out = malloc((n + 1) * 8);
    u64 i = 0;
    if (out == null) {
        utf8_free();
        return(0);
    }
    while (i < n) {
        store_u64_at(out, i, load_u64_at((u8*)regex:dec_cps, i));
        i = i + 1;
    }
    store_u64_at(out, n, n);
    utf8_free();
    return((u64)out);
}

fn parse_instruction(u8* raw, u64 rawlen) -> u64 {
    u64 ts = 0;
    u64 tl = 0;
    u8* s = null;
    u64 len = 0;
    u64 negated = 0;
    u64 pos = 0;
    u64 skind = 0;
    u64 sx = 0;
    u64 sy = 0;
    u64 ekind = 0;
    u64 ex = 0;
    u64 ey = 0;
    u64 has_start = 0;
    u64 has_end = 0;
    u64 j = 0;
    u64 e = 0;
    u64 inst = 18446744073709551615;
    u8 errb[256];
    u8* ubuf = null;
    u8* ib = null;
    u64 rts = 0;
    u64 rtl = 0;
    u64 h = 0;
    u64 pat_end = 0;
    u64 rep_end = 0;
    u64 flags = 0;
    u64 fc = 0;
    u64 src_cps = 0;
    u64 dst_cps = 0;
    u64 aend = 0;
    u64 bend = 0;
    u8 delim = 0;
    u8* body = null;
    u64 bodylen = 0;
    u64 st2 = 0;
    u8 first = 0;
    u8* rest = null;
    u64 restlen = 0;
    u8 tmp[3];
    u8 nb2[32];
    u64 oo = 0;
    trim_range(raw, rawlen, ts*adr, tl*adr);
    s = raw + ts;
    len = tl;
    while (len > 0 && s[0] == 33) {
        negated = 1 - negated;
        s = s + 1;
        len = len - 1;
        while (len > 0 && (s[0] == 32 || s[0] == 9 || s[0] == 10 || s[0] == 13)) {
            s = s + 1;
            len = len - 1;
        }
    }
    if (len > 0 && s[0] == 47) {
        e = find_delim(s, len, 1, 47);
        if (e != 18446744073709551615) {
            if (parse_address_slice(s, e + 1) == 0) {
                return(18446744073709551615);
            }
            skind = sed:ad_kind;
            sx = sed:ad_x;
            sy = sed:ad_y;
            has_start = 1;
            pos = e + 1;
        }
    } else if (len > 0 && s[0] == 36) {
        skind = 3;
        has_start = 1;
        pos = 1;
    } else {
        j = 0;
        while (j < len && ((s[j] >= 48 && s[j] <= 57) || s[j] == 126)) {
            j = j + 1;
        }
        if (j > 0) {
            if (parse_address_slice(s, j) == 0) {
                return(18446744073709551615);
            }
            skind = sed:ad_kind;
            sx = sed:ad_x;
            sy = sed:ad_y;
            has_start = 1;
            pos = j;
        }
    }
    if (pos < len && s[pos] == 44) {
        pos = pos + 1;
        if (pos < len && s[pos] == 47) {
            e = find_delim(s + pos, len - pos, 1, 47);
            if (e != 18446744073709551615) {
                if (parse_address_slice(s + pos, e + 1) == 0) {
                    return(18446744073709551615);
                }
                ekind = sed:ad_kind;
                ex = sed:ad_x;
                ey = sed:ad_y;
                has_end = 1;
                pos = pos + e + 1;
            }
        } else if (pos < len && s[pos] == 36) {
            ekind = 3;
            has_end = 1;
            pos = pos + 1;
        } else {
            j = 0;
            if (pos < len && s[pos] == 43) {
                j = 1;
            }
            while (pos + j < len && ((s[pos + j] >= 48 && s[pos + j] <= 57) || s[pos + j] == 126)) {
                j = j + 1;
            }
            if (j == 0 || (pos < len && s[pos] == 43 && j == 1)) {
                set_err("expected address after ','");
                return(18446744073709551615);
            }
            if (parse_address_slice(s + pos, j) == 0) {
                return(18446744073709551615);
            }
            ekind = sed:ad_kind;
            ex = sed:ad_x;
            ey = sed:ad_y;
            has_end = 1;
            pos = pos + j;
        }
    }
    if (has_start == 1 && skind == 1 && sx == 0) {
        if (has_end == 1 && (ekind == 4 || ekind == 5)) {
            skind = 2;
        } else {
            set_err("invalid usage of line address 0");
            return(18446744073709551615);
        }
    }
    while (pos < len && (s[pos] == 59 || s[pos] == 32)) {
        pos = pos + 1;
    }
    while (pos < len && s[pos] == 33) {
        negated = 1 - negated;
        pos = pos + 1;
    }
    while (pos < len && (s[pos] == 59 || s[pos] == 32)) {
        pos = pos + 1;
    }
    inst = inst_new();
    ib = inst_at(inst);
    if (has_start == 1) {
            store_u64_at(ib, 0, skind);
            store_u64_at(ib, 1, sx);
            store_u64_at(ib, 2, sy);
        }
        if (has_end == 1) {
            store_u64_at(ib, 3, ekind);
            store_u64_at(ib, 4, ex);
            store_u64_at(ib, 5, ey);
        }
        store_u64_at(ib, 6, negated);
    if (pos >= len) {
        store_u64_at(inst_at(inst), 10, 25);
        store_u64_at(inst_at(inst), 11, (u64)str_dup("", 0));
        return(inst);
    }
    first = s[pos];
    rest = s + pos + 1;
    restlen = len - pos - 1;
    ib = inst_at(inst);
    if (first == 115) {
            if (restlen == 0) {
                set_err("missing substitute delimiter");
                return(18446744073709551615);
            }
            delim = rest[0];
            body = rest + 1;
            bodylen = restlen - 1;
            pat_end = find_delim(body, bodylen, 0, delim);
                if (pat_end == 18446744073709551615) {
                    set_err("unterminated substitute pattern");
                    return(18446744073709551615);
                }
                rep_end = find_delim(body + pat_end + 1, bodylen - pat_end - 1, 0, delim);
                if (rep_end == 18446744073709551615) {
                    set_err("unterminated replacement");
                    return(18446744073709551615);
                }
                h = re_new(body, pat_end, sed:opt_extended, errb*adr, 256);
                if (h == 0) {
                    set_err2("invalid regex: ", errb*adr);
                    return(18446744073709551615);
                }
                store_u64_at(ib, 10, 0);
                store_u64_at(ib, 15, h);
                store_u64_at(ib, 11, (u64)str_dup(body + pat_end + 1, rep_end));
                if (pat_end == 0) {
                    flags = flags | 8;
                }
                fc = pat_end + 1 + rep_end + 1;
                while (fc < bodylen) {
                    cyc_flag(body[fc], flags*adr);
                    flags = load_u64_at(flags*adr, 0);
                    fc = fc + 1;
                }
            store_u64_at(ib, 14, flags);
            store_u64_at(ib, 13, nth_of(flags));
            return(inst);
        }
        if (first == 121) {
            if (restlen < 3) {
                set_err("missing y source");
                return(18446744073709551615);
            }
            delim = rest[0];
            body = rest + 1;
            bodylen = restlen - 1;
            aend = find_delim(body, bodylen, 0, delim);
                if (aend == 18446744073709551615) {
                    set_err("unterminated y source");
                    return(18446744073709551615);
                }
                bend = find_delim(body + aend + 1, bodylen - aend - 1, 0, delim);
                if (bend == 18446744073709551615) {
                    set_err("unterminated y dest");
                    return(18446744073709551615);
                }
                src_cps = decode_cps(body, aend);
                dst_cps = decode_cps(body + aend + 1, bend);
                store_u64_at(ib, 10, 11);
                store_u64_at(ib, 11, src_cps);
                store_u64_at(ib, 12, dst_cps);
                store_u64_at(ib, 13, load_u64_at((u8*)src_cps, aend_of(body, aend)));
            store_u64_at(ib, 14, load_u64_at((u8*)dst_cps, bend_of(body + aend + 1, bend)));
            return(inst);
        }
        trim_range(rest, restlen, rts*adr, rtl*adr);
        if (first == 100) {
            store_u64_at(ib, 10, 1);
        } else if (first == 68) {
            store_u64_at(ib, 10, 2);
        } else if (first == 112) {
            store_u64_at(ib, 10, 3);
        } else if (first == 80) {
            store_u64_at(ib, 10, 4);
        } else if (first == 97 || first == 105 || first == 99) {
            ubuf = malloc(restlen + 1);
            if (ubuf == null) {
                return(18446744073709551615);
            }
            st2 = 0;
            while (st2 < restlen && rest[st2] == 92) {
                st2 = st2 + 1;
            }
            while (st2 < restlen && (rest[st2] == 32 || rest[st2] == 9 || rest[st2] == 10 || rest[st2] == 13)) {
                st2 = st2 + 1;
            }
            db_set(ubuf_tmp(), rest + st2, restlen - st2);
            db_append_ch(ubuf_tmp(), 0);
            if (first == 97) {
                store_u64_at(ib, 10, 5);
            } else if (first == 105) {
                store_u64_at(ib, 10, 6);
            } else {
                store_u64_at(ib, 10, 7);
            }
            store_u64_at(ib, 11, (u64)str_dup(db_ptr(ubuf_tmp()), db_len(ubuf_tmp())));
            return(inst);
        } else if (first == 114) {
            store_u64_at(ib, 10, 8);
            store_u64_at(ib, 11, (u64)str_dup(rest + rts, rtl));
        } else if (first == 119) {
            store_u64_at(ib, 10, 9);
            store_u64_at(ib, 11, (u64)str_dup(rest + rts, rtl));
        } else if (first == 87) {
            store_u64_at(ib, 10, 10);
            store_u64_at(ib, 11, (u64)str_dup(rest + rts, rtl));
        } else if (first == 122 && rtl == 0) {
            store_u64_at(ib, 10, 12);
        } else if (first == 61) {
            store_u64_at(ib, 10, 13);
        } else if (first == 113) {
            store_u64_at(ib, 10, 14);
            store_u64_at(ib, 13, parse_usize_or0(rest + rts, rtl));
        } else if (first == 110) {
            store_u64_at(ib, 10, 15);
        } else if (first == 78) {
            store_u64_at(ib, 10, 16);
        } else if (first == 104) {
            store_u64_at(ib, 10, 17);
            store_u64_at(ib, 13, 0);
        } else if (first == 72) {
            store_u64_at(ib, 10, 17);
            store_u64_at(ib, 13, 1);
        } else if (first == 103) {
            store_u64_at(ib, 10, 18);
            store_u64_at(ib, 13, 0);
        } else if (first == 71) {
            store_u64_at(ib, 10, 18);
            store_u64_at(ib, 13, 1);
        } else if (first == 120) {
            store_u64_at(ib, 10, 19);
        } else if (first == 70) {
            store_u64_at(ib, 10, 20);
        } else if (first == 108) {
            store_u64_at(ib, 10, 21);
        } else if (first == 98 || first == 116 || first == 84) {
            if (first == 98) {
                store_u64_at(ib, 10, 22);
            } else if (first == 116) {
                store_u64_at(ib, 10, 23);
            } else {
                store_u64_at(ib, 10, 24);
            }
            if (rtl == 0) {
                store_u64_at(ib, 13, 0);
                store_u64_at(ib, 11, 0);
            } else {
                store_u64_at(ib, 13, 1);
                store_u64_at(ib, 11, (u64)str_dup(rest + rts, rtl));
            }
        } else if (first == 58) {
            store_u64_at(ib, 10, 25);
            store_u64_at(ib, 11, (u64)str_dup(rest + rts, rtl));
        } else if (first == 123 && rtl == 0) {
            store_u64_at(ib, 10, 26);
        } else if (first == 125 && rtl == 0) {
            store_u64_at(ib, 10, 27);
        } else {
            utoa((u64)first, nb2*adr);
            tmp[0] = 0;
            set_err2("unknown command: '", nb2*adr);
            oo = strlen(sed:errmsg*adr);
            sed:errmsg[oo] = 39;
            sed:errmsg[oo + 1] = 0;
            return(18446744073709551615);
        }
        return(inst);
}

fn cyc_flag(u8 fc, u64* flags_io) {
    u64 f = load_u64_at(flags_io, 0);
    if (fc == 103) {
        f = f | 1;
    } else if (fc == 112) {
        f = f | 2;
    } else if (fc == 101) {
        f = f | 4;
    } else if (fc >= 49 && fc <= 57) {
        f = (f & 18446744073709547775) | (((u64)fc - 48) << 8);
    }
    store_u64_at(flags_io, 0, f);
}

fn nth_of(u64 flags) -> u64 {
    return((flags >> 8) & 15);
}

fn aend_of(u8* s, u64 len) -> u64 {
    return(utf8_decode(s, len));
}

fn bend_of(u8* s, u64 len) -> u64 {
    return(utf8_decode(s, len));
}

fn parse_usize_or0(u8* s, u64 len) -> u64 {
    u64 v = parse_usize_bytes(s, len);
    if (v == 18446744073709551615) {
        return(0);
    }
    return(v);
}

sect.sedtmp
    u64 ubuf = 0;
EOS

fn ubuf_tmp() -> u64 {
    if (sedtmp:ubuf == 0) {
        sedtmp:ubuf = db_new();
    }
    return(sedtmp:ubuf);
}

fn parse_script_into(u8* s, u64 len) -> u64 {
    u64 tokens = split_script(s, len);
    u64 groups = malloc(8192);
    u64 ngroups = 0;
    u64 tcount = load_u64_at((u8*)tokens, 1);
    u64 i = 0;
    u64 inst = 0;
    if (groups == 0) {
        return(0);
    }
    while (i < tcount) {
        u8* tok = (u8*)load_u64_at((u8*)load_u64_at((u8*)tokens, 0), i);
        inst = parse_instruction(tok, strlen(tok));
        if (inst == 18446744073709551615) {
            return(0);
        }
        if (load_u64_at(inst_at(inst), 10) == 26) {
            if (ngroups >= 1024) {
                set_err("unmatched '{'");
                return(0);
            }
            store_u64_at((u8*)groups, ngroups, inst);
            ngroups = ngroups + 1;
        } else if (load_u64_at(inst_at(inst), 10) == 27) {
            if (ngroups == 0) {
                set_err("unexpected '}'");
                return(0);
            }
            ngroups = ngroups - 1;
            store_u64_at(inst_at(load_u64_at((u8*)groups, ngroups)), 13, inst);
        }
        i = i + 1;
    }
    if (ngroups != 0) {
        set_err("unmatched '{'");
        return(0);
    }
    return(1);
}


// ---------- execution engine ----------
sect.sed2
    u64 subt = 0;
    u64 subr = 0;
    u64 fileb = 0;
    u64 chunkb = 0;
    u64 execout = 0;
    u64 execout2 = 0;
    u64 addr_err = 0;
EOS

fn out_write_line(u8* data, u64 len) {
    db_append(sed:cur_out, data, len);
    db_append_ch(sed:cur_out, (u8)sed:run_delim);
}

fn read_fd_all(u64 fd, u64 base) -> u64 {
    u8 buf[8192];
    u64 got = 0;
    db_clear(base);
    while (1) {
        got = sys_read(fd, buf*adr, 8192);
        if (got == 0) {
            break;
        }
        if (syscall_error(got) == 1) {
            return(0);
        }
        db_append(base, buf*adr, got);
    }
    return(1);
}

fn flush_reads2() {
    u64 q = sed:readq;
    u64 n = load_u64_at((u8*)q, 1);
    u64 i = 0;
    u64 fd = 0;
    while (i < n) {
        u8* path = (u8*)load_u64_at((u8*)load_u64_at((u8*)q, 0), i);
        fd = sys_open(path, 0, 0);
        if (syscall_error(fd) != 1) {
            if (read_fd_all(fd, sed2:fileb) == 1 && db_len(sed2:fileb) > 0 && utf8_valid_bytes(db_ptr(sed2:fileb), db_len(sed2:fileb)) == 1) {
                u64 pos = 0;
                u64 flen = db_len(sed2:fileb);
                u8* data = db_ptr(sed2:fileb);
                while (pos < flen) {
                    u64 start = pos;
                    while (pos < flen && data[pos] != sed:run_delim) {
                        pos = pos + 1;
                    }
                    out_write_line(data + start, pos - start);
                    if (pos < flen) {
                        pos = pos + 1;
                    }
                }
                if (flen > 0 && data[flen - 1] == sed:run_delim) {
                    // split_lines drops the trailing empty piece; the loop
                    // above already stopped at flen without emitting it.
                }
            }
            sys_close(fd);
        }
        i = i + 1;
    }
    store_u64_at((u8*)q, 1, 0);
}

fn flush_cycle_end2() {
    u64 q = sed:appended;
    u64 n = load_u64_at((u8*)q, 1);
    u64 i = 0;
    while (i < n) {
        u8* s = (u8*)load_u64_at((u8*)load_u64_at((u8*)q, 0), i);
        out_write_line(s, strlen(s));
        i = i + 1;
    }
    store_u64_at((u8*)q, 1, 0);
    flush_reads2();
}

fn wfile_fd(u8* path) -> u64 {
    u64 base = sed:wfiles;
    u64 n = load_u64_at((u8*)base, 1);
    u64 i = 0;
    u64 fd = 0;
    while (i < n) {
        u8* p = (u8*)load_u64_at((u8*)load_u64_at((u8*)base, 0), i * 2);
        if (strcmp(p, path) == 0) {
            return(load_u64_at((u8*)load_u64_at((u8*)base, 0), i * 2 + 1));
        }
        i = i + 1;
    }
    fd = sys_open(path, 577, 438);
    if (syscall_error(fd) == 1) {
        return(18446744073709551615);
    }
    if (n >= load_u64_at((u8*)base, 2)) {
        u64 nb = grow_arr((u8*)load_u64_at((u8*)base, 0), load_u64_at((u8*)base, 2), n + 1, 16);
        store_u64_at((u8*)base, 0, nb);
        store_u64_at((u8*)base, 2, load_u64_at((u8*)base, 2) * 2);
    }
    store_u64_at((u8*)load_u64_at((u8*)base, 0), n * 2, (u64)path);
    store_u64_at((u8*)load_u64_at((u8*)base, 0), n * 2 + 1, fd);
    store_u64_at((u8*)base, 1, n + 1);
    return(fd);
}

fn write_all_fd2(u64 fd, u8* data, u64 len) -> u64 {
    u64 off = 0;
    u64 w = 0;
    while (off < len) {
        w = sys_write(fd, data + off, len - off);
        if (syscall_error(w) == 1) {
            return(0);
        }
        off = off + w;
    }
    return(1);
}

fn addr_match_single(u64 kind, u64 x, u64 y) -> u64 {
    u8* pat = db_ptr(sed:pat);
    u64 plen = db_len(sed:pat);
    if (kind == 1) {
        if (sed:st_line == x) {
            return(1);
        }
        return(0);
    }
    if (kind == 2) {
        return(0);
    }
    if (kind == 3) {
        if (sed:st_line == sed:run_last) {
            return(1);
        }
        return(0);
    }
    if (kind == 4) {
        return(re_is_match(x, pat, plen));
    }
    if (kind == 5) {
        if (sed:st_last_re == 0) {
            sed2:addr_err = 1;
            return(0);
        }
        return(re_is_match(sed:st_last_re, pat, plen));
    }
    if (kind == 6) {
        if (x == 0) {
            if (sed:st_line % y == 0) {
                return(1);
            }
            return(0);
        }
        if (sed:st_line >= x && (sed:st_line - x) % y == 0) {
            return(1);
        }
        return(0);
    }
    return(0);
}

fn addr_match_end(u64 kind, u64 x, u64 y, u64 has_rsl, u64 rsl) -> u64 {
    if (kind == 7) {
        if (has_rsl == 1 && sed:st_line == rsl + x) {
            return(1);
        }
        return(0);
    }
    if (kind == 8) {
        if (has_rsl == 1 && sed:st_line > rsl && sed:st_line % x == 0) {
            return(1);
        }
        return(0);
    }
    return(addr_match_single(kind, x, y));
}

fn utf8_charlen_at(u8* s, u64 pos, u64 len) -> u64 {
    u8 c = 0;
    if (pos >= len) {
        return(0);
    }
    c = s[pos];
    if (c < 128) {
        return(1);
    }
    if (c >= 194 && c <= 223) {
        return(2);
    }
    if (c >= 224 && c <= 239) {
        return(3);
    }
    if (c >= 240 && c <= 244) {
        return(4);
    }
    return(1);
}

fn apply_case_append(u64 base, u8* data, u64 len, u64 transform) {
    u64 i = 0;
    u8 c = 0;
    if (transform == 85) {
        while (i < len) {
            c = data[i];
            if (c >= 97 && c <= 122) {
                c = (u8)(c - 32);
            }
            db_append_ch(base, c);
            i = i + 1;
        }
        return;
    }
    if (transform == 76) {
        while (i < len) {
            c = data[i];
            if (c >= 65 && c <= 90) {
                c = (u8)(c + 32);
            }
            db_append_ch(base, c);
            i = i + 1;
        }
        return;
    }
    db_append(base, data, len);
}

fn pop_last_cp_transform(u64 base, u64 upper) {
    u64 len = db_len(base);
    u64 i = 0;
    u8* p = null;
    u8 c = 0;
    if (len == 0) {
        return;
    }
    p = db_ptr(base);
    i = len - 1;
    while (i > 0 && (p[i] & 192) == 128) {
        i = i - 1;
    }
    if (len - i == 1) {
        c = p[i];
        if (upper == 1 && c >= 97 && c <= 122) {
            c = (u8)(c - 32);
        }
        if (upper == 0 && c >= 65 && c <= 90) {
            c = (u8)(c + 32);
        }
        store_u64_at((u8*)base, 1, i);
        db_append_ch(base, c);
        return;
    }
    store_u64_at((u8*)base, 1, i);
    db_append(base, p + i, len - i);
}

fn parse_replacement_into(u64 outb, u8* repl, u64 rlen, u64 re, u8* text, u64 tlen, u64 wa, u64 wb) {
    u64 i = 0;
    u64 transform = 0;
    u64 clen = 0;
    u64 cp = 0;
    u64 k = 0;
    u64 ngroups = load_u64_at((u8*)re, 2);
    u8* capsb = malloc((ngroups + 1) * 16);
    if (capsb == null) {
        return;
    }
    while (i < rlen) {
        clen = utf8_charlen_at(repl, i, rlen);
        if (clen == 0) {
            clen = 1;
        }
        cp = (u64)repl[i];
        if (clen > 1) {
            cp = 256;
        }
        if (cp == 92 && i + clen < rlen) {
            u64 ei = i + clen;
            u64 elen = utf8_charlen_at(repl, ei, rlen);
            u64 ecp = (u64)repl[ei];
            if (elen > 1) {
                ecp = 256;
            }
            i = ei + elen;
            if (ecp == 38 || ecp == 92) {
                db_append_ch(outb, (u8)ecp);
            } else if (ecp == 110) {
                db_append_ch(outb, 10);
            } else if (ecp == 116) {
                db_append_ch(outb, 9);
            } else if (ecp == 114) {
                db_append_ch(outb, 13);
            } else if (ecp >= 49 && ecp <= 57) {
                u64 gnum = ecp - 48;
                if (re_find_at(re, text, tlen, wa, capsb) == 1 && gnum <= ngroups) {
                    u64 ga = load_u64_at(capsb, gnum * 2);
                    u64 gb = load_u64_at(capsb, gnum * 2 + 1);
                    if (ga != 18446744073709551615) {
                        apply_case_append(outb, text + ga, gb - ga, transform);
                    }
                }
            } else if (ecp == 85) {
                transform = 85;
            } else if (ecp == 76) {
                transform = 76;
            } else if (ecp == 117) {
                pop_last_cp_transform(outb, 1);
            } else if (ecp == 108) {
                pop_last_cp_transform(outb, 0);
            } else if (ecp == 69) {
                transform = 0;
            } else {
                db_append(outb, repl + ei, elen);
            }
            k = k;
        } else if (cp == 38) {
            apply_case_append(outb, text + wa, wb - wa, transform);
            i = i + clen;
        } else {
            apply_case_append(outb, repl + i, clen, transform);
            i = i + clen;
        }
    }
    mfree(capsb);
}

fn rd32_sed(u8* p, u64 off) -> u64 {
    return((u64)p[off] | (((u64)p[off + 1]) << 8) | (((u64)p[off + 2]) << 16) | (((u64)p[off + 3]) << 24));
}

fn sed_exec_replace() {
    u64 plen = db_len(sed:pat);
    u8* pdata = db_ptr(sed:pat);
    u64 i = 0;
    u8 opipe[8];
    u8 epipe2[8];
    u64 pid = 0;
    u64 orfd = 0;
    u64 owfd = 0;
    u64 erfd = 0;
    u64 ewfd = 0;
    u8* cmdstr = null;
    u8 ebuf[8];
    u64 got = 0;
    u32 status = 0;
    u8 rbuf[8192];
    u64 n = 0;
    u8* exo = null;
    while (i < plen) {
        if (pdata[i] == 0) {
            eprint("sed: nul byte found in provided data\n");
            sed:st_exit = 1;
            return;
        }
        i = i + 1;
    }
    cmdstr = str_dup(pdata, plen);
    if (cmdstr == null) {
        return;
    }
    if (syscall_error(sys_pipe2(opipe*adr, 524288)) == 1) {
        eprint("sed: ");
        eprint(strerror(12));
        eprint(" (os error 12)\n");
        sed:st_exit = 1;
        return;
    }
    if (syscall_error(sys_pipe2(epipe2*adr, 524288)) == 1) {
        eprint("sed: ");
        eprint(strerror(12));
        eprint(" (os error 12)\n");
        sed:st_exit = 1;
        return;
    }
    orfd = rd32_sed(opipe*adr, 0);
    owfd = rd32_sed(opipe*adr, 4);
    erfd = rd32_sed(epipe2*adr, 0);
    ewfd = rd32_sed(epipe2*adr, 4);
    sed:av[0] = "sfsh";
    sed:av[1] = "-c";
    sed:av[2] = cmdstr;
    sed:av[3] = null;
    pid = sys_fork();
    if (syscall_error(pid) == 1) {
        eprint("sed: ");
        eprint(strerror(11));
        eprint(" (os error 11)\n");
        sed:st_exit = 1;
        return;
    }
    if (pid == 0) {
        sys_close(orfd);
        sys_close(erfd);
        sys_dup2(owfd, 1);
        sys_close(owfd);
        exec_search_sfsh(cmdstr, sed:st_envp, ewfd);
        sys_exit_group(127);
    }
    sys_close(owfd);
    sys_close(ewfd);
    got = sys_read(erfd, ebuf*adr, 8);
    sys_close(erfd);
    db_clear(sed2:execout);
    while (1) {
        n = sys_read(orfd, rbuf*adr, 8192);
        if (n == 0 || syscall_error(n) == 1) {
            break;
        }
        db_append(sed2:execout, rbuf*adr, n);
    }
    sys_close(orfd);
    sys_wait4(pid, status*adr, 0, 0);
    if (got == 8) {
        u64 ev = (u64)ebuf[0] | (((u64)ebuf[1]) << 8) | (((u64)ebuf[2]) << 16) | (((u64)ebuf[3]) << 24);
        u8 nb[32];
        eprint("sed: ");
        eprint(strerror(ev));
        eprint(" (os error ");
        utoa(ev, nb*adr);
        eprint(nb*adr);
        eprint(")\n");
        sed:st_exit = 1;
        return;
    }
    lossy_to_buf(sed2:execout2, db_ptr(sed2:execout), db_len(sed2:execout));
    exo = db_ptr(sed2:execout2);
    if (db_len(sed2:execout2) > 0 && exo[db_len(sed2:execout2) - 1] == 10) {
        store_u64_at((u8*)sed2:execout2, 1, db_len(sed2:execout2) - 1);
    }
    db_set(sed:pat, db_ptr(sed2:execout2), db_len(sed2:execout2));
}

fn exec_search_sfsh(u8* cmdstr, u64 envp, u64 errfd) {
    u8* path_env = null;
    u64 i = 0;
    u64 j = 0;
    u64 k = 0;
    u64 e = 0;
    u64 last_err = 2;
    u8 cand[4096];
    u8* fb[5];
    u8* sf = "sfsh";
    u64 r = 0;
    u8 eb[8];
    path_env = getenv(envp, "PATH");
    if (path_env == null) {
        path_env = "/bin:/usr/bin";
    }
    i = 0;
    while (1) {
        j = i;
        while (path_env[j] != 0 && path_env[j] != 58) {
            j = j + 1;
        }
        k = 0;
        if (j == i) {
            while (k < 4 && k < 4095) {
                cand[k] = sf[k];
                k = k + 1;
            }
        } else {
            while (i + k < j && k < 4095) {
                cand[k] = path_env[i + k];
                k = k + 1;
            }
            if (k < 4095) {
                cand[k] = 47;
                k = k + 1;
            }
            while (k < 4095 && k - (j - i) - 1 < 4) {
                cand[k] = sf[k - (j - i) - 1];
                k = k + 1;
            }
        }
        cand[k] = 0;
        r = sys_execve(cand*adr, sed:av*adr, envp);
        if (syscall_error(r) == 0) {
            sys_exit_group(0);
        }
        e = 0 - r;
        if (e == 8) {
            fb[0] = "/bin/sh";
            fb[1] = cand*adr;
            fb[2] = "-c";
            fb[3] = cmdstr;
            fb[4] = null;
            r = sys_execve("/bin/sh", fb*adr, envp);
            if (syscall_error(r) == 0) {
                sys_exit_group(0);
            }
            e = 0 - r;
        }
        last_err = e;
        if (path_env[j] == 0) {
            break;
        }
        i = j + 1;
    }
    eb[0] = (u8)(last_err & 255);
        eb[1] = (u8)((last_err >> 8) & 255);
        eb[2] = (u8)((last_err >> 16) & 255);
        eb[3] = (u8)((last_err >> 24) & 255);
        eb[4] = 0;
        eb[5] = 0;
        eb[6] = 0;
        eb[7] = 0;
    sys_write(errfd, eb*adr, 8);
    sys_exit_group(127);
}

fn do_substitute(u8* ib) {
    u64 re = load_u64_at(ib, 15);
    u64 flags = load_u64_at(ib, 14);
    u64 nth = (flags >> 8) & 15;
    u64 global = flags & 1;
    u64 finprint = (flags >> 1) & 1;
    u64 finexec = (flags >> 2) & 1;
    u64 reuse = (flags >> 3) & 1;
    u8* repl = (u8*)load_u64_at(ib, 11);
    u64 tlen = 0;
    u8* text = null;
    u64 from = 0;
    u64 count = 0;
    u64 any = 0;
    u64 ngroups = 0;
    u8* capsb = null;
    u64 a = 0;
    u64 b = 0;
    if (reuse == 1 && sed:st_last_re != 0) {
        re = sed:st_last_re;
    }
    sed:st_last_re = re;
    db_set(sed2:subt, db_ptr(sed:pat), db_len(sed:pat));
    text = db_ptr(sed2:subt);
    tlen = db_len(sed2:subt);
    db_clear(sed2:subr);
    ngroups = load_u64_at((u8*)re, 2);
    capsb = malloc((ngroups + 1) * 16);
    if (capsb == null) {
        return;
    }
    while (from <= tlen) {
        if (re_find_at(re, text, tlen, from, capsb) == 0) {
            break;
        }
        a = load_u64_at(capsb, 0);
        b = load_u64_at(capsb, 1);
        if (a == 18446744073709551615) {
            break;
        }
        if (nth > 0 && count + 1 != nth) {
            db_append(sed2:subr, text + from, b - from);
            from = b;
            count = count + 1;
            continue;
        }
        db_append(sed2:subr, text + from, a - from);
        parse_replacement_into(sed2:subr, repl, strlen(repl), re, text, tlen, a, b);
        from = b;
        count = count + 1;
        any = 1;
        if (global == 0 || (b == a && from >= tlen)) {
            break;
        }
        if (b == a) {
            if (from < tlen) {
                u64 cl = utf8_charlen_at(text, from, tlen);
                db_append(sed2:subr, text + from, cl);
                from = from + cl;
            } else {
                break;
            }
        }
    }
    if (any == 1) {
        if (from < tlen) {
            db_append(sed2:subr, text + from, tlen - from);
        }
        db_set(sed:pat, db_ptr(sed2:subr), db_len(sed2:subr));
        sed:st_subst = 1;
        if (finexec == 1) {
            sed_exec_replace();
        }
        if (finprint == 1) {
            out_write_line(db_ptr(sed:pat), db_len(sed:pat));
        }
    }
    mfree(capsb);
}

fn encode_cp_append(u64 base, u64 cp) {
    if (cp < 128) {
        db_append_ch(base, (u8)cp);
    } else if (cp < 2048) {
        db_append_ch(base, (u8)(192 | (cp >> 6)));
        db_append_ch(base, (u8)(128 | (cp & 63)));
    } else if (cp < 65536) {
        db_append_ch(base, (u8)(224 | (cp >> 12)));
        db_append_ch(base, (u8)(128 | ((cp >> 6) & 63)));
        db_append_ch(base, (u8)(128 | (cp & 63)));
    } else {
        db_append_ch(base, (u8)(240 | (cp >> 18)));
        db_append_ch(base, (u8)(128 | ((cp >> 12) & 63)));
        db_append_ch(base, (u8)(128 | ((cp >> 6) & 63)));
        db_append_ch(base, (u8)(128 | (cp & 63)));
    }
}

fn do_transliterate(u8* ib) {
    u64* src = (u64*)load_u64_at(ib, 11);
    u64* dst = (u64*)load_u64_at(ib, 12);
    u64 slen = load_u64_at(ib, 13);
    u64 dlen = load_u64_at(ib, 14);
    u64 n = utf8_decode(db_ptr(sed:pat), db_len(sed:pat));
    u64 i = 0;
    u64 k = 0;
    u64 cp = 0;
    u64 found = 0;
    db_clear(sed2:subr);
    while (i < n) {
        cp = load_u64_at((u8*)regex:dec_cps, i);
        found = 18446744073709551615;
        k = 0;
        while (k < slen) {
            if (load_u64_at((u8*)src, k) == cp) {
                found = k;
                break;
            }
            k = k + 1;
        }
        if (found != 18446744073709551615 && found < dlen) {
            encode_cp_append(sed2:subr, load_u64_at((u8*)dst, found));
        } else {
            encode_cp_append(sed2:subr, cp);
        }
        i = i + 1;
    }
    utf8_free();
    db_set(sed:pat, db_ptr(sed2:subr), db_len(sed2:subr));
}

fn write_listing(u8* text, u64 len) {
    u64 chunk = sed2:chunkb;
    u64 column = 0;
    u64 i = 0;
    u8 repr[8];
    u64 rlen = 0;
    u8 bb = 0;
    db_clear(chunk);
    while (i < len) {
        bb = text[i];
        rlen = 0;
        if (bb == 92) {
            repr[0] = 92;
            repr[1] = 92;
            rlen = 2;
        } else if (bb == 10) {
            repr[0] = 92;
            repr[1] = 110;
            rlen = 2;
        } else if (bb == 9) {
            repr[0] = 92;
            repr[1] = 116;
            rlen = 2;
        } else if (bb == 13) {
            repr[0] = 92;
            repr[1] = 114;
            rlen = 2;
        } else if (bb == 7) {
            repr[0] = 92;
            repr[1] = 97;
            rlen = 2;
        } else if (bb == 8) {
            repr[0] = 92;
            repr[1] = 98;
            rlen = 2;
        } else if (bb == 12) {
            repr[0] = 92;
            repr[1] = 102;
            rlen = 2;
        } else if (bb == 11) {
            repr[0] = 92;
            repr[1] = 118;
            rlen = 2;
        } else if (bb >= 32 && bb <= 126) {
            repr[0] = bb;
            rlen = 1;
        } else {
            repr[0] = 92;
            repr[1] = (u8)(48 + ((bb >> 6) & 7));
            repr[2] = (u8)(48 + ((bb >> 3) & 7));
            repr[3] = (u8)(48 + (bb & 7));
            rlen = 4;
        }
        if (column + rlen >= 70) {
            db_append_ch(chunk, 92);
            out_write_line(db_ptr(chunk), db_len(chunk));
            db_clear(chunk);
            column = 0;
        }
        db_append(chunk, repr*adr, rlen);
        column = column + rlen;
        i = i + 1;
    }
    db_append_ch(chunk, 36);
    out_write_line(db_ptr(chunk), db_len(chunk));
}

fn find_label(u8* name) -> u64 {
    u64 i = 0;
    while (i < sed:inst_len) {
        u8* ib = inst_at(i);
        if (load_u64_at(ib, 10) == 25) {
            u8* l = (u8*)load_u64_at(ib, 11);
            if (l != null && strcmp(l, name) == 0) {
                return(i);
            }
        }
        i = i + 1;
    }
    return(18446744073709551615);
}

fn line_slice(u64 idx, u64* off_out*o, u64* len_out*o) {
    u8* lines = (u8*)sed:run_lines;
    off_out = load_u64_at(lines, idx * 2);
    len_out = load_u64_at(lines, idx * 2 + 1);
}

fn run_script2() {
    u64 pc = 0;
    u8* ib = null;
    u64 skind = 0;
    u64 sx = 0;
    u64 sy = 0;
    u64 ekind = 0;
    u64 ex = 0;
    u64 ey = 0;
    u64 hit = 0;
    u64 range_final = 0;
    u64 run = 0;
    u64 cmd = 0;
    u64 zero_start = 0;
    u64 start_hit = 0;
    u64 end_hit = 0;
    u64 target = 0;
    u64 taken = 0;
    u64 fd = 0;
    u64 nlpos = 18446744073709551615;
    u64 i = 0;
    u64 loff = 0;
    u64 llen2 = 0;
    u8 nb[32];
    u8* patp = null;
    u8 dl[1];
    u8* lines_base = null;
    u8* lp = null;
    while (pc < sed:inst_len && sed:st_quit == 0) {
        ib = inst_at(pc);
        range_final = 0;
        sed2:addr_err = 0;
        skind = load_u64_at(ib, 0);
        sx = load_u64_at(ib, 1);
        sy = load_u64_at(ib, 2);
        ekind = load_u64_at(ib, 3);
        ex = load_u64_at(ib, 4);
        ey = load_u64_at(ib, 5);
        cmd = load_u64_at(ib, 10);
        if (skind == 0) {
            hit = 1;
        } else if (ekind == 0) {
            hit = addr_match_single(skind, sx, sy);
            if (sed2:addr_err == 1) {
                eprint("sed: no previous regular expression\n");
                sed:st_exit = 1;
                sed:st_quit = 1;
                return;
            }
        } else {
            if (load_u64_at(ib, 7) == 1) {
                end_hit = addr_match_end(ekind, ex, ey, load_u64_at(ib, 8), load_u64_at(ib, 9));
                if (sed2:addr_err == 1) {
                    eprint("sed: no previous regular expression\n");
                    sed:st_exit = 1;
                    sed:st_quit = 1;
                    return;
                }
                if (end_hit == 1) {
                    store_u64_at(ib, 7, 0);
                    store_u64_at(ib, 8, 0);
                }
                range_final = end_hit;
                hit = 1;
            } else {
                zero_start = 0;
                if (skind == 2) {
                    zero_start = 1;
                }
                start_hit = 0;
                if (zero_start == 1 && sed:st_line == 1) {
                    start_hit = 1;
                } else {
                    start_hit = addr_match_single(skind, sx, sy);
                    if (sed2:addr_err == 1) {
                        eprint("sed: no previous regular expression\n");
                        sed:st_exit = 1;
                        sed:st_quit = 1;
                        return;
                    }
                }
                if (start_hit == 1) {
                    if (zero_start == 1) {
                        if (sed:st_line > 0) {
                            store_u64_at(ib, 9, sed:st_line - 1);
                        } else {
                            store_u64_at(ib, 9, 0);
                        }
                    } else {
                        store_u64_at(ib, 9, sed:st_line);
                    }
                    store_u64_at(ib, 8, 1);
                    end_hit = addr_match_end(ekind, ex, ey, 1, load_u64_at(ib, 9));
                    if (sed2:addr_err == 1) {
                        eprint("sed: no previous regular expression\n");
                        sed:st_exit = 1;
                        sed:st_quit = 1;
                        return;
                    }
                    if (end_hit == 1) {
                        store_u64_at(ib, 7, 0);
                        store_u64_at(ib, 8, 0);
                    } else {
                        store_u64_at(ib, 7, 1);
                    }
                    range_final = end_hit;
                    hit = 1;
                } else {
                    hit = 0;
                }
            }
        }
        run = hit;
        if (load_u64_at(ib, 6) == 1) {
            run = 1 - hit;
        }
        if (run == 0) {
            if (cmd == 26) {
                pc = load_u64_at(ib, 13) + 1;
                continue;
            }
            pc = pc + 1;
            continue;
        }
        if (cmd == 0) {
            do_substitute(ib);
        } else if (cmd == 1) {
            flush_cycle_end2();
            sed:st_auto = 0;
            return;
        } else if (cmd == 2) {
            nlpos = 18446744073709551615;
            i = 0;
            patp = db_ptr(sed:pat);
            while (i < db_len(sed:pat)) {
                if (patp[i] == 10) {
                    nlpos = i;
                    break;
                }
                i = i + 1;
            }
            if (nlpos != 18446744073709551615) {
                db_set(sed:pat, db_ptr(sed:pat) + nlpos + 1, db_len(sed:pat) - nlpos - 1);
                sed:st_restart = 1;
                sed:st_auto = 0;
                return;
            }
            flush_cycle_end2();
            sed:st_auto = 0;
            return;
        } else if (cmd == 3) {
            out_write_line(db_ptr(sed:pat), db_len(sed:pat));
        } else if (cmd == 4) {
            nlpos = db_len(sed:pat);
            i = 0;
            patp = db_ptr(sed:pat);
            while (i < db_len(sed:pat)) {
                if (patp[i] == 10) {
                    nlpos = i;
                    break;
                }
                i = i + 1;
            }
            out_write_line(db_ptr(sed:pat), nlpos);
        } else if (cmd == 5) {
            q_push(sed:appended, load_u64_at(ib, 11));
        } else if (cmd == 6) {
            u8* s = (u8*)load_u64_at(ib, 11);
            out_write_line(s, strlen(s));
        } else if (cmd == 7) {
            u64 defer = 0;
            if (load_u64_at(ib, 6) == 0 && ekind != 0 && range_final == 0) {
                defer = 1;
            }
            if (defer == 0) {
                u8* s = (u8*)load_u64_at(ib, 11);
                out_write_line(s, strlen(s));
            }
            flush_cycle_end2();
            sed:st_auto = 0;
            return;
        } else if (cmd == 8) {
            q_push(sed:readq, load_u64_at(ib, 11));
        } else if (cmd == 9) {
            fd = wfile_fd((u8*)load_u64_at(ib, 11));
            if (fd == 18446744073709551615) {
                sed:st_fatal = 1;
                return;
            }
            if (write_all_fd2(fd, db_ptr(sed:pat), db_len(sed:pat)) == 0) {
                sed:st_fatal = 1;
                return;
            }
            dl[0] = (u8)sed:run_delim;
            if (write_all_fd2(fd, dl*adr, 1) == 0) {
                sed:st_fatal = 1;
                return;
            }
        } else if (cmd == 10) {
            nlpos = db_len(sed:pat);
            i = 0;
            patp = db_ptr(sed:pat);
            while (i < db_len(sed:pat)) {
                if (patp[i] == 10) {
                    nlpos = i;
                    break;
                }
                i = i + 1;
            }
            fd = wfile_fd((u8*)load_u64_at(ib, 11));
            if (fd == 18446744073709551615) {
                sed:st_fatal = 1;
                return;
            }
            if (write_all_fd2(fd, db_ptr(sed:pat), nlpos) == 0) {
                sed:st_fatal = 1;
                return;
            }
            dl[0] = (u8)sed:run_delim;
            if (write_all_fd2(fd, dl*adr, 1) == 0) {
                sed:st_fatal = 1;
                return;
            }
        } else if (cmd == 11) {
            do_transliterate(ib);
        } else if (cmd == 12) {
            db_clear(sed:pat);
        } else if (cmd == 13) {
            utoa(sed:st_line, nb*adr);
            out_write_line(nb*adr, strlen(nb*adr));
        } else if (cmd == 14) {
            sed:st_exit = load_u64_at(ib, 13);
            if (sed:run_quiet == 0 && sed:st_auto == 1) {
                out_write_line(db_ptr(sed:pat), db_len(sed:pat));
            }
            flush_cycle_end2();
            sed:st_auto = 0;
            sed:st_quit = 1;
        } else if (cmd == 15) {
            if (sed:run_quiet == 0) {
                out_write_line(db_ptr(sed:pat), db_len(sed:pat));
            }
            flush_cycle_end2();
            if (sed:run_idx + 1 >= sed:run_nlines) {
                sed:st_auto = 0;
                return;
            }
            sed:run_idx = sed:run_idx + 1;
            sed:st_line = sed:st_line + 1;
            line_slice(sed:run_idx, loff*adr, llen2*adr);
            lines_base = (u8*)sed:run_lines;
            lp = (u8*)load_u64_at(lines_base, sed:run_idx * 2);
            db_set(sed:pat, lp, llen2);
            sed:st_subst = 0;
        } else if (cmd == 16) {
            if (sed:run_idx + 1 >= sed:run_nlines) {
                if (sed:run_quiet == 0) {
                    out_write_line(db_ptr(sed:pat), db_len(sed:pat));
                }
                sed:st_auto = 0;
                return;
            }
            sed:run_idx = sed:run_idx + 1;
            sed:st_line = sed:st_line + 1;
            db_append_ch(sed:pat, 10);
            line_slice(sed:run_idx, loff*adr, llen2*adr);
            lines_base = (u8*)sed:run_lines;
            lp = (u8*)load_u64_at(lines_base, sed:run_idx * 2);
            db_append(sed:pat, lp, llen2);
            sed:st_subst = 0;
        } else if (cmd == 17) {
            if (load_u64_at(ib, 13) == 1) {
                db_append_ch(sed:hold, 10);
                db_append(sed:hold, db_ptr(sed:pat), db_len(sed:pat));
            } else {
                db_set(sed:hold, db_ptr(sed:pat), db_len(sed:pat));
            }
        } else if (cmd == 18) {
            if (load_u64_at(ib, 13) == 1) {
                db_append_ch(sed:pat, 10);
                db_append(sed:pat, db_ptr(sed:hold), db_len(sed:hold));
            } else {
                db_set(sed:pat, db_ptr(sed:hold), db_len(sed:hold));
            }
        } else if (cmd == 19) {
            u64 t = sed:pat;
            sed:pat = sed:hold;
            sed:hold = t;
        } else if (cmd == 20) {
            if (sed:run_filename != 0) {
                out_write_line((u8*)sed:run_filename, strlen((u8*)sed:run_filename));
            } else {
                out_write_line("-", 1);
            }
        } else if (cmd == 21) {
            write_listing(db_ptr(sed:pat), db_len(sed:pat));
        } else if (cmd == 22 || cmd == 23 || cmd == 24) {
            if (cmd == 22) {
                taken = 1;
            } else if (cmd == 23) {
                taken = sed:st_subst;
                sed:st_subst = 0;
            } else {
                taken = 1 - sed:st_subst;
                sed:st_subst = 0;
            }
            if (taken == 1) {
                if (load_u64_at(ib, 13) == 1) {
                    target = find_label((u8*)load_u64_at(ib, 11));
                    if (target != 18446744073709551615) {
                        pc = target;
                        continue;
                    }
                } else {
                    pc = sed:inst_len;
                    continue;
                }
            }
        } else {
        }
        pc = pc + 1;
    }
}

fn new_state2() {
    u64 base = sed:wfiles;
    u64 n = load_u64_at((u8*)base, 1);
    u64 i = 0;
    while (i < n) {
        sys_close(load_u64_at((u8*)load_u64_at((u8*)base, 0), i * 2 + 1));
        i = i + 1;
    }
    store_u64_at((u8*)base, 1, 0);
    db_clear(sed:pat);
    db_clear(sed:hold);
    sed:st_line = 0;
    sed:st_last_re = 0;
    sed:st_subst = 0;
    sed:st_quit = 0;
    sed:st_exit = 0;
    sed:st_auto = 1;
    sed:st_restart = 0;
    sed:st_fatal = 0;
    store_u64_at((u8*)sed:appended, 1, 0);
    store_u64_at((u8*)sed:readq, 1, 0);
}

fn reset_address_state2() {
    u64 i = 0;
    while (i < sed:inst_len) {
        store_u64_at(inst_at(i), 7, 0);
        store_u64_at(inst_at(i), 8, 0);
        i = i + 1;
    }
}

fn process_file2(u64 lines_ptr, u64 nlines, u64 last, u64 base, u64 filename) {
    sed:run_lines = lines_ptr;
    sed:run_nlines = nlines;
    sed:run_last = last;
    sed:run_filename = filename;
    sed:run_idx = 0;
    sed:st_fatal = 0;
    while (sed:run_idx < nlines) {
        u8* lines_base = (u8*)lines_ptr;
        if (sed:st_restart == 0) {
            u8* lp = (u8*)load_u64_at(lines_base, sed:run_idx * 2);
            u64 ll = load_u64_at(lines_base, sed:run_idx * 2 + 1);
            db_set(sed:pat, lp, ll);
            sed:st_line = base + sed:run_idx + 1;
            sed:st_subst = 0;
        }
        sed:st_restart = 0;
        sed:st_auto = 1;
        run_script2();
        if (sed:st_fatal == 1) {
            return;
        }
        if (sed:st_quit == 1) {
            break;
        }
        if (sed:st_restart == 1) {
            continue;
        }
        if (sed:run_quiet == 0 && sed:st_auto == 1) {
            out_write_line(db_ptr(sed:pat), db_len(sed:pat));
        }
        flush_cycle_end2();
        sed:run_idx = sed:run_idx + 1;
    }
}

// ---------- main ----------
fn write_stdout_all(u8* data, u64 len) {
    u64 off = 0;
    u64 w = 0;
    while (off < len) {
        w = sys_write(1, data + off, len - off);
        if (syscall_error(w) == 1) {
            return;
        }
        off = off + w;
    }
}

fn read_file_to_db(u8* path, u64 base, u64* err_out*o) -> u64 {
    u64 fd = sys_open(path, 0, 0);
    if (syscall_error(fd) == 1) {
        err_out = 0 - fd;
        return(0);
    }
    if (read_fd_all(fd, base) == 0) {
        sys_close(fd);
        err_out = 5;
        return(0);
    }
    sys_close(fd);
    err_out = 0;
    return(1);
}

fn split_lines_pairs(u8* data, u64 len, u8 delim, u64* count_out*o) -> u64 {
    u64 count = 0;
    u64 i = 0;
    u8* pairs = null;
    u64 start = 0;
    u64 idx = 0;
    if (len == 0) {
        count_out = 0;
        return(0);
    }
    count = 1;
    i = 0;
    while (i < len) {
        if (data[i] == delim) {
            count = count + 1;
        }
        i = i + 1;
    }
    if (data[len - 1] == delim) {
        count = count - 1;
    }
    pairs = malloc(count * 16 + 16);
    if (pairs == null) {
        count_out = 0;
        return(0);
    }
    start = 0;
    i = 0;
    while (i < len && idx < count) {
        if (data[i] == delim) {
            store_u64_at(pairs, idx * 2, (u64)(data + start));
            store_u64_at(pairs, idx * 2 + 1, i - start);
            idx = idx + 1;
            start = i + 1;
        }
        i = i + 1;
    }
    if (idx < count) {
        store_u64_at(pairs, idx * 2, (u64)(data + start));
        store_u64_at(pairs, idx * 2 + 1, len - start);
        idx = idx + 1;
    }
    count_out = count;
    return((u64)pairs);
}

fn fs_write_all(u8* path, u8* data, u64 len) -> u64 {
    u64 fd = sys_open(path, 577, 438);
    u64 r = 0;
    if (syscall_error(fd) == 1) {
        return(0 - fd);
    }
    if (write_all_fd2(fd, data, len) == 0) {
        sys_close(fd);
        return(5);
    }
    r = sys_close(fd);
    r = r;
    return(0);
}

fn print_write_error(u8* path, u64 e) {
    u8 what[1024];
    u64 o = 0;
    u8* pre = "couldn't write ";
    u64 i = 0;
    while (pre[i] != 0) {
        what[o] = pre[i];
        o = o + 1;
        i = i + 1;
    }
    i = 0;
    while (path[i] != 0 && o < 1000) {
        what[o] = path[i];
        o = o + 1;
        i = i + 1;
    }
    what[o] = 0;
    print_os_error(what*adr, e);
}

fn usage_open_error(u8* path, u64 e) {
    u8* es = null;
    u8* mid = null;
    u8 msg[1200];
    u64 o = 0;
    u64 i = 0;
    u8* pre = "couldn't open file ";
    u8 nb[32];
    while (pre[i] != 0) {
        msg[o] = pre[i];
        o = o + 1;
        i = i + 1;
    }
    i = 0;
    while (path[i] != 0 && o < 900) {
        msg[o] = path[i];
        o = o + 1;
        i = i + 1;
    }
    msg[o] = 58;
    o = o + 1;
    msg[o] = 32;
    o = o + 1;
    es = strerror(e);
    i = 0;
        while (es[i] != 0) {
            msg[o] = es[i];
            o = o + 1;
            i = i + 1;
        }
    mid = " (os error ";
    i = 0;
        while (mid[i] != 0) {
            msg[o] = mid[i];
            o = o + 1;
            i = i + 1;
        }
    utoa(e, nb*adr);
    i = 0;
    while (nb[i] != 0) {
        msg[o] = nb[i];
        o = o + 1;
        i = i + 1;
    }
    msg[o] = 41;
    o = o + 1;
    msg[o] = 0;
    usage_exit(msg*adr);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 i = 1;
    u8* a = null;
    u64 done = 0;
    u64 k = 0;
    u64 alen = 0;
    u8 msg[128];
    u64 scripts_q = 0;
    u64 sfiles_q = 0;
    u64 files_q = 0;
    u8* v = null;
    u64 vlen = 0;
    u8* dp = null;
    u8* help = null;
    u64 fi = 0;
    u64 fn2 = 0;
    u64 si = 0;
    u64 sn = 0;
    u64 separate = 0;
    u64 delim = 0;
    u8* inputs = null;
    u64 inputs_cap = 0;
    u64 ninputs = 0;
    u64 total_lines = 0;
    u64 base = 0;
    u64 fidx = 0;
    u64 last = 0;
    u64 stream_base = 0;
    u8* es = null;
    u8* mid = null;
    u8* suf = null;
    u8* ld2 = null;
    u64 ll2 = 0;
    u8* orig_path = null;
    u64 werr = 0;
    u64 pairs = 0;
    u64 nlines = 0;
    u8* data = null;
    u64 dlen = 0;
    u8* iname = null;
    u8* idata = null;
    u64 ilen = 0;
    u8* backup = null;
    mem_init(1073741824);
    scripts_q = q_new();
    sfiles_q = q_new();
    files_q = q_new();
    sed:st_envp = envp;
    sed:scripts_ptr = scripts_q;
    sed:scripts_len = 0;
    sed:scripts_cap = 0;
    sed:sfiles_ptr = sfiles_q;
    sed:sfiles_len = 0;
    sed:sfiles_cap = 0;
    sed:files_ptr = files_q;
    sed:files_len = 0;
    sed:files_cap = 0;
    sed:pat = db_new();
    sed:hold = db_new();
    sed:outb = db_new();
    sed:editb = db_new();
    sed:cur_out = sed:outb;
    sed:appended = q_new();
    sed:readq = q_new();
    sed:wfiles = q_new();
    sed2:subt = db_new();
    sed2:subr = db_new();
    sed2:fileb = db_new();
    sed2:chunkb = db_new();
    sed2:execout = db_new();
    sed2:execout2 = db_new();
    while (i < argc && done == 0) {
        a = get_arg(argv, i);
        alen = strlen(a);
        if (strcmp(a, "--") == 0) {
            i = i + 1;
            while (i < argc) {
                q_push(files_q, (u64)str_dup(get_arg(argv, i), strlen(get_arg(argv, i))));
                i = i + 1;
            }
            done = 1;
            break;
        }
        if (strcmp(a, "--help") == 0) {
            help = "Usage: sed [OPTION]... {script} [input-file]...\n-n, --quiet, --silent     suppress automatic printing of pattern space\n-e script, --expression=script\nadd the script to the commands to be executed\n-f file, --file=file      add script file contents to the commands\n-i[SUFFIX], --in-place[=SUFFIX]\nedit files in place\n-s, --separate            consider files as separate rather than as a single\n";
            write_stdout_all(help, strlen(help));
            help = "continuous long stream\n-E, -r, --regexp-extended use extended regular expressions\n-z, --null-data           separate lines by NUL bytes\n--help                display this help and exit\n--version             output version information and exit\n\n";
            write_stdout_all(help, strlen(help));
            return(0);
        }
        if (strcmp(a, "--version") == 0) {
            write_stdout_all("sed (sfc coreutils) 1.6.0\n", 26);
            return(0);
        }
        if (strcmp(a, "-n") == 0 || strcmp(a, "--quiet") == 0 || strcmp(a, "--silent") == 0) {
            sed:opt_quiet = 1;
        } else if (strcmp(a, "-e") == 0 || strcmp(a, "--expression") == 0) {
            i = i + 1;
            if (i >= argc) {
                usage_exit("option requires an argument -- 'e'");
            }
            v = get_arg(argv, i);
            q_push(scripts_q, (u64)str_dup(v, strlen(v)));
        } else if (strcmp(a, "-f") == 0 || strcmp(a, "--file") == 0) {
            i = i + 1;
            if (i >= argc) {
                usage_exit("option requires an argument -- 'f'");
            }
            v = get_arg(argv, i);
            q_push(sfiles_q, (u64)str_dup(v, strlen(v)));
        } else if (strcmp(a, "-E") == 0 || strcmp(a, "-r") == 0 || strcmp(a, "--regexp-extended") == 0) {
            sed:opt_extended = 1;
        } else if (strcmp(a, "-z") == 0 || strcmp(a, "--null-data") == 0) {
            sed:opt_nulldata = 1;
        } else if (strcmp(a, "-s") == 0 || strcmp(a, "--separate") == 0) {
            sed:opt_separate = 1;
        } else if (strcmp(a, "-i") == 0 || strcmp(a, "--in-place") == 0) {
            sed:opt_inplace = 1;
            sed:opt_suffix_present = 0;
            sed:opt_suffix = 0;
            if (i + 1 < argc) {
                u8* nxt = get_arg(argv, i + 1);
                if (nxt[0] == 46) {
                    i = i + 1;
                    sed:opt_suffix_present = 1;
                    sed:opt_suffix = (u64)str_dup(nxt, strlen(nxt));
                }
            }
        } else if (strcmp(a, "--in-place=SUFFIX") == 0) {
            sed:opt_inplace = 1;
            sed:opt_suffix_present = 1;
            sed:opt_suffix = (u64)str_dup("", 0);
        } else if (alen >= 13 && strncmp(a, "--expression=", 13) == 0) {
            q_push(scripts_q, (u64)str_dup(a + 13, alen - 13));
        } else if (alen >= 7 && strncmp(a, "--file=", 7) == 0) {
            q_push(sfiles_q, (u64)str_dup(a + 7, alen - 7));
        } else if (alen > 2 && a[0] == 45 && a[1] == 105) {
            sed:opt_inplace = 1;
            sed:opt_suffix_present = 1;
            sed:opt_suffix = (u64)str_dup(a + 2, alen - 2);
        } else if (alen > 1 && a[0] == 45) {
            k = 1;
            while (k < alen) {
                if (a[k] == 110) {
                    sed:opt_quiet = 1;
                } else if (a[k] == 69 || a[k] == 114) {
                    sed:opt_extended = 1;
                } else if (a[k] == 122) {
                    sed:opt_nulldata = 1;
                } else if (a[k] == 115) {
                    sed:opt_separate = 1;
                } else if (a[k] == 105) {
                    sed:opt_inplace = 1;
                    if (k + 1 < alen) {
                        sed:opt_suffix_present = 1;
                        sed:opt_suffix = (u64)str_dup(a + k + 1, alen - k - 1);
                    } else {
                        sed:opt_suffix_present = 0;
                        sed:opt_suffix = 0;
                    }
                    break;
                } else if (a[k] == 101 || a[k] == 102) {
                    if (k + 1 < alen) {
                        if (a[k] == 101) {
                            q_push(scripts_q, (u64)str_dup(a + k + 1, alen - k - 1));
                        } else {
                            q_push(sfiles_q, (u64)str_dup(a + k + 1, alen - k - 1));
                        }
                    } else {
                        i = i + 1;
                        if (i >= argc) {
                            usage_exit("option requires an argument");
                        }
                        v = get_arg(argv, i);
                        if (a[k] == 101) {
                            q_push(scripts_q, (u64)str_dup(v, strlen(v)));
                        } else {
                            q_push(sfiles_q, (u64)str_dup(v, strlen(v)));
                        }
                    }
                    break;
                } else {
                    msg[0] = 105;
                    msg[1] = 110;
                    msg[2] = 118;
                    msg[3] = 97;
                    msg[4] = 108;
                    msg[5] = 105;
                    msg[6] = 100;
                    msg[7] = 32;
                    msg[8] = 111;
                    msg[9] = 112;
                    msg[10] = 116;
                    msg[11] = 105;
                    msg[12] = 111;
                    msg[13] = 110;
                    msg[14] = 32;
                    msg[15] = 45;
                    msg[16] = 45;
                    msg[17] = 32;
                    msg[18] = 39;
                    msg[19] = a[k];
                    msg[20] = 39;
                    msg[21] = 0;
                    usage_exit(msg*adr);
                }
                k = k + 1;
            }
        } else {
            if (load_u64_at((u8*)scripts_q, 1) == 0 && load_u64_at((u8*)sfiles_q, 1) == 0) {
                q_push(scripts_q, (u64)str_dup(a, alen));
            } else {
                q_push(files_q, (u64)str_dup(a, alen));
            }
        }
        i = i + 1;
    }
    fi = 0;
    fn2 = load_u64_at((u8*)sfiles_q, 1);
    while (fi < fn2) {
        u8* path = (u8*)load_u64_at((u8*)load_u64_at((u8*)sfiles_q, 0), fi);
        u64 errv = 0;
        u64 sdb = db_new();
            if (read_file_to_db(path, sdb, errv*adr) == 0) {
                usage_open_error(path, errv);
            }
            if (utf8_valid_bytes(db_ptr(sdb), db_len(sdb)) == 0) {
                u8 m2[1200];
                u64 o = 0;
                u8* pre = "couldn't open file ";
                u64 kk = 0;
                while (pre[kk] != 0) {
                    m2[o] = pre[kk];
                    o = o + 1;
                    kk = kk + 1;
                }
                kk = 0;
                while (path[kk] != 0 && o < 1000) {
                    m2[o] = path[kk];
                    o = o + 1;
                    kk = kk + 1;
                }
                suf = ": stream did not contain valid UTF-8";
                kk = 0;
                while (suf[kk] != 0) {
                    m2[o] = suf[kk];
                    o = o + 1;
                    kk = kk + 1;
                }
                m2[o] = 0;
                usage_exit(m2*adr);
            }
            q_push(scripts_q, (u64)db_ptr(sdb));
            sed:scripts_ptr = scripts_q;
            fi = fi + 1;
        }
    if (load_u64_at((u8*)scripts_q, 1) == 0) {
        usage_exit("no script specified");
    }
    sed:inst_ptr = (u64)malloc(1024 * 128);
    sed:inst_cap = 1024;
    sed:inst_len = 0;
    si = 0;
    sn = load_u64_at((u8*)scripts_q, 1);
    while (si < sn) {
            u8* sc = (u8*)load_u64_at((u8*)load_u64_at((u8*)scripts_q, 0), si);
            if (parse_script_into(sc, strlen(sc)) == 0) {
                usage_exit(sed:errmsg*adr);
            }
            si = si + 1;
        }
    sed:run_delim = 10;
    if (sed:opt_nulldata == 1) {
        sed:run_delim = 0;
    }
    sed:run_quiet = sed:opt_quiet;
    separate = sed:opt_separate;
    delim = sed:run_delim;
    inputs = malloc(64 * 40);
    inputs_cap = 64;
    ninputs = 0;
    total_lines = 0;
    base = 0;
    fidx = 0;
        if (sed:opt_inplace == 1) {
            separate = 1;
        }
        if (load_u64_at((u8*)files_q, 1) == 0) {
            u64 sdb = db_new();
            read_fd_all(0, sdb);
            if (utf8_valid_bytes(db_ptr(sdb), db_len(sdb)) == 0) {
                db_clear(sdb);
            }
            if (inputs == null) {
                return(1);
            }
            store_u64_at(inputs, 0, 0);
            store_u64_at(inputs, 1, (u64)db_ptr(sdb));
            store_u64_at(inputs, 2, db_len(sdb));
            ninputs = 1;
        } else {
            u64 fn2 = load_u64_at((u8*)files_q, 1);
            while (fidx < fn2) {
                u8* path = (u8*)load_u64_at((u8*)load_u64_at((u8*)files_q, 0), fidx);
                u64 errv = 0;
                u64 sdb = db_new();
                if (read_file_to_db(path, sdb, errv*adr) == 0) {
                    u8 m3[1200];
                    u64 o = 0;
                    u64 kk = 0;
                    u8* pre = "sed: couldn't read ";
                    u8 nb2[32];
                    while (pre[kk] != 0) {
                        m3[o] = pre[kk];
                        o = o + 1;
                        kk = kk + 1;
                    }
                    kk = 0;
                    while (path[kk] != 0 && o < 900) {
                        m3[o] = path[kk];
                        o = o + 1;
                        kk = kk + 1;
                    }
                    m3[o] = 58;
                    o = o + 1;
                    m3[o] = 32;
                    o = o + 1;
                    es = strerror(errv);
                    kk = 0;
                    while (es[kk] != 0) {
                        m3[o] = es[kk];
                        o = o + 1;
                        kk = kk + 1;
                    }
                    mid = " (os error ";
                    kk = 0;
                    while (mid[kk] != 0) {
                        m3[o] = mid[kk];
                        o = o + 1;
                        kk = kk + 1;
                    }
                    utoa(errv, nb2*adr);
                    kk = 0;
                    while (nb2[kk] != 0) {
                        m3[o] = nb2[kk];
                        o = o + 1;
                        kk = kk + 1;
                    }
                    m3[o] = 41;
                    o = o + 1;
                    m3[o] = 10;
                    o = o + 1;
                    write_all_fd2(2, m3*adr, o);
                    sys_exit_group(1);
                }
                if (utf8_valid_bytes(db_ptr(sdb), db_len(sdb)) == 0) {
                    u8 m3[1200];
                    u64 o = 0;
                    u64 kk = 0;
                    u8* pre = "sed: couldn't read ";
                    while (pre[kk] != 0) {
                        m3[o] = pre[kk];
                        o = o + 1;
                        kk = kk + 1;
                    }
                    kk = 0;
                    while (path[kk] != 0 && o < 900) {
                        m3[o] = path[kk];
                        o = o + 1;
                        kk = kk + 1;
                    }
                    suf = ": stream did not contain valid UTF-8\n";
                    kk = 0;
                    while (suf[kk] != 0) {
                        m3[o] = suf[kk];
                        o = o + 1;
                        kk = kk + 1;
                    }
                    write_all_fd2(2, m3*adr, o);
                    sys_exit_group(1);
                }
                if (ninputs >= inputs_cap) {
                    u64 nb2 = grow_arr(inputs, inputs_cap, ninputs + 1, 40);
                    inputs = (u8*)nb2;
                    inputs_cap = inputs_cap * 2;
                }
                store_u64_at(inputs, ninputs * 5, (u64)path);
                store_u64_at(inputs, ninputs * 5 + 1, (u64)db_ptr(sdb));
                store_u64_at(inputs, ninputs * 5 + 2, db_len(sdb));
                ninputs = ninputs + 1;
                fidx = fidx + 1;
            }
        }
        fidx = 0;
        while (fidx < ninputs) {
            data = (u8*)load_u64_at(inputs, fidx * 5 + 1);
            dlen = load_u64_at(inputs, fidx * 5 + 2);
            nlines = 0;
            pairs = split_lines_pairs(data, dlen, (u8)delim, nlines*adr);
            store_u64_at(inputs, fidx * 5 + 3, pairs);
            store_u64_at(inputs, fidx * 5 + 4, nlines);
            total_lines = total_lines + nlines;
            fidx = fidx + 1;
        }
        new_state2();
        fidx = 0;
        base = 0;
        while (fidx < ninputs) {
            pairs = load_u64_at(inputs, fidx * 5 + 3);
            nlines = load_u64_at(inputs, fidx * 5 + 4);
            if (sed:st_quit == 1) {
                break;
            }
            if (separate == 1) {
                new_state2();
                reset_address_state2();
            }
            last = total_lines;
            stream_base = base;
                if (separate == 1) {
                    last = nlines;
                    stream_base = 0;
                }
                if (sed:opt_inplace == 1) {
                    iname = (u8*)load_u64_at(inputs, fidx * 5);
                    idata = (u8*)load_u64_at(inputs, fidx * 5 + 1);
                    ilen = load_u64_at(inputs, fidx * 5 + 2);
                    sed:cur_out = sed:editb;
                    db_clear(sed:editb);
                    process_file2(pairs, nlines, last, stream_base, (u64)iname);
                    sed:cur_out = sed:outb;
                    dp = db_ptr(sed:editb);
                    if (delim == 0 && ilen > 0 && idata[ilen - 1] != 0 && db_len(sed:editb) > 0 && dp[db_len(sed:editb) - 1] == 0) {
                        store_u64_at((u8*)sed:editb, 1, db_len(sed:editb) - 1);
                    }
                    orig_path = iname;
                    if (orig_path == null) {
                        orig_path = "-";
                    }
                    if (sed:opt_suffix_present == 1) {
                        suf = (u8*)sed:opt_suffix;
                        backup = make_backup_name(orig_path, suf);
                        werr = fs_write_all(backup, idata, ilen);
                        if (werr != 0) {
                            print_write_error(backup, werr);
                        }
                    }
                    werr = fs_write_all(orig_path, db_ptr(sed:editb), db_len(sed:editb));
                    if (werr != 0) {
                        print_write_error(orig_path, werr);
                    }
                } else {
                    sed:cur_out = sed:outb;
                    process_file2(pairs, nlines, last, stream_base, load_u64_at(inputs, fidx * 5));
                }
            base = base + nlines;
            fidx = fidx + 1;
        }
        dp = db_ptr(sed:outb);
        if (delim == 0 && ninputs > 0 && db_len(sed:outb) > 0 && dp[db_len(sed:outb) - 1] == 0) {
            ld2 = (u8*)load_u64_at(inputs, (ninputs - 1) * 5 + 1);
            ll2 = load_u64_at(inputs, (ninputs - 1) * 5 + 2);
            if (ll2 == 0 || ld2[ll2 - 1] != 0) {
                store_u64_at((u8*)sed:outb, 1, db_len(sed:outb) - 1);
            }
        }
        write_stdout_all(db_ptr(sed:outb), db_len(sed:outb));
        if (sed:st_exit != 0) {
            return(sed:st_exit);
        }
        return(0);
}

fn make_backup_name(u8* orig, u8* suffix) -> u8* {
    u64 olen = strlen(orig);
    u64 slen = strlen(suffix);
    u64 i = 0;
    u64 has_star = 0;
    u64 slash = 18446744073709551615;
    u8* out = null;
    u64 o = 0;
    u64 k = 0;
    u64 j = 0;
    while (i < slen) {
        if (suffix[i] == 42) {
            has_star = 1;
        }
        i = i + 1;
    }
    if (has_star == 1) {
        out = malloc(olen + slen + 1);
        if (out == null) {
            return(null);
        }
        o = 0;
        k = 0;
        while (k < slen) {
            if (suffix[k] == 42) {
                j = 0;
                while (j < olen) {
                    out[o] = orig[j];
                    o = o + 1;
                    j = j + 1;
                }
            } else {
                out[o] = suffix[k];
                o = o + 1;
            }
            k = k + 1;
        }
        out[o] = 0;
        return(out);
    }
    i = 0;
    while (i < olen) {
        if (orig[i] == 47) {
            slash = i;
        }
        i = i + 1;
    }
    out = malloc(olen + slen + 1);
    if (out == null) {
        return(null);
    }
    memcpy(out, orig, olen);
    memcpy(out + olen, suffix, slen);
    out[olen + slen] = 0;
    slash = slash;
    return(out);
}
