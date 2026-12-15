sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <mem>

sect.wcws
    u8 tab[256];
    u64 ready = 0;
    u64 carry_len = 0;
    u64 sc_l = 0;
    u64 sc_w = 0;
    u64 sc_inw = 0;
EOS


fn wc_ws_init() {
    if (wcws:ready == 1) { return; }
    wcws:ready = 1;
    wcws:tab[32] = 1;
    wcws:tab[9] = 1;
    wcws:tab[10] = 1;
    wcws:tab[11] = 1;
    wcws:tab[12] = 1;
    wcws:tab[13] = 1;
    wcws:tab[160] = 1;
}


fn wc_is_space_cp(u64 cp) -> u64 {
    if (cp == 9 || cp == 10 || cp == 11 || cp == 12 || cp == 13 || cp == 32) { return(1); }
    if (cp == 160 || cp == 5760 || cp == 8232 || cp == 8233 || cp == 8239 || cp == 8287 || cp == 12288) { return(1); }
    if (cp >= 8192 && cp <= 8202) { return(1); }
    return(0);
}

fn wc_scalar_words(u64 base, u64 start, u64 end, u64 need_l) -> u64 {
    u8* p = (u8*)base;
    u64 i = start;
    u64 b = 0;
    u64 seqlen = 0;
    u64 cp = 0;
    u64 valid = 0;
    u64 k = 0;
    u64 lo = 0;
    u64 hi = 0;
    u64 cb = 0;
    u64 carry_from = end;
    while (i < end) {
        b = (u64)p[i];
        if (b < 128) {
            if (b == 10 && need_l == 1) { wcws:sc_l = wcws:sc_l + 1; }
            if (b == 32 || b == 9 || b == 10 || b == 11 || b == 12 || b == 13) {
                wcws:sc_inw = 0;
            } else {
                if (wcws:sc_inw == 0) {
                    wcws:sc_w = wcws:sc_w + 1;
                    wcws:sc_inw = 1;
                }
            }
            i = i + 1;
            continue;
        }
        seqlen = 0;
        if (b >= 194 && b <= 223) { seqlen = 2; }
        else if (b >= 224 && b <= 239) { seqlen = 3; }
        else if (b >= 240 && b <= 244) { seqlen = 4; }
        if (seqlen == 0) {
            if (wcws:sc_inw == 0) {
                wcws:sc_w = wcws:sc_w + 1;
                wcws:sc_inw = 1;
            }
            i = i + 1;
            continue;
        }
        if (i + seqlen > end) {
            carry_from = i;
            break;
        }
        valid = 1;
        cp = b & 31;
        if (seqlen == 3) { cp = b & 15; }
        if (seqlen == 4) { cp = b & 7; }
        k = 1;
        while (k < seqlen) {
            cb = (u64)p[i + k];
            lo = 128;
            hi = 191;
            if (k == 1) {
                if (b == 224) { lo = 160; }
                if (b == 237) { hi = 159; }
                if (b == 240) { lo = 144; }
                if (b == 244) { hi = 143; }
            }
            if (cb < lo || cb > hi) { valid = 0; }
            cp = (cp << 6) | (cb & 63);
            k = k + 1;
        }
        if (valid == 1 && wc_is_space_cp(cp) == 1) {
            wcws:sc_inw = 0;
            i = i + seqlen;
        } else {
            if (wcws:sc_inw == 0) {
                wcws:sc_w = wcws:sc_w + 1;
                wcws:sc_inw = 1;
            }
            if (valid == 0) { i = i + 1; } else { i = i + seqlen; }
        }
    }
    if (carry_from < end) {
        u64 clen = end - carry_from;
        k = 0;
        while (k < clen) {
            p[k] = p[carry_from + k];
            k = k + 1;
        }
        wcws:carry_len = clen;
        return(carry_from);
    }
    wcws:carry_len = 0;
    return(end);
}


fn locale_is_utf8_str(u8* v) -> u64 {
    u64 i = 0;
    if (v == null) { return(0); }
    while (v[i] != 0) {
        if ((v[i] == 117 || v[i] == 85) && (v[i + 1] == 116 || v[i + 1] == 84) && (v[i + 2] == 102 || v[i + 2] == 70)) { return(1); }
        i = i + 1;
    }
    return(0);
}

fn locale_utf8_mode(u64 envp) -> u64 {
    u8* n0 = (u8*)"LC_ALL";
    u8* n1 = (u8*)"LC_CTYPE";
    u8* n2 = (u8*)"LANG";
    u8* v = getenv(envp, n0);
    if (v != null && v[0] != 0) { return(locale_is_utf8_str(v)); }
    v = getenv(envp, n1);
    if (v != null && v[0] != 0) { return(locale_is_utf8_str(v)); }
    v = getenv(envp, n2);
    if (v != null && v[0] != 0) { return(locale_is_utf8_str(v)); }
    return(0);
}



fn wc_fd(u64 fd, u64 need_l, u64 need_w, u64 need_b, u64 utf8_mode, u64* lines*o, u64* words*o, u64* bytes*o) -> u64 {
    if (need_l == 0 && need_w == 0 && need_b == 1) {
        Stat st;
        u64 sr = sys_fstat(fd, st*adr);
        if (syscall_error(sr) == 0) {
            u32 fmt = st.mode & S_IFMT;
            if (fmt == S_IFREG) {
                lines = 0; words = 0; bytes = st.size;
                return(0);
            }
        }
    }

    u64 buf[8192];
    u8* bp = (u8*)(buf*adr);
    u64 l = 0;
    u64 w = 0;
    u64 b = 0;
    u64 in_word = 0;
    u64 wi = 0;
    u64 ti = 0;
    u64 wv = 0;
    u64 nlm = 0;
    u64 spm = 0;
    u64 nsm = 0;
    u64 shf = 0;
    u64 carry0 = 0;
    u64 gotn = 0;
    u64 nn = 0;
    u64 switched = 0;
    u64 coff = 0;
    u64 mx = 0;
    u64 im = 0;
    u64 mt = 0;
    u64 zm = 0;
    wcws:carry_len = 0;
    while (1) {
        i64 n = 0;
        carry0 = wcws:carry_len;
        if (utf8_mode == 1 && need_w == 1) {
            n = sys_read(fd, buf*adr + carry0, 65536 - carry0);
        } else {
            n = sys_read(fd, buf*adr, 65536);
            carry0 = 0;
        }
        if (n == 0) {
            if (utf8_mode == 1 && need_w == 1 && carry0 > 0) {
                u64 ci = 0;
                while (ci < carry0) {
                    if (in_word == 0) {
                        w = w + 1;
                        in_word = 1;
                    }
                    ci = ci + 1;
                }
                wcws:carry_len = 0;
            }
            break;
        }
        if (n < 0) {
            u64 err = 0 - n;
            if (err == EINTR) { continue; }
            return(err);
        }
        gotn = (u64)n;
        b = b + gotn;
        nn = carry0 + gotn;
        if (utf8_mode == 1 && need_w == 1) {
            u64 nwords = nn / 8;
            switched = 0;
            wi = 0;
            while (wi < nwords) {
                wv = buf[wi];
                if (carry0 == 0 && (wv & 0x8080808080808080) == 0) {
                    mx = wv ^ 0x0a0a0a0a0a0a0a0a;
                    mt = (mx & 0x7f7f7f7f7f7f7f7f) + 0x7f7f7f7f7f7f7f7f;
                    nlm = ~(mt | mx) & 0x8080808080808080;
                    if (need_l == 1) {
                        zm = nlm;
                        while (zm != 0) {
                            zm = zm & (zm - 1);
                            l = l + 1;
                        }
                    }
                    spm = nlm;
                    mx = wv ^ 0x2020202020202020;
                    mt = (mx & 0x7f7f7f7f7f7f7f7f) + 0x7f7f7f7f7f7f7f7f;
                    spm = spm | (~(mt | mx) & 0x8080808080808080);
                    mx = wv ^ 0x0909090909090909;
                    mt = (mx & 0x7f7f7f7f7f7f7f7f) + 0x7f7f7f7f7f7f7f7f;
                    spm = spm | (~(mt | mx) & 0x8080808080808080);
                    mx = wv ^ 0x0b0b0b0b0b0b0b0b;
                    mt = (mx & 0x7f7f7f7f7f7f7f7f) + 0x7f7f7f7f7f7f7f7f;
                    spm = spm | (~(mt | mx) & 0x8080808080808080);
                    mx = wv ^ 0x0c0c0c0c0c0c0c0c;
                    mt = (mx & 0x7f7f7f7f7f7f7f7f) + 0x7f7f7f7f7f7f7f7f;
                    spm = spm | (~(mt | mx) & 0x8080808080808080);
                    mx = wv ^ 0x0d0d0d0d0d0d0d0d;
                    mt = (mx & 0x7f7f7f7f7f7f7f7f) + 0x7f7f7f7f7f7f7f7f;
                    spm = spm | (~(mt | mx) & 0x8080808080808080);
                    nsm = ~spm & 0x8080808080808080;
                    shf = nsm << 8;
                    if (in_word == 1) { shf = shf | 0x80; }
                    zm = nsm & ~shf;
                    while (zm != 0) {
                        zm = zm & (zm - 1);
                        w = w + 1;
                    }
                    in_word = (nsm >> 63) & 1;
                    wi = wi + 1;
                } else {
                    wcws:sc_l = l;
                    wcws:sc_w = w;
                    wcws:sc_inw = in_word;
                    coff = wc_scalar_words(buf*adr, wi * 8, nn, need_l);
                    l = wcws:sc_l;
                    w = wcws:sc_w;
                    in_word = wcws:sc_inw;
                    switched = 1;
                    wi = nwords;
                }
            }
            if (switched == 0) {
                wcws:sc_l = l;
                wcws:sc_w = w;
                wcws:sc_inw = in_word;
                coff = wc_scalar_words(buf*adr, nwords * 8, nn, need_l);
                l = wcws:sc_l;
                w = wcws:sc_w;
                in_word = wcws:sc_inw;
            }
            coff = coff;
        } else if (need_l == 1 || need_w == 1) {
            u64 nwords = nn / 8;
            if (need_l == 1 && need_w == 0) {
                wi = 0;
                while (wi + 4 <= nwords) {
                wv = buf[wi];
                mx = wv ^ 0x0a0a0a0a0a0a0a0a;
                im = (mx - 0x0101010101010101) & ~mx & 0x8080808080808080;
                if (im != 0) {
                    mt = (mx & 0x7f7f7f7f7f7f7f7f) + 0x7f7f7f7f7f7f7f7f;
                    zm = ~(mt | mx) & 0x8080808080808080;
                    while (zm != 0) {
                        zm = zm & (zm - 1);
                        l = l + 1;
                    }
                }
                wv = buf[wi + 1];
                mx = wv ^ 0x0a0a0a0a0a0a0a0a;
                im = (mx - 0x0101010101010101) & ~mx & 0x8080808080808080;
                if (im != 0) {
                    mt = (mx & 0x7f7f7f7f7f7f7f7f) + 0x7f7f7f7f7f7f7f7f;
                    zm = ~(mt | mx) & 0x8080808080808080;
                    while (zm != 0) {
                        zm = zm & (zm - 1);
                        l = l + 1;
                    }
                }
                wv = buf[wi + 2];
                mx = wv ^ 0x0a0a0a0a0a0a0a0a;
                im = (mx - 0x0101010101010101) & ~mx & 0x8080808080808080;
                if (im != 0) {
                    mt = (mx & 0x7f7f7f7f7f7f7f7f) + 0x7f7f7f7f7f7f7f7f;
                    zm = ~(mt | mx) & 0x8080808080808080;
                    while (zm != 0) {
                        zm = zm & (zm - 1);
                        l = l + 1;
                    }
                }
                wv = buf[wi + 3];
                mx = wv ^ 0x0a0a0a0a0a0a0a0a;
                im = (mx - 0x0101010101010101) & ~mx & 0x8080808080808080;
                if (im != 0) {
                    mt = (mx & 0x7f7f7f7f7f7f7f7f) + 0x7f7f7f7f7f7f7f7f;
                    zm = ~(mt | mx) & 0x8080808080808080;
                    while (zm != 0) {
                        zm = zm & (zm - 1);
                        l = l + 1;
                    }
                }
                    wi = wi + 4;
                }
                while (wi < nwords) {
                wv = buf[wi];
                mx = wv ^ 0x0a0a0a0a0a0a0a0a;
                im = (mx - 0x0101010101010101) & ~mx & 0x8080808080808080;
                if (im != 0) {
                    mt = (mx & 0x7f7f7f7f7f7f7f7f) + 0x7f7f7f7f7f7f7f7f;
                    zm = ~(mt | mx) & 0x8080808080808080;
                    while (zm != 0) {
                        zm = zm & (zm - 1);
                        l = l + 1;
                    }
                }
                    wi = wi + 1;
                }
            } else {

            wi = 0;
            while (wi + 4 <= nwords) {
                wv = buf[wi];
                mx = wv ^ 0x0a0a0a0a0a0a0a0a;
                mt = (mx & 0x7f7f7f7f7f7f7f7f) + 0x7f7f7f7f7f7f7f7f;
                nlm = ~(mt | mx) & 0x8080808080808080;
                if (need_l == 1) {
                    zm = nlm;
                    while (zm != 0) {
                        zm = zm & (zm - 1);
                        l = l + 1;
                    }
                }
                if (need_w == 1) {
                    spm = nlm;
                    mx = wv ^ 0x2020202020202020;
                    mt = (mx & 0x7f7f7f7f7f7f7f7f) + 0x7f7f7f7f7f7f7f7f;
                    spm = spm | (~(mt | mx) & 0x8080808080808080);
                    mx = wv ^ 0x0909090909090909;
                    mt = (mx & 0x7f7f7f7f7f7f7f7f) + 0x7f7f7f7f7f7f7f7f;
                    spm = spm | (~(mt | mx) & 0x8080808080808080);
                    mx = wv ^ 0x0b0b0b0b0b0b0b0b;
                    mt = (mx & 0x7f7f7f7f7f7f7f7f) + 0x7f7f7f7f7f7f7f7f;
                    spm = spm | (~(mt | mx) & 0x8080808080808080);
                    mx = wv ^ 0x0c0c0c0c0c0c0c0c;
                    mt = (mx & 0x7f7f7f7f7f7f7f7f) + 0x7f7f7f7f7f7f7f7f;
                    spm = spm | (~(mt | mx) & 0x8080808080808080);
                    mx = wv ^ 0x0d0d0d0d0d0d0d0d;
                    mt = (mx & 0x7f7f7f7f7f7f7f7f) + 0x7f7f7f7f7f7f7f7f;
                    spm = spm | (~(mt | mx) & 0x8080808080808080);
                    mx = wv ^ 0xa0a0a0a0a0a0a0a0;
                    mt = (mx & 0x7f7f7f7f7f7f7f7f) + 0x7f7f7f7f7f7f7f7f;
                    spm = spm | (~(mt | mx) & 0x8080808080808080);
                    nsm = ~spm & 0x8080808080808080;
                    shf = nsm << 8;
                    if (in_word == 1) { shf = shf | 0x80; }
                    zm = nsm & ~shf;
                    while (zm != 0) {
                        zm = zm & (zm - 1);
                        w = w + 1;
                    }
                    in_word = (nsm >> 63) & 1;
                }

                wv = buf[wi + 1];
                mx = wv ^ 0x0a0a0a0a0a0a0a0a;
                mt = (mx & 0x7f7f7f7f7f7f7f7f) + 0x7f7f7f7f7f7f7f7f;
                nlm = ~(mt | mx) & 0x8080808080808080;
                if (need_l == 1) {
                    zm = nlm;
                    while (zm != 0) {
                        zm = zm & (zm - 1);
                        l = l + 1;
                    }
                }
                if (need_w == 1) {
                    spm = nlm;
                    mx = wv ^ 0x2020202020202020;
                    mt = (mx & 0x7f7f7f7f7f7f7f7f) + 0x7f7f7f7f7f7f7f7f;
                    spm = spm | (~(mt | mx) & 0x8080808080808080);
                    mx = wv ^ 0x0909090909090909;
                    mt = (mx & 0x7f7f7f7f7f7f7f7f) + 0x7f7f7f7f7f7f7f7f;
                    spm = spm | (~(mt | mx) & 0x8080808080808080);
                    mx = wv ^ 0x0b0b0b0b0b0b0b0b;
                    mt = (mx & 0x7f7f7f7f7f7f7f7f) + 0x7f7f7f7f7f7f7f7f;
                    spm = spm | (~(mt | mx) & 0x8080808080808080);
                    mx = wv ^ 0x0c0c0c0c0c0c0c0c;
                    mt = (mx & 0x7f7f7f7f7f7f7f7f) + 0x7f7f7f7f7f7f7f7f;
                    spm = spm | (~(mt | mx) & 0x8080808080808080);
                    mx = wv ^ 0x0d0d0d0d0d0d0d0d;
                    mt = (mx & 0x7f7f7f7f7f7f7f7f) + 0x7f7f7f7f7f7f7f7f;
                    spm = spm | (~(mt | mx) & 0x8080808080808080);
                    mx = wv ^ 0xa0a0a0a0a0a0a0a0;
                    mt = (mx & 0x7f7f7f7f7f7f7f7f) + 0x7f7f7f7f7f7f7f7f;
                    spm = spm | (~(mt | mx) & 0x8080808080808080);
                    nsm = ~spm & 0x8080808080808080;
                    shf = nsm << 8;
                    if (in_word == 1) { shf = shf | 0x80; }
                    zm = nsm & ~shf;
                    while (zm != 0) {
                        zm = zm & (zm - 1);
                        w = w + 1;
                    }
                    in_word = (nsm >> 63) & 1;
                }

                wv = buf[wi + 2];
                mx = wv ^ 0x0a0a0a0a0a0a0a0a;
                mt = (mx & 0x7f7f7f7f7f7f7f7f) + 0x7f7f7f7f7f7f7f7f;
                nlm = ~(mt | mx) & 0x8080808080808080;
                if (need_l == 1) {
                    zm = nlm;
                    while (zm != 0) {
                        zm = zm & (zm - 1);
                        l = l + 1;
                    }
                }
                if (need_w == 1) {
                    spm = nlm;
                    mx = wv ^ 0x2020202020202020;
                    mt = (mx & 0x7f7f7f7f7f7f7f7f) + 0x7f7f7f7f7f7f7f7f;
                    spm = spm | (~(mt | mx) & 0x8080808080808080);
                    mx = wv ^ 0x0909090909090909;
                    mt = (mx & 0x7f7f7f7f7f7f7f7f) + 0x7f7f7f7f7f7f7f7f;
                    spm = spm | (~(mt | mx) & 0x8080808080808080);
                    mx = wv ^ 0x0b0b0b0b0b0b0b0b;
                    mt = (mx & 0x7f7f7f7f7f7f7f7f) + 0x7f7f7f7f7f7f7f7f;
                    spm = spm | (~(mt | mx) & 0x8080808080808080);
                    mx = wv ^ 0x0c0c0c0c0c0c0c0c;
                    mt = (mx & 0x7f7f7f7f7f7f7f7f) + 0x7f7f7f7f7f7f7f7f;
                    spm = spm | (~(mt | mx) & 0x8080808080808080);
                    mx = wv ^ 0x0d0d0d0d0d0d0d0d;
                    mt = (mx & 0x7f7f7f7f7f7f7f7f) + 0x7f7f7f7f7f7f7f7f;
                    spm = spm | (~(mt | mx) & 0x8080808080808080);
                    mx = wv ^ 0xa0a0a0a0a0a0a0a0;
                    mt = (mx & 0x7f7f7f7f7f7f7f7f) + 0x7f7f7f7f7f7f7f7f;
                    spm = spm | (~(mt | mx) & 0x8080808080808080);
                    nsm = ~spm & 0x8080808080808080;
                    shf = nsm << 8;
                    if (in_word == 1) { shf = shf | 0x80; }
                    zm = nsm & ~shf;
                    while (zm != 0) {
                        zm = zm & (zm - 1);
                        w = w + 1;
                    }
                    in_word = (nsm >> 63) & 1;
                }

                wv = buf[wi + 3];
                mx = wv ^ 0x0a0a0a0a0a0a0a0a;
                mt = (mx & 0x7f7f7f7f7f7f7f7f) + 0x7f7f7f7f7f7f7f7f;
                nlm = ~(mt | mx) & 0x8080808080808080;
                if (need_l == 1) {
                    zm = nlm;
                    while (zm != 0) {
                        zm = zm & (zm - 1);
                        l = l + 1;
                    }
                }
                if (need_w == 1) {
                    spm = nlm;
                    mx = wv ^ 0x2020202020202020;
                    mt = (mx & 0x7f7f7f7f7f7f7f7f) + 0x7f7f7f7f7f7f7f7f;
                    spm = spm | (~(mt | mx) & 0x8080808080808080);
                    mx = wv ^ 0x0909090909090909;
                    mt = (mx & 0x7f7f7f7f7f7f7f7f) + 0x7f7f7f7f7f7f7f7f;
                    spm = spm | (~(mt | mx) & 0x8080808080808080);
                    mx = wv ^ 0x0b0b0b0b0b0b0b0b;
                    mt = (mx & 0x7f7f7f7f7f7f7f7f) + 0x7f7f7f7f7f7f7f7f;
                    spm = spm | (~(mt | mx) & 0x8080808080808080);
                    mx = wv ^ 0x0c0c0c0c0c0c0c0c;
                    mt = (mx & 0x7f7f7f7f7f7f7f7f) + 0x7f7f7f7f7f7f7f7f;
                    spm = spm | (~(mt | mx) & 0x8080808080808080);
                    mx = wv ^ 0x0d0d0d0d0d0d0d0d;
                    mt = (mx & 0x7f7f7f7f7f7f7f7f) + 0x7f7f7f7f7f7f7f7f;
                    spm = spm | (~(mt | mx) & 0x8080808080808080);
                    mx = wv ^ 0xa0a0a0a0a0a0a0a0;
                    mt = (mx & 0x7f7f7f7f7f7f7f7f) + 0x7f7f7f7f7f7f7f7f;
                    spm = spm | (~(mt | mx) & 0x8080808080808080);
                    nsm = ~spm & 0x8080808080808080;
                    shf = nsm << 8;
                    if (in_word == 1) { shf = shf | 0x80; }
                    zm = nsm & ~shf;
                    while (zm != 0) {
                        zm = zm & (zm - 1);
                        w = w + 1;
                    }
                    in_word = (nsm >> 63) & 1;
                }

                wi = wi + 4;
            }
            while (wi < nwords) {
                wv = buf[wi];
                mx = wv ^ 0x0a0a0a0a0a0a0a0a;
                mt = (mx & 0x7f7f7f7f7f7f7f7f) + 0x7f7f7f7f7f7f7f7f;
                nlm = ~(mt | mx) & 0x8080808080808080;
                if (need_l == 1) {
                    zm = nlm;
                    while (zm != 0) {
                        zm = zm & (zm - 1);
                        l = l + 1;
                    }
                }
                if (need_w == 1) {
                    spm = nlm;
                    mx = wv ^ 0x2020202020202020;
                    mt = (mx & 0x7f7f7f7f7f7f7f7f) + 0x7f7f7f7f7f7f7f7f;
                    spm = spm | (~(mt | mx) & 0x8080808080808080);
                    mx = wv ^ 0x0909090909090909;
                    mt = (mx & 0x7f7f7f7f7f7f7f7f) + 0x7f7f7f7f7f7f7f7f;
                    spm = spm | (~(mt | mx) & 0x8080808080808080);
                    mx = wv ^ 0x0b0b0b0b0b0b0b0b;
                    mt = (mx & 0x7f7f7f7f7f7f7f7f) + 0x7f7f7f7f7f7f7f7f;
                    spm = spm | (~(mt | mx) & 0x8080808080808080);
                    mx = wv ^ 0x0c0c0c0c0c0c0c0c;
                    mt = (mx & 0x7f7f7f7f7f7f7f7f) + 0x7f7f7f7f7f7f7f7f;
                    spm = spm | (~(mt | mx) & 0x8080808080808080);
                    mx = wv ^ 0x0d0d0d0d0d0d0d0d;
                    mt = (mx & 0x7f7f7f7f7f7f7f7f) + 0x7f7f7f7f7f7f7f7f;
                    spm = spm | (~(mt | mx) & 0x8080808080808080);
                    mx = wv ^ 0xa0a0a0a0a0a0a0a0;
                    mt = (mx & 0x7f7f7f7f7f7f7f7f) + 0x7f7f7f7f7f7f7f7f;
                    spm = spm | (~(mt | mx) & 0x8080808080808080);
                    nsm = ~spm & 0x8080808080808080;
                    shf = nsm << 8;
                    if (in_word == 1) { shf = shf | 0x80; }
                    zm = nsm & ~shf;
                    while (zm != 0) {
                        zm = zm & (zm - 1);
                        w = w + 1;
                    }
                    in_word = (nsm >> 63) & 1;
                }
                wi = wi + 1;
            }
            }
            ti = nwords * 8;
            wc_ws_init();
            while (ti < nn) {
                u8 c = bp[ti];
                if (wcws:tab[c] == 1) {
                    in_word = 0;
                } else if (in_word == 0) {
                    w = w + 1;
                    in_word = 1;
                }
                if (need_l == 1 && c == 10) { l = l + 1; }
                ti = ti + 1;
            }
        }
    }
    lines = l;
    words = w;
    bytes = b;
    return(0);
}

fn num_width(u64 v) -> u64 {
    u8 buf[32];
    utoa(v, buf*adr);
    return(strlen(buf*adr));
}

fn pad_count(u64 v, u64 width) {
    u8 buf[32];
    utoa(v, buf*adr);
    u64 len = strlen(buf*adr);
    while (len < width) { print_char(32); len = len + 1; }
    print_string(buf*adr);
}

fn calc_width(u64 l, u64 w, u64 b, u64 show_l, u64 show_w, u64 show_b, u64 nfiles) -> u64 {
    if (nfiles > 1) { return(7); }
    u64 m = 1;
    if (show_l == 1) { u64 x = num_width(l); if (x > m) { m = x; } }
    if (show_w == 1) { u64 x = num_width(w); if (x > m) { m = x; } }
    if (show_b == 1) { u64 x = num_width(b); if (x > m) { m = x; } }
    return(m);
}

fn print_counts(u64 l, u64 w, u64 b, u64 show_l, u64 show_w, u64 show_b, u64 width, u8* name) {
    u64 first = 1;
    if (show_l == 1) { pad_count(l, width); first = 0; }
    if (show_w == 1) {
        if (first == 0) { print_char(32); }
        pad_count(w, width);
        first = 0;
    }
    if (show_b == 1) {
        if (first == 0) { print_char(32); }
        pad_count(b, width);
    }
    if (name != null) {
        print_char(32);
        print_string(name);
    }
    print_char(10);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 show_l = 0;
    u64 show_w = 0;
    u64 show_b = 0;
    u64 i = 1;
    u64 first_file = argc;

    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "--help") == 0) {
            print_string("Usage: wc [OPTION]... [FILE]...\n  -c, --bytes\n  -m, --chars\n  -l, --lines\n  -w, --words\n");
            return(0);
        }
        if (strcmp(a, "-l") == 0 || strcmp(a, "--lines") == 0) { show_l = 1; i = i + 1; continue; }
        if (strcmp(a, "-w") == 0 || strcmp(a, "--words") == 0) { show_w = 1; i = i + 1; continue; }
        if (strcmp(a, "-c") == 0 || strcmp(a, "--bytes") == 0 || strcmp(a, "-m") == 0 || strcmp(a, "--chars") == 0) { show_b = 1; i = i + 1; continue; }
        if (strcmp(a, "--") == 0) { i = i + 1; first_file = i; break; }
        if (a[0] == 45 && a[1] != 0 && a[1] != 45) {
            u64 j = 1;
            while (a[j] != 0) {
                u8 c = a[j];
                if (c == 108) { show_l = 1; }
                else if (c == 119) { show_w = 1; }
                else if (c == 99 || c == 109) { show_b = 1; }
                else { eprint("wc: invalid option\n"); return(1); }
                j = j + 1;
            }
            i = i + 1;
            continue;
        }
        first_file = i;
        break;
    }
    if (first_file > argc) { first_file = argc; }
    if (show_l == 0 && show_w == 0 && show_b == 0) { show_l = 1; show_w = 1; show_b = 1; }
    u64 nshow = show_l + show_w + show_b;
    u64 swidth = 1;
    if (nshow > 1) { swidth = 7; }

    u64 nfiles = 0;
    if (argc > first_file) { nfiles = argc - first_file; }
    u64 tl = 0; u64 tw = 0; u64 tb = 0;
    u64 rc = 0;
    u64 utf8m = locale_utf8_mode(envp);

    if (nfiles == 0) {
        u64 l = 0; u64 w = 0; u64 b = 0;
        u64 e = wc_fd(0, show_l, show_w, show_b, utf8m, l*adr, w*adr, b*adr);
        if (e != 0) { eprint("wc: stdin: "); eprint(strerror(e)); eprint("\n"); return(1); }
        print_counts(l, w, b, show_l, show_w, show_b, swidth, null);
        return(0);
    }

    u64 fwidth = 1;
    if (1) {
        u64 pf = first_file;
        while (pf < argc) {
            u8* ppath = get_arg(argv, pf);
            if (strcmp(ppath, "-") == 0) {
                if (fwidth < 7) { fwidth = 7; }
            } else {
                u64 pfd = sys_open(ppath, O_RDONLY, 0);
                if (syscall_error(pfd) == 0) {
                    Stat pst;
                    u64 psr = sys_fstat(pfd, pst*adr);
                    if (syscall_error(psr) == 0) {
                        u64 fmt2 = pst.mode & S_IFMT;
                        if (fmt2 == S_IFREG) {
                            u64 dig = num_width(pst.size);
                            if (dig > fwidth) { fwidth = dig; }
                        } else {
                            if (fwidth < 7) { fwidth = 7; }
                        }
                    }
                    sys_close(pfd);
                }
            }
            pf = pf + 1;
        }
    }
    u64 fw2 = fwidth;
    if (nshow == 1 && nfiles == 1) { fw2 = 1; }
    u64 f = first_file;
    while (f < argc) {
        u8* path = get_arg(argv, f);
        u64 l = 0; u64 w = 0; u64 b = 0;
        u64 fd = 0;
        if (strcmp(path, "-") == 0) { fd = 0; }
        else {
            fd = sys_open(path, O_RDONLY, 0);
            if (syscall_error(fd) == 1) {
                u64 err = 0 - fd;
                eprint("wc: "); eprint(path); eprint(": "); eprint(strerror(err)); eprint("\n");
                rc = 1; f = f + 1; continue;
            }
        }
        u64 e = wc_fd(fd, show_l, show_w, show_b, utf8m, l*adr, w*adr, b*adr);
        if (fd != 0) { sys_close(fd); }
        if (e != 0) { eprint("wc: "); eprint(path); eprint(": "); eprint(strerror(e)); eprint("\n"); rc = 1; f = f + 1; continue; }
        tl = tl + l; tw = tw + w; tb = tb + b;
        print_counts(l, w, b, show_l, show_w, show_b, fw2, path);
        f = f + 1;
    }
    if (nfiles > 1) {
        print_counts(tl, tw, tb, show_l, show_w, show_b, fw2, "total");
    }
    return(rc);
}
