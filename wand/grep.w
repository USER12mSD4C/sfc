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
    u64 lit_p = 0;
    u64 lit_l = 0;
    u64 litlow_p = 0;
    u64 lit_start_ok = 0;
    u64 lit_mode = 0;
    u64 lit_br_base = 0;
    u64 lit_br_offs = 0;
    u64 lit_br_n = 0;
    u64 lit_br_low_base = 0;
    u64 patlow_p = 0;
    u64 lowb_p = 0;
    u64 lowb_cap = 0;
    u8 nlvec[16];
    u8 fcvec[16];
    u8 ctztab[32];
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

fn memmem_icase(u8* hay, u64 hlen, u8* needle_low, u64 nlen) -> i64 {
    u64 i = 0;
    u64 last = 0;
    u8 first = 0;
    if (nlen == 0) { return(0); }
    if (nlen > hlen) { return(-1); }
    grep_low_init();
    first = needle_low[0];
    last = hlen - nlen;
    while (i <= last) {
        if (grepct:lowtab[hay[i]] != first) {
            i = i + 1;
            continue;
        }
        if (1) {
            u64 j = 1;
            u64 ok = 1;
            while (j < nlen) {
                if (grepct:lowtab[hay[i + j]] != needle_low[j]) { ok = 0; break; }
                j = j + 1;
            }
            if (ok == 1) { return((i64)i); }
        }
        i = i + 1;
    }
    return(-1);
}

fn lower_dup(u8* src, u64 len) -> u64 {
    u8* nb = malloc(len + 1);
    u64 j = 0;
    if (nb == null) { return(0); }
    grep_low_init();
    while (j < len) {
        nb[j] = grepct:lowtab[src[j]];
        j = j + 1;
    }
    nb[len] = 0;
    return((u64)nb);
}

fn grep_re_match(u8* line, u64 len) -> i64 {
    u8* buf = line;
    if (grepct:icase_g == 1) {
        u64 i = 0;
        if (grepct:lowb_p == 0 || grepct:lowb_cap < len + 1) {
            u8* nb = malloc(len + 1);
            if (nb == null) { return(-1); }
            if (grepct:lowb_p != 0) { mfree((u8*)grepct:lowb_p); }
            grepct:lowb_p = (u64)nb;
            grepct:lowb_cap = len + 1;
        }
        buf = (u8*)grepct:lowb_p;
        grep_low_init();
        while (i < len) {
            buf[i] = grepct:lowtab[line[i]];
            i = i + 1;
        }
        buf[len] = 0;
    }
    if (re_is_match(grepct:re_handle, buf, len) == 1) {
        return(0);
    }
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
            while ((t & 255) == 0) {
                t = t >> 8;
                bit = bit + 8;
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

fn extract_best_literal(u8* pat, u64 plen, u64 ere, u64 icase) {
    u8* cur = malloc(plen + 1);
    u8* best = malloc(plen + 1);
    u8* runbuf = malloc(plen + 1);
    u64* run_off = malloc((plen + 1) * 8);
    u64* run_poff = malloc((plen + 1) * 8);
    u64* run_len = malloc((plen + 1) * 8);
    u64* run_br = malloc((plen + 1) * 8);
    u64 curlen = 0;
    u64 runbuf_len = 0;
    u64 nruns = 0;
    u64 branch = 0;
    u64 depth = 0;
    u64 run_depth = 0;
    u64 run_poff_cur = 0;
    u64* br_start = malloc((plen + 1) * 8);
    u64 poff_ok2 = 0;
    u64 all_ascii2 = 0;
    u64 bi2 = 0;
    u64 bs2 = 0;
    u64 ok_all = 0;
    u64 bb2 = 0;
    u64 fr2 = 0;
    u64 rr2 = 0;
    u64* offs2 = null;
    u64 best_idx = 0;
    u64 i = 0;
    u8 c = 0;
    u64 done = 0;
    u64 bestlen = 0;
    u64 r = 0;
    u64 r2 = 0;
    u64 b = 0;
    u64 ok = 0;
    u64 found = 0;
    grepct:lit_p = 0;
    grepct:lit_l = 0;
    if (cur == null || best == null || runbuf == null || run_off == null || run_len == null || run_br == null || br_start == null) { return; }
    br_start[0] = 0;
    while (i < plen && done == 0) {
        c = pat[i];
        if (c == 92) {
            u8 nc = 0;
            if (i + 1 >= plen) { break; }
            nc = pat[i + 1];
            if ((nc >= 65 && nc <= 90) || (nc >= 97 && nc <= 122) || (nc >= 48 && nc <= 57)) {
                if (curlen > 0 && run_depth == 0) { memcpy(runbuf + runbuf_len, cur, curlen); run_off[nruns] = runbuf_len; run_len[nruns] = curlen; run_br[nruns] = branch; run_poff[nruns] = run_poff_cur; nruns = nruns + 1; runbuf_len = runbuf_len + curlen; }
                curlen = 0;
                i = i + 2;
                continue;
            }
            if (ere == 0 && (nc == 43 || nc == 63)) {
                if (curlen > 0) { curlen = curlen - 1; }
                if (curlen > 0 && run_depth == 0) { memcpy(runbuf + runbuf_len, cur, curlen); run_off[nruns] = runbuf_len; run_len[nruns] = curlen; run_br[nruns] = branch; run_poff[nruns] = run_poff_cur; nruns = nruns + 1; runbuf_len = runbuf_len + curlen; }
                curlen = 0;
                i = i + 2;
                continue;
            }
            if (ere == 0 && nc == 124) {
                if (curlen > 0 && run_depth == 0) { memcpy(runbuf + runbuf_len, cur, curlen); run_off[nruns] = runbuf_len; run_len[nruns] = curlen; run_br[nruns] = branch; run_poff[nruns] = run_poff_cur; nruns = nruns + 1; runbuf_len = runbuf_len + curlen; }
                curlen = 0;
                if (depth == 0) { branch = branch + 1; br_start[branch] = i + 2; }
                i = i + 2;
                continue;
            }
            if (ere == 0 && nc == 40) {
                if (curlen > 0 && run_depth == 0) { memcpy(runbuf + runbuf_len, cur, curlen); run_off[nruns] = runbuf_len; run_len[nruns] = curlen; run_br[nruns] = branch; run_poff[nruns] = run_poff_cur; nruns = nruns + 1; runbuf_len = runbuf_len + curlen; }
                curlen = 0;
                depth = depth + 1;
                i = i + 2;
                continue;
            }
            if (ere == 0 && nc == 41) {
                curlen = 0;
                if (depth > 0) { depth = depth - 1; }
                i = i + 2;
                continue;
            }
            if (ere == 0 && nc == 125) {
                if (curlen > 0 && run_depth == 0) { memcpy(runbuf + runbuf_len, cur, curlen); run_off[nruns] = runbuf_len; run_len[nruns] = curlen; run_br[nruns] = branch; run_poff[nruns] = run_poff_cur; nruns = nruns + 1; runbuf_len = runbuf_len + curlen; }
                curlen = 0;
                i = i + 2;
                continue;
            }
            if (ere == 0 && nc == 123) {
                u64 j = i + 2;
                if (curlen > 0) { curlen = curlen - 1; }
                if (curlen > 0 && run_depth == 0) { memcpy(runbuf + runbuf_len, cur, curlen); run_off[nruns] = runbuf_len; run_len[nruns] = curlen; run_br[nruns] = branch; run_poff[nruns] = run_poff_cur; nruns = nruns + 1; runbuf_len = runbuf_len + curlen; }
                curlen = 0;
                while (j < plen && pat[j] != 125) { j = j + 1; }
                if (j >= plen) { done = 1; break; }
                i = j + 1;
                continue;
            }
            if (curlen == 0) { run_depth = depth; run_poff_cur = i; }
            cur[curlen] = nc;
            curlen = curlen + 1;
            i = i + 2;
            continue;
        }
        if (c == 91) {
            u64 j = i + 1;
            if (curlen > 0 && run_depth == 0) { memcpy(runbuf + runbuf_len, cur, curlen); run_off[nruns] = runbuf_len; run_len[nruns] = curlen; run_br[nruns] = branch; run_poff[nruns] = run_poff_cur; nruns = nruns + 1; runbuf_len = runbuf_len + curlen; }
            curlen = 0;
            if (j < plen && pat[j] == 94) { j = j + 1; }
            if (j < plen && pat[j] == 93) { j = j + 1; }
            while (j < plen && pat[j] != 93) {
                if (pat[j] == 92 && j + 1 < plen) { j = j + 1; }
                j = j + 1;
            }
            i = j + 1;
            continue;
        }
        if (c == 46 || c == 94 || c == 36) {
            if (curlen > 0 && run_depth == 0) { memcpy(runbuf + runbuf_len, cur, curlen); run_off[nruns] = runbuf_len; run_len[nruns] = curlen; run_br[nruns] = branch; run_poff[nruns] = run_poff_cur; nruns = nruns + 1; runbuf_len = runbuf_len + curlen; }
            curlen = 0;
            i = i + 1;
            continue;
        }
        if (c == 42) {
            if (curlen > 0) { curlen = curlen - 1; }
            if (curlen > 0 && run_depth == 0) { memcpy(runbuf + runbuf_len, cur, curlen); run_off[nruns] = runbuf_len; run_len[nruns] = curlen; run_br[nruns] = branch; run_poff[nruns] = run_poff_cur; nruns = nruns + 1; runbuf_len = runbuf_len + curlen; }
            curlen = 0;
            i = i + 1;
            continue;
        }
        if (ere == 1 && (c == 43 || c == 63)) {
            if (curlen > 0) { curlen = curlen - 1; }
            if (curlen > 0 && run_depth == 0) { memcpy(runbuf + runbuf_len, cur, curlen); run_off[nruns] = runbuf_len; run_len[nruns] = curlen; run_br[nruns] = branch; run_poff[nruns] = run_poff_cur; nruns = nruns + 1; runbuf_len = runbuf_len + curlen; }
            curlen = 0;
            i = i + 1;
            continue;
        }
        if (ere == 1 && c == 124) {
            if (curlen > 0 && run_depth == 0) { memcpy(runbuf + runbuf_len, cur, curlen); run_off[nruns] = runbuf_len; run_len[nruns] = curlen; run_br[nruns] = branch; run_poff[nruns] = run_poff_cur; nruns = nruns + 1; runbuf_len = runbuf_len + curlen; }
            curlen = 0;
            if (depth == 0) { branch = branch + 1; br_start[branch] = i + 1; }
            i = i + 1;
            continue;
        }
        if (ere == 1 && c == 40) {
            if (curlen > 0 && run_depth == 0) { memcpy(runbuf + runbuf_len, cur, curlen); run_off[nruns] = runbuf_len; run_len[nruns] = curlen; run_br[nruns] = branch; run_poff[nruns] = run_poff_cur; nruns = nruns + 1; runbuf_len = runbuf_len + curlen; }
            curlen = 0;
            depth = depth + 1;
            i = i + 1;
            continue;
        }
        if (ere == 1 && c == 41) {
            curlen = 0;
            if (depth > 0) { depth = depth - 1; }
            i = i + 1;
            continue;
        }
        if (ere == 1 && c == 123) {
            u64 j = i + 1;
            if (curlen > 0) { curlen = curlen - 1; }
            if (curlen > 0 && run_depth == 0) { memcpy(runbuf + runbuf_len, cur, curlen); run_off[nruns] = runbuf_len; run_len[nruns] = curlen; run_br[nruns] = branch; run_poff[nruns] = run_poff_cur; nruns = nruns + 1; runbuf_len = runbuf_len + curlen; }
            curlen = 0;
            while (j < plen && pat[j] != 125) { j = j + 1; }
            if (j >= plen) { done = 1; break; }
            i = j + 1;
            continue;
        }
        if (curlen == 0) { run_depth = depth; run_poff_cur = i; }
        cur[curlen] = c;
        curlen = curlen + 1;
        i = i + 1;
    }
    if (curlen > 0 && run_depth == 0) {
        memcpy(runbuf + runbuf_len, cur, curlen);
        run_off[nruns] = runbuf_len;
        run_len[nruns] = curlen;
        run_br[nruns] = branch;
        run_poff[nruns] = run_poff_cur;
        nruns = nruns + 1;
        runbuf_len = runbuf_len + curlen;
    }
    r = 0;
    while (r < nruns) {
        if (branch == 0 || run_br[r] == 0) {
            ok = 1;
            b = 1;
            while (b <= branch) {
                found = 0;
                r2 = 0;
                while (r2 < nruns) {
                    if (run_br[r2] == b && run_len[r2] == run_len[r] && memcmp(runbuf + run_off[r2], runbuf + run_off[r], run_len[r]) == 0) {
                        found = 1;
                        break;
                    }
                    r2 = r2 + 1;
                }
                if (found == 0) { ok = 0; break; }
                b = b + 1;
            }
            if (ok == 1 && run_br[r] == 0 && run_len[r] > bestlen) {
                memcpy(best, runbuf + run_off[r], run_len[r]);
                bestlen = run_len[r];
                best_idx = r;
            }
            if (branch == 0 && run_len[r] > bestlen) {
                memcpy(best, runbuf + run_off[r], run_len[r]);
                bestlen = run_len[r];
                best_idx = r;
            }
        }
        r = r + 1;
    }
    if (branch == 0 && bestlen > 0 && best_idx == 0) {
        u64 poff_ok = 0;
        u64 all_ascii = 1;
        u64 bi = 0;
        if (run_poff[0] == 0) { poff_ok = 1; }
        if (plen > 0 && pat[0] == 94 && run_poff[0] == 1) { poff_ok = 1; }
        while (bi < bestlen) {
            if (best[bi] >= 128) { all_ascii = 0; break; }
            bi = bi + 1;
        }
        if (poff_ok == 1 && all_ascii == 1) {
            grepct:lit_start_ok = 1;
            grepct:lit_mode = 1;
        }
    }
    if (branch >= 1 && grepct:lit_mode == 0) {
        ok_all = 1;
        offs2 = malloc((branch + 1) * 16);
        if (offs2 == null) { ok_all = 0; }
        bb2 = 0;
        while (bb2 <= branch && ok_all == 1) {
            fr2 = 18446744073709551615;
            rr2 = 0;
            while (rr2 < nruns) {
                if (run_br[rr2] == bb2) { fr2 = rr2; break; }
                rr2 = rr2 + 1;
            }
            if (fr2 == 18446744073709551615) { ok_all = 0; break; }
            poff_ok2 = 0;
            all_ascii2 = 1;
            bs2 = br_start[bb2];
            if (run_poff[fr2] == bs2) { poff_ok2 = 1; }
            if (bs2 < plen && pat[bs2] == 94 && run_poff[fr2] == bs2 + 1) { poff_ok2 = 1; }
            bi2 = 0;
            while (bi2 < run_len[fr2]) {
                if (runbuf[run_off[fr2] + bi2] >= 128) { all_ascii2 = 0; break; }
                bi2 = bi2 + 1;
            }
            if (poff_ok2 == 0 || all_ascii2 == 0) { ok_all = 0; break; }
            offs2[bb2 * 2] = run_off[fr2];
            offs2[bb2 * 2 + 1] = run_len[fr2];
            bb2 = bb2 + 1;
        }
        if (ok_all == 1) {
            grepct:lit_mode = 2;
            grepct:lit_br_base = (u64)runbuf;
            grepct:lit_br_offs = (u64)offs2;
            grepct:lit_br_n = branch + 1;
            if (icase == 1) {
                u8* lowb = malloc(runbuf_len + 1);
                if (lowb != null) {
                    u64 li = 0;
                    grep_low_init();
                    while (li < runbuf_len) {
                        lowb[li] = grepct:lowtab[runbuf[li]];
                        li = li + 1;
                    }
                    lowb[runbuf_len] = 0;
                    grepct:lit_br_low_base = (u64)lowb;
                }
            }
            mfree(cur);
            mfree(br_start);
            grepct:lit_p = (u64)best;
            grepct:lit_l = bestlen;
            return;
        }
        if (offs2 != null) { mfree(offs2); }
    }
    if (branch == 0 && nruns > 0 && grepct:lit_mode == 0) {
        poff_ok2 = 0;
        all_ascii2 = 1;
        if (run_poff[0] == 0) { poff_ok2 = 1; }
        if (plen > 0 && pat[0] == 94 && run_poff[0] == 1) { poff_ok2 = 1; }
        if (poff_ok2 == 1) {
            bi2 = 0;
            while (bi2 < run_len[0]) {
                if (runbuf[run_off[0] + bi2] >= 128) { all_ascii2 = 0; break; }
                bi2 = bi2 + 1;
            }
            if (all_ascii2 == 1) {
                memcpy(best, runbuf + run_off[0], run_len[0]);
                bestlen = run_len[0];
                grepct:lit_start_ok = 1;
                grepct:lit_mode = 1;
            }
        }
    }
    mfree(br_start);
    mfree(cur);
    mfree(run_poff);
    mfree(runbuf);
    mfree(run_off);
    mfree(run_len);
    mfree(run_br);
    grepct:lit_p = (u64)best;
    grepct:lit_l = bestlen;
}

fn grep_re_match_at(u8* line, u64 len, u64 startpos) -> i64 {
    u8* buf = line;
    if (grepct:icase_g == 1) {
        u64 i = 0;
        if (grepct:lowb_p == 0 || grepct:lowb_cap < len + 1) {
            u8* nb = malloc(len + 1);
            if (nb == null) { return(-1); }
            if (grepct:lowb_p != 0) { mfree((u8*)grepct:lowb_p); }
            grepct:lowb_p = (u64)nb;
            grepct:lowb_cap = len + 1;
        }
        buf = (u8*)grepct:lowb_p;
        grep_low_init();
        while (i < len) {
            buf[i] = grepct:lowtab[line[i]];
            i = i + 1;
        }
        buf[len] = 0;
    }
    if (re_match_at_bytepos(grepct:re_handle, buf, len, startpos) == 1) {
        return(0);
    }
    return(-1);
}

fn grep_process_line(u8* bp, u64 ls, u64 le, u8* label, u8* pat, u64 plen, u64 icase, u64 invert, u64 show_num, u64 show_name, u64 only_name, u64 quiet, u64 count_only, u64 suppress) -> u64 {
    i64 pos = -1;
    u64 hit = 0;
    u64 bb2 = 0;
    u64 got_hit2 = 0;
    u64 search_from2 = 0;
    u64 blitp = 0;
    u64 blitl2 = 0;
    u8* blit = null;
    grepct:lineno_g = grepct:lineno_g + 1;
    if (grepct:mode_fixed == 1) {
        if (icase == 1) {
            pos = memmem_icase(bp + ls, le - ls, (u8*)grepct:patlow_p, plen);
        } else {
            pos = memmem_fast(bp, ls, le, pat, plen);
        }
    } else {
        u64 skip_re = 0;
        if (grepct:lit_mode == 2) {
            bb2 = 0;
            got_hit2 = 0;
            while (bb2 < grepct:lit_br_n && got_hit2 == 0) {
                blitp = load_u64_at((u8*)grepct:lit_br_offs, bb2 * 2);
                blitl2 = load_u64_at((u8*)grepct:lit_br_offs, bb2 * 2 + 1);
                if (icase == 1) {
                    blit = (u8*)grepct:lit_br_low_base + blitp;
                } else {
                    blit = (u8*)grepct:lit_br_base + blitp;
                }
                search_from2 = ls;
                while (got_hit2 == 0) {
                    i64 occ = -1;
                    if (icase == 1) {
                        i64 rel = memmem_icase(bp + search_from2, le - search_from2, blit, blitl2);
                        if (rel >= 0) { occ = (i64)(search_from2 + (u64)rel); }
                    } else {
                        occ = memmem_fast(bp, search_from2, le, blit, blitl2);
                    }
                    if (occ < 0) { break; }
                    if (grep_re_match_at(bp + ls, le - ls, (u64)occ - ls) == 0) {
                        pos = 0;
                        got_hit2 = 1;
                        break;
                    }
                    search_from2 = (u64)occ + 1;
                    if (search_from2 > le) { break; }
                }
                bb2 = bb2 + 1;
            }
            if (got_hit2 == 0) { skip_re = 1; }
        } else if (grepct:lit_start_ok == 1 && grepct:lit_l >= 1) {
            u64 search_from = ls;
            u64 occ_done = 0;
            while (occ_done == 0) {
                i64 occ = -1;
                if (icase == 1) {
                    i64 rel = memmem_icase(bp + search_from, le - search_from, (u8*)grepct:litlow_p, grepct:lit_l);
                    if (rel >= 0) { occ = (i64)(search_from + (u64)rel); }
                } else {
                    occ = memmem_fast(bp, search_from, le, (u8*)grepct:lit_p, grepct:lit_l);
                }
                if (occ < 0) { break; }
                if (grep_re_match_at(bp + ls, le - ls, (u64)occ - ls) == 0) {
                    pos = 0;
                    occ_done = 1;
                    break;
                }
                search_from = (u64)occ + 1;
                if (search_from > le) { break; }
            }
            if (occ_done == 0) { skip_re = 1; }
        } else if (grepct:lit_l >= 1) {
            if (icase == 1) {
                if (memmem_icase(bp + ls, le - ls, (u8*)grepct:litlow_p, grepct:lit_l) < 0) { skip_re = 1; }
            } else {
                if (memmem_fast(bp, ls, le, (u8*)grepct:lit_p, grepct:lit_l) < 0) { skip_re = 1; }
            }
        }
        if (skip_re == 0 && pos < 0) {
            pos = grep_re_match(bp + ls, le - ls);
        }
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

fn grep_count_fixed(u64 fd, u8* pat, u64 plen) -> u64 {
    u64 capb = 65536;
    u64* buf = malloc(capb);
    u8* bp = (u8*)buf;
    u64 total = 0;
    u64 pos = 0;
    u64 eof = 0;
    i64 nr = 0;
    u64 count = 0;
    u64 counted = 0;
    u64 limit = 0;
    u64 i = 0;
    u64 ev = 0;
    u64 evf = 0;
    u64 t = 0;
    u64 bit = 0;
    u64 blk = 0;
    u64 pp = 0;
    u64 kk = 0;
    u64 ok = 0;
    u8* pbuf2 = null;
    u8* pnl2 = null;
    u8* pfc2 = null;
    u8* pev = null;
    u32 evm[8];
    if (buf == null) { return(0); }
    while (i < 16) { grepct:nlvec[i] = 10; grepct:fcvec[i] = pat[0]; i = i + 1; }
    pnl2 = grepct:nlvec*adr;
    grepct:ctztab[0] = 0;
    grepct:ctztab[1] = 1;
    grepct:ctztab[2] = 28;
    grepct:ctztab[3] = 2;
    grepct:ctztab[4] = 29;
    grepct:ctztab[5] = 14;
    grepct:ctztab[6] = 24;
    grepct:ctztab[7] = 3;
    grepct:ctztab[8] = 30;
    grepct:ctztab[9] = 22;
    grepct:ctztab[10] = 20;
    grepct:ctztab[11] = 15;
    grepct:ctztab[12] = 25;
    grepct:ctztab[13] = 17;
    grepct:ctztab[14] = 4;
    grepct:ctztab[15] = 8;
    grepct:ctztab[16] = 31;
    grepct:ctztab[17] = 27;
    grepct:ctztab[18] = 13;
    grepct:ctztab[19] = 23;
    grepct:ctztab[20] = 21;
    grepct:ctztab[21] = 19;
    grepct:ctztab[22] = 16;
    grepct:ctztab[23] = 7;
    grepct:ctztab[24] = 26;
    grepct:ctztab[25] = 12;
    grepct:ctztab[26] = 18;
    grepct:ctztab[27] = 6;
    grepct:ctztab[28] = 11;
    grepct:ctztab[29] = 5;
    grepct:ctztab[30] = 10;
    grepct:ctztab[31] = 9;
    pfc2 = grepct:fcvec*adr;
    pev = evm*adr;
    while (1) {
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
        limit = total;
        if (eof == 0) {
            if (total >= plen - 1) { limit = total - (plen - 1); } else { limit = 0; }
        }
        while (pos + 64 <= limit) {
            pbuf2 = bp + pos;
        ::nasm::{
            mov r10, [pbuf2]
            mov rax, [pnl2]
            movdqu xmm14, [rax+0]
            mov rax, [pfc2]
            movdqu xmm15, [rax+0]
            mov rax, [pev]
            movdqu xmm0, [r10+0]
            movdqu xmm1, xmm0
            pcmpeqb xmm0, xmm14
            pmovmskb edx, xmm0
            mov [rax+0], edx
            pcmpeqb xmm1, xmm15
            pmovmskb edx, xmm1
            mov [rax+4], edx
            movdqu xmm0, [r10+16]
            movdqu xmm1, xmm0
            pcmpeqb xmm0, xmm14
            pmovmskb edx, xmm0
            mov [rax+8], edx
            pcmpeqb xmm1, xmm15
            pmovmskb edx, xmm1
            mov [rax+12], edx
            movdqu xmm0, [r10+32]
            movdqu xmm1, xmm0
            pcmpeqb xmm0, xmm14
            pmovmskb edx, xmm0
            mov [rax+16], edx
            pcmpeqb xmm1, xmm15
            pmovmskb edx, xmm1
            mov [rax+20], edx
            movdqu xmm0, [r10+48]
            movdqu xmm1, xmm0
            pcmpeqb xmm0, xmm14
            pmovmskb edx, xmm0
            mov [rax+24], edx
            pcmpeqb xmm1, xmm15
            pmovmskb edx, xmm1
            mov [rax+28], edx
        }
            blk = 0;
            while (blk < 4) {
                ev = evm[blk * 2];
                evf = evm[blk * 2 + 1];
                ev = ev | evf;
                while (ev != 0) {
                    t = ev & (0 - ev);
                    bit = (u64)grepct:ctztab[((t * 0x077cb531) & 4294967295) >> 27];
                    pp = pos + blk * 16 + bit;
                    if ((evm[blk * 2] >> bit) & 1) {
                        counted = 0;
                    } else if (counted == 0 && pp + plen <= total) {
                        ok = 1;
                        kk = 1;
                        while (kk < plen) {
                            if (bp[pp + kk] != pat[kk]) { ok = 0; break; }
                            kk = kk + 1;
                        }
                        if (ok == 1) { count = count + 1; counted = 1; }
                    }
                    ev = ev & (ev - 1);
                }
                blk = blk + 1;
            }
            pos = pos + 64;
        }
        if (eof == 0) {
            if (pos > 0) {
                memcpy(bp, bp + pos, total - pos);
                total = total - pos;
                pos = 0;
            }
            continue;
        }
        while (pos < total) {
            if (bp[pos] == 10) {
                counted = 0;
            } else if (bp[pos] == pat[0] && counted == 0 && pos + plen <= total) {
                ok = 1;
                kk = 1;
                while (kk < plen) {
                    if (bp[pos + kk] != pat[kk]) { ok = 0; break; }
                    kk = kk + 1;
                }
                if (ok == 1) { count = count + 1; counted = 1; }
            }
            pos = pos + 1;
        }
        break;
    }
    return(count);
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
    u64 pi2 = 0;
    u64 has_nl = 0;
    i64 fh = -1;
    i64 nr = 0;
    u64* nbuf = null;
    grepct:matches_g = 0;
    grepct:lineno_g = 0;
    grepct:bin_pending = 0;
    if (buf == null) { return(0); }
    if (grepct:mode_fixed == 1 && icase == 0 && count_only == 1 && invert == 0 && quiet == 0 && only_name == 0 && plen >= 1 && plen <= 64) {
        pi2 = 0;
        has_nl = 0;
        while (pi2 < plen) {
            if (pat[pi2] == 10) { has_nl = 1; }
            pi2 = pi2 + 1;
        }
        if (has_nl == 0) {
            grepct:matches_g = grep_count_fixed(fd, pat, plen);
            if (show_name == 1) { out_str(label); out_char(58); }
            out_num(grepct:matches_g);
            out_char(10);
            if (grepct:matches_g > 0) { return(1); }
            return(0);
        }
    }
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
                while ((t & 255) == 0) {
                    t = t >> 8;
                    bit = bit + 8;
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
    if (icase == 1 && fixed == 1) {
        grepct:patlow_p = lower_dup(pat, plen);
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
        if (grepct:re_handle != 0) {
            extract_best_literal(pat, plen, ere, icase);
            re_set_pike(1);
            if (icase == 1 && grepct:lit_l >= 1) {
                grepct:litlow_p = lower_dup((u8*)grepct:lit_p, grepct:lit_l);
            }
        }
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
