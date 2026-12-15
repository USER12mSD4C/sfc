sc.true
// regex - BRE/ERE regular expression engine (Wand port of the sfc
// Rust regex module): AST parser, compiler to a small instruction
// program, and a backtracking VM over Unicode codepoints with
// capture groups and back references.

#import <string>
#import <mem>

sect.regex
    u64 p_cps = 0;
    u64 p_len = 0;
    u64 p_pos = 0;
    u64 p_ere = 0;
    u64 p_groups = 0;
    u64 pool_ptr = 0;
    u64 pool_cap = 0;
    u64 pool_len = 0;
    u64 prog_ptr = 0;
    u64 prog_cap = 0;
    u64 prog_len = 0;
    u64 marks = 0;
    u64 cap_base = 0;
    u64 cls_ptr = 0;
    u64 cls_cap = 0;
    u64 cls_len = 0;
    u64 itm_ptr = 0;
    u64 itm_cap = 0;
    u64 itm_len = 0;
    u8 errbuf[256];
    u64 dec_cps = 0;
    u64 dec_pos = 0;
    u64 dec_len = 0;
    u64 dec_cap = 0;
    u64 vm_stack = 0;
    u64 vm_cap = 0;
    u64 vm_stride = 0;
    u64 vm_ncaps_cur = 0;
    u64 vm_built_stride = 0;
    u64 vm_scr = 0;
    u64 vm_scr_cap = 0;
    u64 vm_scr2 = 0;
    u64 vm_scr2_cap = 0;
    u64 pike_on = 0;
    u64 pike_clist = 0;
    u64 pike_nlist = 0;
    u64 pike_seen = 0;
    u64 pike_gen = 0;
    u64 pike_cap = 0;
    u64 pike_stack = 0;
    u64 class_map = 0;
    u64 class_map_h = 0;
    u64 class_map_prog = 0;
    u64 fs_h = 0;
    u64 fs_prog = 0;
    u64 fs_count = 0;
    u64 fs_kinds = 0;
    u64 fs_args = 0;
    u64 fs_disabled = 0;
    u8 fstable[256];
    u8 caps_scratch[1024];
    u8 caps_scratch2[1024];
    u64 dec_skip_pos = 0;
    u64 hdr_h = 0;
    u64 hdr_prog = 0;
    u64 hdr_prog_len = 0;
    u64 hdr_ngroups = 0;
    u64 hdr_ncaps = 0;
    u64 hdr_nclasses = 0;
    u64 hdr_word8 = 0;
    u64 prep_h = 0;
    u64 prep_prog = 0;
    u64 pike_seen11 = 0;
    u64 clos_h = 0;
    u64 clos_prog = 0;
    u64 clos_offs = 0;
    u64 clos_data = 0;
    u64 clos_ok = 0;
    u64 pike_bytes = 0;
EOS

fn re_set_error(u8* msg) {
    u64 i = 0;
    while (msg[i] != 0 && i < 250) {
        regex:errbuf[i] = msg[i];
        i = i + 1;
    }
    regex:errbuf[i] = 0;
}

fn re_set_error_name_cp(u8* prefix, u64* cps, u64 nlen) {
    u64 o = 0;
    u64 i = 0;
    while (prefix[i] != 0 && o < 230) {
        regex:errbuf[o] = prefix[i];
        o = o + 1;
        i = i + 1;
    }
    i = 0;
    while (i < nlen && o < 250) {
        u64 cp = load_u64_at((u8*)cps, i);
        if (cp < 128) {
            regex:errbuf[o] = (u8)cp;
            o = o + 1;
        } else {
            regex:errbuf[o] = 63;
            o = o + 1;
        }
        i = i + 1;
    }
    regex:errbuf[o] = 39;
    o = o + 1;
    regex:errbuf[o] = 0;
}

fn re_set_error_name(u8* prefix, u8* name, u64 nlen) {
    u64 o = 0;
    u64 i = 0;
    while (prefix[i] != 0 && o < 240) {
        regex:errbuf[o] = prefix[i];
        o = o + 1;
        i = i + 1;
    }
    i = 0;
    while (i < nlen && o < 250) {
        regex:errbuf[o] = name[i];
        o = o + 1;
        i = i + 1;
    }
    regex:errbuf[o] = 39;
    o = o + 1;
    regex:errbuf[o] = 0;
}

fn load_u64_at(u8* base, u64 idx) -> u64 {
    u64* p*i = base + idx * 8;
    return(p);
}

fn store_u64_at(u8* base, u64 idx, u64 v) {
    u64* p*o = base + idx * 8;
    p = v;
}

fn grow_array(u8* base, u64 cap, u64 need, u64 stride) -> u64 {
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

// ---------- UTF-8 decode ----------
// Decodes into sect dec_cps/dec_pos (malloc'd). Invalid bytes become
// single codepoints equal to the byte value.
fn utf8_decode(u8* bytes, u64 len) -> u64 {
    u64 cap = len + 1;
    u64* cps = null;
    u64* pos = null;
    if (regex:dec_cap >= cap && regex:dec_cps != 0 && regex:dec_pos != 0) {
        cps = (u64*)regex:dec_cps;
        pos = (u64*)regex:dec_pos;
    } else {
        cps = malloc(cap * 8);
        pos = malloc((cap + 1) * 8);
        if (cps != null && pos != null) {
            if (regex:dec_cps != 0) { mfree((u8*)regex:dec_cps); }
            if (regex:dec_pos != 0) { mfree((u8*)regex:dec_pos); }
            regex:dec_cap = cap;
        }
    }
    u64 i = 0;
    u64 n = 0;
    u64 b = 0;
    u64 need = 0;
    u64 cp = 0;
    u64 ok = 0;
    u64 k = 0;
    if (cps == null || pos == null) {
        regex:dec_cps = 0;
        regex:dec_pos = 0;
        regex:dec_len = 0;
        return(0);
    }
    while (i < len) {
        if (i + 8 <= len) {
            u64 wbits = load_u64_at(bytes + i, 0);
            if ((wbits & 0x8080808080808080) == 0) {
                cps[n] = (wbits) & 255;
                cps[n + 1] = (wbits >> 8) & 255;
                cps[n + 2] = (wbits >> 16) & 255;
                cps[n + 3] = (wbits >> 24) & 255;
                cps[n + 4] = (wbits >> 32) & 255;
                cps[n + 5] = (wbits >> 40) & 255;
                cps[n + 6] = (wbits >> 48) & 255;
                cps[n + 7] = (wbits >> 56) & 255;
                if (regex:dec_skip_pos == 0) {
                    pos[n] = i;
                    pos[n + 1] = i + 1;
                    pos[n + 2] = i + 2;
                    pos[n + 3] = i + 3;
                    pos[n + 4] = i + 4;
                    pos[n + 5] = i + 5;
                    pos[n + 6] = i + 6;
                    pos[n + 7] = i + 7;
                }
                n = n + 8;
                i = i + 8;
                continue;
            }
        }
        b = (u64)bytes[i];
        need = 1;
        cp = b;
        ok = 1;
        if (b >= 194 && b <= 223) {
            need = 2;
            cp = b & 31;
        } else if (b >= 224 && b <= 239) {
            need = 3;
            cp = b & 15;
        } else if (b >= 240 && b <= 244) {
            need = 4;
            cp = b & 7;
        } else if (b >= 128) {
            ok = 0;
        }
        if (ok == 1 && need > 1) {
            if (i + need > len) {
                ok = 0;
            } else {
                k = 1;
                while (k < need) {
                    if ((bytes[i + k] & 192) != 128) {
                        ok = 0;
                    }
                    cp = (cp << 6) | ((u64)bytes[i + k] & 63);
                    k = k + 1;
                }
            }
        }
        if (ok == 0) {
            cp = b;
            need = 1;
        }
        store_u64_at(cps, n, cp);
        if (regex:dec_skip_pos == 0) {
            store_u64_at(pos, n, i);
        }
        n = n + 1;
        i = i + need;
    }
    if (regex:dec_skip_pos == 0) {
        store_u64_at(pos, n, len);
    }
    regex:dec_cps = (u64)cps;
    regex:dec_pos = (u64)pos;
    regex:dec_len = n;
    return(n);
}

fn utf8_free() {
    // Decode buffers persist across calls (grow-only); contents are
    // rewritten by the next utf8_decode. Freeing them per call made
    // regex-heavy loops churn the allocator.
    regex:dec_len = 0;
}

// ---------- AST pool ----------
// Node stride 8: [kind, a, b, c, d, next, 0, 0]
// kinds: 0 Empty 1 Lit(a=cp) 2 Any 3 Class(a=id) 4 Bol 5 Eol
//        6 WordB(a=neg) 7 Backref(a=n) 8 Concat(a=first) 9 Alt(a=first)
//        10 Repeat(a=child,b=min,c=max,d=greedy) 11 Group(a=g,b=child)
fn ast_new(u64 kind, u64 a, u64 b, u64 c, u64 d) -> u64 {
    u64 idx = regex:pool_len;
    u8* base = (u8*)regex:pool_ptr;
    if (idx >= regex:pool_cap) {
        u64 nb = grow_array(base, regex:pool_cap, idx + 1, 64);
        regex:pool_ptr = nb;
        regex:pool_cap = regex:pool_cap * 2;
        if (regex:pool_cap < idx + 1) {
            regex:pool_cap = idx + 1;
        }
        base = (u8*)nb;
    }
    store_u64_at(base, idx * 8, kind);
    store_u64_at(base, idx * 8 + 1, a);
    store_u64_at(base, idx * 8 + 2, b);
    store_u64_at(base, idx * 8 + 3, c);
    store_u64_at(base, idx * 8 + 4, d);
    store_u64_at(base, idx * 8 + 5, 18446744073709551615);
    store_u64_at(base, idx * 8 + 6, 0);
    store_u64_at(base, idx * 8 + 7, 0);
    regex:pool_len = idx + 1;
    return(idx);
}

fn ast_field(u64 node, u64 off) -> u64 {
    return(load_u64_at((u8*)regex:pool_ptr, node * 8 + off));
}

fn ast_set_next(u64 node, u64 nxt) {
    store_u64_at((u8*)regex:pool_ptr, node * 8 + 5, nxt);
}

// ---------- Character classes ----------
// Item stride 3: [type(0 char,1 range,2 posix), lo, hi]
// Class stride 4: [negate, item_start, item_count, 0]
fn cls_add_item(u64 typ, u64 lo, u64 hi) {
    u64 idx = regex:itm_len;
    u8* base = (u8*)regex:itm_ptr;
    if (idx >= regex:itm_cap) {
        u64 nb = grow_array(base, regex:itm_cap, idx + 1, 24);
        regex:itm_ptr = nb;
        regex:itm_cap = regex:itm_cap * 2;
        if (regex:itm_cap < idx + 1) {
            regex:itm_cap = idx + 1;
        }
        base = (u8*)nb;
    }
    store_u64_at(base, idx * 3, typ);
    store_u64_at(base, idx * 3 + 1, lo);
    store_u64_at(base, idx * 3 + 2, hi);
    regex:itm_len = idx + 1;
}

fn cls_finish(u64 negate, u64 item_start) -> u64 {
    u64 idx = regex:cls_len;
    u8* base = (u8*)regex:cls_ptr;
    if (idx >= regex:cls_cap) {
        u64 nb = grow_array(base, regex:cls_cap, idx + 1, 32);
        regex:cls_ptr = nb;
        regex:cls_cap = regex:cls_cap * 2;
        if (regex:cls_cap < idx + 1) {
            regex:cls_cap = idx + 1;
        }
        base = (u8*)nb;
    }
    store_u64_at(base, idx * 4, negate);
    store_u64_at(base, idx * 4 + 1, item_start);
    store_u64_at(base, idx * 4 + 2, regex:itm_len - item_start);
    store_u64_at(base, idx * 4 + 3, 0);
    regex:cls_len = idx + 1;
    return(idx);
}

fn posix_matches(u64 id, u64 cp) -> u64 {
    u64 r = 0;
    if (id == 0) {
        r = (cp >= 48 && cp <= 57) || (cp >= 65 && cp <= 90) || (cp >= 97 && cp <= 122);
    } else if (id == 1) {
        r = (cp >= 65 && cp <= 90) || (cp >= 97 && cp <= 122);
    } else if (id == 2) {
        r = cp == 32 || cp == 9;
    } else if (id == 3) {
        r = cp < 32 || cp == 127;
    } else if (id == 4) {
        r = cp >= 48 && cp <= 57;
    } else if (id == 5) {
        r = cp >= 33 && cp <= 126;
    } else if (id == 6) {
        r = cp >= 97 && cp <= 122;
    } else if (id == 7) {
        r = (cp >= 33 && cp <= 126) || cp == 32;
    } else if (id == 8) {
        r = (cp >= 33 && cp <= 47) || (cp >= 58 && cp <= 64) || (cp >= 91 && cp <= 96) || (cp >= 123 && cp <= 126);
    } else if (id == 9) {
        r = cp == 32 || cp == 9 || cp == 10 || cp == 11 || cp == 12 || cp == 13;
    } else if (id == 10) {
        r = cp >= 65 && cp <= 90;
    } else if (id == 11) {
        r = (cp >= 48 && cp <= 57) || (cp >= 65 && cp <= 70) || (cp >= 97 && cp <= 102);
    }
    if (r == 1) {
        return(1);
    }
    return(0);
}

fn is_word_cp(u64 cp) -> u64 {
    if (cp >= 128) {
        return(1);
    }
    if ((cp >= 48 && cp <= 57) || (cp >= 65 && cp <= 90) || (cp >= 97 && cp <= 122) || cp == 95) {
        return(1);
    }
    return(0);
}

// ---------- Parser ----------
fn p_peek() -> u64 {
    if (regex:p_pos >= regex:p_len) {
        return(18446744073709551615);
    }
    return(load_u64_at((u8*)regex:p_cps, regex:p_pos));
}

fn p_peek_at(u64 off) -> u64 {
    if (regex:p_pos + off >= regex:p_len) {
        return(18446744073709551615);
    }
    return(load_u64_at((u8*)regex:p_cps, regex:p_pos + off));
}

fn p_next() -> u64 {
    u64 c = p_peek();
    if (c != 18446744073709551615) {
        regex:p_pos = regex:p_pos + 1;
    }
    return(c);
}

fn parse_class_char() -> u64 {
    u64 c = p_next();
    u64 e = 0;
    if (c == 18446744073709551615) {
        re_set_error("unterminated character class");
        return(18446744073709551615);
    }
    if (c == 92) {
        e = p_next();
        if (e == 18446744073709551615) {
            re_set_error("trailing backslash in class");
            return(18446744073709551615);
        }
        if (e == 110) {
            return(10);
        }
        if (e == 116) {
            return(9);
        }
        if (e == 114) {
            return(13);
        }
        return(e);
    }
    return(c);
}

fn parse_class() -> u64 {
    u64 negate = 0;
    u64 item_start = regex:itm_len;
    u64 c = 0;
    u64 start = 0;
    u64 endc = 0;
    u64 pid = 0;
    u64 j = 0;
    u64 closed = 0;
    if (p_peek() == 94) {
        negate = 1;
        regex:p_pos = regex:p_pos + 1;
    }
    if (p_peek() == 93) {
        cls_add_item(0, 93, 0);
        regex:p_pos = regex:p_pos + 1;
    }
    while (closed == 0) {
        c = p_peek();
        if (c == 18446744073709551615) {
            re_set_error("unterminated character class");
            return(18446744073709551615);
        }
        if (c == 93) {
            regex:p_pos = regex:p_pos + 1;
            closed = 1;
            break;
        }
        if (c == 91 && p_peek_at(1) == 58) {
            // possible [:name:]
            j = regex:p_pos + 2;
            while (j + 1 < regex:p_len) {
                if (load_u64_at((u8*)regex:p_cps, j) == 58 && load_u64_at((u8*)regex:p_cps, j + 1) == 93) {
                    break;
                }
                j = j + 1;
            }
            if (j + 1 < regex:p_len) {
                pid = parse_posix_name(regex:p_pos + 2, j - (regex:p_pos + 2));
                if (pid == 18446744073709551615) {
                    u64 nb2[8];
                    u64 nn = j - (regex:p_pos + 2);
                    u64 kk = 0;
                    if (nn > 200) {
                        nn = 200;
                    }
                    while (kk < nn) {
                        nb2[kk] = load_u64_at((u8*)regex:p_cps, regex:p_pos + 2 + kk);
                        kk = kk + 1;
                    }
                    re_set_error_name_cp("invalid character class '", nb2*adr, nn);
                    return(18446744073709551615);
                }
                cls_add_item(2, pid, 0);
                regex:p_pos = j + 2;
                continue;
            }
        }
        start = parse_class_char();
        if (start == 18446744073709551615) {
            return(18446744073709551615);
        }
        if (p_peek() == 45 && p_peek_at(1) != 93) {
            regex:p_pos = regex:p_pos + 1;
            endc = parse_class_char();
            if (endc == 18446744073709551615) {
                return(18446744073709551615);
            }
            cls_add_item(1, start, endc);
        } else {
            cls_add_item(0, start, 0);
        }
    }
    return(cls_finish(negate, item_start));
}

fn parse_posix_name(u64 at, u64 nlen) -> u64 {
    u8* n0 = "alnum";
    u8* n1 = "alpha";
    u8* n2 = "blank";
    u8* n3 = "cntrl";
    u8* n4 = "digit";
    u8* n5 = "graph";
    u8* n6 = "lower";
    u8* n7 = "print";
    u8* n8 = "punct";
    u8* n9 = "space";
    u8* n10 = "upper";
    u8* n11 = "xdigit";
    u8* names[12];
    u64 i = 0;
    u64 k = 0;
    u64 eq = 0;
    names[0] = n0;
    names[1] = n1;
    names[2] = n2;
    names[3] = n3;
    names[4] = n4;
    names[5] = n5;
    names[6] = n6;
    names[7] = n7;
    names[8] = n8;
    names[9] = n9;
    names[10] = n10;
    names[11] = n11;
    while (i < 12) {
        if (strlen(names[i]) == nlen) {
            eq = 1;
            k = 0;
            while (k < nlen) {
                if ((u64)names[i][k] != load_u64_at((u8*)regex:p_cps, at + k)) {
                    eq = 0;
                }
                k = k + 1;
            }
            if (eq == 1) {
                return(i);
            }
        }
        i = i + 1;
    }
    return(18446744073709551615);
}

fn parse_interval_at(u64 pos, u64* next_out*o, u64* min_out*o, u64* max_out*o) -> u64 {
    u64 i = pos + 1;
    u64 start = 0;
    u64 v = 0;
    u64 minv = 0;
    u64 maxv = 0;
    u64 has_max = 0;
    if (load_u64_at((u8*)regex:p_cps, i) == 18446744073709551615 && i >= regex:p_len) {
        return(0);
    }
    start = i;
    while (i < regex:p_len) {
        u64 c = load_u64_at((u8*)regex:p_cps, i);
        if (c < 48 || c > 57) {
            break;
        }
        i = i + 1;
    }
    if (i == start) {
        return(0);
    }
    v = 0;
    while (start < i) {
        u64 d = load_u64_at((u8*)regex:p_cps, start) - 48;
        if (v > (18446744073709551615 - d) / 10) {
            return(0);
        }
        v = v * 10 + d;
        start = start + 1;
    }
    minv = v;
    maxv = v;
    has_max = 1;
    if (i < regex:p_len && load_u64_at((u8*)regex:p_cps, i) == 44) {
        i = i + 1;
        start = i;
        while (i < regex:p_len) {
            u64 c = load_u64_at((u8*)regex:p_cps, i);
            if (c < 48 || c > 57) {
                break;
            }
            i = i + 1;
        }
        if (i == start) {
            has_max = 0;
        } else {
            v = 0;
            while (start < i) {
                u64 d = load_u64_at((u8*)regex:p_cps, start) - 48;
                if (v > (18446744073709551615 - d) / 10) {
                    return(0);
                }
                v = v * 10 + d;
                start = start + 1;
            }
            maxv = v;
        }
    }
    if (i >= regex:p_len || load_u64_at((u8*)regex:p_cps, i) != 125) {
        return(0);
    }
    next_out = i + 1;
    min_out = minv;
    if (has_max == 1) {
        max_out = maxv;
    } else {
        max_out = 18446744073709551615;
    }
    return(1);
}

fn parse_escape() -> u64 {
    u64 c = p_next();
    u64 cls = 0;
    u64 g = 0;
    u64 inner = 0;
    if (c == 18446744073709551615) {
        re_set_error("trailing backslash");
        return(18446744073709551615);
    }
    if (c == 100) {
        cls_add_item(2, 4, 0);
        cls = cls_finish(0, regex:itm_len - 1);
        return(ast_new(3, cls, 0, 0, 0));
    }
    if (c == 68) {
        cls_add_item(2, 4, 0);
        cls = cls_finish(1, regex:itm_len - 1);
        return(ast_new(3, cls, 0, 0, 0));
    }
    if (c == 119) {
        cls_add_item(0, 95, 0);
        cls_add_item(2, 0, 0);
        cls = cls_finish(0, regex:itm_len - 2);
        return(ast_new(3, cls, 0, 0, 0));
    }
    if (c == 87) {
        cls_add_item(0, 95, 0);
        cls_add_item(2, 0, 0);
        cls = cls_finish(1, regex:itm_len - 2);
        return(ast_new(3, cls, 0, 0, 0));
    }
    if (c == 115) {
        cls_add_item(2, 9, 0);
        cls = cls_finish(0, regex:itm_len - 1);
        return(ast_new(3, cls, 0, 0, 0));
    }
    if (c == 83) {
        cls_add_item(2, 9, 0);
        cls = cls_finish(1, regex:itm_len - 1);
        return(ast_new(3, cls, 0, 0, 0));
    }
    if (c == 98) {
        return(ast_new(6, 0, 0, 0, 0));
    }
    if (c == 66) {
        return(ast_new(6, 1, 0, 0, 0));
    }
    if (c == 110) {
        return(ast_new(1, 10, 0, 0, 0));
    }
    if (c == 116) {
        return(ast_new(1, 9, 0, 0, 0));
    }
    if (c == 114) {
        return(ast_new(1, 13, 0, 0, 0));
    }
    if (c == 102) {
        return(ast_new(1, 12, 0, 0, 0));
    }
    if (c == 118) {
        return(ast_new(1, 11, 0, 0, 0));
    }
    if (c >= 49 && c <= 57) {
        return(ast_new(7, c - 48, 0, 0, 0));
    }
    if (c == 40 && regex:p_ere == 0) {
        regex:p_groups = regex:p_groups + 1;
        g = regex:p_groups;
        inner = parse_alt();
        if (inner == 18446744073709551615) {
            return(18446744073709551615);
        }
        if (p_next() != 92 || p_next() != 41) {
            re_set_error("unmatched \\(");
            return(18446744073709551615);
        }
        return(ast_new(11, g, inner, 0, 0));
    }
    if (c == 41 && regex:p_ere == 0) {
        re_set_error("unmatched \\)");
        return(18446744073709551615);
    }
    return(ast_new(1, c, 0, 0, 0));
}

fn parse_atom() -> u64 {
    u64 c = p_next();
    u64 g = 0;
    u64 inner = 0;
    u64 cls = 0;
    if (c == 18446744073709551615) {
        re_set_error("unexpected end of pattern");
        return(18446744073709551615);
    }
    if (c == 94) {
        return(ast_new(4, 0, 0, 0, 0));
    }
    if (c == 36) {
        if (regex:p_ere == 1 || regex:p_pos >= regex:p_len) {
            return(ast_new(5, 0, 0, 0, 0));
        }
        return(ast_new(1, 36, 0, 0, 0));
    }
    if (c == 46) {
        return(ast_new(2, 0, 0, 0, 0));
    }
    if (c == 91) {
        cls = parse_class();
        if (cls == 18446744073709551615) {
            return(18446744073709551615);
        }
        return(ast_new(3, cls, 0, 0, 0));
    }
    if (c == 40 && regex:p_ere == 1) {
        regex:p_groups = regex:p_groups + 1;
        g = regex:p_groups;
        inner = parse_alt();
        if (inner == 18446744073709551615) {
            return(18446744073709551615);
        }
        if (p_next() != 41) {
            re_set_error("unmatched '('");
            return(18446744073709551615);
        }
        return(ast_new(11, g, inner, 0, 0));
    }
    if (c == 41 && regex:p_ere == 1) {
        re_set_error("unmatched ')'");
        return(18446744073709551615);
    }
    if (c == 92) {
        return(parse_escape());
    }
    return(ast_new(1, c, 0, 0, 0));
}

fn parse_repeat() -> u64 {
    u64 atom = parse_atom();
    u64 has_q = 0;
    u64 qmin = 0;
    u64 qmax = 0;
    u64 nxt = 0;
    u64 greedy = 1;
    if (atom == 18446744073709551615) {
        return(18446744073709551615);
    }
    if (regex:p_ere == 1) {
        if (p_peek() == 42) {
            regex:p_pos = regex:p_pos + 1;
            has_q = 1;
            qmin = 0;
            qmax = 18446744073709551615;
        } else if (p_peek() == 43) {
            regex:p_pos = regex:p_pos + 1;
            has_q = 1;
            qmin = 1;
            qmax = 18446744073709551615;
        } else if (p_peek() == 63) {
            regex:p_pos = regex:p_pos + 1;
            has_q = 1;
            qmin = 0;
            qmax = 1;
        } else if (p_peek() == 123) {
            if (parse_interval_at(regex:p_pos, nxt*adr, qmin*adr, qmax*adr) == 1) {
                regex:p_pos = nxt;
                has_q = 1;
            }
        }
        if (has_q == 1 && p_peek() == 63) {
            regex:p_pos = regex:p_pos + 1;
            greedy = 0;
        }
    } else {
        if (p_peek() == 42) {
            regex:p_pos = regex:p_pos + 1;
            has_q = 1;
            qmin = 0;
            qmax = 18446744073709551615;
        } else if (p_peek() == 92 && p_peek_at(1) == 43) {
            regex:p_pos = regex:p_pos + 2;
            has_q = 1;
            qmin = 1;
            qmax = 18446744073709551615;
        } else if (p_peek() == 92 && p_peek_at(1) == 63) {
            regex:p_pos = regex:p_pos + 2;
            has_q = 1;
            qmin = 0;
            qmax = 1;
        } else if (p_peek() == 92 && p_peek_at(1) == 123) {
            if (parse_interval_at(regex:p_pos + 1, nxt*adr, qmin*adr, qmax*adr) == 1) {
                regex:p_pos = nxt;
                has_q = 1;
            }
        }
    }
    if (has_q == 0) {
        return(atom);
    }
    return(ast_new(10, atom, qmin, qmax, greedy));
}

fn parse_concat() -> u64 {
    u64 head = 18446744073709551615;
    u64 tail = 18446744073709551615;
    u64 item = 0;
    u64 c = 0;
    u64 stop = 0;
    while (stop == 0) {
        c = p_peek();
        if (c == 18446744073709551615) {
            stop = 1;
        } else if (regex:p_ere == 1) {
            if (c == 124 || c == 41) {
                stop = 1;
            }
        } else {
            if (c == 41 || (c == 92 && p_peek_at(1) == 124) || (c == 92 && p_peek_at(1) == 41)) {
                stop = 1;
            }
        }
        if (stop == 0) {
            item = parse_repeat();
            if (item == 18446744073709551615) {
                return(18446744073709551615);
            }
            if (head == 18446744073709551615) {
                head = item;
            } else {
                ast_set_next(tail, item);
            }
            tail = item;
        }
    }
    if (head == 18446744073709551615) {
        return(ast_new(0, 0, 0, 0, 0));
    }
    if (ast_field(head, 5) == 18446744073709551615) {
        return(head);
    }
    return(ast_new(8, head, 0, 0, 0));
}

fn parse_alt() -> u64 {
    u64 head = 18446744073709551615;
    u64 tail = 18446744073709551615;
    u64 branch = 0;
    u64 is_alt = 0;
    branch = parse_concat();
    if (branch == 18446744073709551615) {
        return(18446744073709551615);
    }
    head = branch;
    tail = branch;
    while (1) {
        if (regex:p_ere == 1) {
            if (p_peek() == 124) {
                is_alt = 1;
            }
        } else {
            if (p_peek() == 92 && p_peek_at(1) == 124) {
                is_alt = 1;
            }
        }
        if (is_alt == 0) {
            break;
        }
        if (is_alt == 1) {
            if (regex:p_ere == 0) {
                regex:p_pos = regex:p_pos + 2;
            } else {
                regex:p_pos = regex:p_pos + 1;
            }
            branch = parse_concat();
            if (branch == 18446744073709551615) {
                return(18446744073709551615);
            }
            ast_set_next(tail, branch);
            tail = branch;
            is_alt = 0;
        }
    }
    if (ast_field(head, 5) == 18446744073709551615) {
        return(head);
    }
    return(ast_new(9, head, 0, 0, 0));
}

// ---------- Compiler ----------
// Inst stride 4: [kind, x, y, z]
// kinds: 0 Char(x=cp) 1 Any 2 Class(x=id) 3 Bol 4 Eol 5 WordB(x=neg)
//        6 Save(x=slot) 7 Split(x=a,y=b) 8 Loop(x=body,y=exit,z=mark*2+greedy)
//        9 Jump(x=t) 10 Backref(x=n) 11 Match
fn prog_push(u64 kind, u64 x, u64 y, u64 z) -> u64 {
    u64 idx = regex:prog_len;
    u8* base = (u8*)regex:prog_ptr;
    if (idx >= regex:prog_cap) {
        u64 nb = grow_array(base, regex:prog_cap, idx + 1, 32);
        regex:prog_ptr = nb;
        regex:prog_cap = regex:prog_cap * 2;
        if (regex:prog_cap < idx + 1) {
            regex:prog_cap = idx + 1;
        }
        base = (u8*)nb;
    }
    store_u64_at(base, idx * 4, kind);
    store_u64_at(base, idx * 4 + 1, x);
    store_u64_at(base, idx * 4 + 2, y);
    store_u64_at(base, idx * 4 + 3, z);
    regex:prog_len = idx + 1;
    return(idx);
}

fn prog_set(u64 idx, u64 kind, u64 x, u64 y, u64 z) {
    u8* base = (u8*)regex:prog_ptr;
    store_u64_at(base, idx * 4, kind);
    store_u64_at(base, idx * 4 + 1, x);
    store_u64_at(base, idx * 4 + 2, y);
    store_u64_at(base, idx * 4 + 3, z);
}

fn emit_alt(u64 first_child) -> u64 {
    u64 count = 0;
    u64 node = first_child;
    u64 first = 0;
    u64 sp = 0;
    u64 body = 0;
    u64 j = 0;
    u64 jumps_ptr = malloc(8192);
    u64 jumps_cap = 1024;
    u64 njumps = 0;
    u64 end = 0;
    u64 i = 0;
    u64 nb2 = 0;
    if (jumps_ptr == 0) {
        return(0);
    }
    while (node != 18446744073709551615) {
        count = count + 1;
        node = ast_field(node, 5);
    }
    if (count == 1) {
        return(emit_node(first_child));
    }
    first = regex:prog_len;
    node = first_child;
    while (ast_field(node, 5) != 18446744073709551615) {
        sp = prog_push(7, 0, 0, 0);
        if (i == 0) {
            first = sp;
        }
        body = emit_node(node);
        j = prog_push(9, 0, 0, 0);
        prog_set(sp, 7, body, j + 1, 0);
        if (njumps >= jumps_cap) {
            u64 nb2 = grow_array((u8*)jumps_ptr, jumps_cap, njumps + 1, 8);
            jumps_ptr = nb2;
            jumps_cap = jumps_cap * 2;
        }
        store_u64_at((u8*)jumps_ptr, njumps, j);
        njumps = njumps + 1;
        node = ast_field(node, 5);
        i = i + 1;
    }
    emit_node(node);
    end = regex:prog_len;
    i = 0;
    while (i < njumps) {
        prog_set(load_u64_at((u8*)jumps_ptr, i), 9, end, 0, 0);
        i = i + 1;
    }
    mfree((u8*)jumps_ptr);
    return(first);
}

fn emit_node(u64 node) -> u64 {
    u64 kind = ast_field(node, 0);
    u64 a = ast_field(node, 1);
    u64 b = ast_field(node, 2);
    u64 c = ast_field(node, 3);
    u64 d = ast_field(node, 4);
    u64 first = 0;
    u64 started = 0;
    u64 p = 0;
    u64 child = 0;
    u64 i = 0;
    u64 sp = 0;
    u64 body = 0;
    u64 after = 0;
    u64 mark = 0;
    if (kind == 0) {
        return(regex:prog_len);
    }
    if (kind == 1) {
        return(prog_push(0, a, 0, 0));
    }
    if (kind == 2) {
        return(prog_push(1, 0, 0, 0));
    }
    if (kind == 3) {
        return(prog_push(2, a, 0, 0));
    }
    if (kind == 4) {
        return(prog_push(3, 0, 0, 0));
    }
    if (kind == 5) {
        return(prog_push(4, 0, 0, 0));
    }
    if (kind == 6) {
        return(prog_push(5, a, 0, 0));
    }
    if (kind == 7) {
        return(prog_push(10, a, 0, 0));
    }
    if (kind == 8) {
        first = regex:prog_len;
        child = a;
        while (child != 18446744073709551615) {
            p = emit_node(child);
            if (started == 0) {
                first = p;
                started = 1;
            }
            child = ast_field(child, 5);
        }
        return(first);
    }
    if (kind == 9) {
        return(emit_alt(a));
    }
    if (kind == 11) {
        p = prog_push(6, a * 2, 0, 0);
        emit_node(b);
        prog_push(6, a * 2 + 1, 0, 0);
        return(p);
    }
    // kind == 10 Repeat
    first = regex:prog_len;
    i = 0;
    while (i < b) {
        p = emit_node(a);
        if (started == 0) {
            first = p;
            started = 1;
        }
        i = i + 1;
    }
    if (c == 18446744073709551615) {
        mark = regex:cap_base + regex:marks;
        regex:marks = regex:marks + 1;
        sp = prog_push(8, 0, 0, mark * 2 + d);
        if (started == 0) {
            first = sp;
        }
        body = emit_node(a);
        prog_push(9, sp, 0, 0);
        after = regex:prog_len;
        prog_set(sp, 8, body, after, mark * 2 + d);
    } else {
        i = b;
        while (i < c) {
            sp = prog_push(7, 0, 0, 0);
            body = emit_node(a);
            if (started == 0) {
                first = sp;
                started = 1;
            }
            after = regex:prog_len;
            if (d == 1) {
                prog_set(sp, 7, body, after, 0);
            } else {
                prog_set(sp, 7, after, body, 0);
            }
            i = i + 1;
        }
    }
    return(first);
}

// ---------- VM ----------
// Regex object layout (u64 words): [prog, prog_len, ngroups, ncaps,
// classes, nclasses, items]
fn re_class_matches(u64 h, u64 class_id, u64 cp) -> u64 {
    u8* classes = (u8*)load_u64_at(h_addr(h), 4);
    u8* items = (u8*)load_u64_at(h_addr(h), 6);
    u64 negate = load_u64_at(classes, class_id * 4);
    u64 istart = load_u64_at(classes, class_id * 4 + 1);
    u64 icount = load_u64_at(classes, class_id * 4 + 2);
    u64 hit = 0;
    u64 i = 0;
    u64 typ = 0;
    u64 lo = 0;
    u64 hi = 0;
    while (i < icount) {
        typ = load_u64_at(items, (istart + i) * 3);
        lo = load_u64_at(items, (istart + i) * 3 + 1);
        hi = load_u64_at(items, (istart + i) * 3 + 2);
        if (typ == 0 && cp == lo) {
            hit = 1;
        }
        if (typ == 1 && cp >= lo && cp <= hi) {
            hit = 1;
        }
        if (typ == 2 && posix_matches(lo, cp) == 1) {
            hit = 1;
        }
        i = i + 1;
    }
    if (hit != negate) {
        return(1);
    }
    return(0);
}

fn h_addr(u64 h) -> u8* {
    return((u8*)h);
}

fn caps_clone(u8* src, u64 nslots) -> u8* {
    u8* dst = malloc(nslots * 8);
    if (dst != null) {
        memcpy(dst, src, nslots * 8);
    }
    return(dst);
}

// Runs the VM from start position. On success copies slot positions
// (pos+1 encoding, 0=unset) into caps_out and returns 1.
fn push_frame2(u64 cur_len, u64 pc, u64 pos, u64* caps_src) -> u64 {
    u64* stack = (u64*)regex:vm_stack;
    u64* scr = (u64*)regex:vm_scr;
    u64 len = cur_len;
    u64 stride = regex:vm_stride;
    u64 ncaps = regex:vm_ncaps_cur;
    u64 k = 0;
    if (len >= regex:vm_cap) {
        if (caps_src != null) {
            while (k < ncaps) {
                scr[k] = caps_src[k];
                k = k + 1;
            }
        } else {
            while (k < ncaps) {
                scr[k] = 0;
                k = k + 1;
            }
        }
        u64 nb = grow_array((u8*)stack, regex:vm_cap, len + 1, stride * 8);
        stack = (u64*)nb;
        regex:vm_stack = nb;
        regex:vm_cap = regex:vm_cap * 2;
        stack[len * stride] = pc;
        stack[len * stride + 1] = pos;
        k = 0;
        while (k < ncaps) {
            stack[len * stride + 2 + k] = scr[k];
            k = k + 1;
        }
        return(len + 1);
    }
    stack[len * stride] = pc;
    stack[len * stride + 1] = pos;
    if (caps_src != null) {
        while (k < ncaps) {
            stack[len * stride + 2 + k] = caps_src[k];
            k = k + 1;
        }
    } else {
        while (k < ncaps) {
            stack[len * stride + 2 + k] = 0;
            k = k + 1;
        }
    }
    return(len + 1);
}

fn re_set_pike(u64 v) {
    regex:pike_on = v;
}

fn re_pike_ensure(u64 prog_len) -> u64 {
    u64 need = prog_len + 64;
    u64 i = 0;
    u64* seen = null;
    if (regex:pike_cap >= need) { return(1); }
    if (regex:pike_clist != 0) { mfree((u8*)regex:pike_clist); }
    if (regex:pike_nlist != 0) { mfree((u8*)regex:pike_nlist); }
    if (regex:pike_seen != 0) { mfree((u8*)regex:pike_seen); }
    if (regex:pike_stack != 0) { mfree((u8*)regex:pike_stack); }
    regex:pike_clist = (u64)malloc(need * 8);
    regex:pike_nlist = (u64)malloc(need * 8);
    regex:pike_seen = (u64)malloc(need * 8);
    regex:pike_stack = (u64)malloc((2 * need + 64) * 8);
    regex:pike_cap = need;
    regex:pike_gen = 0;
    if (regex:pike_clist == 0 || regex:pike_nlist == 0 || regex:pike_seen == 0 || regex:pike_stack == 0) { return(0); }
    seen = (u64*)regex:pike_seen;
    i = 0;
    while (i < need) {
        seen[i] = 0;
        i = i + 1;
    }
    return(1);
}

// Epsilon closure for Pike VM: append consume-kind (0,1,2) and match (11)
// thread pcs reachable from pc0 at pos. Saves (6) are no-ops; the visited
// stamp (pike_gen) replaces the backtracker's empty-loop stall check.
fn pike_add(u64 h, u64* prog, u64* cps, u64 cplen, u64* list, u64* list_len, u64 pc0, u64 pos) {
    u64* stack = (u64*)regex:pike_stack;
    u64* seen = (u64*)regex:pike_seen;
    u64 sp = 0;
    u64 pc = 0;
    u64 kind = 0;
    u64 x = 0;
    u64 y = 0;
    u64 before = 0;
    u64 afterw = 0;
    u64 cp_prev = 0;
    u64 cp_cur = 0;
    u8* pbytes = (u8*)regex:pike_bytes;
    stack[sp] = pc0;
    sp = sp + 1;
    while (sp > 0) {
        sp = sp - 1;
        pc = stack[sp];
        if (seen[pc] == regex:pike_gen) { continue; }
        seen[pc] = regex:pike_gen;
        kind = prog[pc * 4];
        x = prog[pc * 4 + 1];
        y = prog[pc * 4 + 2];
        if (kind == 0 || kind == 1 || kind == 2 || kind == 11) {
            list[list_len[0]] = pc;
            list_len[0] = list_len[0] + 1;
            if (kind == 11) { regex:pike_seen11 = 1; }
        } else if (kind == 3) {
            cp_prev = 0;
            if (pos > 0) {
                if (pbytes != null) { cp_prev = (u64)pbytes[pos - 1]; }
                else { cp_prev = cps[pos - 1]; }
            }
            if (pos == 0 || cp_prev == 10) { stack[sp] = pc + 1; sp = sp + 1; }
        } else if (kind == 4) {
            cp_cur = 0;
            if (pos < cplen) {
                if (pbytes != null) { cp_cur = (u64)pbytes[pos]; }
                else { cp_cur = cps[pos]; }
            }
            if (pos == cplen || cp_cur == 10) { stack[sp] = pc + 1; sp = sp + 1; }
        } else if (kind == 5) {
            before = 0;
            afterw = 0;
            cp_prev = 0;
            cp_cur = 0;
            if (pos > 0) {
                if (pbytes != null) { cp_prev = (u64)pbytes[pos - 1]; }
                else { cp_prev = cps[pos - 1]; }
            }
            if (pos < cplen) {
                if (pbytes != null) { cp_cur = (u64)pbytes[pos]; }
                else { cp_cur = cps[pos]; }
            }
            if (pos > 0 && is_word_cp(cp_prev) == 1) { before = 1; }
            if (pos < cplen && is_word_cp(cp_cur) == 1) { afterw = 1; }
            if ((before != afterw) == (x == 0)) { stack[sp] = pc + 1; sp = sp + 1; }
        } else if (kind == 7 || kind == 8) {
            stack[sp] = y; sp = sp + 1;
            stack[sp] = x; sp = sp + 1;
        } else if (kind == 9) {
            stack[sp] = x; sp = sp + 1;
        } else if (kind == 6) {
            stack[sp] = pc + 1; sp = sp + 1;
        }
    }
}

// Single-start Pike VM: boolean match of prog from start_pos over the
// already-decoded codepoints (dec_cps/dec_len), mirroring re_run semantics
// for match existence. Caller guarantees no kind10 in prog (header word 8).
fn re_hdr_load(u64 h) {
    if (regex:hdr_h == h) { return; }
    regex:hdr_prog = load_u64_at(h_addr(h), 0);
    regex:hdr_prog_len = load_u64_at(h_addr(h), 1);
    regex:hdr_ngroups = load_u64_at(h_addr(h), 2);
    regex:hdr_ncaps = load_u64_at(h_addr(h), 3);
    regex:hdr_nclasses = load_u64_at(h_addr(h), 5);
    regex:hdr_word8 = load_u64_at(h_addr(h), 8);
    regex:hdr_h = h;
    regex:prep_h = 0;
    regex:prep_prog = 0;
}


fn clos_append(u64* prog, u64* list, u64* list_len, u64 pc) {
    u64* offs = (u64*)regex:clos_offs;
    u64* data = (u64*)regex:clos_data;
    u64* seen = (u64*)regex:pike_seen;
    u64 a = 0;
    u64 b = 0;
    u64 j = 0;
    u64 q = 0;
    if (pc >= regex:hdr_prog_len) { return; }
    a = offs[pc];
    b = offs[pc + 1];
    j = a;
    while (j < b) {
        q = data[j];
        if (seen[q] != regex:pike_gen) {
            seen[q] = regex:pike_gen;
            list[list_len[0]] = q;
            list_len[0] = list_len[0] + 1;
            if (prog[q * 4] == 11) { regex:pike_seen11 = 1; }
        }
        j = j + 1;
    }
}

// Precompute epsilon closures per pc for position-independent
// programs (no anchor kinds 3/4/5 anywhere). clos_data holds the
// flat terminal-pc lists; clos_offs[pc..pc+1] slices one list.
fn pike_clos_build(u64 h) {
    u64* prog = (u64*)regex:hdr_prog;
    u64 prog_len = regex:hdr_prog_len;
    u64* stack = (u64*)regex:pike_stack;
    u64* seen = (u64*)regex:pike_seen;
    u64* offs = null;
    u64* data = null;
    u64 sp = 0;
    u64 pc = 0;
    u64 npc = 0;
    u64 kind = 0;
    u64 x = 0;
    u64 y = 0;
    u64 total = 0;
    u64 cap = 0;
    u64 i = 0;
    if (regex:clos_h == h && regex:clos_prog == (u64)prog && regex:clos_offs != 0) { return; }
    if (regex:clos_offs != 0) {
        mfree((u8*)regex:clos_offs);
        regex:clos_offs = 0;
    }
    if (regex:clos_data != 0) {
        mfree((u8*)regex:clos_data);
        regex:clos_data = 0;
    }
    regex:clos_h = h;
    regex:clos_prog = (u64)prog;
    regex:clos_ok = 0;
    if (prog_len > 256) { return; }
    i = 0;
    while (i < prog_len) {
        if (prog[i * 4] == 3 || prog[i * 4] == 4 || prog[i * 4] == 5) { return; }
        i = i + 1;
    }
    offs = (u64*)malloc((prog_len + 1) * 8);
    cap = prog_len * prog_len + 1;
    data = (u64*)malloc(cap * 8);
    if (offs == null || data == null) {
        if (offs != null) { mfree((u8*)offs); }
        if (data != null) { mfree((u8*)data); }
        return;
    }
    total = 0;
    pc = 0;
    while (pc < prog_len) {
        offs[pc] = total;
        regex:pike_gen = regex:pike_gen + 1;
        sp = 0;
        stack[sp] = pc;
        sp = sp + 1;
        while (sp > 0) {
            sp = sp - 1;
            npc = stack[sp];
            if (npc >= prog_len) { continue; }
            if (seen[npc] == regex:pike_gen) { continue; }
            seen[npc] = regex:pike_gen;
            kind = prog[npc * 4];
            x = prog[npc * 4 + 1];
            y = prog[npc * 4 + 2];
            if (kind == 0 || kind == 1 || kind == 2 || kind == 11) {
                if (total < cap) {
                    data[total] = npc;
                    total = total + 1;
                }
            } else if (kind == 7 || kind == 8) {
                stack[sp] = y;
                sp = sp + 1;
                stack[sp] = x;
                sp = sp + 1;
            } else if (kind == 9) {
                stack[sp] = x;
                sp = sp + 1;
            } else if (kind == 6) {
                stack[sp] = npc + 1;
                sp = sp + 1;
            }
        }
        pc = pc + 1;
    }
    offs[prog_len] = total;
    regex:clos_offs = (u64)offs;
    regex:clos_data = (u64)data;
    regex:clos_ok = 1;
}

fn pike_prepare(u64 h, u64 prog_len) -> u64 {
    if (regex:prep_h == h && regex:prep_prog == regex:hdr_prog) { return(1); }
    if (re_pike_ensure(prog_len) == 0) { return(0); }
    pike_class_build(h);
    pike_firstset_build(h);
    pike_clos_build(h);
    regex:prep_h = h;
    regex:prep_prog = regex:hdr_prog;
    return(1);
}

fn pike_class_build(u64 h) {
    u64 nclasses = regex:hdr_nclasses;
    u64 prog = regex:hdr_prog;
    u64 c = 0;
    u64 b = 0;
    u8* map = null;
    if (regex:class_map != 0 && regex:class_map_h == h && regex:class_map_prog == prog) { return; }
    if (regex:class_map != 0) {
        mfree((u8*)regex:class_map);
        regex:class_map = 0;
    }
    regex:class_map_h = h;
    regex:class_map_prog = prog;
    if (nclasses == 0 || nclasses > 4096) { return; }
    map = (u8*)malloc(nclasses * 128);
    if (map == null) { return; }
    c = 0;
    while (c < nclasses) {
        b = 0;
        while (b < 128) {
            map[c * 128 + b] = (u8)re_class_matches(h, c, b);
            b = b + 1;
        }
        c = c + 1;
    }
    regex:class_map = (u64)map;
}

fn pike_class_ok(u64 h, u64 cid, u64 cp) -> u64 {
    u8* map = (u8*)regex:class_map;
    if (map != null && cp < 128) {
        return((u64)map[cid * 128 + cp]);
    }
    return(re_class_matches(h, cid, cp));
}

fn re_pike(u64 h, u64 start_pos) -> u64 {
    u64* prog = null;
    u64 prog_len = 0;
    re_hdr_load(h);
    prog = (u64*)regex:hdr_prog;
    prog_len = regex:hdr_prog_len;
    u64* cps = (u64*)regex:dec_cps;
    u64 cplen = regex:dec_len;
    u64 pos = start_pos;
    u64 clen = 0;
    u64 nlen = 0;
    u64 i = 0;
    u64 pc = 0;
    u64 kind = 0;
    u64 x = 0;
    u64 found = 0;
    u64* clist = null;
    u64* nlist = null;
    u64* tmp = null;
    u64* offs_ = null;
    u64* data_ = null;
    u64* seen_ = null;
    u64 ca_ = 0;
    u64 cb_ = 0;
    u64 cj_ = 0;
    u64 cq_ = 0;
    if (pike_prepare(h, prog_len) == 0) { return(0); }
    offs_ = (u64*)regex:clos_offs;
    data_ = (u64*)regex:clos_data;
    seen_ = (u64*)regex:pike_seen;
    clist = (u64*)regex:pike_clist;
    nlist = (u64*)regex:pike_nlist;
    regex:pike_gen = regex:pike_gen + 1;
    clen = 0;
    regex:pike_seen11 = 0;
    if (regex:clos_ok == 1) {
        ca_ = offs_[0];
        cb_ = offs_[1];
        cj_ = ca_;
        while (cj_ < cb_) {
            cq_ = data_[cj_];
            if (seen_[cq_] != regex:pike_gen) {
                seen_[cq_] = regex:pike_gen;
                clist[clen] = cq_;
                clen = clen + 1;
                if (prog[cq_ * 4] == 11) { regex:pike_seen11 = 1; }
            }
            cj_ = cj_ + 1;
        }
    }
    else { pike_add(h, prog, cps, cplen, clist, clen*adr, 0, pos); }
    if (clen == 0) { return(0); }
    while (pos <= cplen && found == 0) {
        if (regex:pike_seen11 == 1) { found = 1; }
        if (found == 1 || pos == cplen) { break; }
        regex:pike_gen = regex:pike_gen + 1;
        regex:pike_seen11 = 0;
        nlen = 0;
        i = 0;
        while (i < clen) {
            pc = clist[i];
            kind = prog[pc * 4];
            x = prog[pc * 4 + 1];
            if (kind == 0) {
                if (cps[pos] == x) {
                    if (regex:clos_ok == 1) {
                        if (pc + 1 < regex:hdr_prog_len) {
                            ca_ = offs_[pc + 1];
                            cb_ = offs_[pc + 2];
                            cj_ = ca_;
                            while (cj_ < cb_) {
                                cq_ = data_[cj_];
                                if (seen_[cq_] != regex:pike_gen) {
                                    seen_[cq_] = regex:pike_gen;
                                    nlist[nlen] = cq_;
                                    nlen = nlen + 1;
                                    if (prog[cq_ * 4] == 11) { regex:pike_seen11 = 1; }
                                }
                                cj_ = cj_ + 1;
                            }
                        }
                    }
                    else { pike_add(h, prog, cps, cplen, nlist, nlen*adr, pc + 1, pos + 1); }
                }
            } else if (kind == 1) {
                if (cps[pos] != 10) {
                    if (regex:clos_ok == 1) {
                        if (pc + 1 < regex:hdr_prog_len) {
                            ca_ = offs_[pc + 1];
                            cb_ = offs_[pc + 2];
                            cj_ = ca_;
                            while (cj_ < cb_) {
                                cq_ = data_[cj_];
                                if (seen_[cq_] != regex:pike_gen) {
                                    seen_[cq_] = regex:pike_gen;
                                    nlist[nlen] = cq_;
                                    nlen = nlen + 1;
                                    if (prog[cq_ * 4] == 11) { regex:pike_seen11 = 1; }
                                }
                                cj_ = cj_ + 1;
                            }
                        }
                    }
                    else { pike_add(h, prog, cps, cplen, nlist, nlen*adr, pc + 1, pos + 1); }
                }
            } else if (kind == 2) {
                if (pike_class_ok(h, x, cps[pos]) == 1) {
                    if (regex:clos_ok == 1) {
                        if (pc + 1 < regex:hdr_prog_len) {
                            ca_ = offs_[pc + 1];
                            cb_ = offs_[pc + 2];
                            cj_ = ca_;
                            while (cj_ < cb_) {
                                cq_ = data_[cj_];
                                if (seen_[cq_] != regex:pike_gen) {
                                    seen_[cq_] = regex:pike_gen;
                                    nlist[nlen] = cq_;
                                    nlen = nlen + 1;
                                    if (prog[cq_ * 4] == 11) { regex:pike_seen11 = 1; }
                                }
                                cj_ = cj_ + 1;
                            }
                        }
                    }
                    else { pike_add(h, prog, cps, cplen, nlist, nlen*adr, pc + 1, pos + 1); }
                }
            }
            i = i + 1;
        }
        tmp = clist;
        clist = nlist;
        nlist = tmp;
        clen = nlen;
        pos = pos + 1;
        if (clen == 0) { break; }
    }
    regex:pike_clist = (u64)clist;
    regex:pike_nlist = (u64)nlist;
    return(found);
}



// Byte-direct single-start Pike for pure-ASCII input (see
// re_pike_find_bytes). Caller verifies text_is_ascii.
fn re_pike_bytes(u64 h, u8* bytes, u64 bytelen, u64 start_pos) -> u64 {
    u64* prog = null;
    u64 prog_len = 0;
    re_hdr_load(h);
    prog = (u64*)regex:hdr_prog;
    prog_len = regex:hdr_prog_len;
    u64 pos = start_pos;
    u64 clen = 0;
    u64 nlen = 0;
    u64 i = 0;
    u64 pc = 0;
    u64 kind = 0;
    u64 x = 0;
    u64 found = 0;
    u64 cp = 0;
    u64* clist = null;
    u64* nlist = null;
    u64* tmp = null;
    u64* offs_ = null;
    u64* data_ = null;
    u64* seen_ = null;
    u64 ca_ = 0;
    u64 cb_ = 0;
    u64 cj_ = 0;
    u64 cq_ = 0;
    if (pike_prepare(h, prog_len) == 0) { return(0); }
    offs_ = (u64*)regex:clos_offs;
    data_ = (u64*)regex:clos_data;
    seen_ = (u64*)regex:pike_seen;
    clist = (u64*)regex:pike_clist;
    nlist = (u64*)regex:pike_nlist;
    regex:pike_gen = regex:pike_gen + 1;
    clen = 0;
    regex:pike_bytes = (u64)bytes;
    regex:pike_seen11 = 0;
    if (regex:clos_ok == 1) {
        ca_ = offs_[0];
        cb_ = offs_[1];
        cj_ = ca_;
        while (cj_ < cb_) {
            cq_ = data_[cj_];
            if (seen_[cq_] != regex:pike_gen) {
                seen_[cq_] = regex:pike_gen;
                clist[clen] = cq_;
                clen = clen + 1;
                if (prog[cq_ * 4] == 11) { regex:pike_seen11 = 1; }
            }
            cj_ = cj_ + 1;
        }
    }
    else { pike_add(h, prog, null, bytelen, clist, clen*adr, 0, pos); }
    if (clen == 0) {
        regex:pike_bytes = 0;
        return(0);
    }
    while (pos <= bytelen && found == 0) {
        if (regex:pike_seen11 == 1) { found = 1; }
        if (found == 1 || pos == bytelen) { break; }
        regex:pike_gen = regex:pike_gen + 1;
        regex:pike_seen11 = 0;
        nlen = 0;
        cp = (u64)bytes[pos];
        i = 0;
        while (i < clen) {
            pc = clist[i];
            kind = prog[pc * 4];
            x = prog[pc * 4 + 1];
            if (kind == 0) {
                if (cp == x) {
                    if (regex:clos_ok == 1) {
                        if (pc + 1 < regex:hdr_prog_len) {
                            ca_ = offs_[pc + 1];
                            cb_ = offs_[pc + 2];
                            cj_ = ca_;
                            while (cj_ < cb_) {
                                cq_ = data_[cj_];
                                if (seen_[cq_] != regex:pike_gen) {
                                    seen_[cq_] = regex:pike_gen;
                                    nlist[nlen] = cq_;
                                    nlen = nlen + 1;
                                    if (prog[cq_ * 4] == 11) { regex:pike_seen11 = 1; }
                                }
                                cj_ = cj_ + 1;
                            }
                        }
                    }
                    else { pike_add(h, prog, null, bytelen, nlist, nlen*adr, pc + 1, pos + 1); }
                }
            } else if (kind == 1) {
                if (cp != 10) {
                    if (regex:clos_ok == 1) {
                        if (pc + 1 < regex:hdr_prog_len) {
                            ca_ = offs_[pc + 1];
                            cb_ = offs_[pc + 2];
                            cj_ = ca_;
                            while (cj_ < cb_) {
                                cq_ = data_[cj_];
                                if (seen_[cq_] != regex:pike_gen) {
                                    seen_[cq_] = regex:pike_gen;
                                    nlist[nlen] = cq_;
                                    nlen = nlen + 1;
                                    if (prog[cq_ * 4] == 11) { regex:pike_seen11 = 1; }
                                }
                                cj_ = cj_ + 1;
                            }
                        }
                    }
                    else { pike_add(h, prog, null, bytelen, nlist, nlen*adr, pc + 1, pos + 1); }
                }
            } else if (kind == 2) {
                if (pike_class_ok(h, x, cp) == 1) {
                    if (regex:clos_ok == 1) {
                        if (pc + 1 < regex:hdr_prog_len) {
                            ca_ = offs_[pc + 1];
                            cb_ = offs_[pc + 2];
                            cj_ = ca_;
                            while (cj_ < cb_) {
                                cq_ = data_[cj_];
                                if (seen_[cq_] != regex:pike_gen) {
                                    seen_[cq_] = regex:pike_gen;
                                    nlist[nlen] = cq_;
                                    nlen = nlen + 1;
                                    if (prog[cq_ * 4] == 11) { regex:pike_seen11 = 1; }
                                }
                                cj_ = cj_ + 1;
                            }
                        }
                    }
                    else { pike_add(h, prog, null, bytelen, nlist, nlen*adr, pc + 1, pos + 1); }
                }
            }
            i = i + 1;
        }
        tmp = clist;
        clist = nlist;
        nlist = tmp;
        clen = nlen;
        pos = pos + 1;
        if (clen == 0) { break; }
    }
    regex:pike_bytes = 0;
    regex:pike_clist = (u64)clist;
    regex:pike_nlist = (u64)nlist;
    return(found);
}


fn firstset_can(u64 h, u64 cp) -> u64 {
    u64* kinds = (u64*)regex:fs_kinds;
    u64* args = (u64*)regex:fs_args;
    u64 i = 0;
    u64 k = 0;
    u64 x = 0;
    while (i < regex:fs_count) {
        k = kinds[i];
        x = args[i];
        if (k == 0 && cp == x) { return(1); }
        if (k == 1 && cp != 10) { return(1); }
        if (k == 2 && pike_class_ok(h, x, cp) == 1) { return(1); }
        if (k == 10) { return(1); }
        i = i + 1;
    }
    return(0);
}

// First-consume set of a program: consume instructions reachable
// from pc 0 by epsilon steps (anchors 3/4/5 treated as passable,
// which only ever makes the set larger -- conservative for
// skipping). If kind11 is epsilon-reachable the pattern may match
// empty, and skipping is disabled.
fn pike_firstset_build(u64 h) {
    u64* prog = null;
    u64 prog_len = 0;
    re_hdr_load(h);
    prog = (u64*)regex:hdr_prog;
    prog_len = regex:hdr_prog_len;
    u64* stack = (u64*)regex:pike_stack;
    u64* seen = (u64*)regex:pike_seen;
    u64* kinds = null;
    u64* args = null;
    u64 sp = 0;
    u64 pc = 0;
    u64 kind = 0;
    u64 x = 0;
    u64 y = 0;
    u64 b = 0;
    u64 i = 0;
    if (regex:fs_kinds != 0 && regex:fs_h == h && regex:fs_prog == (u64)prog) { return; }
    if (regex:fs_kinds != 0) {
        mfree((u8*)regex:fs_kinds);
        regex:fs_kinds = 0;
    }
    if (regex:fs_args != 0) {
        mfree((u8*)regex:fs_args);
        regex:fs_args = 0;
    }
    regex:fs_h = h;
    regex:fs_prog = (u64)prog;
    regex:fs_count = 0;
    regex:fs_disabled = 0;
    kinds = (u64*)malloc((prog_len + 1) * 8);
    args = (u64*)malloc((prog_len + 1) * 8);
    if (kinds == null || args == null) {
        regex:fs_disabled = 1;
        return;
    }
    regex:fs_kinds = (u64)kinds;
    regex:fs_args = (u64)args;
    regex:pike_gen = regex:pike_gen + 1;
    stack[sp] = 0;
    sp = sp + 1;
    while (sp > 0) {
        sp = sp - 1;
        pc = stack[sp];
        if (pc >= prog_len) { continue; }
        if (seen[pc] == regex:pike_gen) { continue; }
        seen[pc] = regex:pike_gen;
        kind = prog[pc * 4];
        x = prog[pc * 4 + 1];
        y = prog[pc * 4 + 2];
        if (kind == 0 || kind == 1 || kind == 2 || kind == 10) {
            kinds[regex:fs_count] = kind;
            args[regex:fs_count] = x;
            regex:fs_count = regex:fs_count + 1;
        } else if (kind == 11) {
            regex:fs_disabled = 1;
        } else if (kind == 3 || kind == 4 || kind == 5 || kind == 6) {
            stack[sp] = pc + 1;
            sp = sp + 1;
        } else if (kind == 7 || kind == 8) {
            stack[sp] = y;
            sp = sp + 1;
            stack[sp] = x;
            sp = sp + 1;
        } else if (kind == 9) {
            stack[sp] = x;
            sp = sp + 1;
        }
    }
    if (regex:fs_disabled == 1) { return; }
    b = 0;
    while (b < 256) {
        regex:fstable[b] = 0;
        i = 0;
        while (i < regex:fs_count) {
            if (firstset_can(h, b) == 1) {
                regex:fstable[b] = 1;
                break;
            }
            i = i + 1;
        }
        b = b + 1;
    }
}

// Inject-start Pike search: one Thompson simulation over the whole
// input, injecting a fresh start thread at every position. Used by
// re_find_at for unanchored search (grep's general path). Match
// existence only; caps are left unset (callers here discard them).
fn re_pike_find(u64 h, u64 start_pos) -> u64 {
    u64* prog = null;
    u64 prog_len = 0;
    re_hdr_load(h);
    prog = (u64*)regex:hdr_prog;
    prog_len = regex:hdr_prog_len;
    u64* cps = (u64*)regex:dec_cps;
    u64 cplen = regex:dec_len;
    u64 pos = start_pos;
    u64 clen = 0;
    u64 nlen = 0;
    u64 i = 0;
    u64 pc = 0;
    u64 kind = 0;
    u64 x = 0;
    u64 found = 0;
    u64 cp = 0;
    u64 can = 0;
    u64* clist = null;
    u64* nlist = null;
    u64* tmp = null;
    u64* offs_ = null;
    u64* data_ = null;
    u64* seen_ = null;
    u64 ca_ = 0;
    u64 cb_ = 0;
    u64 cj_ = 0;
    u64 cq_ = 0;
    if (pike_prepare(h, prog_len) == 0) { return(0); }
    offs_ = (u64*)regex:clos_offs;
    data_ = (u64*)regex:clos_data;
    seen_ = (u64*)regex:pike_seen;
    clist = (u64*)regex:pike_clist;
    nlist = (u64*)regex:pike_nlist;
    regex:pike_gen = regex:pike_gen + 1;
    clen = 0;
    regex:pike_seen11 = 0;
    while (pos <= cplen && found == 0) {
        if (clen == 0 && pos < cplen && regex:fs_disabled == 0) {
            cp = cps[pos];
            can = 0;
            if (cp < 128) {
                can = (u64)regex:fstable[cp];
            } else {
                can = firstset_can(h, cp);
            }
            if (can == 0) {
                pos = pos + 1;
                continue;
            }
        }
        if (regex:clos_ok == 1) {
        ca_ = offs_[0];
        cb_ = offs_[1];
        cj_ = ca_;
        while (cj_ < cb_) {
            cq_ = data_[cj_];
            if (seen_[cq_] != regex:pike_gen) {
                seen_[cq_] = regex:pike_gen;
                clist[clen] = cq_;
                clen = clen + 1;
                if (prog[cq_ * 4] == 11) { regex:pike_seen11 = 1; }
            }
            cj_ = cj_ + 1;
        }
    }
        else { pike_add(h, prog, cps, cplen, clist, clen*adr, 0, pos); }
        if (regex:pike_seen11 == 1) { found = 1; }
        if (found == 1 || pos == cplen) { break; }
        regex:pike_gen = regex:pike_gen + 1;
        regex:pike_seen11 = 0;
        nlen = 0;
        i = 0;
        while (i < clen) {
            pc = clist[i];
            kind = prog[pc * 4];
            x = prog[pc * 4 + 1];
            if (kind == 0) {
                if (cps[pos] == x) {
                    if (regex:clos_ok == 1) {
                        if (pc + 1 < regex:hdr_prog_len) {
                            ca_ = offs_[pc + 1];
                            cb_ = offs_[pc + 2];
                            cj_ = ca_;
                            while (cj_ < cb_) {
                                cq_ = data_[cj_];
                                if (seen_[cq_] != regex:pike_gen) {
                                    seen_[cq_] = regex:pike_gen;
                                    nlist[nlen] = cq_;
                                    nlen = nlen + 1;
                                    if (prog[cq_ * 4] == 11) { regex:pike_seen11 = 1; }
                                }
                                cj_ = cj_ + 1;
                            }
                        }
                    }
                    else { pike_add(h, prog, cps, cplen, nlist, nlen*adr, pc + 1, pos + 1); }
                }
            } else if (kind == 1) {
                if (cps[pos] != 10) {
                    if (regex:clos_ok == 1) {
                        if (pc + 1 < regex:hdr_prog_len) {
                            ca_ = offs_[pc + 1];
                            cb_ = offs_[pc + 2];
                            cj_ = ca_;
                            while (cj_ < cb_) {
                                cq_ = data_[cj_];
                                if (seen_[cq_] != regex:pike_gen) {
                                    seen_[cq_] = regex:pike_gen;
                                    nlist[nlen] = cq_;
                                    nlen = nlen + 1;
                                    if (prog[cq_ * 4] == 11) { regex:pike_seen11 = 1; }
                                }
                                cj_ = cj_ + 1;
                            }
                        }
                    }
                    else { pike_add(h, prog, cps, cplen, nlist, nlen*adr, pc + 1, pos + 1); }
                }
            } else if (kind == 2) {
                if (pike_class_ok(h, x, cps[pos]) == 1) {
                    if (regex:clos_ok == 1) {
                        if (pc + 1 < regex:hdr_prog_len) {
                            ca_ = offs_[pc + 1];
                            cb_ = offs_[pc + 2];
                            cj_ = ca_;
                            while (cj_ < cb_) {
                                cq_ = data_[cj_];
                                if (seen_[cq_] != regex:pike_gen) {
                                    seen_[cq_] = regex:pike_gen;
                                    nlist[nlen] = cq_;
                                    nlen = nlen + 1;
                                    if (prog[cq_ * 4] == 11) { regex:pike_seen11 = 1; }
                                }
                                cj_ = cj_ + 1;
                            }
                        }
                    }
                    else { pike_add(h, prog, cps, cplen, nlist, nlen*adr, pc + 1, pos + 1); }
                }
            }
            i = i + 1;
        }
        tmp = clist;
        clist = nlist;
        nlist = tmp;
        clen = nlen;
        pos = pos + 1;
    }
    regex:pike_clist = (u64)clist;
    regex:pike_nlist = (u64)nlist;
    return(found);
}


fn text_is_ascii(u8* t, u64 n) -> u64 {
    u64 i = 0;
    u64 w = 0;
    u64* wp = null;
    while (i + 8 <= n) {
        wp = (u64*)(t + i);
        w = wp[0];
        if ((w & 0x8080808080808080) != 0) { return(0); }
        i = i + 8;
    }
    while (i < n) {
        if (t[i] >= 128) { return(0); }
        i = i + 1;
    }
    return(1);
}

// Byte-direct variant of re_pike_find for pure-ASCII input: codepoints
// are the bytes themselves, so no utf8_decode is needed. Caller must
// have verified text_is_ascii. pike_bytes makes pike_add's anchor
// checks read bytes instead of the cps array.
fn re_pike_find_bytes(u64 h, u8* bytes, u64 bytelen, u64 start_pos) -> u64 {
    u64* prog = null;
    u64 prog_len = 0;
    re_hdr_load(h);
    prog = (u64*)regex:hdr_prog;
    prog_len = regex:hdr_prog_len;
    u64 pos = start_pos;
    u64 clen = 0;
    u64 nlen = 0;
    u64 i = 0;
    u64 pc = 0;
    u64 kind = 0;
    u64 x = 0;
    u64 found = 0;
    u64 cp = 0;
    u64 can = 0;
    u64* clist = null;
    u64* nlist = null;
    u64* tmp = null;
    u64* offs_ = null;
    u64* data_ = null;
    u64* seen_ = null;
    u64 ca_ = 0;
    u64 cb_ = 0;
    u64 cj_ = 0;
    u64 cq_ = 0;
    if (pike_prepare(h, prog_len) == 0) { return(0); }
    offs_ = (u64*)regex:clos_offs;
    data_ = (u64*)regex:clos_data;
    seen_ = (u64*)regex:pike_seen;
    clist = (u64*)regex:pike_clist;
    nlist = (u64*)regex:pike_nlist;
    regex:pike_gen = regex:pike_gen + 1;
    clen = 0;
    regex:pike_bytes = (u64)bytes;
    regex:pike_seen11 = 0;
    while (pos <= bytelen && found == 0) {
        if (clen == 0 && pos < bytelen && regex:fs_disabled == 0) {
            cp = (u64)bytes[pos];
            can = 0;
            if (cp < 128) {
                can = (u64)regex:fstable[cp];
            } else {
                can = firstset_can(h, cp);
            }
            if (can == 0) {
                pos = pos + 1;
                continue;
            }
        }
        if (regex:clos_ok == 1) {
        ca_ = offs_[0];
        cb_ = offs_[1];
        cj_ = ca_;
        while (cj_ < cb_) {
            cq_ = data_[cj_];
            if (seen_[cq_] != regex:pike_gen) {
                seen_[cq_] = regex:pike_gen;
                clist[clen] = cq_;
                clen = clen + 1;
                if (prog[cq_ * 4] == 11) { regex:pike_seen11 = 1; }
            }
            cj_ = cj_ + 1;
        }
    }
        else { pike_add(h, prog, null, bytelen, clist, clen*adr, 0, pos); }
        if (regex:pike_seen11 == 1) { found = 1; }
        if (found == 1 || pos == bytelen) { break; }
        regex:pike_gen = regex:pike_gen + 1;
        regex:pike_seen11 = 0;
        nlen = 0;
        cp = (u64)bytes[pos];
        i = 0;
        while (i < clen) {
            pc = clist[i];
            kind = prog[pc * 4];
            x = prog[pc * 4 + 1];
            if (kind == 0) {
                if (cp == x) {
                    if (regex:clos_ok == 1) {
                        if (pc + 1 < regex:hdr_prog_len) {
                            ca_ = offs_[pc + 1];
                            cb_ = offs_[pc + 2];
                            cj_ = ca_;
                            while (cj_ < cb_) {
                                cq_ = data_[cj_];
                                if (seen_[cq_] != regex:pike_gen) {
                                    seen_[cq_] = regex:pike_gen;
                                    nlist[nlen] = cq_;
                                    nlen = nlen + 1;
                                    if (prog[cq_ * 4] == 11) { regex:pike_seen11 = 1; }
                                }
                                cj_ = cj_ + 1;
                            }
                        }
                    }
                    else { pike_add(h, prog, null, bytelen, nlist, nlen*adr, pc + 1, pos + 1); }
                }
            } else if (kind == 1) {
                if (cp != 10) {
                    if (regex:clos_ok == 1) {
                        if (pc + 1 < regex:hdr_prog_len) {
                            ca_ = offs_[pc + 1];
                            cb_ = offs_[pc + 2];
                            cj_ = ca_;
                            while (cj_ < cb_) {
                                cq_ = data_[cj_];
                                if (seen_[cq_] != regex:pike_gen) {
                                    seen_[cq_] = regex:pike_gen;
                                    nlist[nlen] = cq_;
                                    nlen = nlen + 1;
                                    if (prog[cq_ * 4] == 11) { regex:pike_seen11 = 1; }
                                }
                                cj_ = cj_ + 1;
                            }
                        }
                    }
                    else { pike_add(h, prog, null, bytelen, nlist, nlen*adr, pc + 1, pos + 1); }
                }
            } else if (kind == 2) {
                if (pike_class_ok(h, x, cp) == 1) {
                    if (regex:clos_ok == 1) {
                        if (pc + 1 < regex:hdr_prog_len) {
                            ca_ = offs_[pc + 1];
                            cb_ = offs_[pc + 2];
                            cj_ = ca_;
                            while (cj_ < cb_) {
                                cq_ = data_[cj_];
                                if (seen_[cq_] != regex:pike_gen) {
                                    seen_[cq_] = regex:pike_gen;
                                    nlist[nlen] = cq_;
                                    nlen = nlen + 1;
                                    if (prog[cq_ * 4] == 11) { regex:pike_seen11 = 1; }
                                }
                                cj_ = cj_ + 1;
                            }
                        }
                    }
                    else { pike_add(h, prog, null, bytelen, nlist, nlen*adr, pc + 1, pos + 1); }
                }
            }
            i = i + 1;
        }
        tmp = clist;
        clist = nlist;
        nlist = tmp;
        clen = nlen;
        pos = pos + 1;
    }
    regex:pike_bytes = 0;
    regex:pike_clist = (u64)clist;
    regex:pike_nlist = (u64)nlist;
    return(found);
}

fn re_run(u64 h, u64 start_pos, u64* caps_out) -> u64 {
    u64* prog = null;
    u64 ncaps = 0;
    re_hdr_load(h);
    prog = (u64*)regex:hdr_prog;
    ncaps = regex:hdr_ncaps;
    if (regex:pike_on == 1 && regex:hdr_word8 == 1) {
        return(re_pike(h, start_pos));
    }
    u64* cps = (u64*)regex:dec_cps;
    u64 cplen = regex:dec_len;
    u64 stack_len = 0;
    u64 steps = 0;
    u64 pc = 0;
    u64 pos = 0;
    u64* caps = null;
    u64* vstack = null;
    u64* scr2 = null;
    u64 kind = 0;
    u64 x = 0;
    u64 y = 0;
    u64 z = 0;
    u64 found = 0;
    u64 i = 0;
    u64 stalled = 0;
    u64 mark = 0;
    u64 greedy = 0;
    u64 a1 = 0;
    u64 b1 = 0;
    u64 blen = 0;
    u64 ok = 0;
    u64 k = 0;
    u64 before = 0;
    u64 afterw = 0;
    u64 stride = ncaps + 2;
    u64 fidx = 0;
    u64 fb = 0;
    regex:vm_stride = stride;
    regex:vm_ncaps_cur = ncaps;
    if (regex:vm_stack != 0 && regex:vm_built_stride != stride) {
        mfree((u8*)regex:vm_stack);
        regex:vm_stack = 0;
        regex:vm_cap = 0;
    }
    if (regex:vm_stack == 0) {
        regex:vm_stack = (u64)malloc(1024 * stride * 8);
        regex:vm_cap = 1024;
        regex:vm_built_stride = stride;
    }
    if (regex:vm_scr_cap < ncaps) {
        if (regex:vm_scr != 0) { mfree((u8*)regex:vm_scr); }
        regex:vm_scr = (u64)malloc(ncaps * 8);
        regex:vm_scr_cap = ncaps;
    }
    if (regex:vm_scr2_cap < ncaps) {
        if (regex:vm_scr2 != 0) { mfree((u8*)regex:vm_scr2); }
        regex:vm_scr2 = (u64)malloc(ncaps * 8);
        regex:vm_scr2_cap = ncaps;
    }
    if (regex:vm_stack == 0 || regex:vm_scr == 0 || regex:vm_scr2 == 0) {
        return(0);
    }
    scr2 = (u64*)regex:vm_scr2;
    stack_len = push_frame2(0, 0, start_pos, null);
    while (stack_len > 0 && found == 0) {
        stack_len = stack_len - 1;
        fidx = stack_len;
        vstack = (u64*)regex:vm_stack;
        pc = vstack[fidx * stride];
        pos = vstack[fidx * stride + 1];
        caps = vstack + (fidx * stride + 2) * 8;
        steps = steps + 1;
        if (steps > 4000000) {
            break;
        }
        kind = prog[pc * 4];
        x = prog[pc * 4 + 1];
        y = prog[pc * 4 + 2];
        z = prog[pc * 4 + 3];
        if (kind == 11) {
            memcpy((u8*)caps_out, (u8*)caps, ncaps * 8);
            found = 1;
            break;
        } else if (kind == 0) {
            if (pos < cplen && cps[pos] == x) {
                if (stack_len < regex:vm_cap) {
                fb = stack_len * stride;
                vstack = (u64*)regex:vm_stack;
                vstack[fb] = pc + 1;
                vstack[fb + 1] = pos + 1;
                k = 0;
                while (k < ncaps) {
                    vstack[fb + 2 + k] = caps[k];
                    k = k + 1;
                }
                stack_len = stack_len + 1;
            } else {
                stack_len = push_frame2(stack_len, pc + 1, pos + 1, caps);
            }
                continue;
            }
        } else if (kind == 1) {
            if (pos < cplen && cps[pos] != 10) {
                if (stack_len < regex:vm_cap) {
                fb = stack_len * stride;
                vstack = (u64*)regex:vm_stack;
                vstack[fb] = pc + 1;
                vstack[fb + 1] = pos + 1;
                k = 0;
                while (k < ncaps) {
                    vstack[fb + 2 + k] = caps[k];
                    k = k + 1;
                }
                stack_len = stack_len + 1;
            } else {
                stack_len = push_frame2(stack_len, pc + 1, pos + 1, caps);
            }
                continue;
            }
        } else if (kind == 2) {
            if (pos < cplen && re_class_matches(h, x, cps[pos]) == 1) {
                if (stack_len < regex:vm_cap) {
                fb = stack_len * stride;
                vstack = (u64*)regex:vm_stack;
                vstack[fb] = pc + 1;
                vstack[fb + 1] = pos + 1;
                k = 0;
                while (k < ncaps) {
                    vstack[fb + 2 + k] = caps[k];
                    k = k + 1;
                }
                stack_len = stack_len + 1;
            } else {
                stack_len = push_frame2(stack_len, pc + 1, pos + 1, caps);
            }
                continue;
            }
        } else if (kind == 3) {
            if (pos == 0 || cps[pos - 1] == 10) {
                if (stack_len < regex:vm_cap) {
                fb = stack_len * stride;
                vstack = (u64*)regex:vm_stack;
                vstack[fb] = pc + 1;
                vstack[fb + 1] = pos;
                k = 0;
                while (k < ncaps) {
                    vstack[fb + 2 + k] = caps[k];
                    k = k + 1;
                }
                stack_len = stack_len + 1;
            } else {
                stack_len = push_frame2(stack_len, pc + 1, pos, caps);
            }
                continue;
            }
        } else if (kind == 4) {
            if (pos == cplen || cps[pos] == 10) {
                if (stack_len < regex:vm_cap) {
                fb = stack_len * stride;
                vstack = (u64*)regex:vm_stack;
                vstack[fb] = pc + 1;
                vstack[fb + 1] = pos;
                k = 0;
                while (k < ncaps) {
                    vstack[fb + 2 + k] = caps[k];
                    k = k + 1;
                }
                stack_len = stack_len + 1;
            } else {
                stack_len = push_frame2(stack_len, pc + 1, pos, caps);
            }
                continue;
            }
        } else if (kind == 5) {
            before = 0;
            afterw = 0;
            if (pos > 0 && is_word_cp(cps[pos - 1]) == 1) {
                before = 1;
            }
            if (pos < cplen && is_word_cp(cps[pos]) == 1) {
                afterw = 1;
            }
            if ((before != afterw) == (x == 0)) {
                if (stack_len < regex:vm_cap) {
                fb = stack_len * stride;
                vstack = (u64*)regex:vm_stack;
                vstack[fb] = pc + 1;
                vstack[fb + 1] = pos;
                k = 0;
                while (k < ncaps) {
                    vstack[fb + 2 + k] = caps[k];
                    k = k + 1;
                }
                stack_len = stack_len + 1;
            } else {
                stack_len = push_frame2(stack_len, pc + 1, pos, caps);
            }
                continue;
            }
        } else if (kind == 6) {
            if (x < ncaps) {
                caps[x] = pos + 1;
            }
            if (stack_len < regex:vm_cap) {
                fb = stack_len * stride;
                vstack = (u64*)regex:vm_stack;
                vstack[fb] = pc + 1;
                vstack[fb + 1] = pos;
                k = 0;
                while (k < ncaps) {
                    vstack[fb + 2 + k] = caps[k];
                    k = k + 1;
                }
                stack_len = stack_len + 1;
            } else {
                stack_len = push_frame2(stack_len, pc + 1, pos, caps);
            }
            continue;
        } else if (kind == 7) {
            k = 0;
            while (k < ncaps) {
                scr2[k] = caps[k];
                k = k + 1;
            }
if (stack_len < regex:vm_cap) {
                fb = stack_len * stride;
                vstack = (u64*)regex:vm_stack;
                vstack[fb] = y;
                vstack[fb + 1] = pos;
                k = 0;
                while (k < ncaps) {
                    vstack[fb + 2 + k] = scr2[k];
                    k = k + 1;
                }
                stack_len = stack_len + 1;
            } else {
                stack_len = push_frame2(stack_len, y, pos, scr2);
            }
            vstack = (u64*)regex:vm_stack;
            caps = vstack + (fidx * stride + 2) * 8;
            if (stack_len < regex:vm_cap) {
                fb = stack_len * stride;
                vstack = (u64*)regex:vm_stack;
                vstack[fb] = x;
                vstack[fb + 1] = pos;
                k = 0;
                while (k < ncaps) {
                    vstack[fb + 2 + k] = caps[k];
                    k = k + 1;
                }
                stack_len = stack_len + 1;
            } else {
                stack_len = push_frame2(stack_len, x, pos, caps);
            }
            continue;
        } else if (kind == 8) {
            mark = z / 2;
            greedy = z % 2;
            stalled = 0;
            if (mark < ncaps && caps[mark] == pos + 1) {
                stalled = 1;
            }
            if (stalled == 0) {
                k = 0;
                while (k < ncaps) {
                    scr2[k] = caps[k];
                    k = k + 1;
                }
                if (mark < ncaps) {
                    scr2[mark] = pos + 1;
                }
            }
            if (greedy == 1) {
                if (stack_len < regex:vm_cap) {
                fb = stack_len * stride;
                vstack = (u64*)regex:vm_stack;
                vstack[fb] = y;
                vstack[fb + 1] = pos;
                k = 0;
                while (k < ncaps) {
                    vstack[fb + 2 + k] = caps[k];
                    k = k + 1;
                }
                stack_len = stack_len + 1;
            } else {
                stack_len = push_frame2(stack_len, y, pos, caps);
            }
                if (stalled == 0) {
                    vstack = (u64*)regex:vm_stack;
                    caps = vstack + (fidx * stride + 2) * 8;
                    if (stack_len < regex:vm_cap) {
                fb = stack_len * stride;
                vstack = (u64*)regex:vm_stack;
                vstack[fb] = x;
                vstack[fb + 1] = pos;
                k = 0;
                while (k < ncaps) {
                    vstack[fb + 2 + k] = scr2[k];
                    k = k + 1;
                }
                stack_len = stack_len + 1;
            } else {
                stack_len = push_frame2(stack_len, x, pos, scr2);
            }
                }
            } else {
                if (stalled == 0) {
                    if (stack_len < regex:vm_cap) {
                fb = stack_len * stride;
                vstack = (u64*)regex:vm_stack;
                vstack[fb] = x;
                vstack[fb + 1] = pos;
                k = 0;
                while (k < ncaps) {
                    vstack[fb + 2 + k] = scr2[k];
                    k = k + 1;
                }
                stack_len = stack_len + 1;
            } else {
                stack_len = push_frame2(stack_len, x, pos, scr2);
            }
                    vstack = (u64*)regex:vm_stack;
                    caps = vstack + (fidx * stride + 2) * 8;
                }
                if (stack_len < regex:vm_cap) {
                fb = stack_len * stride;
                vstack = (u64*)regex:vm_stack;
                vstack[fb] = y;
                vstack[fb + 1] = pos;
                k = 0;
                while (k < ncaps) {
                    vstack[fb + 2 + k] = caps[k];
                    k = k + 1;
                }
                stack_len = stack_len + 1;
            } else {
                stack_len = push_frame2(stack_len, y, pos, caps);
            }
            }
            continue;
        } else if (kind == 9) {
            if (stack_len < regex:vm_cap) {
                fb = stack_len * stride;
                vstack = (u64*)regex:vm_stack;
                vstack[fb] = x;
                vstack[fb + 1] = pos;
                k = 0;
                while (k < ncaps) {
                    vstack[fb + 2 + k] = caps[k];
                    k = k + 1;
                }
                stack_len = stack_len + 1;
            } else {
                stack_len = push_frame2(stack_len, x, pos, caps);
            }
            continue;
        } else if (kind == 10) {
            ok = 0;
            if (x * 2 + 1 < ncaps) {
                a1 = caps[x * 2];
                b1 = caps[x * 2 + 1];
                if (a1 != 0 && b1 != 0) {
                    blen = (b1 - 1) - (a1 - 1);
                    ok = 1;
                    k = 0;
                    while (k < blen) {
                        if (a1 - 1 + k >= cplen || pos + k >= cplen || cps[a1 - 1 + k] != cps[pos + k]) {
                            ok = 0;
                            break;
                        }
                        k = k + 1;
                    }
                }
            }
            if (ok == 1) {
                if (stack_len < regex:vm_cap) {
                fb = stack_len * stride;
                vstack = (u64*)regex:vm_stack;
                vstack[fb] = pc + 1;
                vstack[fb + 1] = pos + blen;
                k = 0;
                while (k < ncaps) {
                    vstack[fb + 2 + k] = caps[k];
                    k = k + 1;
                }
                stack_len = stack_len + 1;
            } else {
                stack_len = push_frame2(stack_len, pc + 1, pos + blen, caps);
            }
                continue;
            }
        }
    }
    return(found);
}

fn re_find_at(u64 h, u8* text, u64 textlen, u64 start_param, u8* caps_bytes) -> u64 {
    u64 ngroups = 0;
    u64 ncaps = 0;
    re_hdr_load(h);
    ngroups = regex:hdr_ngroups;
    ncaps = regex:hdr_ncaps;
    u64 cplen = 0;
    u64 startcp = 0;
    u64 pos = 0;
    u64 found = 0;
    u8* caps_slots = null;
    u64* bytepos = null;
    u64 g = 0;
    u64 s1 = 0;
    u64 s2 = 0;
    u64 pike_ok = 0;
    if (regex:pike_on == 1 && regex:hdr_word8 == 1) {
        pike_ok = 1;
    }
    if (pike_ok == 1 && text_is_ascii(text, textlen) == 1) {
        startcp = start_param;
        if (startcp > textlen) {
            startcp = textlen;
        }
        found = re_pike_find_bytes(h, text, textlen, startcp);
        if (found == 1) {
            g = 0;
            while (g <= ngroups) {
                store_u64_at(caps_bytes, g * 2, 18446744073709551615);
                store_u64_at(caps_bytes, g * 2 + 1, 18446744073709551615);
                g = g + 1;
            }
        }
        utf8_free();
        return(found);
    }
    if (pike_ok == 1) {
        regex:dec_skip_pos = 1;
    }
    cplen = utf8_decode(text, textlen);
    regex:dec_skip_pos = 0;
    bytepos = (u64*)regex:dec_pos;
    startcp = start_param;
    if (startcp > cplen) {
        startcp = cplen;
    }
    if (pike_ok == 1) {
        found = re_pike_find(h, startcp);
        if (found == 1) {
            g = 0;
            while (g <= ngroups) {
                store_u64_at(caps_bytes, g * 2, 18446744073709551615);
                store_u64_at(caps_bytes, g * 2 + 1, 18446744073709551615);
                g = g + 1;
            }
        }
        utf8_free();
        return(found);
    }
    caps_slots = malloc(ncaps * 8);
    if (caps_slots == null) {
        return(0);
    }
    pos = startcp;
    while (pos <= cplen && found == 0) {
        u64 i = 0;
        while (i < ncaps) {
            store_u64_at(caps_slots, i, 0);
            i = i + 1;
        }
        if (re_run(h, pos, caps_slots) == 1) {
            found = 1;
            g = 0;
            while (g <= ngroups) {
                s1 = load_u64_at(caps_slots, g * 2);
                s2 = load_u64_at(caps_slots, g * 2 + 1);
                if (s1 != 0 && s2 != 0 && s1 - 1 <= s2 - 1) {
                    store_u64_at(caps_bytes, g * 2, load_u64_at((u8*)bytepos, s1 - 1));
                    store_u64_at(caps_bytes, g * 2 + 1, load_u64_at((u8*)bytepos, s2 - 1));
                } else {
                    store_u64_at(caps_bytes, g * 2, 18446744073709551615);
                    store_u64_at(caps_bytes, g * 2 + 1, 18446744073709551615);
                }
                g = g + 1;
            }
        }
        pos = pos + 1;
    }
    mfree(caps_slots);
    utf8_free();
    return(found);
}

fn re_match_at_bytepos(u64 h, u8* text, u64 textlen, u64 bytepos_want) -> u64 {
    u64 ncaps = 0;
    re_hdr_load(h);
    ncaps = regex:hdr_ncaps;
    u8* caps_slots = null;
    u64 slot_malloc = 0;
    u64 cplen = 0;
    u64* bytepos = null;
    u64 cp = 0;
    u64 r = 0;
    if (regex:pike_on == 1 && regex:hdr_word8 == 1 && text_is_ascii(text, textlen) == 1) {
        if (bytepos_want <= textlen) {
            r = re_pike_bytes(h, text, textlen, bytepos_want);
        }
        utf8_free();
        return(r);
    }
    if (regex:pike_on == 1 && regex:hdr_word8 == 1 && ncaps * 8 <= 1024) {
        caps_slots = regex:caps_scratch2*adr;
    } else {
        caps_slots = malloc(ncaps * 8);
        slot_malloc = 1;
    }
    if (caps_slots == null) {
        return(0);
    }
    cplen = utf8_decode(text, textlen);
    bytepos = (u64*)regex:dec_pos;
    cp = cplen;
    if (bytepos_want == textlen) {
        cp = cplen;
    } else if (bytepos != null && bytepos_want < cplen && bytepos[bytepos_want] == bytepos_want) {
        cp = bytepos_want;
    } else if (bytepos != null) {
        u64 i = 0;
        cp = cplen + 1;
        while (i < cplen) {
            if (bytepos[i] == bytepos_want) {
                cp = i;
                break;
            }
            i = i + 1;
        }
    }
    if (cp <= cplen) {
        r = re_run(h, cp, (u64*)caps_slots);
    }
    if (slot_malloc == 1) {
        mfree(caps_slots);
    }
    utf8_free();
    return(r);
}

fn re_is_match(u64 h, u8* text, u64 textlen) -> u64 {
    u64 ngroups = 0;
    u8* caps = null;
    u64 r = 0;
    re_hdr_load(h);
    ngroups = regex:hdr_ngroups;
    if (regex:pike_on == 1 && regex:hdr_word8 == 1 && (ngroups + 1) * 16 <= 1024) {
        return(re_find_at(h, text, textlen, 0, regex:caps_scratch*adr));
    }
    caps = malloc((ngroups + 1) * 16);
    if (caps == null) {
        return(0);
    }
    r = re_find_at(h, text, textlen, 0, caps);
    mfree(caps);
    return(r);
}

fn re_new(u8* pat, u64 patlen, u64 ere, u8* errbuf, u64 errcap) -> u64 {
    u64 root = 0;
    u64 handle = 0;
    u64 cap_base = 0;
    u64 cplen = 0;
    u64 i = 0;
    u64* nprog = null;
    u64 pike_ok = 1;
    u64 pike_loop = 0;
    u64 ii = 0;
    regex:p_ere = ere;
    regex:p_groups = 0;
    regex:p_pos = 0;
    regex:pool_ptr = 0;
    regex:pool_cap = 0;
    regex:pool_len = 0;
    regex:prog_ptr = 0;
    regex:prog_cap = 0;
    regex:prog_len = 0;
    regex:marks = 0;
    regex:cls_ptr = 0;
    regex:cls_cap = 0;
    regex:cls_len = 0;
    regex:itm_ptr = 0;
    regex:itm_cap = 0;
    regex:itm_len = 0;
    regex:errbuf[0] = 0;
    cplen = utf8_decode(pat, patlen);
    regex:p_cps = regex:dec_cps;
    regex:p_len = cplen;
    regex:pool_ptr = (u64)malloc(1024 * 64);
    regex:pool_cap = 1024;
    regex:prog_ptr = (u64)malloc(1024 * 32);
    regex:prog_cap = 1024;
    regex:cls_ptr = (u64)malloc(1024 * 32);
    regex:cls_cap = 1024;
    regex:itm_ptr = (u64)malloc(4096 * 24);
    regex:itm_cap = 4096;
    if (regex:pool_ptr == 0 || regex:prog_ptr == 0 || regex:cls_ptr == 0 || regex:itm_ptr == 0) {
        copy_str_to(errbuf, errcap, "out of memory");
        utf8_free();
        return(0);
    }
    root = parse_alt();
    if (root == 18446744073709551615) {
        copy_str_to(errbuf, errcap, regex:errbuf*adr);
        utf8_free();
        return(0);
    }
    cap_base = 2 * (regex:p_groups + 1);
    regex:cap_base = cap_base;
    prog_push(6, 0, 0, 0);
    emit_node(root);
    prog_push(6, 1, 0, 0);
    prog_push(11, 0, 0, 0);
    handle = (u64)malloc(72);
    if (handle == 0) {
        copy_str_to(errbuf, errcap, "out of memory");
        utf8_free();
        return(0);
    }
    store_u64_at((u8*)handle, 0, regex:prog_ptr);
    store_u64_at((u8*)handle, 1, regex:prog_len);
    store_u64_at((u8*)handle, 2, regex:p_groups);
    store_u64_at((u8*)handle, 3, cap_base + regex:marks);
    store_u64_at((u8*)handle, 4, regex:cls_ptr);
    store_u64_at((u8*)handle, 5, regex:cls_len);
    store_u64_at((u8*)handle, 6, regex:itm_ptr);
    store_u64_at((u8*)handle, 7, regex:itm_len);
    nprog = (u64*)regex:prog_ptr;
    pike_ok = 1;
    pike_loop = 0;
    ii = 0;
    while (ii < regex:prog_len) {
        if (nprog[ii * 4] == 10) { pike_ok = 0; }
        if (nprog[ii * 4] == 8) { pike_loop = 1; }
        ii = ii + 1;
    }
    if (pike_loop == 0) { pike_ok = 0; }
    store_u64_at((u8*)handle, 8, pike_ok);
    mfree((u8*)regex:pool_ptr);
    regex:pool_ptr = 0;
    utf8_free();
    return(handle);
}

fn copy_str_to(u8* dst, u64 cap, u8* src) {
    u64 i = 0;
    while (src[i] != 0 && i + 1 < cap) {
        dst[i] = src[i];
        i = i + 1;
    }
    dst[i] = 0;
}
