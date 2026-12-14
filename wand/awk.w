sc.true
// awk - pattern processing language (Wand port, mirrors the former
// Rust sfc awk).

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <mem>
#import <math>
#import "regex"

sect.awk
    u8 errmsg[512];
    u8* av[4];
    u64 inf_bits = 0;
    u64 pool_ptr = 0;
    u64 pool_cap = 0;
    u64 pool_len = 0;
    u64 tok_ptr = 0;
    u64 tok_len = 0;
    u64 tok_cap = 0;
    u64 lex_pos = 0;
    u64 lex_len = 0;
    u64 lex_cps = 0;
    u64 stmt_ptr = 0;
    u64 stmt_len = 0;
    u64 stmt_cap = 0;
    u64 rules_ptr = 0;
    u64 rules_len = 0;
    u64 rules_cap = 0;
    u64 vars_ptr = 0;
    u64 vars_len = 0;
    u64 vars_cap = 0;
    u64 fields_ptr = 0;
    u64 fields_len = 0;
    u64 fields_cap = 0;
    u64 funcs_ptr = 0;
    u64 funcs_len = 0;
    u64 funcs_cap = 0;
    u64 output_dyn = 0;
    u64 rng = 1;
    u64 exit_code = 0;
    u64 nr = 0;
    u64 fnr = 0;
    u64 input_data = 0;
    u64 input_len = 0;
    u64 input_pos = 0;
    u64 input_name = 0;
    u64 getline_ptr = 0;
    u64 getline_len = 0;
    u64 getline_cap = 0;
    u64 redirf_ptr = 0;
    u64 redirf_len = 0;
    u64 redirf_cap = 0;
    u64 redirp_ptr = 0;
    u64 redirp_len = 0;
    u64 redirp_cap = 0;
    u64 inrange_ptr = 0;
    u64 field0_dirty = 0;
    u64 flow_kind = 0;
    u64 flow_code = 0;
    u64 flow_val = 0;
    u64 st_envp = 0;
    u8 tzraw[131072];
    u64 tz_loaded = 0;
    u64 tz_mode = 0;
    u64 tz_ntrans = 0;
    u64 tz_ntypes = 0;
    u64 tz_trans[1024];
    u64 tz_tidx[1024];
    u64 tz_gmtoffx[64];
    u64 tz_isdstx[64];
    u64 tz_aboff[64];
    u64 tz_fixed_off = 0;
    u64 tz_posix_ok = 0;
    u64 pz_std_off = 0;
    u64 pz_dst_off = 0;
    u64 pz_std_name = 0;
    u64 pz_dst_name = 0;
    u64 pz_has_dst = 0;
    u64 pz_s_type = 0;
    u64 pz_s_a = 0;
    u64 pz_s_b = 0;
    u64 pz_s_c = 0;
    u64 pz_s_time = 0;
    u64 pz_e_type = 0;
    u64 pz_e_a = 0;
    u64 pz_e_b = 0;
    u64 pz_e_c = 0;
    u64 pz_e_time = 7200;
    u64 tz_ft_std_off = 0;
    u64 tz_ft_dst_off = 0;
    u64 tz_ft_std_name = 0;
    u64 tz_ft_dst_name = 0;
    u64 tz_ft_has_dst = 0;
    u64 tz_ft_s_type = 0;
    u64 tz_ft_s_a = 0;
    u64 tz_ft_s_b = 0;
    u64 tz_ft_s_c = 0;
    u64 tz_ft_s_time = 0;
    u64 tz_ft_e_type = 0;
    u64 tz_ft_e_a = 0;
    u64 tz_ft_e_b = 0;
    u64 tz_ft_e_c = 0;
    u64 tz_ft_e_time = 7200;
    u8 pz_names[128];
EOS

fn load_u64_at(u8* base, u64 idx) -> u64 {
    u64* p*i = base + idx * 8;
    return(p);
}

fn store_u64_at(u8* base, u64 idx, u64 v) {
    u64* p*o = base + idx * 8;
    p = v;
}

fn load_f64_at(u8* base, u64 idx) -> f64 {
    f64* p*i = base + idx * 8;
    return(p);
}

fn store_f64_at(u8* base, u64 idx, f64 v) {
    f64* p*o = base + idx * 8;
    p = v;
}

fn grow_arr(u8* base, u64 cap, u64 need, u64 stride) -> u64 {
    u8* nb = null;
    u64 ncap = cap;
    if (need <= cap) {
        return((u64)base);
    }
    if (ncap == 0) {
        ncap = 1;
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
    while (msg[i] != 0 && i < 500) {
        awk:errmsg[i] = msg[i];
        i = i + 1;
    }
    awk:errmsg[i] = 0;
}

fn str_dup8(u8* s, u64 len) -> u8* {
    u8* c = malloc(len + 1);
    if (c == null) {
        return(null);
    }
    memcpy(c, s, len);
    c[len] = 0;
    return(c);
}

fn write_all_fd(u64 fd, u8* data, u64 len) -> u64 {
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

fn out_append(u8* data, u64 len) {
    u64 base = awk:output_dyn;
    u64 cur = load_u64_at((u8*)base, 1);
    u64 cap = load_u64_at((u8*)base, 2);
    if (cur + len > cap) {
        u64 nb = grow_arr((u8*)load_u64_at((u8*)base, 0), cap, cur + len, 1);
        store_u64_at((u8*)base, 0, nb);
        store_u64_at((u8*)base, 2, cap * 2);
        if (load_u64_at((u8*)base, 2) < cur + len) {
            store_u64_at((u8*)base, 2, cur + len);
        }
    }
    memcpy((u8*)load_u64_at((u8*)base, 0) + cur, data, len);
    store_u64_at((u8*)base, 1, cur + len);
}

fn dyn_new() -> u64 {
    u8* b = malloc(24);
    u8* p = malloc(8192);
    if (b == null || p == null) {
        return(0);
    }
    store_u64_at(b, 0, (u64)p);
    store_u64_at(b, 1, 0);
    store_u64_at(b, 2, 8192);
    return((u64)b);
}

fn sat_i64(f64 x) -> i64 {
    if (x != x) {
        return(0);
    }
    if (x >= 9223372036854775807.0) {
        return(9223372036854775807);
    }
    if (x <= -9223372036854775808.0) {
        return(-9223372036854775807 - 1);
    }
    return((i64)x);
}

fn sat_u64(f64 x) -> u64 {
    if (x != x) {
        return(0);
    }
    if (x <= 0.0) {
        return(0);
    }
    if (x >= 18446744073709551615.0) {
        return(18446744073709551615);
    }
    return((u64)x);
}

fn is_inf_f(f64 x) -> u64 {
    f64 inf = 1.0 / 0.0;
    if (x == inf || x == 0.0 - inf) {
        return(1);
    }
    return(0);
}

fn trunc_f(f64 x) -> f64 {
    if (x != x) {
        return(x);
    }
    if (x >= 4503599627370496.0 || x <= -4503599627370496.0) {
        return(x);
    }
    if (x >= 0.0) {
        return((f64)(i64)x);
    }
    return(0.0 - (f64)(i64)(0.0 - x));
}

fn floor_f(f64 x) -> f64 {
    f64 t = trunc_f(x);
    if (x < 0.0 && t != x) {
        return(t - 1.0);
    }
    return(t);
}

fn frexp2(f64 x, u64* e_out*o) -> f64 {
    f64 m = x;
    i64 e = 0;
    u64 neg = 0;
    if (m < 0.0) {
        neg = 1;
        m = 0.0 - m;
    }
    if (m == 0.0) {
        e_out = 0;
        return(0.0);
    }
    while (m >= 1.0) {
        m = m / 2.0;
        e = e + 1;
    }
    while (m < 0.5) {
        m = m * 2.0;
        e = e - 1;
    }
    e_out = (u64)e;
    if (neg == 1) {
        return(0.0 - m);
    }
    return(m);
}

fn pow10_f(i64 n) -> f64 {
    f64 r = 1.0;
    f64 b = 10.0;
    u64 nn = 0;
    if (n < 0) {
        return(1.0 / pow10_f(0.0 - n));
    }
    nn = (u64)n;
    while (nn > 0) {
        if ((nn & 1) == 1) {
            r = r * b;
        }
        nn = nn >> 1;
        if (nn > 0) {
            b = b * b;
        }
    }
    return(r);
}

fn exp_f(f64 x) -> f64 {
    f64 r = x;
    f64 term = 1.0;
    f64 sum = 1.0;
    u64 k = 0;
    u64 i = 0;
    if (x != x) {
        return(x);
    }
    if (x > 709.782712893384) {
        return(1.0 / 0.0);
    }
    if (x < -745.0) {
        return(0.0);
    }
    while (r > 0.5 || r < -0.5) {
        r = r / 2.0;
        k = k + 1;
    }
    i = 1;
    while (i < 40) {
        term = term * r / (f64)i;
        sum = sum + term;
        i = i + 1;
    }
    while (k > 0) {
        sum = sum * sum;
        k = k - 1;
    }
    return(sum);
}

fn log_f(f64 x) -> f64 {
    f64 m = x;
    i64 e = 0;
    f64 z = 0.0;
    f64 z2 = 0.0;
    f64 term = 0.0;
    f64 sum = 0.0;
    u64 i = 0;
    if (x != x) {
        return(x);
    }
    if (x < 0.0) {
        return(0.0 / 0.0);
    }
    if (x == 0.0) {
        return((0.0 - 1.0) / 0.0);
    }
    if (is_inf_f(x) == 1) {
        return(x);
    }
    while (m >= 2.0) {
        m = m / 2.0;
        e = e + 1;
    }
    while (m < 1.0) {
        m = m * 2.0;
        e = e - 1;
    }
    z = (m - 1.0) / (m + 1.0);
    z2 = z * z;
    term = z;
    i = 0;
    while (i < 40) {
        sum = sum + term / (f64)(2 * i + 1);
        term = term * z2;
        i = i + 1;
    }
    return(2.0 * sum + (f64)e * 0.6931471805599453);
}

fn atan_f(f64 t) -> f64 {
    f64 z = t;
    f64 term = 0.0;
    f64 sum = 0.0;
    f64 z2 = 0.0;
    u64 i = 0;
    u64 k = 0;
    if (z > 1.0) {
        return(1.5707963267948966 - atan_f(1.0 / z));
    }
    if (z < -1.0) {
        return(-1.5707963267948966 - atan_f(1.0 / z));
    }
    k = 0;
    while (k < 6) {
        z = z / (1.0 + sqrt(1.0 + z * z));
        k = k + 1;
    }
    z2 = z * z;
    term = z;
    i = 0;
    while (i < 30) {
        sum = sum + term / (f64)(2 * i + 1);
        term = 0.0 - term * z2;
        i = i + 1;
    }
    return(sum * 64.0);
}

fn atan2_f(f64 y, f64 x) -> f64 {
    if (x > 0.0) {
        return(atan_f(y / x));
    }
    if (x < 0.0 && y >= 0.0) {
        return(atan_f(y / x) + 3.141592653589793);
    }
    if (x < 0.0 && y < 0.0) {
        return(atan_f(y / x) - 3.141592653589793);
    }
    if (y > 0.0) {
        return(1.5707963267948966);
    }
    if (y < 0.0) {
        return(-1.5707963267948966);
    }
    return(0.0);
}

fn pow_f(f64 x, f64 y) -> f64 {
    f64 ay = 0.0;
    u64 n = 0;
    f64 r = 1.0;
    f64 base = 0.0;
    if (y == trunc_f(y) && y <= 100000.0 && y >= -100000.0) {
        if (y < 0.0) {
            if (x == 0.0) {
                return(1.0 / 0.0);
            }
            return(1.0 / pow_f(x, 0.0 - y));
        }
        n = (u64)y;
        base = x;
        while (n > 0) {
            if ((n & 1) == 1) {
                r = r * base;
            }
            n = n >> 1;
            if (n > 0) {
                base = base * base;
            }
        }
        return(r);
    }
    if (x == 0.0) {
        if (y > 0.0) {
            return(0.0);
        }
        if (y == 0.0) {
            return(1.0);
        }
        return(1.0 / 0.0);
    }
    if (x < 0.0) {
        return(0.0 / 0.0);
    }
    return(exp_f(y * log_f(x)));
}

fn fmod_f(f64 x, f64 y) -> f64 {
    f64 q = trunc_f(x / y);
    return(x - q * y);
}

// ---------- dynbuf [ptr,len,cap] ----------

fn db_len(u64 base) -> u64 {
    return(load_u64_at((u8*)base, 1));
}

fn db_ptr(u64 base) -> u8* {
    return((u8*)load_u64_at((u8*)base, 0));
}

fn db_at(u64 base, u64 idx) -> u8 {
    u8* p = db_ptr(base);
    return(p[idx]);
}

fn ptr_byte(u8* p, u64 idx) -> u8 {
    return(p[idx]);
}

fn u64_byte(u64 p, u64 idx) -> u8 {
    u8* b = (u8*)p;
    return(b[idx]);
}

fn db_clear(u64 base) {
    store_u64_at((u8*)base, 1, 0);
}

fn db_reserve(u64 base, u64 need) {
    u64 cap = load_u64_at((u8*)base, 2);
    u64 len = load_u64_at((u8*)base, 1);
    u64 ncap = cap;
    u8* p = null;
    if (need <= cap) {
        return;
    }
    if (ncap == 0) {
        ncap = 1;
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

// ---------- bignum (little-endian u32 limbs in u64 slots) ----------
fn bn_zero(u8* bn) {
    u64 i = 0;
    while (i < 200) {
        store_u64_at(bn, i, 0);
        i = i + 1;
    }
}

fn bn_from_u64(u8* bn, u64 v) {
    bn_zero(bn);
    store_u64_at(bn, 0, v & 4294967295);
    store_u64_at(bn, 1, v >> 32);
}

fn bn_mul_small(u8* bn, u64 m) {
    u64 carry = 0;
    u64 i = 0;
    u64 cur = 0;
    while (i < 200) {
        cur = load_u64_at(bn, i) * m + carry;
        store_u64_at(bn, i, cur & 4294967295);
        carry = cur >> 32;
        i = i + 1;
    }
}

fn bn_shl_bits(u8* bn, u64 bits) {
    u64 words = bits / 32;
    u64 rem = bits % 32;
    u64 i = 0;
    u64 cur = 0;
    u64 nxt = 0;
    if (rem > 0) {
        i = 199;
        while (i > 0) {
            cur = load_u64_at(bn, i) << rem;
            nxt = load_u64_at(bn, i - 1) >> (32 - rem);
            store_u64_at(bn, i, (cur | nxt) & 4294967295);
            i = i - 1;
        }
        store_u64_at(bn, 0, (load_u64_at(bn, 0) << rem) & 4294967295);
    }
    if (words > 0) {
        i = 199;
        while (i >= words) {
            store_u64_at(bn, i, load_u64_at(bn, i - words));
            if (i == 0) {
                break;
            }
            i = i - 1;
        }
        i = 0;
        while (i < words) {
            store_u64_at(bn, i, 0);
            i = i + 1;
        }
    }
}

// Shifts right by bits, returns rounding class: 0 <half, 1 ==half, 2 >half.
fn bn_shr_round(u8* bn, u64 bits) -> u64 {
    u64 words = bits / 32;
    u64 rem = bits % 32;
    u64 i = 0;
    u64 half_bit = 0;
    u64 sticky = 0;
    u64 cls = 0;
    if (bits == 0) {
        return(0);
    }
    if (rem > 0) {
        half_bit = (load_u64_at(bn, words) >> (rem - 1)) & 1;
        i = 0;
        while (i < words) {
            if (load_u64_at(bn, i) != 0) {
                sticky = 1;
            }
            i = i + 1;
        }
        if (rem > 1) {
            if (load_u64_at(bn, words) & ((1 << (rem - 1)) - 1) != 0) {
                sticky = 1;
            }
        }
    } else {
        half_bit = (load_u64_at(bn, words - 1) >> 31) & 1;
        i = 0;
        while (i + 1 < words) {
            if (load_u64_at(bn, i) != 0) {
                sticky = 1;
            }
            i = i + 1;
        }
        if (load_u64_at(bn, words - 1) & 2147483647 != 0) {
            sticky = 1;
        }
    }
    if (half_bit == 1 && sticky == 1) {
        cls = 2;
    } else if (half_bit == 1) {
        cls = 1;
    }
    i = 0;
    while (i < 200) {
        u64 v = 0;
        if (i + words < 200) {
            v = load_u64_at(bn, i + words);
        }
        if (rem > 0) {
            u64 hi = 0;
            if (i + words + 1 < 200) {
                hi = load_u64_at(bn, i + words + 1);
            }
            v = ((v >> rem) | (hi << (32 - rem))) & 4294967295;
        }
        store_u64_at(bn, i, v);
        i = i + 1;
    }
    return(cls);
}

fn bn_inc(u8* bn) {
    u64 i = 0;
    u64 cur = 0;
    while (i < 200) {
        cur = load_u64_at(bn, i) + 1;
        store_u64_at(bn, i, cur & 4294967295);
        if (cur <= 4294967295) {
            break;
        }
        i = i + 1;
    }
}

fn bn_is_zero(u8* bn) -> u64 {
    u64 i = 0;
    while (i < 200) {
        if (load_u64_at(bn, i) != 0) {
            return(0);
        }
        i = i + 1;
    }
    return(1);
}

fn bn_to_dec(u8* bn, u8* out) {
    u64 tmp[200];
    u64 chunks[220];
    u64 nch = 0;
    u64 i = 0;
    u64 o = 0;
    if (bn_is_zero(bn) == 1) {
        out[0] = 48;
        out[1] = 0;
        return;
    }
    i = 0;
    while (i < 200) {
        tmp[i] = load_u64_at(bn, i);
        i = i + 1;
    }
    while (1) {
        u64 rem = 0;
        u64 any = 0;
        i = 199;
        while (i > 0) {
            u64 cur = (rem << 32) | tmp[i];
            tmp[i] = cur / 1000000000;
            rem = cur % 1000000000;
            if (tmp[i] != 0) {
                any = 1;
            }
            i = i - 1;
        }
        if (1) {
            u64 cur = (rem << 32) | tmp[0];
            tmp[0] = cur / 1000000000;
            rem = cur % 1000000000;
            if (tmp[0] != 0) {
                any = 1;
            }
        }
        chunks[nch] = rem;
        nch = nch + 1;
        if (any == 0) {
            break;
        }
    }
    i = nch;
    while (i > 0) {
        u64 chunk = chunks[i - 1];
        u8 nb2[16];
        u64 kk = 0;
        utoa(chunk, nb2*adr);
        if (i == nch) {
            while (nb2[kk] != 0) {
                out[o] = nb2[kk];
                o = o + 1;
                kk = kk + 1;
            }
        } else {
            kk = 0;
            while (kk < 9) {
                u64 dig = 0;
                u64 pw = 8 - kk;
                u64 t = chunk;
                while (pw > 0) {
                    t = t / 10;
                    pw = pw - 1;
                }
                dig = t % 10;
                out[o] = (u8)(48 + dig);
                o = o + 1;
                kk = kk + 1;
            }
        }
        i = i - 1;
    }
    out[o] = 0;
}

// Decompose abs(x) into mantissa integer M (53-bit) and e2 with x = M * 2^(e2-52).
fn frexp_mantissa(f64 ax, u64* m_out*o, i64* e_out*o) {
    u64 eb = 0;
    f64 m = frexp2(ax, eb*adr);
    i64 e2 = (i64)eb;
    u64 mm = 0;
    if (ax == 0.0) {
        m_out = 0;
        e_out = 0;
        return;
    }
    mm = (u64)(m * 4503599627370496.0);
    m_out = mm;
    e_out = e2 - 52;
}

// Fixed-point formatting of abs(x) with prec decimals (exact, half-even).
fn fmt_fixed_exact(f64 ax, u64 prec, u64 base) {
    u64 bn[200];
    u8 digs[2400];
    u64 mm = 0;
    i64 e2 = 0;
    u64 i = 0;
    u64 ndig = 0;
    u64 shift = 0;
    u64 cls = 0;
    if (ax != ax) {
        db_append(base, "nan", 3);
        return;
    }
    if (is_inf_f(ax) == 1) {
        db_append(base, "inf", 3);
        return;
    }
    if (prec > 1200) {
        prec = 1200;
    }
    frexp_mantissa(ax, mm*adr, e2*adr);
    bn_from_u64(bn*adr, mm);
    i = 0;
    while (i < prec) {
        bn_mul_small(bn*adr, 10);
        i = i + 1;
    }
    if (e2 >= 0) {
        bn_shl_bits(bn*adr, (u64)e2);
    } else {
        cls = bn_shr_round(bn*adr, (u64)(0 - e2));
        if (cls == 2 || (cls == 1 && (load_u64_at(bn*adr, 0) & 1) == 1)) {
            bn_inc(bn*adr);
        }
    }
    bn_to_dec(bn*adr, digs*adr);
    ndig = strlen(digs*adr);
    if (prec == 0) {
        db_append(base, digs*adr, ndig);
        return;
    }
    if (ndig <= prec) {
        db_append_ch(base, 48);
        db_append_ch(base, 46);
        i = 0;
        while (i < prec - ndig) {
            db_append_ch(base, 48);
            i = i + 1;
        }
        db_append(base, digs*adr, ndig);
        return;
    }
    db_append(base, digs*adr, ndig - prec);
    db_append_ch(base, 46);
    db_append(base, digs*adr + ndig - prec, prec);
    shift = shift;
}

// Significant-digit generation for %e/%g: writes digits (prec+1 sig digits,
// rounded half-even via f64 digit extraction) and exponent via out params.
// digits_out is a dynbuf base receiving digit chars (no dot).
fn fmt_sig_digits(f64 ax, u64 sig, u64* exp_out*o, u64 digits_base) {
    f64 m = ax;
    i64 e10 = 0;
    u64 i = 0;
    u64 d = 0;
    f64 frac = 0.0;
    u64 lastd = 0;
    if (ax == 0.0) {
        db_clear(digits_base);
        i = 0;
        while (i < sig) {
            db_append_ch(digits_base, 48);
            i = i + 1;
        }
        exp_out = 0;
        return;
    }
    while (m >= 10.0) {
        m = m / 10.0;
        e10 = e10 + 1;
    }
    while (m < 1.0) {
        m = m * 10.0;
        e10 = e10 - 1;
    }
    db_clear(digits_base);
    i = 0;
    while (i < sig + 2) {
        d = (u64)m;
        if (d > 9) {
            d = 9;
        }
        db_append_ch(digits_base, (u8)(48 + d));
        m = (m - (f64)d) * 10.0;
        if (m < 0.0) {
            m = 0.0;
        }
        i = i + 1;
    }
    // rounding digit is the (sig)th index (0-based sig), sticky from next
    if (1) {
        u8* dp = db_ptr(digits_base);
        u64 rd = (u64)(dp[sig] - 48);
        u64 sticky = 0;
        u64 last = (u64)(dp[sig - 1] - 48);
        if (m > 0.0) {
            sticky = 1;
        }
        if (rd > 5 || (rd == 5 && sticky == 1) || (rd == 5 && (last & 1) == 1)) {
            i = sig - 1;
            while (1) {
                if (i == 18446744073709551615) {
                    break;
                }
                if (dp[i] == 57) {
                    dp[i] = 48;
                    if (i == 0) {
                        e10 = e10 + 1;
                        break;
                    }
                    i = i - 1;
                } else {
                    dp[i] = dp[i] + 1;
                    break;
                }
            }
            if (i == 18446744073709551615) {
                dp[0] = 49;
            }
        }
        frac = frac;
        lastd = lastd;
    }
    store_u64_at((u8*)digits_base, 1, sig);
    exp_out = (u64)e10;
}

fn append_exp_part(u64 base, i64 e10, u64 upper) {
    u8 nb[32];
    u64 v = 0;
    if (upper == 1) {
        db_append_ch(base, 69);
    } else {
        db_append_ch(base, 101);
    }
    if (e10 < 0) {
        db_append_ch(base, 45);
        v = (u64)(0 - e10);
    } else {
        db_append_ch(base, 43);
        v = (u64)e10;
    }
    utoa(v, nb*adr);
    if (strlen(nb*adr) < 2) {
        db_append_ch(base, 48);
    }
    db_append(base, nb*adr, strlen(nb*adr));
}

// %e with prec decimals after point. Writes into dynbuf base (abs value).
fn fmt_sci_pre(f64 ax, u64 prec, u64 upper, u64 base) {
    u64 e10 = 0;
    u64 digits_base = dyn_new();
    if (ax != ax) {
        db_append(base, "nan", 3);
        return;
    }
    if (is_inf_f(ax) == 1) {
        db_append(base, "inf", 3);
        return;
    }
    fmt_sig_digits(ax, prec + 1, e10*adr, digits_base);
    db_append_ch(base, db_at(digits_base, 0));
    if (prec > 0) {
        db_append_ch(base, 46);
        db_append(base, db_ptr(digits_base) + 1, prec);
    }
    append_exp_part(base, (i64)e10, upper);
}

// %g core on abs value, prec significant digits (prec>=1). Writes result.
fn fmt_g_core(f64 absx, u64 prec, u64 upper, u64 base) {
    u64 e10 = 0;
    u64 digits_base = dyn_new();
    i64 exp10 = 0;
    u64 i = 0;
    if (absx != absx) {
        db_append(base, "nan", 3);
        return;
    }
    if (is_inf_f(absx) == 1) {
        db_append(base, "inf", 3);
        return;
    }
    if (prec == 0) {
        prec = 1;
    }
    fmt_sig_digits(absx, prec, e10*adr, digits_base);
    exp10 = (i64)e10;
    if (exp10 < -4 || exp10 >= (i64)prec) {
        db_append_ch(base, db_at(digits_base, 0));
        if (prec > 1) {
            db_append_ch(base, 46);
            db_append(base, db_ptr(digits_base) + 1, prec - 1);
        }
        append_exp_part(base, exp10, upper);
        trim_gzeros(base);
        return;
    }
    if (1) {
        u8* dp = db_ptr(digits_base);
        u64 intdigs = 0;
        if (exp10 >= 0) {
            intdigs = (u64)exp10 + 1;
            i = 0;
            while (i < intdigs) {
                db_append_ch(base, dp[i]);
                i = i + 1;
            }
        } else {
            db_append_ch(base, 48);
        }
        if ((i64)prec - 1 - exp10 > 0) {
            db_append_ch(base, 46);
            if (exp10 < 0) {
                u64 z = 0;
                while (z < (u64)(0 - exp10) - 1) {
                    db_append_ch(base, 48);
                    z = z + 1;
                }
            }
            i = 0;
            while (i < prec) {
                db_append_ch(base, dp[intdigs + i]);
                i = i + 1;
                if (i >= prec - intdigs) {
                    break;
                }
            }
            // pad with zeros if significant digits ran out (exp>=prec handled above)
            i = prec - intdigs;
            while (i < (u64)((i64)prec - 1 - exp10)) {
                db_append_ch(base, 48);
                i = i + 1;
            }
        }
        trim_gzeros(base);
    }
}

fn trim_gzeros(u64 base) {
    u64 len = db_len(base);
    u64 epos = 18446744073709551615;
    u8* p = db_ptr(base);
    u64 i = 0;
    while (i < len) {
        if (p[i] == 101 || p[i] == 69) {
            epos = i;
            break;
        }
        i = i + 1;
    }
    if (epos != 18446744073709551615) {
        u64 mend = epos;
        while (mend > 0 && p[mend - 1] == 48) {
            mend = mend - 1;
        }
        if (mend > 0 && p[mend - 1] == 46) {
            mend = mend - 1;
        }
        if (mend < epos) {
            u64 tail_len = len - epos;
            u8* tail = str_dup8(p + epos, tail_len);
            store_u64_at((u8*)base, 1, mend);
            db_append(base, tail, tail_len);
        }
        return;
    }
    while (len > 0 && p[len - 1] == 48) {
        len = len - 1;
    }
    if (len > 0 && p[len - 1] == 46) {
        len = len - 1;
    }
    store_u64_at((u8*)base, 1, len);
}

fn fmt_g_pre(f64 x, u8* fmt, u64 base) {
    u64 prec = 6;
    u64 i = 0;
    u64 upper = 0;
    u64 p10 = 0;
    if (fmt[i] == 37) {
        i = i + 1;
    }
    while (fmt[i] == 45 || fmt[i] == 43 || fmt[i] == 32 || fmt[i] == 35 || fmt[i] == 48) {
        i = i + 1;
    }
    while (fmt[i] >= 48 && fmt[i] <= 57) {
        i = i + 1;
    }
    if (fmt[i] == 46) {
        i = i + 1;
        p10 = 0;
        while (fmt[i] >= 48 && fmt[i] <= 57) {
            p10 = p10 * 10 + (u64)(fmt[i] - 48);
            i = i + 1;
        }
        prec = p10;
    }
    if (prec == 0) {
        prec = 1;
    }
    if (fmt[i] == 71) {
        upper = 1;
    }
    if (x < 0.0) {
        fmt_g_core(0.0 - x, prec, upper, base);
    } else {
        fmt_g_core(x, prec, upper, base);
    }
    if (x < 0.0 && x != 0.0) {
        u8* p = db_ptr(base);
        u64 len = db_len(base);
        u8* tmp = str_dup8(p, len);
        db_clear(base);
        db_append_ch(base, 45);
        db_append(base, tmp, len);
    }
}

fn format_num_fmt2(f64 n, u8* fmt, u64 base) {
    if (n != n) {
        db_append(base, "nan", 3);
        return;
    }
    if (is_inf_f(n) == 1) {
        if (n > 0.0) {
            db_append(base, "inf", 3);
        } else {
            db_append(base, "-inf", 4);
        }
        return;
    }
    if (n == 0.0) {
        n = 0.0;
    }
    if (trunc_f(n) == n && n < 1000000000000000.0 && n > -1000000000000000.0) {
        u8 nb[32];
        if (n < 0.0) {
            utoa((u64)(0.0 - n), nb*adr);
            db_append_ch(base, 45);
            db_append(base, nb*adr, strlen(nb*adr));
        } else {
            utoa((u64)n, nb*adr);
            db_append(base, nb*adr, strlen(nb*adr));
        }
        return;
    }
    if (1) {
        u64 td = scratch_dyn(498);
        db_clear(td);
        fmt_g_pre(n, fmt, td);
        db_append(base, db_ptr(td), db_len(td));
    }
}

// ---------- strtod (Rust f64::from_str semantics) ----------
fn parse_f64_full(u8* s, u64 len, f64* outv*o) -> u64 {
    u64 i = 0;
    u64 neg = 0;
    u64 mant = 0;
    u64 mant_digits = 0;
    i64 exp10 = 0;
    u64 any_digit = 0;
    u64 frac_digits = 0;
    u64 extra_exp = 0;
    f64 val = 0.0;
    if (len == 0) {
        return(0);
    }
    if (s[i] == 43) {
        i = i + 1;
    } else if (s[i] == 45) {
        neg = 1;
        i = i + 1;
    }
    if (len - i >= 3) {
        u8 c0 = s[i];
        u8 c1 = s[i + 1];
        u8 c2 = s[i + 2];
        if ((c0 == 105 || c0 == 73) && (c1 == 110 || c1 == 78) && (c2 == 102 || c2 == 70)) {
            u64 j = i + 3;
            if (j < len && (s[j] == 105 || s[j] == 73) && j + 1 < len && (s[j + 1] == 110 || s[j + 1] == 78) && j + 2 < len && (s[j + 2] == 102 || s[j + 2] == 70)) {
                j = j + 3;
            }
            if (j != len) {
                return(0);
            }
            if (neg == 1) {
                outv = 0.0 - (1.0 / 0.0);
            } else {
                outv = 1.0 / 0.0;
            }
            return(1);
        }
        if ((c0 == 110 || c0 == 78) && (c1 == 97 || c1 == 65) && (c2 == 110 || c2 == 78)) {
            if (i + 3 != len) {
                return(0);
            }
            outv = 0.0 / 0.0;
            return(1);
        }
    }
    while (i < len && s[i] >= 48 && s[i] <= 57) {
        any_digit = 1;
        if (mant_digits < 19) {
            mant = mant * 10 + (u64)(s[i] - 48);
            mant_digits = mant_digits + 1;
        } else {
            extra_exp = extra_exp + 1;
        }
        i = i + 1;
    }
    if (i < len && s[i] == 46) {
        i = i + 1;
        while (i < len && s[i] >= 48 && s[i] <= 57) {
            any_digit = 1;
            if (mant_digits < 19) {
                mant = mant * 10 + (u64)(s[i] - 48);
                mant_digits = mant_digits + 1;
                frac_digits = frac_digits + 1;
            }
            i = i + 1;
        }
    }
    if (any_digit == 0) {
        return(0);
    }
    if (i < len && (s[i] == 101 || s[i] == 69)) {
        u64 esign = 0;
        i64 eval2 = 0;
        i = i + 1;
        if (i < len && s[i] == 43) {
            i = i + 1;
        } else if (i < len && s[i] == 45) {
            esign = 1;
            i = i + 1;
        }
        if (i >= len || s[i] < 48 || s[i] > 57) {
            return(0);
        }
        while (i < len && s[i] >= 48 && s[i] <= 57) {
            eval2 = eval2 * 10 + (i64)(s[i] - 48);
            if (eval2 > 100000) {
                eval2 = 100000;
            }
            i = i + 1;
        }
        if (esign == 1) {
            exp10 = exp10 - eval2;
        } else {
            exp10 = exp10 + eval2;
        }
    }
    if (i != len) {
        return(0);
    }
    exp10 = exp10 - (i64)frac_digits + (i64)extra_exp;
    val = (f64)mant;
    if (exp10 > 400) {
        if (mant == 0) {
            val = 0.0;
        } else {
            val = 1.0 / 0.0;
        }
    } else if (exp10 < -400) {
        val = 0.0;
    } else if (exp10 > 0) {
        val = val * pow10_f(exp10);
    } else if (exp10 < 0) {
        val = val / pow10_f(0 - exp10);
    }
    if (neg == 1) {
        val = 0.0 - val;
    }
    outv = val;
    return(1);
}

fn parse_num2(u8* s, u64 len) -> f64 {
    u64 a = 0;
    u64 b = len;
    f64 v = 0.0;
    while (a < b && (s[a] == 32 || s[a] == 9 || s[a] == 10 || s[a] == 13 || s[a] == 11 || s[a] == 12)) {
        a = a + 1;
    }
    while (b > a && (s[b - 1] == 32 || s[b - 1] == 9 || s[b - 1] == 10 || s[b - 1] == 13 || s[b - 1] == 11 || s[b - 1] == 12)) {
        b = b - 1;
    }
    if (a >= b) {
        return(0.0);
    }
    if (parse_f64_full(s + a, b - a, v*adr) == 0) {
        return(0.0);
    }
    return(v);
}

// ---------- time: civil conversions ----------
fn floor_div_i64(i64 a, i64 b) -> i64 {
    i64 q = a / b;
    if ((a % b != 0) && ((a < 0) != (b < 0))) {
        q = q - 1;
    }
    return(q);
}

fn days_from_civil(i64 y0, i64 m, i64 d) -> i64 {
    i64 y = y0;
    i64 era = 0;
    i64 yoe = 0;
    i64 doy = 0;
    i64 doe = 0;
    if (m <= 2) {
        y = y - 1;
    }
    era = floor_div_i64(y, 400);
    yoe = y - era * 400;
    if (m > 2) {
        doy = (153 * (m - 3) + 2) / 5 + d - 1;
    } else {
        doy = (153 * (m + 9) + 2) / 5 + d - 1;
    }
    doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    return(era * 146097 + doe - 719468);
}

fn civil_from_days(i64 z0, i64* y_out*o, i64* m_out*o, i64* d_out*o) {
    i64 z = z0 + 719468;
    i64 era = floor_div_i64(z, 146097);
    i64 doe = z - era * 146097;
    i64 yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    i64 y = yoe + era * 400;
    i64 doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    i64 mp = (5 * doy + 2) / 153;
    i64 d = doy - (153 * mp + 2) / 5 + 1;
    i64 m = 0;
    if (mp < 10) {
        m = mp + 3;
    } else {
        m = mp - 9;
    }
    if (m <= 2) {
        y = y + 1;
    }
    y_out = y;
    m_out = m;
    d_out = d;
}

fn is_leap_y(i64 y) -> u64 {
    if (y % 4 != 0) {
        return(0);
    }
    if (y % 100 != 0) {
        return(1);
    }
    if (y % 400 == 0) {
        return(1);
    }
    return(0);
}

// ---------- TZif / POSIX TZ ----------
fn be32u(u8* b, u64 off) -> u64 {
    return((((u64)b[off]) << 24) | (((u64)b[off + 1]) << 16) | (((u64)b[off + 2]) << 8) | (u64)b[off + 3]);
}

fn be64su(u8* b, u64 off) -> u64 {
    u64 v = 0;
    u64 i = 0;
    while (i < 8) {
        v = (v << 8) | (u64)b[off + i];
        i = i + 1;
    }
    return(v);
}

fn tz_block_size2(u64 off, u64 tsize) -> u64 {
    u8* raw = awk:tzraw*adr;
    u64 leapcnt = be32u(raw, off + 28);
    u64 timecnt = be32u(raw, off + 32);
    u64 typecnt = be32u(raw, off + 36);
    u64 charcnt = be32u(raw, off + 40);
    u64 isstdcnt = be32u(raw, off + 24);
    u64 isutcnt = be32u(raw, off + 20);
    u64 leap_size = 8;
    if (tsize == 8) {
        leap_size = 12;
    }
    return(44 + timecnt * (tsize + 1) + typecnt * 6 + charcnt + leapcnt * leap_size + isstdcnt + isutcnt);
}

fn tz_parse_block2(u64 off, u64 tsize, u64* charbase_out*o) {
    u8* raw = awk:tzraw*adr;
    u64 timecnt = be32u(raw, off + 32);
    u64 typecnt = be32u(raw, off + 36);
    u64 dat = off + 44;
    u64 i = 0;
    if (timecnt > 1024) {
        timecnt = 1024;
    }
    if (typecnt > 64) {
        typecnt = 64;
    }
    awk:tz_ntrans = timecnt;
    awk:tz_ntypes = typecnt;
    while (i < timecnt) {
        if (tsize == 8) {
            awk:tz_trans[i] = be64su(raw, dat + i * 8);
        } else {
            awk:tz_trans[i] = (u64)(i64)(i32)be32u(raw, dat + i * 4);
        }
        i = i + 1;
    }
    dat = dat + timecnt * tsize;
    i = 0;
    while (i < timecnt) {
        awk:tz_tidx[i] = (u64)raw[dat + i];
        i = i + 1;
    }
    dat = dat + timecnt;
    charbase_out = dat + typecnt * 6;
    awktz3:charbase = dat + typecnt * 6;
    i = 0;
    while (i < typecnt) {
        awk:tz_gmtoffx[i] = (u64)(i64)(i32)be32u(raw, dat + i * 6);
        awk:tz_isdstx[i] = (u64)raw[dat + i * 6 + 4];
        awk:tz_aboff[i] = (u64)raw[dat + i * 6 + 5];
        i = i + 1;
    }
}

fn tz_parse_name(u8* s, u64* pos_io, u64* name_out*o, u64* namelen_out*o) -> u64 {
    u64 i = load_u64_at(pos_io, 0);
    u64 start = i;
    u64 n = 0;
    if (s[i] == 60) {
        i = i + 1;
        start = i;
        while (s[i] != 0 && s[i] != 62) {
            i = i + 1;
        }
        if (s[i] != 62) {
            return(0);
        }
        n = i - start;
        i = i + 1;
    } else {
        while ((s[i] >= 65 && s[i] <= 90) || (s[i] >= 97 && s[i] <= 122)) {
            i = i + 1;
        }
        n = i - start;
        if (n == 0) {
            return(0);
        }
    }
    name_out = (u64)(s + start);
    namelen_out = n;
    store_u64_at(pos_io, 0, i);
    return(1);
}

fn tz_parse_offset(u8* s, u64* pos_io, u64* gmtoff_out*o) -> u64 {
    u64 i = load_u64_at(pos_io, 0);
    u64 sign = 1;
    u64 v = 0;
    u64 any = 0;
    u64 total = 0;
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
    if (sign == 1) {
        gmtoff_out = 0 - total;
    } else {
        gmtoff_out = total;
    }
    store_u64_at(pos_io, 0, i);
    return(1);
}

fn tz_parse_rule(u8* s, u64* pos_io, u64* typ_o*o, u64* a_o*o, u64* b_o*o, u64* c_o*o, u64* time_o*o) -> u64 {
    u64 i = load_u64_at(pos_io, 0);
    u64 v = 0;
    u64 any = 0;
    u64 sign = 0;
    u64 timev = 7200;
    typ_o = 0;
    a_o = 0;
    b_o = 0;
    c_o = 0;
    if (s[i] == 77) {
        i = i + 1;
        typ_o = 1;
        v = 0;
        while (s[i] >= 48 && s[i] <= 57) {
            v = v * 10 + (u64)(s[i] - 48);
            i = i + 1;
        }
        a_o = v;
        if (s[i] != 46) {
            return(0);
        }
        i = i + 1;
        v = 0;
        while (s[i] >= 48 && s[i] <= 57) {
            v = v * 10 + (u64)(s[i] - 48);
            i = i + 1;
        }
        b_o = v;
        if (s[i] != 46) {
            return(0);
        }
        i = i + 1;
        v = 0;
        while (s[i] >= 48 && s[i] <= 57) {
            v = v * 10 + (u64)(s[i] - 48);
            i = i + 1;
        }
        c_o = v;
    } else if (s[i] == 74) {
        i = i + 1;
        typ_o = 2;
        v = 0;
        while (s[i] >= 48 && s[i] <= 57) {
            v = v * 10 + (u64)(s[i] - 48);
            any = 1;
            i = i + 1;
        }
        if (any == 0) {
            return(0);
        }
        a_o = v;
    } else {
        v = 0;
        while (s[i] >= 48 && s[i] <= 57) {
            v = v * 10 + (u64)(s[i] - 48);
            any = 1;
            i = i + 1;
        }
        if (any == 0) {
            return(0);
        }
        typ_o = 3;
        a_o = v;
    }
    if (s[i] == 47) {
        i = i + 1;
        if (s[i] == 45) {
            sign = 1;
            i = i + 1;
        } else if (s[i] == 43) {
            i = i + 1;
        }
        v = 0;
        any = 0;
        while (s[i] >= 48 && s[i] <= 57) {
            v = v * 10 + (u64)(s[i] - 48);
            any = 1;
            i = i + 1;
        }
        if (any == 0) {
            return(0);
        }
        timev = v * 3600;
        if (s[i] == 58) {
            u64 m = 0;
            i = i + 1;
            while (s[i] >= 48 && s[i] <= 57) {
                m = m * 10 + (u64)(s[i] - 48);
                i = i + 1;
            }
            timev = timev + m * 60;
        }
        if (s[i] == 58) {
            u64 sec = 0;
            i = i + 1;
            while (s[i] >= 48 && s[i] <= 57) {
                sec = sec * 10 + (u64)(s[i] - 48);
                i = i + 1;
            }
            timev = timev + sec;
        }
        if (sign == 1) {
            timev = 0 - timev;
        }
    }
    time_o = timev;
    store_u64_at(pos_io, 0, i);
    return(1);
}

fn tz_set_rule(u64 base, u8* s, u64* pos_io) -> u64 {
    u64 noff = 0;
    u64 typ = 0;
    u64 a = 0;
    u64 b = 0;
    u64 c = 0;
    u64 tv = 0;
    u64 ok = 0;
    ok = tz_parse_rule(s, pos_io, typ*adr, a*adr, b*adr, c*adr, tv*adr);
    if (ok == 0) {
        return(0);
    }
    store_u64_at((u8*)base, 0, typ);
    store_u64_at((u8*)base, 1, a);
    store_u64_at((u8*)base, 2, b);
    store_u64_at((u8*)base, 3, c);
    store_u64_at((u8*)base, 4, tv);
    noff = noff;
    return(1);
}

fn tz_parse_posix_into(u8* s, u64* std_off_o*o, u64* dst_off_o*o, u64* std_name_o*o, u64* std_nlen_o*o, u64* dst_name_o*o, u64* dst_nlen_o*o, u64* has_dst_o*o, u64* s_type_o*o, u64* s_a_o*o, u64* s_b_o*o, u64* s_c_o*o, u64* s_time_o*o, u64* e_type_o*o, u64* e_a_o*o, u64* e_b_o*o, u64* e_c_o*o, u64* e_time_o*o) -> u64 {
    u64 pos = 0;
    u64 sname = 0;
    u64 snlen = 0;
    u64 dname = 0;
    u64 dnlen = 0;
    u64 soff = 0;
    u64 doff = 0;
    u64 has = 0;
    if (tz_parse_name(s, pos*adr, sname*adr, snlen*adr) == 0) {
        return(0);
    }
    if (tz_parse_offset(s, pos*adr, soff*adr) == 0) {
        return(0);
    }
    std_off_o = soff;
    std_name_o = sname;
    std_nlen_o = snlen;
    has_dst_o = 0;
    dst_off_o = soff + 3600;
    dst_name_o = 0;
    dst_nlen_o = 0;
    s_type_o = 0;
    e_type_o = 0;
    s_time_o = 7200;
    e_time_o = 7200;
    if (s[pos] == 0) {
        return(1);
    }
    if (tz_parse_name(s, pos*adr, dname*adr, dnlen*adr) == 0) {
        return(0);
    }
    has = 1;
    has_dst_o = 1;
    dst_name_o = dname;
    dst_nlen_o = dnlen;
    if (s[pos] == 44) {
        pos = pos + 1;
        if (tz_set_rule(s_types_base(), s, pos*adr) == 0) {
            return(0);
        }
        s_type_o = load_u64_at(s_types_base(), 0);
        s_a_o = load_u64_at(s_types_base(), 1);
        s_b_o = load_u64_at(s_types_base(), 2);
        s_c_o = load_u64_at(s_types_base(), 3);
        s_time_o = load_u64_at(s_types_base(), 4);
        if (s[pos] != 44) {
            return(0);
        }
        pos = pos + 1;
        if (tz_set_rule(e_types_base(), s, pos*adr) == 0) {
            return(0);
        }
        e_type_o = load_u64_at(e_types_base(), 0);
        e_a_o = load_u64_at(e_types_base(), 1);
        e_b_o = load_u64_at(e_types_base(), 2);
        e_c_o = load_u64_at(e_types_base(), 3);
        e_time_o = load_u64_at(e_types_base(), 4);
        return(1);
    }
    if (s[pos] == 0) {
        return(1);
    }
    if (tz_parse_offset(s, pos*adr, doff*adr) == 1) {
        dst_off_o = doff;
        if (s[pos] == 0) {
            return(1);
        }
        if (s[pos] != 44) {
            return(0);
        }
        pos = pos + 1;
        if (tz_set_rule(s_types_base(), s, pos*adr) == 0) {
            return(0);
        }
        s_type_o = load_u64_at(s_types_base(), 0);
        s_a_o = load_u64_at(s_types_base(), 1);
        s_b_o = load_u64_at(s_types_base(), 2);
        s_c_o = load_u64_at(s_types_base(), 3);
        s_time_o = load_u64_at(s_types_base(), 4);
        if (s[pos] != 44) {
            return(0);
        }
        pos = pos + 1;
        if (tz_set_rule(e_types_base(), s, pos*adr) == 0) {
            return(0);
        }
        e_type_o = load_u64_at(e_types_base(), 0);
        e_a_o = load_u64_at(e_types_base(), 1);
        e_b_o = load_u64_at(e_types_base(), 2);
        e_c_o = load_u64_at(e_types_base(), 3);
        e_time_o = load_u64_at(e_types_base(), 4);
        return(1);
    }
    return(0);
}

sect.awktz2
    u64 srule[5];
    u64 erule[5];
EOS

fn s_types_base() -> u8* {
    return(awktz2:srule*adr);
}

fn e_types_base() -> u8* {
    return(awktz2:erule*adr);
}

fn tz_try_file2(u8* path) -> u64 {
    u8* data = awk:tzraw*adr;
    u64 fd = sys_open(path, 0, 0);
    u64 n = 0;
    u64 charbase = 0;
    if (syscall_error(fd) == 1) {
        return(0);
    }
    while (n < 131072) {
        u64 got = sys_read(fd, data + n, 131072 - n);
        if (got == 0 || syscall_error(got) == 1) {
            break;
        }
        n = n + got;
    }
    sys_close(fd);
    if (n < 44 || data[0] != 84 || data[1] != 90 || data[2] != 105 || data[3] != 102) {
        return(0);
    }
    if (data[4] == 0) {
        tz_parse_block2(0, 4, charbase*adr);
    } else {
        u64 v2off = tz_block_size2(0, 4);
        if (v2off + 44 > n) {
            tz_parse_block2(0, 4, charbase*adr);
        } else {
            tz_parse_block2(v2off, 8, charbase*adr);
            if (1) {
                u64 ftr = v2off + tz_block_size2(v2off, 8);
                if (ftr + 2 < n && data[ftr] == 10) {
                    u64 fend = ftr + 1;
                    while (fend < n && data[fend] != 10) {
                        fend = fend + 1;
                    }
                    if (fend > ftr + 1 && fend < n) {
                        u64 save = data[fend];
                        data[fend] = 0;
                        if (tz_parse_posix_into(data + ftr + 1, awk:tz_ft_std_off*adr, awk:tz_ft_dst_off*adr, awk:tz_ft_std_name*adr, awktz4:tz_ft_std_nlen*adr, awk:tz_ft_dst_name*adr, awktz4:tz_ft_dst_nlen*adr, awk:tz_ft_has_dst*adr, awk:tz_ft_s_type*adr, awk:tz_ft_s_a*adr, awk:tz_ft_s_b*adr, awk:tz_ft_s_c*adr, awk:tz_ft_s_time*adr, awk:tz_ft_e_type*adr, awk:tz_ft_e_a*adr, awk:tz_ft_e_b*adr, awk:tz_ft_e_c*adr, awk:tz_ft_e_time*adr) == 1) {
                            awktz4:tz_ft_ok = 1;
                        }
                        data[fend] = save;
                    }
                }
            }
        }
    }
    awk:tz_mode = 1;
    return(1);
}

fn tz_load2(u64 envp) {
    u8* tz = getenv(envp, "TZ");
    u8 path[512];
    u64 i = 0;
    if (awk:tz_loaded == 1) {
        return;
    }
    awk:tz_loaded = 1;
    awk:tz_mode = 0;
    if (tz == null || tz[0] == 0) {
        if (tz_try_file2("/etc/localtime") == 1) {
            return;
        }
        awk:tz_mode = 2;
        awk:pz_std_off = 0;
        awk:pz_std_name = (u64)str_dup8("UTC", 3);
        awktz4:pz_std_nlen = 3;
        return;
    }
    if (tz[0] == 58) {
        tz = tz + 1;
    }
    if (tz[0] == 47) {
        if (tz_try_file2(tz) == 1) {
            return;
        }
    } else {
        if (1) {
            u8* dir = getenv(envp, "TZDIR");
            u8* pre = "/usr/share/zoneinfo/";
            u64 o = 0;
            u64 k = 0;
            if (dir != null) {
                while (dir[k] != 0 && o < 500) {
                    path[o] = dir[k];
                    o = o + 1;
                    k = k + 1;
                }
                if (o < 500) {
                    path[o] = 47;
                    o = o + 1;
                }
            } else {
                while (pre[k] != 0) {
                    path[o] = pre[k];
                    o = o + 1;
                    k = k + 1;
                }
            }
            k = 0;
            while (tz[k] != 0 && o < 500) {
                path[o] = tz[k];
                o = o + 1;
                k = k + 1;
            }
            path[o] = 0;
            i = o;
            if (tz_try_file2(path*adr) == 1) {
                return;
            }
        }
    }
    if (tz_parse_posix_into(tz, awk:pz_std_off*adr, awk:pz_dst_off*adr, awk:pz_std_name*adr, awktz4:pz_std_nlen*adr, awk:pz_dst_name*adr, awktz4:pz_dst_nlen*adr, awk:pz_has_dst*adr, awk:pz_s_type*adr, awk:pz_s_a*adr, awk:pz_s_b*adr, awk:pz_s_c*adr, awk:pz_s_time*adr, awk:pz_e_type*adr, awk:pz_e_a*adr, awk:pz_e_b*adr, awk:pz_e_c*adr, awk:pz_e_time*adr) == 1) {
        awk:tz_mode = 3;
        return;
    }
    awk:tz_mode = 2;
    awk:pz_std_off = 0;
    awk:pz_std_name = (u64)str_dup8("UTC", 3);
    awktz4:pz_std_nlen = 3;
}

fn tz_rule_epoch(i64 year, u64 typ, u64 a, u64 b, u64 c, u64 timev, i64 gmtoff) -> i64 {
    i64 days = 0;
    i64 tod = 0;
    if (typ == 1) {
        i64 first = days_from_civil(year, (i64)a, 1);
        i64 wday1 = ((first % 7) + 7 + 4) % 7;
        i64 delta = ((i64)c - wday1 + 7) % 7;
        days = first + delta + (i64)(b - 1) * 7;
        if ((i64)b >= 5) {
            i64 dim_next = days_from_civil(year, (i64)a + 1, 1);
            if (days + 7 >= dim_next) {
                days = days - 7;
            }
        }
    } else if (typ == 2) {
        days = days_from_civil(year, 1, 1) + (i64)a - 1;
        if (is_leap_y(year) == 1 && (i64)a >= 60) {
            days = days + 1;
        }
    } else {
        days = days_from_civil(year, 1, 1) + (i64)a;
    }
    tod = (i64)timev;
    return(days * 86400 + tod - gmtoff);
}

fn tz_eval_posix(u64 std_off_u, u64 dst_off_u, u64 std_name, u64 dst_name, u64 has_dst, u64 s_type, u64 s_a, u64 s_b, u64 s_c, u64 s_time, u64 e_type, u64 e_a, u64 e_b, u64 e_c, u64 e_time, i64 secs, i64* off_out*o, u64* isdst_out*o, u64* name_out*o) {
    i64 std_off = (i64)std_off_u;
    i64 dst_off = (i64)dst_off_u;
    i64 year = 0;
    i64 m = 0;
    i64 d = 0;
    if (has_dst == 0) {
        off_out = std_off;
        isdst_out = 0;
        name_out = std_name;
        return;
    }
    civil_from_days(floor_div_i64(secs, 86400), year*adr, m*adr, d*adr);
    if (1) {
        i64 start = tz_rule_epoch(year, s_type, s_a, s_b, s_c, s_time, std_off);
        i64 end = tz_rule_epoch(year, e_type, e_a, e_b, e_c, e_time, dst_off);
        u64 in_dst = 0;
        if (start < end) {
            if (secs >= start && secs < end) {
                in_dst = 1;
            }
        } else {
            if (secs >= start || secs < end) {
                in_dst = 1;
            }
        }
        if (in_dst == 1) {
            off_out = dst_off;
            isdst_out = 1;
            name_out = dst_name;
        } else {
            off_out = std_off;
            isdst_out = 0;
            name_out = std_name;
        }
    }
}

fn tz_offset_at(i64 secs, i64* off_out*o, u64* isdst_out*o, u64* name_out*o, u64* namelen_out*o) {
    u8* raw = awk:tzraw*adr;
    if (awk:tz_mode == 1) {
        u64 n = awk:tz_ntrans;
        u64 idx = 0;
        u64 found = 0;
        i64 chosen = -1;
        u64 i = 0;
        while (i < n) {
            if ((i64)awk:tz_trans[i] <= secs) {
                chosen = (i64)i;
            } else {
                break;
            }
            i = i + 1;
        }
        if (chosen >= 0) {
            u64 ty = awk:tz_tidx[chosen];
            if (chosen == (i64)(n - 1) && awktz4:tz_ft_ok == 1 && secs >= (i64)awk:tz_trans[n - 1]) {
                u64 fn_off = 0;
                u64 fn_isdst = 0;
                u64 fn_name = 0;
                tz_eval_posix(awk:tz_ft_std_off, awk:tz_ft_dst_off, awk:tz_ft_std_name, awk:tz_ft_dst_name, awk:tz_ft_has_dst, awk:tz_ft_s_type, awk:tz_ft_s_a, awk:tz_ft_s_b, awk:tz_ft_s_c, awk:tz_ft_s_time, awk:tz_ft_e_type, awk:tz_ft_e_a, awk:tz_ft_e_b, awk:tz_ft_e_c, awk:tz_ft_e_time, secs, fn_off*adr, fn_isdst*adr, fn_name*adr);
                off_out = fn_off;
                isdst_out = fn_isdst;
                name_out = fn_name;
                namelen_out = strlen((u8*)fn_name);
                return;
            }
            if (ty >= awk:tz_ntypes) {
                ty = 0;
            }
            off_out = (i64)awk:tz_gmtoffx[ty];
            isdst_out = awk:tz_isdstx[ty];
            idx = awk:tz_aboff[ty];
            if (1) {
                u64 cb = tz_charbase();
                u64 e2 = cb + idx;
                while (raw[e2] != 0 && e2 < 131072) {
                    e2 = e2 + 1;
                }
                name_out = (u64)(raw + cb + idx);
                namelen_out = e2 - (cb + idx);
            }
            found = found;
            return;
        }
        if (1) {
            u64 ty = 0;
            u64 k = 0;
            u64 pick = 18446744073709551615;
            while (k < awk:tz_ntypes) {
                if (awk:tz_isdstx[k] == 0) {
                    pick = k;
                    break;
                }
                k = k + 1;
            }
            if (pick == 18446744073709551615) {
                pick = 0;
            }
            ty = pick;
            off_out = (i64)awk:tz_gmtoffx[ty];
            isdst_out = awk:tz_isdstx[ty];
            idx = awk:tz_aboff[ty];
            if (1) {
                u64 cb = tz_charbase();
                u64 e2 = cb + idx;
                while (raw[e2] != 0 && e2 < 131072) {
                    e2 = e2 + 1;
                }
                name_out = (u64)(raw + cb + idx);
                namelen_out = e2 - (cb + idx);
            }
        }
        return;
    }
    if (awk:tz_mode == 3) {
        u64 fn_isdst = 0;
        u64 fn_name = 0;
        i64 fn_off = 0;
        tz_eval_posix(awk:pz_std_off, awk:pz_dst_off, awk:pz_std_name, awk:pz_dst_name, awk:pz_has_dst, awk:pz_s_type, awk:pz_s_a, awk:pz_s_b, awk:pz_s_c, awk:pz_s_time, awk:pz_e_type, awk:pz_e_a, awk:pz_e_b, awk:pz_e_c, awk:pz_e_time, secs, fn_off*adr, fn_isdst*adr, fn_name*adr);
        off_out = fn_off;
        isdst_out = fn_isdst;
        name_out = fn_name;
        if (isdst_out == 1) {
            namelen_out = awktz4:pz_dst_nlen;
        } else {
            namelen_out = awktz4:pz_std_nlen;
        }
        return;
    }
    off_out = 0;
    isdst_out = 0;
    name_out = (u64)str_dup8("UTC", 3);
    namelen_out = 3;
}

sect.awktz3
    u64 charbase = 0;
EOS

fn tz_charbase() -> u64 {
    return(awktz3:charbase);
}

fn local_breakdown(i64 secs, i64* y_o*o, i64* mo_o*o, i64* d_o*o, i64* h_o*o, i64* mi_o*o, i64* s_o*o, i64* wday_o*o, i64* yday_o*o, i64* gmtoff_o*o, u64* isdst_o*o, u64* tzname_o*o, u64* tzlen_o*o) {
    i64 ytmp = 0;
    i64 gmtoff = 0;
    u64 isdst = 0;
    u64 name = 0;
    u64 nlen = 0;
    i64 local = 0;
    i64 days = 0;
    i64 sod = 0;
    tz_offset_at(secs, gmtoff*adr, isdst*adr, name*adr, nlen*adr);
    local = secs + gmtoff;
    days = floor_div_i64(local, 86400);
    sod = local - days * 86400;
    civil_from_days(days, ytmp*adr, mo_o, d_o);
    y_o = ytmp;
    h_o = sod / 3600;
    mi_o = (sod % 3600) / 60;
    s_o = sod % 60;
    wday_o = ((days % 7) + 7 + 4) % 7;
    yday_o = days - days_from_civil(ytmp, 1, 1);
    gmtoff_o = gmtoff;
    isdst_o = isdst;
    tzname_o = name;
    tzlen_o = nlen;
}

fn mktime2(i64 year, i64 mon, i64 day, i64 hour, i64 min, i64 secv, i64 isdst_in) -> i64 {
    i64 total_months = year * 12 + (mon - 1);
    i64 yy = floor_div_i64(total_months, 12);
    i64 mm = total_months - yy * 12 + 1;
    i64 days = days_from_civil(yy, mm, 1) + (day - 1);
    i64 naive = days * 86400 + hour * 3600 + min * 60 + secv;
    i64 guess = naive;
    i64 k = 0;
    u64 want_dst = 0;
    if (isdst_in > 0) {
        want_dst = 1;
    }
    while (k < 4) {
        i64 off = 0;
        u64 isdst = 0;
        u64 nm = 0;
        u64 nl = 0;
        tz_offset_at(guess, off*adr, isdst*adr, nm*adr, nl*adr);
        guess = naive - off;
        k = k + 1;
        if (isdst_in < 0) {
            continue;
        }
        if (isdst == want_dst) {
            break;
        }
    }
    return(guess);
}

sect.awktz4
    u64 pz_std_nlen = 0;
    u64 pz_dst_nlen = 0;
    u64 tz_ft_std_nlen = 0;
    u64 tz_ft_dst_nlen = 0;
    u64 tz_ft_ok = 0;
EOS


// ---------- strftime / mktime ----------
fn append_num_pad(u64 base, i64 v, u64 width, u64 padch) {
    u8 nb[32];
    u64 n = 0;
    u64 neg = 0;
    u64 uv = 0;
    if (v < 0) {
        neg = 1;
        uv = (u64)(0 - v);
    } else {
        uv = (u64)v;
    }
    utoa(uv, nb*adr);
    n = strlen(nb*adr);
    if (neg == 1) {
        db_append_ch(base, 45);
        n = n + 1;
    }
    while (n < width) {
        db_append_ch(base, (u8)padch);
        n = n + 1;
    }
    db_append(base, nb*adr, strlen(nb*adr));
}

fn append_word_nth(u64 base, u8* table, u64 nth) {
    u64 i = 0;
    u64 idx = 0;
    u64 start = 0;
    while (table[i] != 0) {
        if (table[i] == 32) {
            if (idx == nth) {
                db_append(base, table + start, i - start);
                return;
            }
            idx = idx + 1;
            start = i + 1;
        }
        i = i + 1;
    }
    if (idx == nth) {
        db_append(base, table + start, i - start);
    }
}

fn iso_weeks_in_year(i64 y) -> u64 {
    i64 jan1 = days_from_civil(y, 1, 1);
    i64 wday = ((jan1 % 7) + 7 + 4) % 7;
    if (wday == 4) {
        return(53);
    }
    if (wday == 3 && is_leap_y(y) == 1) {
        return(53);
    }
    return(52);
}

fn strftime2(u8* fmt, u64 flen, i64 secs, u64 envp, u64 outb) {
    i64 yy = 0;
    i64 mo = 0;
    i64 dd = 0;
    i64 hh = 0;
    i64 mi = 0;
    i64 ss = 0;
    i64 wday = 0;
    i64 yday = 0;
    i64 gmtoff = 0;
    u64 isdst = 0;
    u64 tzname = 0;
    u64 tzlen = 0;
    u64 i = 0;
    u8 c = 0;
    db_clear(outb);
    tz_load2(envp);
    local_breakdown(secs, yy*adr, mo*adr, dd*adr, hh*adr, mi*adr, ss*adr, wday*adr, yday*adr, gmtoff*adr, isdst*adr, tzname*adr, tzlen*adr);
    while (i < flen) {
        c = fmt[i];
        if (c != 37) {
            db_append_ch(outb, c);
            i = i + 1;
            continue;
        }
        i = i + 1;
        if (i >= flen) {
            db_append_ch(outb, 37);
            break;
        }
        c = fmt[i];
        i = i + 1;
        if (c == 37) {
            db_append_ch(outb, 37);
        } else if (c == 110) {
            db_append_ch(outb, 10);
        } else if (c == 116) {
            db_append_ch(outb, 9);
        } else if (c == 89) {
            if (yy < 0) {
                db_append_ch(outb, 45);
                append_num_pad(outb, 0 - yy, 4, 48);
            } else {
                append_num_pad(outb, yy, 4, 48);
            }
        } else if (c == 67) {
            if (yy >= 0) {
                append_num_pad(outb, yy / 100, 2, 48);
            } else {
                append_num_pad(outb, -((-yy) / 100), 2, 48);
            }
        } else if (c == 121) {
            append_num_pad(outb, ((yy % 100) + 100) % 100, 2, 48);
        } else if (c == 109) {
            append_num_pad(outb, mo, 2, 48);
        } else if (c == 100) {
            append_num_pad(outb, dd, 2, 48);
        } else if (c == 101) {
            append_num_pad(outb, dd, 2, 32);
        } else if (c == 72) {
            append_num_pad(outb, hh, 2, 48);
        } else if (c == 107) {
            append_num_pad(outb, hh, 2, 32);
        } else if (c == 73) {
            i64 h12 = hh % 12;
            if (h12 == 0) {
                h12 = 12;
            }
            append_num_pad(outb, h12, 2, 48);
        } else if (c == 108) {
            i64 h12 = hh % 12;
            if (h12 == 0) {
                h12 = 12;
            }
            append_num_pad(outb, h12, 2, 32);
        } else if (c == 77) {
            append_num_pad(outb, mi, 2, 48);
        } else if (c == 83) {
            append_num_pad(outb, ss, 2, 48);
        } else if (c == 115) {
            append_num_pad(outb, secs, 1, 48);
        } else if (c == 106) {
            append_num_pad(outb, yday + 1, 3, 48);
        } else if (c == 112) {
            if (hh < 12) {
                db_append(outb, "AM", 2);
            } else {
                db_append(outb, "PM", 2);
            }
        } else if (c == 80) {
            if (hh < 12) {
                db_append(outb, "am", 2);
            } else {
                db_append(outb, "pm", 2);
            }
        } else if (c == 65) {
            append_word_nth(outb, "Sunday Monday Tuesday Wednesday Thursday Friday Saturday", (u64)wday);
        } else if (c == 97) {
            append_word_nth(outb, "Sun Mon Tue Wed Thu Fri Sat", (u64)wday);
        } else if (c == 66) {
            append_word_nth(outb, "January February March April May June July August September October November December", (u64)(mo - 1));
        } else if (c == 98 || c == 104) {
            append_word_nth(outb, "Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec", (u64)(mo - 1));
        } else if (c == 122) {
            u64 aoff = 0;
            if (gmtoff < 0) {
                aoff = (u64)(0 - gmtoff);
            } else {
                aoff = (u64)gmtoff;
            }
            u64 oh = aoff / 3600;
            u64 om = (aoff % 3600) / 60;
            u64 os2 = aoff % 60;
            if (gmtoff < 0) {
                db_append_ch(outb, 45);
            } else {
                db_append_ch(outb, 43);
            }
            append_num_pad(outb, (i64)oh, 2, 48);
            append_num_pad(outb, (i64)om, 2, 48);
            if (os2 != 0) {
                append_num_pad(outb, (i64)os2, 2, 48);
            }
        } else if (c == 90) {
            if (tzname != 0) {
                db_append(outb, (u8*)tzname, tzlen);
            }
        } else if (c == 70) {
            append_num_pad(outb, yy, 4, 48);
            db_append_ch(outb, 45);
            append_num_pad(outb, mo, 2, 48);
            db_append_ch(outb, 45);
            append_num_pad(outb, dd, 2, 48);
        } else if (c == 84) {
            append_num_pad(outb, hh, 2, 48);
            db_append_ch(outb, 58);
            append_num_pad(outb, mi, 2, 48);
            db_append_ch(outb, 58);
            append_num_pad(outb, ss, 2, 48);
        } else if (c == 82) {
            append_num_pad(outb, hh, 2, 48);
            db_append_ch(outb, 58);
            append_num_pad(outb, mi, 2, 48);
        } else if (c == 114) {
            i64 h12 = hh % 12;
            if (h12 == 0) {
                h12 = 12;
            }
            append_num_pad(outb, h12, 2, 48);
            db_append_ch(outb, 58);
            append_num_pad(outb, mi, 2, 48);
            db_append_ch(outb, 58);
            append_num_pad(outb, ss, 2, 48);
            db_append_ch(outb, 32);
            if (hh < 12) {
                db_append(outb, "AM", 2);
            } else {
                db_append(outb, "PM", 2);
            }
        } else if (c == 68) {
            append_num_pad(outb, mo, 2, 48);
            db_append_ch(outb, 47);
            append_num_pad(outb, dd, 2, 48);
            db_append_ch(outb, 47);
            append_num_pad(outb, ((yy % 100) + 100) % 100, 2, 48);
        } else if (c == 118) {
            append_num_pad(outb, dd, 2, 32);
            db_append_ch(outb, 45);
            append_word_nth(outb, "Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec", (u64)(mo - 1));
            db_append_ch(outb, 45);
            append_num_pad(outb, yy, 4, 48);
        } else if (c == 99) {
            append_word_nth(outb, "Sun Mon Tue Wed Thu Fri Sat", (u64)wday);
            db_append_ch(outb, 32);
            append_word_nth(outb, "Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec", (u64)(mo - 1));
            db_append_ch(outb, 32);
            append_num_pad(outb, dd, 2, 32);
            db_append_ch(outb, 32);
            append_num_pad(outb, hh, 2, 48);
            db_append_ch(outb, 58);
            append_num_pad(outb, mi, 2, 48);
            db_append_ch(outb, 58);
            append_num_pad(outb, ss, 2, 48);
            db_append_ch(outb, 32);
            append_num_pad(outb, yy, 4, 48);
        } else if (c == 119) {
            append_num_pad(outb, wday, 1, 48);
        } else if (c == 117) {
            append_num_pad(outb, ((wday + 6) % 7) + 1, 1, 48);
        } else if (c == 85) {
            append_num_pad(outb, (yday - wday + 7) / 7, 2, 48);
        } else if (c == 87) {
            i64 wm = (wday + 6) % 7;
            append_num_pad(outb, (yday - wm + 7) / 7, 2, 48);
        } else if (c == 86 || c == 71 || c == 103) {
            i64 dow_iso = ((wday + 6) % 7) + 1;
            i64 week = (yday - dow_iso + 10) / 7;
            i64 iso_year = yy;
            if (week < 1) {
                iso_year = yy - 1;
                week = (i64)iso_weeks_in_year(iso_year);
            } else if (week > (i64)iso_weeks_in_year(yy)) {
                iso_year = yy + 1;
                week = 1;
            }
            if (c == 86) {
                append_num_pad(outb, week, 2, 48);
            } else if (c == 71) {
                if (iso_year < 0) {
                    db_append_ch(outb, 45);
                    append_num_pad(outb, 0 - iso_year, 4, 48);
                } else {
                    append_num_pad(outb, iso_year, 4, 48);
                }
            } else {
                append_num_pad(outb, ((iso_year % 100) + 100) % 100, 2, 48);
            }
        } else {
            db_append_ch(outb, 37);
            db_append_ch(outb, c);
        }
    }
}

fn format_time2(u8* fmt, u64 flen, i64 secs, u64 envp, u64 outb) {
    if (secs > 4000000000000000 || secs < -4000000000000000) {
        db_clear(outb);
        return;
    }
    strftime2(fmt, flen, secs, envp, outb);
}

fn parse_i64_full(u8* s, u64 len, i64* outv*o) -> u64 {
    u64 i = 0;
    u64 neg = 0;
    i64 v = 0;
    if (len == 0) {
        return(0);
    }
    if (s[i] == 43) {
        i = i + 1;
    } else if (s[i] == 45) {
        neg = 1;
        i = i + 1;
    }
    if (i >= len) {
        return(0);
    }
    while (i < len) {
        if (s[i] < 48 || s[i] > 57) {
            return(0);
        }
        if (v > (9223372036854775807 - (i64)(s[i] - 48)) / 10) {
            return(0);
        }
        v = v * 10 + (i64)(s[i] - 48);
        i = i + 1;
    }
    if (neg == 1) {
        outv = 0 - v;
    } else {
        outv = v;
    }
    return(1);
}

fn parse_mktime2(u8* s, u64 len, u64 envp) -> i64 {
    u64 toks[16];
    u64 ntok = 0;
    u64 i = 0;
    u64 starts[8];
    u64 lens[8];
    i64 v = 0;
    i64 tm_year = 0;
    i64 tm_mon = 0;
    i64 tm_mday = 0;
    i64 tm_hour = 0;
    i64 tm_min = 0;
    i64 tm_sec = 0;
    i64 isdst = -1;
    tz_load2(envp);
    while (i < len && ntok < 8) {
        while (i < len && (s[i] == 32 || s[i] == 9 || s[i] == 10 || s[i] == 11 || s[i] == 12 || s[i] == 13)) {
            i = i + 1;
        }
        if (i >= len) {
            break;
        }
        starts[ntok] = i;
        while (i < len && (s[i] != 32 && s[i] != 9 && s[i] != 10 && s[i] != 11 && s[i] != 12 && s[i] != 13)) {
            i = i + 1;
        }
        lens[ntok] = i - starts[ntok];
        ntok = ntok + 1;
    }
    toks[0] = ntok;
    if (ntok < 6) {
        return(-1);
    }
    if (parse_i64_full(s + starts[0], lens[0], v*adr) == 1) {
        tm_year = v - 1900;
    }
    if (parse_i64_full(s + starts[1], lens[1], v*adr) == 1) {
        tm_mon = v - 1;
    }
    if (parse_i64_full(s + starts[2], lens[2], v*adr) == 1) {
        tm_mday = v;
    }
    if (parse_i64_full(s + starts[3], lens[3], v*adr) == 1) {
        tm_hour = v;
    }
    if (parse_i64_full(s + starts[4], lens[4], v*adr) == 1) {
        tm_min = v;
    }
    if (parse_i64_full(s + starts[5], lens[5], v*adr) == 1) {
        tm_sec = v;
    }
    if (ntok > 6 && parse_i64_full(s + starts[6], lens[6], v*adr) == 1) {
        isdst = v;
    }
    tm_year = (i64)(i32)tm_year;
    tm_mon = (i32)tm_mon;
    tm_mday = (i32)tm_mday;
    tm_hour = (i32)tm_hour;
    tm_min = (i32)tm_min;
    tm_sec = (i32)tm_sec;
    return(mktime2(1900 + tm_year, tm_mon + 1, tm_mday, tm_hour, tm_min, tm_sec, isdst));
}

// ---------- lexer ----------
sect.awklex
    u64 cps = 0;
    u64 len = 0;
    u64 pos = 0;
    u64 expect_regex = 1;
EOS

fn tok_push_str(u64 kind, u8* bytes, u64 blen) {
    u64 idx = awk:tok_len;
    u8* base = (u8*)awk:tok_ptr;
    if (idx >= awk:tok_cap) {
        u64 nb = grow_arr(base, awk:tok_cap, idx + 1, 32);
        awk:tok_ptr = nb;
        awk:tok_cap = awk:tok_cap * 2;
        if (awk:tok_cap < idx + 1) {
            awk:tok_cap = idx + 1;
        }
        base = (u8*)nb;
    }
    store_u64_at(base, idx * 4, kind);
    store_f64_at(base, idx * 4 + 1, 0.0);
    store_u64_at(base, idx * 4 + 2, (u64)str_dup8(bytes, blen));
    store_u64_at(base, idx * 4 + 3, blen);
    awk:tok_len = idx + 1;
}

fn tok_push_num(f64 v) {
    u64 idx = awk:tok_len;
    u8* base = (u8*)awk:tok_ptr;
    if (idx >= awk:tok_cap) {
        u64 nb = grow_arr(base, awk:tok_cap, idx + 1, 32);
        awk:tok_ptr = nb;
        awk:tok_cap = awk:tok_cap * 2;
        if (awk:tok_cap < idx + 1) {
            awk:tok_cap = idx + 1;
        }
        base = (u8*)nb;
    }
    store_u64_at(base, idx * 4, 0);
    store_f64_at(base, idx * 4 + 1, v);
    store_u64_at(base, idx * 4 + 2, 0);
    store_u64_at(base, idx * 4 + 3, 0);
    awk:tok_len = idx + 1;
}

fn tok_kind(u64 idx) -> u64 {
    return(load_u64_at((u8*)awk:tok_ptr, idx * 4));
}

fn tok_num(u64 idx) -> f64 {
    return(load_f64_at((u8*)awk:tok_ptr, idx * 4 + 1));
}

fn tok_ptr(u64 idx) -> u8* {
    return((u8*)load_u64_at((u8*)awk:tok_ptr, idx * 4 + 2));
}

fn tok_len2(u64 idx) -> u64 {
    return(load_u64_at((u8*)awk:tok_ptr, idx * 4 + 3));
}

fn lex_peek() -> u64 {
    if (awklex:pos >= awklex:len) {
        return(18446744073709551615);
    }
    return(load_u64_at((u8*)awklex:cps, awklex:pos));
}

fn lex_peek_at(u64 off) -> u64 {
    if (awklex:pos + off >= awklex:len) {
        return(18446744073709551615);
    }
    return(load_u64_at((u8*)awklex:cps, awklex:pos + off));
}

fn lex_next() -> u64 {
    u64 c = lex_peek();
    if (c != 18446744073709551615) {
        awklex:pos = awklex:pos + 1;
    }
    return(c);
}

fn encode_cp_to(u64 base, u64 cp) {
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

fn lex_is_ws(u64 cp) -> u64 {
    if (cp == 32 || cp == 9 || cp == 10 || cp == 11 || cp == 12 || cp == 13) {
        return(1);
    }
    return(0);
}

fn lex_is_alpha(u64 cp) -> u64 {
    if (cp >= 128) {
        return(1);
    }
    if ((cp >= 65 && cp <= 90) || (cp >= 97 && cp <= 122)) {
        return(1);
    }
    return(0);
}

fn lex_is_alnum(u64 cp) -> u64 {
    if (lex_is_alpha(cp) == 1) {
        return(1);
    }
    if (cp >= 48 && cp <= 57) {
        return(1);
    }
    return(0);
}

fn lex_update_expect(u64 tok_idx) {
    u64 kind = tok_kind(tok_idx);
    u8* s = tok_ptr(tok_idx);
    if (kind == 2) {
        if (strcmp(s, "print") == 0 || strcmp(s, "printf") == 0 || strcmp(s, "return") == 0 || strcmp(s, "if") == 0 || strcmp(s, "else") == 0 || strcmp(s, "while") == 0 || strcmp(s, "for") == 0 || strcmp(s, "do") == 0 || strcmp(s, "in") == 0 || strcmp(s, "next") == 0 || strcmp(s, "nextfile") == 0 || strcmp(s, "exit") == 0 || strcmp(s, "break") == 0 || strcmp(s, "continue") == 0 || strcmp(s, "delete") == 0 || strcmp(s, "function") == 0 || strcmp(s, "func") == 0 || strcmp(s, "BEGIN") == 0 || strcmp(s, "END") == 0) {
            awklex:expect_regex = 1;
        } else {
            awklex:expect_regex = 0;
        }
        return;
    }
    if (kind == 4) {
        if (strcmp(s, ")") == 0 || strcmp(s, "]") == 0 || strcmp(s, "++") == 0 || strcmp(s, "--") == 0 || strcmp(s, "$") == 0) {
            awklex:expect_regex = 0;
        } else {
            awklex:expect_regex = 1;
        }
        return;
    }
    awklex:expect_regex = 0;
}

fn lex_op_match(u8* two) -> u64 {
    u8* ops[19];
    u64 i = 0;
    ops[0] = "**";
    ops[1] = "==";
    ops[2] = "!=";
    ops[3] = "!~";
    ops[4] = "<=";
    ops[5] = ">=";
    ops[6] = "&&";
    ops[7] = "||";
    ops[8] = "++";
    ops[9] = "--";
    ops[10] = "+=";
    ops[11] = "-=";
    ops[12] = "*=";
    ops[13] = "/=";
    ops[14] = "%=";
    ops[15] = "^=";
    ops[16] = "~=";
    ops[17] = ">>";
    ops[18] = "<<";
    while (i < 19) {
        if (strcmp(ops[i], two) == 0) {
            return(1);
        }
        i = i + 1;
    }
    return(0);
}

fn tokenize_prog(u8* prog, u64 plen) {
    u64 n = utf8_decode(prog, plen);
    u64* cps_copy = malloc((n + 1) * 8);
    u64 i = 0;
    u64 c = 0;
    u64 buf = dyn_new();
    u64 sbuf = dyn_new();
    awklex:cps = (u64)cps_copy;
    awklex:len = n;
    awklex:pos = 0;
    awklex:expect_regex = 1;
    awk:tok_len = 0;
    while (i < n) {
        store_u64_at(cps_copy, i, load_u64_at((u8*)regex:dec_cps, i));
        i = i + 1;
    }
    utf8_free();
    while (1) {
        c = lex_peek();
        if (c == 18446744073709551615) {
            break;
        }
        if (lex_is_ws(c) == 1) {
            lex_next();
            continue;
        }
        if (c == 35) {
            while (lex_peek() != 18446744073709551615 && lex_peek() != 10) {
                lex_next();
            }
            continue;
        }
        if (c == 34) {
            lex_next();
            db_clear(sbuf);
            while (1) {
                u64 ch = lex_next();
                if (ch == 18446744073709551615 || ch == 34) {
                    break;
                }
                if (ch == 92) {
                    u64 e = lex_next();
                    if (e == 110) {
                        db_append_ch(sbuf, 10);
                    } else if (e == 116) {
                        db_append_ch(sbuf, 9);
                    } else if (e == 114) {
                        db_append_ch(sbuf, 13);
                    } else if (e == 34) {
                        db_append_ch(sbuf, 34);
                    } else if (e == 92) {
                        db_append_ch(sbuf, 92);
                    } else if (e == 18446744073709551615) {
                        db_append_ch(sbuf, 92);
                    } else {
                        db_append_ch(sbuf, 92);
                        encode_cp_to(sbuf, e);
                    }
                } else {
                    encode_cp_to(sbuf, ch);
                }
            }
            tok_push_str(1, db_ptr(sbuf), db_len(sbuf));
            lex_update_expect(awk:tok_len - 1);
            continue;
        }
        if (c == 47 && awklex:expect_regex == 1 && lex_peek_at(1) != 47 && lex_peek_at(1) != 61) {
            lex_next();
            db_clear(sbuf);
            if (1) {
                u64 in_class = 0;
                u64 done = 0;
                while (done == 0) {
                    u64 ch = lex_next();
                    if (ch == 18446744073709551615) {
                        break;
                    }
                    if (ch == 92) {
                        encode_cp_to(sbuf, ch);
                        u64 nn = lex_next();
                        if (nn != 18446744073709551615) {
                            encode_cp_to(sbuf, nn);
                        }
                        continue;
                    }
                    if (ch == 91) {
                        in_class = 1;
                    } else if (ch == 93) {
                        in_class = 0;
                    } else if (ch == 47 && in_class == 0) {
                        done = 1;
                        break;
                    }
                    encode_cp_to(sbuf, ch);
                }
            }
            tok_push_str(3, db_ptr(sbuf), db_len(sbuf));
            lex_update_expect(awk:tok_len - 1);
            continue;
        }
        if ((c >= 48 && c <= 57) || (c == 46 && lex_peek_at(1) >= 48 && lex_peek_at(1) <= 57)) {
            f64 v = 0.0;
            db_clear(sbuf);
            while (lex_peek() != 18446744073709551615 && ((lex_peek() >= 48 && lex_peek() <= 57) || lex_peek() == 46)) {
                db_append_ch(sbuf, (u8)lex_next());
            }
            if (lex_peek() == 101 || lex_peek() == 69) {
                db_append_ch(sbuf, (u8)lex_next());
                if (lex_peek() == 43 || lex_peek() == 45) {
                    db_append_ch(sbuf, (u8)lex_next());
                }
                while (lex_peek() >= 48 && lex_peek() <= 57) {
                    db_append_ch(sbuf, (u8)lex_next());
                }
            }
            if (parse_f64_full(db_ptr(sbuf), db_len(sbuf), v*adr) == 0) {
                v = 0.0;
            }
            tok_push_num(v);
            lex_update_expect(awk:tok_len - 1);
            continue;
        }
        if (lex_is_alpha(c) == 1 || c == 95) {
            db_clear(sbuf);
            while (lex_peek() != 18446744073709551615 && (lex_is_alnum(lex_peek()) == 1 || lex_peek() == 95)) {
                encode_cp_to(sbuf, lex_next());
            }
            tok_push_str(2, db_ptr(sbuf), db_len(sbuf));
            lex_update_expect(awk:tok_len - 1);
            continue;
        }
        if (1) {
            u8 two[3];
            u64 c2 = lex_peek_at(1);
            two[0] = (u8)c;
            two[1] = (u8)c2;
            two[2] = 0;
            if (c2 != 18446744073709551615 && c < 128 && c2 < 128 && lex_op_match(two*adr) == 1) {
                lex_next();
                lex_next();
                tok_push_str(4, two*adr, 2);
                lex_update_expect(awk:tok_len - 1);
                continue;
            }
        }
        lex_next();
        if (1) {
            u64 one_buf = dyn_new();
            encode_cp_to(one_buf, c);
            tok_push_str(4, db_ptr(one_buf), db_len(one_buf));
        }
        lex_update_expect(awk:tok_len - 1);
    }
    tok_push_str(5, "", 0);
}

// ---------- parser ----------
// Expr pool stride 8. Stmt pool stride 8 (same layout).
fn expr_new(u64 kind, u64 a, u64 b, u64 c, u64 d) -> u64 {
    u64 idx = awk:pool_len;
    u8* base = (u8*)awk:pool_ptr;
    if (idx >= awk:pool_cap) {
        u64 nb = grow_arr(base, awk:pool_cap, idx + 1, 64);
        awk:pool_ptr = nb;
        awk:pool_cap = awk:pool_cap * 2;
        if (awk:pool_cap < idx + 1) {
            awk:pool_cap = idx + 1;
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
    awk:pool_len = idx + 1;
    return(idx);
}

fn expr_field(u64 node, u64 off) -> u64 {
    return(load_u64_at((u8*)awk:pool_ptr, node * 8 + off));
}

fn expr_set_next(u64 node, u64 nxt) {
    store_u64_at((u8*)awk:pool_ptr, node * 8 + 5, nxt);
}

fn stmt_new(u64 kind, u64 a, u64 b, u64 c, u64 d) -> u64 {
    u64 idx = awk:stmt_len;
    u8* base = (u8*)awk:stmt_ptr;
    if (idx >= awk:stmt_cap) {
        u64 nb = grow_arr(base, awk:stmt_cap, idx + 1, 64);
        awk:stmt_ptr = nb;
        awk:stmt_cap = awk:stmt_cap * 2;
        if (awk:stmt_cap < idx + 1) {
            awk:stmt_cap = idx + 1;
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
    awk:stmt_len = idx + 1;
    return(idx);
}

fn stmt_field(u64 node, u64 off) -> u64 {
    return(load_u64_at((u8*)awk:stmt_ptr, node * 8 + off));
}

fn stmt_set_next(u64 node, u64 nxt) {
    store_u64_at((u8*)awk:stmt_ptr, node * 8 + 5, nxt);
}

sect.awkpar
    u64 pos = 0;
    u64 err = 0;
EOS

fn tok_at(u64 idx) -> u8* {
    if (idx >= awk:tok_len) {
        return(null);
    }
    return((u8*)awk:tok_ptr + idx * 32);
}

fn p_peek_kind() -> u64 {
    u64 idx = awkpar:pos;
    if (idx >= awk:tok_len) {
        return(5);
    }
    return(tok_kind(idx));
}

fn p_op(u8* s) -> u64 {
    u64 idx = awkpar:pos;
    if (idx >= awk:tok_len) {
        return(0);
    }
    if (tok_kind(idx) != 4) {
        return(0);
    }
    if (strcmp(tok_ptr(idx), s) == 0) {
        return(1);
    }
    return(0);
}

fn p_eat_op(u8* s) -> u64 {
    if (p_op(s) == 1) {
        awkpar:pos = awkpar:pos + 1;
        return(1);
    }
    return(0);
}

fn p_eat_ident(u8* s) -> u64 {
    u64 idx = awkpar:pos;
    if (idx >= awk:tok_len) {
        return(0);
    }
    if (tok_kind(idx) == 2 && strcmp(tok_ptr(idx), s) == 0) {
        awkpar:pos = awkpar:pos + 1;
        return(1);
    }
    return(0);
}

fn tok_debug(u64 idx, u64 base) {
    u64 kind = 5;
    u8* s = null;
    u64 sl = 0;
    u64 i = 0;
    u64 td = 0;
    u64 tl = 0;
    u64 has_dot = 0;
    u64 j = 0;
    u8 hx[16];
    u8 ch = 0;
    if (idx < awk:tok_len) {
        kind = tok_kind(idx);
        s = tok_ptr(idx);
        sl = tok_len2(idx);
    }
    if (kind == 0) {
        td = dyn_new();
        format_num_fmt2(tok_num(idx), "%g", td);
        tl = db_len(td);
        while (j < tl) {
            if (db_at(td, j) == 46 || db_at(td, j) == 101 || db_at(td, j) == 69) {
                has_dot = 1;
            }
            j = j + 1;
        }
        db_append(base, "Num(", 4);
        db_append(base, db_ptr(td), tl);
        if (has_dot == 0 && tl > 0 && db_at(td, 0) != 110) {
            db_append(base, ".0", 2);
        }
        db_append_ch(base, 41);
        return;
    }
    if (kind == 5) {
        db_append(base, "Eof", 3);
        return;
    }
    if (kind == 1) {
        db_append(base, "Str(", 4);
        db_append_ch(base, 34);
    } else if (kind == 2) {
        db_append(base, "Ident(", 6);
        db_append_ch(base, 34);
    } else if (kind == 3) {
        db_append(base, "Regex(", 6);
        db_append_ch(base, 34);
    } else {
        db_append(base, "Op(", 3);
        db_append_ch(base, 34);
    }
    while (i < sl) {
        ch = s[i];
        if (ch == 34) {
            db_append_ch(base, 92);
            db_append_ch(base, 34);
        } else if (ch == 92) {
            db_append_ch(base, 92);
            db_append_ch(base, 92);
        } else if (ch == 10) {
            db_append_ch(base, 92);
            db_append_ch(base, 110);
        } else if (ch == 13) {
            db_append_ch(base, 92);
            db_append_ch(base, 114);
        } else if (ch == 9) {
            db_append_ch(base, 92);
            db_append_ch(base, 116);
        } else if (ch < 32 || ch == 127) {
            db_append_ch(base, 92);
            db_append_ch(base, 117);
            db_append_ch(base, 123);
            utoa((u64)ch, hx*adr);
            db_append(base, hx*adr, strlen(hx*adr));
            db_append_ch(base, 125);
        } else {
            db_append_ch(base, ch);
        }
        i = i + 1;
    }
    db_append_ch(base, 34);
    db_append_ch(base, 41);
}

fn p_expect_op(u8* s) -> u64 {
    u64 db = dyn_new();
    u64 o = 0;
    u8* pre = "expected '";
    if (p_eat_op(s) == 1) {
        return(1);
    }
    while (pre[o] != 0) {
            db_append_ch(db, pre[o]);
            o = o + 1;
        }
        db_append(db, s, strlen(s));
        db_append(db, "', found ", 9);
        tok_debug(awkpar:pos, db);
        db_append_ch(db, 0);
        set_err(db_ptr(db));
    awkpar:err = 1;
    return(0);
}

fn parse_program2() -> u64 {
    u64 endex = 0;
    u64 rules = malloc(4096 * 40);
    u64 nrules = 0;
    u64 rcap = 4096;
    while (p_peek_kind() != 5) {
        p_eat_op(";");
        if (p_peek_kind() == 5) {
            break;
        }
        if (p_eat_ident("BEGIN")) {
            u64 body = parse_block();
            if (awkpar:err == 1) {
                return(0);
            }
            rules = rule_push(rules, nrules*adr, rcap*adr, 0, 18446744073709551615, body, 0, 0);
            nrules = load_u64_at(nrules*adr, 0);
            rcap = load_u64_at(rcap*adr, 0);
        } else if (p_eat_ident("END")) {
            u64 body = parse_block();
            if (awkpar:err == 1) {
                return(0);
            }
            rules = rule_push(rules, nrules*adr, rcap*adr, 1, 18446744073709551615, body, 0, 0);
            nrules = load_u64_at(nrules*adr, 0);
            rcap = load_u64_at(rcap*adr, 0);
        } else if (p_eat_ident("function") == 1 || p_eat_ident("func") == 1) {
            u64 name = 0;
            u64 params = malloc(8192);
            u64 nparams = 0;
            u64 body = 0;
            if (p_peek_kind() != 2) {
                set_err("expected function name");
                awkpar:err = 1;
                return(0);
            }
            name = (u64)str_dup8(tok_ptr(awkpar:pos), tok_len2(awkpar:pos));
            awkpar:pos = awkpar:pos + 1;
            if (p_expect_op("(") == 0) {
                return(0);
            }
            if (p_op(")") == 0) {
                while (1) {
                    if (p_peek_kind() != 2) {
                        set_err("expected parameter");
                        awkpar:err = 1;
                        return(0);
                    }
                    store_u64_at(params, nparams, (u64)str_dup8(tok_ptr(awkpar:pos), tok_len2(awkpar:pos)));
                    nparams = nparams + 1;
                    awkpar:pos = awkpar:pos + 1;
                    if (p_eat_op(",") == 0) {
                        break;
                    }
                }
            }
            if (p_expect_op(")") == 0) {
                return(0);
            }
            body = parse_block();
            if (awkpar:err == 1) {
                return(0);
            }
            rules = rule_push(rules, nrules*adr, rcap*adr, 4, name, body, params, nparams);
            nrules = load_u64_at(nrules*adr, 0);
            rcap = load_u64_at(rcap*adr, 0);
        } else {
            u64 pattern_none = 0;
            u64 pattern = 18446744073709551615;
            u64 body = 0;
            if (p_op("{") == 1) {
                pattern_none = 1;
            } else {
                pattern = parse_expr(0);
                if (awkpar:err == 1) {
                    return(0);
                }
            }
            if (pattern_none == 0 && p_op(",") == 1) {
                awkpar:pos = awkpar:pos + 1;
                if (1) {
                    endex = parse_expr(0);
                    if (awkpar:err == 1) {
                        return(0);
                    }
                    body = parse_block();
                    if (awkpar:err == 1) {
                        return(0);
                    }
                    rules = rule_push(rules, nrules*adr, rcap*adr, 3, pattern, endex, body, 0);
                    nrules = load_u64_at(nrules*adr, 0);
                    rcap = load_u64_at(rcap*adr, 0);
                }
            } else {
                body = parse_block();
                if (awkpar:err == 1) {
                    return(0);
                }
                rules = rule_push(rules, nrules*adr, rcap*adr, 2, pattern, body, 0, 0);
                nrules = load_u64_at(nrules*adr, 0);
                rcap = load_u64_at(rcap*adr, 0);
            }
        }
        p_eat_op(";");
    }
    awk:rules_ptr = rules;
    awk:rules_len = nrules;
    awk:rules_cap = rcap;
    return(1);
}

fn rule_push(u8* rules, u64* nrules_io, u64* rcap_io, u64 kind, u64 a, u64 b, u64 c, u64 d) -> u8* {
    u64 nrules = load_u64_at(nrules_io, 0);
    u64 rcap = load_u64_at(rcap_io, 0);
    if (nrules >= rcap) {
        u64 nb = grow_arr(rules, rcap, nrules + 1, 40);
        rules = (u8*)nb;
        rcap = rcap * 2;
        store_u64_at(rcap_io, 0, rcap);
    }
    store_u64_at(rules, nrules * 5, kind);
    store_u64_at(rules, nrules * 5 + 1, a);
    store_u64_at(rules, nrules * 5 + 2, b);
    store_u64_at(rules, nrules * 5 + 3, c);
    store_u64_at(rules, nrules * 5 + 4, d);
    store_u64_at(nrules_io, 0, nrules + 1);
    return(rules);
}

fn parse_block() -> u64 {
    u64 head = 18446744073709551615;
    u64 tail = 18446744073709551615;
    u64 st = 0;
    if (p_expect_op("{") == 0) {
        return(18446744073709551615);
    }
    while (p_op("}") == 0 && p_peek_kind() != 5) {
        p_eat_op(";");
        if (p_op("}") == 1) {
            break;
        }
        st = parse_stmt();
        if (awkpar:err == 1) {
            return(18446744073709551615);
        }
        if (head == 18446744073709551615) {
            head = st;
        } else {
            stmt_set_next(tail, st);
        }
        tail = st;
        p_eat_op(";");
    }
    if (p_expect_op("}") == 0) {
        return(18446744073709551615);
    }
    return(head);
}

// ---------- parser: statements ----------
fn parse_print_args() -> u64 {
    u64 head = 18446744073709551615;
    u64 tail = 18446744073709551615;
    u64 e = 0;
    if (p_op(";") == 1 || p_op("}") == 1 || p_peek_kind() == 5) {
        return(head);
    }
    if (p_op(">") == 1 || p_op(">>") == 1 || p_op("|") == 1) {
        return(head);
    }
    e = parse_expr(0);
    if (awkpar:err == 1) {
        return(18446744073709551615);
    }
    head = e;
    tail = e;
    while (p_eat_op(",") == 1) {
        e = parse_expr(0);
        if (awkpar:err == 1) {
            return(18446744073709551615);
        }
        expr_set_next(tail, e);
        tail = e;
    }
    return(head);
}

fn parse_redir_part() -> u64 {
    u64 kind = 0;
    u64 oidx = awkpar:pos;
    u8* os = tok_ptr(oidx);
    u64 target = 0;
    if (strcmp(os, ">>") == 0) {
        kind = 1;
    } else if (strcmp(os, "|") == 0) {
        kind = 2;
    }
    awkpar:pos = awkpar:pos + 1;
    target = parse_expr(0);
    if (awkpar:err == 1) {
        return(18446744073709551615);
    }
    return(stmt_new(21, kind, target, 0, 0));
}

fn parse_stmt() -> u64 {
    u64 st = 0;
    u64 a = 0;
    u64 b = 0;
    u64 c = 0;
    u64 d = 0;
    u64 is_printf = 0;
    u64 args = 0;
    u64 redir = 18446744073709551615;
    u64 cond = 0;
    u64 then_s = 0;
    u64 else_s = 18446744073709551615;
    u64 body = 0;
    u64 init = 18446744073709551615;
    u64 incr = 18446744073709551615;
    u64 cases_head = 18446744073709551615;
    u64 cases_tail = 18446744073709551615;
    u64 case_node = 0;
    u64 e = 0;
    if (p_op("{") == 1) {
        a = parse_block();
        if (awkpar:err == 1) {
            return(18446744073709551615);
        }
        return(stmt_new(0, a, 0, 0, 0));
    }
    if (p_eat_ident("print") == 1 || p_eat_ident("printf") == 1) {
        if (tok_kind(awkpar:pos - 1) == 2 && strcmp(tok_ptr(awkpar:pos - 1), "printf") == 0) {
            is_printf = 1;
        }
        args = parse_print_args();
        if (awkpar:err == 1) {
            return(18446744073709551615);
        }
        if (p_op(">") == 1 || p_op(">>") == 1 || p_op("|") == 1) {
            redir = parse_redir_part();
            if (awkpar:err == 1) {
                return(18446744073709551615);
            }
        }
        if (is_printf == 1) {
            if (args == 18446744073709551615) {
                return(stmt_new(18, 0, 0, 0, 0));
            }
            return(stmt_new(2, args, expr_field(args, 5), redir, 0));
        }
        return(stmt_new(1, args, redir, 0, 0));
    }
    if (p_eat_ident("if") == 1) {
        if (p_expect_op("(") == 0) {
            return(18446744073709551615);
        }
        cond = parse_expr(0);
        if (awkpar:err == 1) {
            return(18446744073709551615);
        }
        if (p_expect_op(")") == 0) {
            return(18446744073709551615);
        }
        then_s = parse_stmt();
        if (awkpar:err == 1) {
            return(18446744073709551615);
        }
        p_eat_op(";");
        if (p_eat_ident("else") == 1) {
            else_s = parse_stmt();
            if (awkpar:err == 1) {
                return(18446744073709551615);
            }
        }
        return(stmt_new(3, cond, then_s, else_s, 0));
    }
    if (p_eat_ident("switch") == 1) {
        if (p_expect_op("(") == 0) {
            return(18446744073709551615);
        }
        cond = parse_expr(0);
        if (awkpar:err == 1) {
            return(18446744073709551615);
        }
        if (p_expect_op(")") == 0) {
            return(18446744073709551615);
        }
        if (p_expect_op("{") == 0) {
            return(18446744073709551615);
        }
        while (p_op("}") == 0 && p_peek_kind() != 5) {
            p_eat_op(";");
            if (p_op("}") == 1) {
                break;
            }
            if (p_eat_ident("case") == 1) {
                u64 ce = parse_expr(0);
                u64 bhead = 18446744073709551615;
                u64 btail = 18446744073709551615;
                if (awkpar:err == 1) {
                    return(18446744073709551615);
                }
                if (p_expect_op(":") == 0) {
                    return(18446744073709551615);
                }
                while (p_op("}") == 0 && p_peek_kind() != 5 && (p_peek_kind() != 2 || (strcmp(tok_ptr(awkpar:pos), "case") != 0 && strcmp(tok_ptr(awkpar:pos), "default") != 0))) {
                    p_eat_op(";");
                    if (p_op("}") == 1 || (p_peek_kind() == 2 && (strcmp(tok_ptr(awkpar:pos), "case") == 0 || strcmp(tok_ptr(awkpar:pos), "default") == 0))) {
                        break;
                    }
                    st = parse_stmt();
                    if (awkpar:err == 1) {
                        return(18446744073709551615);
                    }
                    if (bhead == 18446744073709551615) {
                        bhead = st;
                    } else {
                        stmt_set_next(btail, st);
                    }
                    btail = st;
                    p_eat_op(";");
                }
                case_node = stmt_new(19, ce, bhead, 0, 0);
            } else if (p_eat_ident("default") == 1) {
                u64 bhead = 18446744073709551615;
                u64 btail = 18446744073709551615;
                if (p_expect_op(":") == 0) {
                    return(18446744073709551615);
                }
                while (p_op("}") == 0 && p_peek_kind() != 5 && (p_peek_kind() != 2 || (strcmp(tok_ptr(awkpar:pos), "case") != 0 && strcmp(tok_ptr(awkpar:pos), "default") != 0))) {
                    p_eat_op(";");
                    if (p_op("}") == 1 || (p_peek_kind() == 2 && (strcmp(tok_ptr(awkpar:pos), "case") == 0 || strcmp(tok_ptr(awkpar:pos), "default") == 0))) {
                        break;
                    }
                    st = parse_stmt();
                    if (awkpar:err == 1) {
                        return(18446744073709551615);
                    }
                    if (bhead == 18446744073709551615) {
                        bhead = st;
                    } else {
                        stmt_set_next(btail, st);
                    }
                    btail = st;
                    p_eat_op(";");
                }
                case_node = stmt_new(20, bhead, 0, 0, 0);
            } else {
                set_err("expected case or default in switch");
                awkpar:err = 1;
                return(18446744073709551615);
            }
            if (cases_head == 18446744073709551615) {
                cases_head = case_node;
            } else {
                stmt_set_next(cases_tail, case_node);
            }
            cases_tail = case_node;
        }
        if (p_expect_op("}") == 0) {
            return(18446744073709551615);
        }
        return(stmt_new(17, cond, cases_head, 0, 0));
    }
    if (p_eat_ident("while") == 1) {
        if (p_expect_op("(") == 0) {
            return(18446744073709551615);
        }
        cond = parse_expr(0);
        if (awkpar:err == 1) {
            return(18446744073709551615);
        }
        if (p_expect_op(")") == 0) {
            return(18446744073709551615);
        }
        body = parse_stmt();
        if (awkpar:err == 1) {
            return(18446744073709551615);
        }
        return(stmt_new(4, cond, body, 0, 0));
    }
    if (p_eat_ident("do") == 1) {
        body = parse_stmt();
        if (awkpar:err == 1) {
            return(18446744073709551615);
        }
        if (p_eat_ident("while") == 0) {
            set_err("expected while after do");
            awkpar:err = 1;
            return(18446744073709551615);
        }
        if (p_expect_op("(") == 0) {
            return(18446744073709551615);
        }
        cond = parse_expr(0);
        if (awkpar:err == 1) {
            return(18446744073709551615);
        }
        if (p_expect_op(")") == 0) {
            return(18446744073709551615);
        }
        return(stmt_new(5, body, cond, 0, 0));
    }
    if (p_eat_ident("for") == 1) {
        if (p_expect_op("(") == 0) {
            return(18446744073708551615);
        }
        return(parse_for_rest());
    }
    if (p_eat_ident("break") == 1) {
        return(stmt_new(8, 0, 0, 0, 0));
    }
    if (p_eat_ident("continue") == 1) {
        return(stmt_new(9, 0, 0, 0, 0));
    }
    if (p_eat_ident("nextfile") == 1) {
        return(stmt_new(11, 0, 0, 0, 0));
    }
    if (p_eat_ident("next") == 1) {
        return(stmt_new(10, 0, 0, 0, 0));
    }
    if (p_eat_ident("exit") == 1) {
        if (p_op(";") == 1 || p_op("}") == 1 || p_peek_kind() == 5) {
            return(stmt_new(12, 18446744073709551615, 0, 0, 0));
        }
        e = parse_expr(0);
        if (awkpar:err == 1) {
            return(18446744073709551615);
        }
        return(stmt_new(12, e, 0, 0, 0));
    }
    if (p_eat_ident("return") == 1) {
        if (p_op(";") == 1 || p_op("}") == 1 || p_peek_kind() == 5) {
            return(stmt_new(13, 18446744073709551615, 0, 0, 0));
        }
        e = parse_expr(0);
        if (awkpar:err == 1) {
            return(18446744073709551615);
        }
        return(stmt_new(13, e, 0, 0, 0));
    }
    if (p_eat_ident("getline") == 1) {
        e = parse_getline_expr();
        if (awkpar:err == 1) {
            return(18446744073709551615);
        }
        return(stmt_new(14, e, 0, 0, 0));
    }
    if (p_eat_ident("delete") == 1) {
        if (p_peek_kind() == 2) {
            u8* dname = str_dup8(tok_ptr(awkpar:pos), tok_len2(awkpar:pos));
            awkpar:pos = awkpar:pos + 1;
            if (p_eat_op("[") == 1) {
                u64 key = parse_expr(0);
                if (awkpar:err == 1) {
                    return(18446744073709551615);
                }
                while (p_eat_op(",") == 1) {
                    u64 right = parse_expr(0);
                    if (awkpar:err == 1) {
                        return(18446744073709551615);
                    }
                    key = expr_new(7, 44, key, right, 0);
                }
                if (p_expect_op("]") == 0) {
                    return(18446744073709551615);
                }
                return(stmt_new(15, (u64)dname, key, 0, 0));
            }
            return(stmt_new(16, (u64)dname, 0, 0, 0));
        }
        set_err("expected array name after delete");
        awkpar:err = 1;
        return(18446744073709551615);
    }
    e = parse_expr(0);
    if (awkpar:err == 1) {
        return(18446744073709551615);
    }
    return(stmt_new(14, e, 0, 0, 0));
}

fn parse_for_rest() -> u64 {
    u64 init = 18446744073709551615;
    u64 cond = 18446744073709551615;
    u64 incr = 18446744073709551615;
    u64 body = 0;
    u64 st = 0;
    u8* arrname = null;
    if (p_op(";") == 1) {
        awkpar:pos = awkpar:pos + 1;
        if (p_op(";") == 0) {
            cond = parse_expr(0);
            if (awkpar:err == 1) {
                return(18446744073709551615);
            }
        }
        if (p_expect_op(";") == 0) {
            return(18446744073709551615);
        }
        if (p_op(")") == 0) {
            incr = parse_expr(0);
            if (awkpar:err == 1) {
                return(18446744073709551615);
            }
        }
        if (p_expect_op(")") == 0) {
            return(18446744073709551615);
        }
        body = parse_stmt();
        if (awkpar:err == 1) {
            return(18446744073709551615);
        }
        return(stmt_new(6, init, cond, incr, body));
    }
    if (p_peek_kind() == 2) {
        u64 nxti = awkpar:pos + 1;
        if (nxti < awk:tok_len && tok_kind(nxti) == 2 && strcmp(tok_ptr(nxti), "in") == 0) {
            u8* varname = str_dup8(tok_ptr(awkpar:pos), tok_len2(awkpar:pos));
            awkpar:pos = awkpar:pos + 2;
            if (p_peek_kind() != 2) {
                set_err("expected array name");
                awkpar:err = 1;
                return(18446744073709551615);
            }
            arrname = str_dup8(tok_ptr(awkpar:pos), tok_len2(awkpar:pos));
            awkpar:pos = awkpar:pos + 1;
            if (p_expect_op(")") == 0) {
                return(18446744073709551615);
            }
            body = parse_stmt();
            if (awkpar:err == 1) {
                return(18446744073709551615);
            }
            return(stmt_new(7, (u64)varname, (u64)arrname, body, 0));
        }
    }
    st = parse_stmt();
    if (awkpar:err == 1) {
        return(18446744073709551615);
    }
    init = st;
    if (p_expect_op(";") == 0) {
        return(18446744073709551615);
    }
    if (p_op(";") == 0) {
        cond = parse_expr(0);
        if (awkpar:err == 1) {
            return(18446744073709551615);
        }
    }
    if (p_expect_op(";") == 0) {
        return(18446744073709551615);
    }
    if (p_op(")") == 0) {
        incr = parse_expr(0);
        if (awkpar:err == 1) {
            return(18446744073709551615);
        }
    }
    if (p_expect_op(")") == 0) {
        return(18446744073709551615);
    }
    body = parse_stmt();
    if (awkpar:err == 1) {
        return(18446744073709551615);
    }
    return(stmt_new(6, init, cond, incr, body));
}

fn starts_expr() -> u64 {
    u64 k = p_peek_kind();
    if (k == 0 || k == 1 || k == 2 || k == 3) {
        return(1);
    }
    if (k == 4) {
        u8* o = tok_ptr(awkpar:pos);
        if (strcmp(o, "$") == 0 || strcmp(o, "(") == 0 || strcmp(o, "!") == 0) {
            return(1);
        }
    }
    return(0);
}

fn parse_expr(u64 min_prec) -> u64 {
    u64 left = parse_prefix();
    u64 op_str = 0;
    u64 prec = 0;
    u64 right_assoc = 0;
    u64 is_concat = 0;
    u64 is_in = 0;
    u64 is_pipe = 0;
    u64 right = 0;
    u64 code = 0;
    u64 varnode = 0;
    u64 savepos = 0;
    u64 saveerr = 0;
    u64 next_min = 0;
    u64 tgt = 0;
    if (awkpar:err == 1) {
        return(18446744073709551615);
    }
    while (1) {
        is_concat = 0;
        is_in = 0;
        is_pipe = 0;
        op_str = 0;
        prec = 0;
        right_assoc = 0;
        if (p_peek_kind() == 4) {
            u8* o = tok_ptr(awkpar:pos);
            if (strcmp(o, "?") == 0) {
                op_str = (u64)o;
                prec = 2;
                right_assoc = 1;
            } else if (strcmp(o, "||") == 0) {
                op_str = (u64)o;
                prec = 3;
            } else if (strcmp(o, "&&") == 0) {
                op_str = (u64)o;
                prec = 4;
            } else if (strcmp(o, "==") == 0 || strcmp(o, "!=") == 0) {
                op_str = (u64)o;
                prec = 5;
            } else if (strcmp(o, "<") == 0 || strcmp(o, "<=") == 0 || strcmp(o, ">") == 0 || strcmp(o, ">=") == 0 || strcmp(o, "~") == 0 || strcmp(o, "!~") == 0) {
                op_str = (u64)o;
                prec = 6;
            } else if (strcmp(o, "+") == 0 || strcmp(o, "-") == 0) {
                op_str = (u64)o;
                prec = 7;
            } else if (strcmp(o, "*") == 0 || strcmp(o, "/") == 0 || strcmp(o, "%") == 0) {
                op_str = (u64)o;
                prec = 8;
            } else if (strcmp(o, "^") == 0 || strcmp(o, "**") == 0) {
                op_str = (u64)o;
                prec = 9;
                right_assoc = 1;
            } else if (strcmp(o, "=") == 0 || strcmp(o, "+=") == 0 || strcmp(o, "-=") == 0 || strcmp(o, "*=") == 0 || strcmp(o, "/=") == 0 || strcmp(o, "%=") == 0 || strcmp(o, "^=") == 0) {
                op_str = (u64)o;
                prec = 1;
                right_assoc = 1;
            } else if (strcmp(o, "|") == 0) {
                if (awkpar:pos + 1 < awk:tok_len && tok_kind(awkpar:pos + 1) == 2 && strcmp(tok_ptr(awkpar:pos + 1), "getline") == 0) {
                    op_str = (u64)o;
                    prec = 0;
                    is_pipe = 1;
                } else {
                    break;
                }
            } else {
                if (starts_expr() == 1 && min_prec <= 7) {
                    is_concat = 1;
                    prec = 7;
                } else {
                    break;
                }
            }
        } else if (p_peek_kind() == 2 && strcmp(tok_ptr(awkpar:pos), "in") == 0) {
            op_str = (u64)tok_ptr(awkpar:pos);
            prec = 6;
            is_in = 1;
        } else {
            if (starts_expr() == 1 && min_prec <= 7) {
                is_concat = 1;
                prec = 7;
            } else {
                break;
            }
        }
        if (prec < min_prec) {
            break;
        }
        if (is_concat == 1) {
            right = parse_expr(prec + 1);
            if (awkpar:err == 1) {
                return(18446744073709551615);
            }
            left = expr_new(7, 32, left, right, 0);
            continue;
        }
        if (is_pipe == 1) {
            awkpar:pos = awkpar:pos + 1;
            if (p_eat_ident("getline") == 0) {
                break;
            }
            varnode = 18446744073709551615;
            if (starts_expr() == 1 && p_op(";") == 0 && p_op("}") == 0 && p_op(")") == 0) {
                savepos = awkpar:pos;
                saveerr = awkpar:err;
                tgt = parse_prefix();
                    if (awkpar:err == 0) {
                        if (expr_field(tgt, 0) == 2 || expr_field(tgt, 0) == 4 || expr_field(tgt, 0) == 3) {
                            varnode = tgt;
                        } else {
                            awkpar:pos = savepos;
                        }
                    } else {
                        awkpar:pos = savepos;
                        awkpar:err = saveerr;
                    }
            }
            left = expr_new(13, varnode, left, 1, 0);
            continue;
        }
        awkpar:pos = awkpar:pos + 1;
        if (strcmp((u8*)op_str, "?") == 0) {
            u64 yes = parse_expr(0);
            if (awkpar:err == 1) {
                return(18446744073709551615);
            }
            if (p_expect_op(":") == 0) {
                return(18446744073709551615);
            }
            right = parse_expr(2);
            if (awkpar:err == 1) {
                return(18446744073709551615);
            }
            left = expr_new(9, left, yes, right, 0);
            continue;
        }
        next_min = prec + 1;
        if (right_assoc == 1) {
            next_min = prec;
        }
        right = parse_expr(next_min);
        if (awkpar:err == 1) {
            return(18446744073709551615);
        }
        if (is_in == 1) {
            if (expr_field(right, 0) != 2) {
                set_err("expected array name after 'in'");
                awkpar:err = 1;
                return(18446744073709551615);
            }
            left = expr_new(11, left, expr_field(right, 1), 0, 0);
            continue;
        }
        if (strcmp((u8*)op_str, "=") == 0 || strcmp((u8*)op_str, "+=") == 0 || strcmp((u8*)op_str, "-=") == 0 || strcmp((u8*)op_str, "*=") == 0 || strcmp((u8*)op_str, "/=") == 0 || strcmp((u8*)op_str, "%=") == 0 || strcmp((u8*)op_str, "^=") == 0) {
            left = expr_new(8, (u64)u64_byte(op_str, 0), left, right, 0);
            continue;
        }
        code = (u64)u64_byte(op_str, 0);
        if (strcmp((u8*)op_str, "<=") == 0) {
            code = 108;
        } else if (strcmp((u8*)op_str, ">=") == 0) {
            code = 103;
        } else if (strcmp((u8*)op_str, "!=") == 0) {
            code = 110;
        } else if (strcmp((u8*)op_str, "!~") == 0) {
            code = 78;
        }
        left = expr_new(7, code, left, right, 0);
    }
    return(left);
}


fn lv_target_err(u64 idx) {
    u64 edb = dyn_new();
    db_append(edb, "invalid ++/-- target ", 21);
    tok_debug(idx, edb);
    db_append_ch(edb, 0);
    set_err(db_ptr(edb));
}

fn parse_lvalue(u64 prefix, i64 delta) -> u64 {
    u64 fnode = 0;
    u64 errdb = 0;
    u8* lvname = null;
    u64 idx = awkpar:pos;
    u64 kind = p_peek_kind();
    u64 target = 0;
    u64 key = 0;
    u64 right = 0;
    if (kind == 2) {
        lvname = str_dup8(tok_ptr(idx), tok_len2(idx));
        awkpar:pos = awkpar:pos + 1;
        if (p_op("[") == 1) {
            awkpar:pos = awkpar:pos + 1;
            key = parse_expr(0);
            if (awkpar:err == 1) {
                return(18446744073709551615);
            }
            while (p_eat_op(",") == 1) {
                right = parse_expr(0);
                if (awkpar:err == 1) {
                    return(18446744073709551615);
                }
                key = expr_new(7, 44, key, right, 0);
            }
            if (p_expect_op("]") == 0) {
                return(18446744073709551615);
            }
            target = expr_new(4, (u64)lvname, key, 0, 0);
        } else {
            target = expr_new(2, (u64)lvname, 0, 0, 0);
        }
        return(expr_new(12, target, prefix, (u64)delta, 0));
    }
    if (kind == 4 && strcmp(tok_ptr(idx), "$") == 0) {
        awkpar:pos = awkpar:pos + 1;
        target = parse_prefix();
        if (awkpar:err == 1) {
            return(18446744073709551615);
        }
        fnode = expr_new(3, target, 0, 0, 0);
        return(expr_new(12, fnode, prefix, (u64)delta, 0));
    }
    lv_target_err(idx);
    awkpar:err = 1;
    return(18446744073709551615);
}

fn parse_getline_expr() -> u64 {
    u64 savepos = 0;
    u64 saveerr = 0;
    u64 tgt = 0;
    u64 src = 0;
    if (p_op("<") == 1) {
        awkpar:pos = awkpar:pos + 1;
        src = parse_expr(0);
        if (awkpar:err == 1) {
            return(18446744073709551615);
        }
        return(expr_new(13, 18446744073709551615, src, 0, 0));
    }
    if (starts_expr() == 1 && p_op(";") == 0 && p_op("}") == 0 && p_op(")") == 0 && p_op("|") == 0) {
        savepos = awkpar:pos;
        saveerr = awkpar:err;
        tgt = parse_prefix();
        if (awkpar:err == 0) {
            if (p_op("<") == 1) {
                awkpar:pos = awkpar:pos + 1;
                src = parse_expr(0);
                if (awkpar:err == 1) {
                    return(18446744073709551615);
                }
                return(expr_new(13, tgt, src, 0, 0));
            }
            if (expr_field(tgt, 0) == 2 || expr_field(tgt, 0) == 4 || expr_field(tgt, 0) == 3) {
                return(expr_new(13, tgt, 18446744073709551615, 0, 0));
            }
            awkpar:pos = savepos;
        } else {
            awkpar:pos = savepos;
            awkpar:err = saveerr;
        }
    }
    return(expr_new(13, 18446744073709551615, 18446744073709551615, 0, 0));
}

fn parse_prefix() -> u64 {
    u64 idx = awkpar:pos;
    u64 kind = p_peek_kind();
    u64 e = 0;
    u64 key = 0;
    u64 right = 0;
    u64 head = 18446744073709551615;
    u64 tail = 18446744073709551615;
    u64 arg = 0;
    u8* name = null;
    u64 db = 0;
    if (kind == 0) {
        awkpar:pos = awkpar:pos + 1;
        e = expr_new(0, 0, 0, 0, 0);
        store_f64_at((u8*)awk:pool_ptr, e * 8 + 1, tok_num(idx));
        return(e);
    }
    if (kind == 1) {
        awkpar:pos = awkpar:pos + 1;
        return(expr_new(1, (u64)tok_ptr(idx), tok_len2(idx), 0, 0));
    }
    if (kind == 3) {
        awkpar:pos = awkpar:pos + 1;
        return(expr_new(5, (u64)tok_ptr(idx), tok_len2(idx), 0, 0));
    }
    if (kind == 4 && strcmp(tok_ptr(idx), "$") == 0) {
        awkpar:pos = awkpar:pos + 1;
        e = parse_prefix();
        if (awkpar:err == 1) {
            return(18446744073709551615);
        }
        return(expr_new(3, e, 0, 0, 0));
    }
    if (kind == 4 && strcmp(tok_ptr(idx), "(") == 0) {
        awkpar:pos = awkpar:pos + 1;
        e = parse_expr(0);
        if (awkpar:err == 1) {
            return(18446744073709551615);
        }
        if (p_expect_op(")") == 0) {
            return(18446744073709551615);
        }
        return(e);
    }
    if (kind == 4 && (strcmp(tok_ptr(idx), "-") == 0 || strcmp(tok_ptr(idx), "!") == 0 || strcmp(tok_ptr(idx), "+") == 0)) {
        u8 opc = ptr_byte(tok_ptr(idx), 0);
        awkpar:pos = awkpar:pos + 1;
        e = parse_expr(9);
        if (awkpar:err == 1) {
            return(18446744073709551615);
        }
        return(expr_new(6, (u64)opc, e, 0, 0));
    }
    if (kind == 4 && (strcmp(tok_ptr(idx), "++") == 0 || strcmp(tok_ptr(idx), "--") == 0)) {
        i64 delta = 1;
        if (strcmp(tok_ptr(idx), "--") == 0) {
            delta = -1;
        }
        awkpar:pos = awkpar:pos + 1;
        return(parse_lvalue(1, delta));
    }
    if (kind == 5) {
        set_err("unexpected end of program");
        awkpar:err = 1;
        return(18446744073709551615);
    }
    if (kind == 2) {
        name = str_dup8(tok_ptr(idx), tok_len2(idx));
        awkpar:pos = awkpar:pos + 1;
        if (strcmp(name, "getline") == 0) {
            return(parse_getline_expr());
        }
        if (p_op("(") == 1) {
            awkpar:pos = awkpar:pos + 1;
            if (p_op(")") == 0) {
                while (1) {
                    arg = parse_expr(0);
                    if (awkpar:err == 1) {
                        return(18446744073709551615);
                    }
                    if (head == 18446744073709551615) {
                        head = arg;
                    } else {
                        expr_set_next(tail, arg);
                    }
                    tail = arg;
                    if (p_eat_op(",") == 0) {
                        break;
                    }
                }
            }
            if (p_expect_op(")") == 0) {
                return(18446744073709551615);
            }
            return(expr_new(10, (u64)name, head, 0, 0));
        }
        if (p_op("[") == 1) {
            awkpar:pos = awkpar:pos + 1;
            key = parse_expr(0);
            if (awkpar:err == 1) {
                return(18446744073709551615);
            }
            while (p_eat_op(",") == 1) {
                right = parse_expr(0);
                if (awkpar:err == 1) {
                    return(18446744073709551615);
                }
                key = expr_new(7, 44, key, right, 0);
            }
            if (p_expect_op("]") == 0) {
                return(18446744073709551615);
            }
            e = expr_new(4, (u64)name, key, 0, 0);
            if (p_op("++") == 1 || p_op("--") == 1) {
                i64 delta2 = 1;
                if (p_eat_op("++") == 0) {
                    awkpar:pos = awkpar:pos + 1;
                    delta2 = -1;
                }
                e = expr_new(12, e, 1, (u64)delta2, 0);
            }
            return(e);
        }
        e = expr_new(2, (u64)name, 0, 0, 0);
        if (p_op("++") == 1 || p_op("--") == 1) {
            i64 delta2 = 1;
            if (p_eat_op("++") == 0) {
                awkpar:pos = awkpar:pos + 1;
                delta2 = -1;
            }
            e = expr_new(12, e, 0, delta2, 0);
        }
        return(e);
    }
    db = dyn_new();
    db_append(db, "unexpected token ", 17);
        tok_debug(idx, db);
        db_append_ch(db, 0);
        set_err(db_ptr(db));
    awkpar:err = 1;
    return(18446744073709551615);
}

// ---------- values ----------
// Val block stride 5: [kind(0 num,1 str), numf64, str_ptr, str_len, str_cap]
sect.awkval
    u64 vpool = 0;
    u64 scratch_dyn[512];
EOS

fn vblock(u64 idx) -> u8* {
    return((u8*)awkval:vpool + idx * 40);
}

fn v_kind(u8* b) -> u64 {
    return(load_u64_at(b, 0));
}

fn v_numf(u8* b) -> f64 {
    return(load_f64_at(b, 1));
}

fn v_set_num(u8* b, f64 x) {
    store_u64_at(b, 0, 0);
    store_f64_at(b, 1, x);
}

fn v_set_str(u8* b, u8* data, u64 len) {
    u64 cap = load_u64_at(b, 4);
    u8* p = (u8*)load_u64_at(b, 2);
    store_u64_at(b, 0, 1);
    if (len + 1 > cap) {
        u8* nb = malloc(len + 64);
        if (nb != null) {
            if (p != null) {
                mfree(p);
            }
            p = nb;
            cap = len + 64;
        }
    }
    if (p != null) {
        memcpy(p, data, len);
        p[len] = 0;
    }
    store_u64_at(b, 2, (u64)p);
    store_u64_at(b, 3, len);
    store_u64_at(b, 4, cap);
}

fn v_copy(u8* dst, u8* src) {
    if (load_u64_at(src, 0) == 0) {
        v_set_num(dst, load_f64_at(src, 1));
        return;
    }
    v_set_str(dst, (u8*)load_u64_at(src, 2), load_u64_at(src, 3));
}

fn scratch_dyn(u64 idx) -> u64 {
    u64 v = awkval:scratch_dyn[idx];
    if (v == 0) {
        v = dyn_new();
        awkval:scratch_dyn[idx] = v;
    }
    return(v);
}

fn v_text_of(u8* b, u64 out) {
    if (load_u64_at(b, 0) == 1) {
        db_append(out, (u8*)load_u64_at(b, 2), load_u64_at(b, 3));
        return;
    }
    format_num_fmt2(load_f64_at(b, 1), "%.6g", out);
}

fn cell_find(u8* name) -> u64 {
    u64 i = 0;
    while (i < awk:vars_len) {
        if (strcmp((u8*)load_u64_at((u8*)awk:vars_ptr, i * 8), name) == 0) {
            return(i);
        }
        i = i + 1;
    }
    return(18446744073709551615);
}

fn cell_new(u8* name) -> u64 {
    u64 idx = awk:vars_len;
    u8* base = (u8*)awk:vars_ptr;
    if (idx >= awk:vars_cap) {
        u64 nb = grow_arr(base, awk:vars_cap, idx + 1, 64);
        awk:vars_ptr = nb;
        awk:vars_cap = awk:vars_cap * 2;
        if (awk:vars_cap < idx + 1) {
            awk:vars_cap = idx + 1;
        }
        base = (u8*)nb;
    }
    store_u64_at(base, idx * 8, (u64)name);
    store_u64_at(base, idx * 8 + 1, 0);
    store_u64_at(base, idx * 8 + 2, 1);
    store_f64_at(base, idx * 8 + 3, 0.0);
    store_u64_at(base, idx * 8 + 4, 0);
    store_u64_at(base, idx * 8 + 5, 0);
    store_u64_at(base, idx * 8 + 6, 0);
    store_u64_at(base, idx * 8 + 7, 0);
    awk:vars_len = idx + 1;
    return(idx);
}

fn vars_init() {
    awk:vars_ptr = (u64)malloc(8192);
    awk:vars_cap = 128;
    awk:vars_len = 0;
}

fn cell_get_val(u8* name, u8* dst) {
    u64 idx = cell_find(name);
    if (idx == 18446744073709551615) {
        v_set_str(dst, "", 0);
        return;
    }
    if (load_u64_at((u8*)awk:vars_ptr, idx * 8 + 1) == 1) {
        v_set_num(dst, 0.0);
        return;
    }
    if (load_u64_at((u8*)awk:vars_ptr, idx * 8 + 2) == 0) {
        v_set_num(dst, load_f64_at((u8*)awk:vars_ptr, idx * 8 + 3));
        return;
    }
    v_set_str(dst, (u8*)load_u64_at((u8*)awk:vars_ptr, idx * 8 + 4), load_u64_at((u8*)awk:vars_ptr, idx * 8 + 5));
}

fn sync_nf2() {
    u64 tb = vblock(250);
    u64 nf = 0;
    cell_get_val("NF", tb);
    if (load_u64_at(tb, 0) == 0) {
        nf = (u64)sat_i64(load_f64_at(tb, 1));
        if (load_f64_at(tb, 1) < 0.0) {
            nf = 0;
        }
    } else {
        nf = (u64)sat_i64(parse_num2((u8*)load_u64_at(tb, 2), load_u64_at(tb, 3)));
    }
    while (awk:fields_len <= nf + 1) {
        fields_push_str("", 0);
    }
    awk:fields_len = nf + 1;
    awk:field0_dirty = 1;
}

fn set_cell_direct(u8* name, u8* src) {
    u64 idx = cell_find(name);
    u8* base = null;
    if (idx == 18446744073709551615) {
        idx = cell_new(str_dup8(name, strlen(name)));
    }
    base = (u8*)awk:vars_ptr;
    store_u64_at(base, idx * 8 + 1, 0);
    if (load_u64_at(src, 0) == 0) {
        store_u64_at(base, idx * 8 + 2, 0);
        store_f64_at(base, idx * 8 + 3, load_f64_at(src, 1));
        store_u64_at(base, idx * 8 + 4, 0);
        store_u64_at(base, idx * 8 + 5, 0);
        return;
    }
    store_u64_at(base, idx * 8 + 2, 1);
    store_u64_at(base, idx * 8 + 4, (u64)str_dup8((u8*)load_u64_at(src, 2), load_u64_at(src, 3)));
    store_u64_at(base, idx * 8 + 5, load_u64_at(src, 3));
}

fn set_cell(u8* name, u8* src) {
    set_cell_direct(name, src);
    if (strcmp(name, "NF") == 0) {
        sync_nf2();
    }
    if (strcmp(name, "OFS") == 0) {
        awk:field0_dirty = 1;
    }
}

fn var_text(u8* name, u64 out_dyn) {
    u64 tb = vblock(251);
    cell_get_val(name, tb);
    v_text_of(tb, out_dyn);
}

fn convfmt_str(u64 out_dyn) {
    u64 tb = vblock(252);
    cell_get_val("CONVFMT", tb);
    if (load_u64_at(tb, 0) == 1) {
        db_append(out_dyn, (u8*)load_u64_at(tb, 2), load_u64_at(tb, 3));
        return;
    }
    format_num_fmt2(load_f64_at(tb, 1), "%.6g", out_dyn);
}

fn val_to_str(u8* b, u64 out_dyn) {
    if (load_u64_at(b, 0) == 1) {
        db_append(out_dyn, (u8*)load_u64_at(b, 2), load_u64_at(b, 3));
        return;
    }
    if (1) {
        u64 cf = scratch_dyn(500);
        db_clear(cf);
        convfmt_str(cf);
        db_append_ch(cf, 0);
        format_num_fmt2(load_f64_at(b, 1), db_ptr(cf), out_dyn);
    }
}

fn v_num_of(u8* b) -> f64 {
    if (load_u64_at(b, 0) == 0) {
        return(load_f64_at(b, 1));
    }
    return(parse_num2((u8*)load_u64_at(b, 2), load_u64_at(b, 3)));
}

fn v_truthy(u8* b) -> u64 {
    if (load_u64_at(b, 0) == 0) {
        if (load_f64_at(b, 1) != 0.0) {
            return(1);
        }
        return(0);
    }
    if (load_u64_at(b, 3) > 0) {
        return(1);
    }
    return(0);
}

fn is_numstr_bytes(u8* s, u64 len) -> u64 {
    u64 a = 0;
    u64 bb = len;
    f64 v = 0.0;
    while (a < bb && (s[a] == 32 || s[a] == 9 || s[a] == 10 || s[a] == 13 || s[a] == 11 || s[a] == 12)) {
        a = a + 1;
    }
    while (bb > a && (s[bb - 1] == 32 || s[bb - 1] == 9 || s[bb - 1] == 10 || s[bb - 1] == 13 || s[bb - 1] == 11 || s[bb - 1] == 12)) {
        bb = bb - 1;
    }
    if (a >= bb) {
        return(0);
    }
    if (parse_f64_full(s + a, bb - a, v*adr) == 0) {
        return(0);
    }
    return(1);
}

fn cmp_ord(u8* a, u8* b) -> i64 {
    u64 ka = load_u64_at(a, 0);
    u64 kb = load_u64_at(b, 0);
    if (ka == 0 && kb == 0) {
        f64 x = load_f64_at(a, 1);
        f64 y = load_f64_at(b, 1);
        if (x < y) {
            return(-1);
        }
        if (x > y) {
            return(1);
        }
        return(0);
    }
    if (ka == 1 && kb == 1) {
        u64 la = load_u64_at(a, 3);
        u64 lb = load_u64_at(b, 3);
        u64 m = la;
        u64 i = 0;
        if (lb < m) {
            m = lb;
        }
        while (i < m) {
            u8 ca = ptr_byte((u8*)load_u64_at(a, 2), i);
            u8 cb = ptr_byte((u8*)load_u64_at(b, 2), i);
            if (ca != cb) {
                if (ca < cb) {
                    return(-1);
                }
                return(1);
            }
            i = i + 1;
        }
        if (la < lb) {
            return(-1);
        }
        if (la > lb) {
            return(1);
        }
        return(0);
    }
    if (1) {
        u64 anum = 0;
        u64 bnum = 0;
        if (ka == 0 || is_numstr_bytes((u8*)load_u64_at(a, 2), load_u64_at(a, 3)) == 1) {
            anum = 1;
        }
        if (kb == 0 || is_numstr_bytes((u8*)load_u64_at(b, 2), load_u64_at(b, 3)) == 1) {
            bnum = 1;
        }
        if (anum == 1 && bnum == 1) {
            f64 x = v_num_of(a);
            f64 y = v_num_of(b);
            if (x < y) {
                return(-1);
            }
            if (x > y) {
                return(1);
            }
            return(0);
        }
        if (1) {
            u64 da = scratch_dyn(501);
            u64 db2 = scratch_dyn(502);
            db_clear(da);
            db_clear(db2);
            val_to_str(a, da);
            val_to_str(b, db2);
            if (1) {
                u64 la = db_len(da);
                u64 lb = db_len(db2);
                u64 m = la;
                u64 i = 0;
                if (lb < m) {
                    m = lb;
                }
                while (i < m) {
                    u8 ca = db_at(da, i);
                    u8 cb = db_at(db2, i);
                    if (ca != cb) {
                        if (ca < cb) {
                            return(-1);
                        }
                        return(1);
                    }
                    i = i + 1;
                }
                if (la < lb) {
                    return(-1);
                }
                if (la > lb) {
                    return(1);
                }
                return(0);
            }
        }
    }
}

fn cmp_eq2(u8* a, u8* b) -> u64 {
    u64 ka = load_u64_at(a, 0);
    u64 kb = load_u64_at(b, 0);
    if (ka == 0 && kb == 0) {
        f64 d = load_f64_at(a, 1) - load_f64_at(b, 1);
        if (d < 0.0) {
            d = 0.0 - d;
        }
        if (d < 0.0000000000000002220446049250313) {
            return(1);
        }
        return(0);
    }
    if (ka == 1 && kb == 1) {
        if (load_u64_at(a, 3) == load_u64_at(b, 3) && memcmp((u8*)load_u64_at(a, 2), (u8*)load_u64_at(b, 2), load_u64_at(a, 3)) == 0) {
            return(1);
        }
        return(0);
    }
    return(cmp_eq_mixed(a, b));
}

fn cmp_eq_mixed(u8* a, u8* b) -> u64 {
    u64 ka = load_u64_at(a, 0);
    u64 kb = load_u64_at(b, 0);
    u64 anum = 0;
    u64 bnum = 0;
    if (ka == 0 || is_numstr_bytes((u8*)load_u64_at(a, 2), load_u64_at(a, 3)) == 1) {
        anum = 1;
    }
    if (kb == 0 || is_numstr_bytes((u8*)load_u64_at(b, 2), load_u64_at(b, 3)) == 1) {
        bnum = 1;
    }
    if (anum == 1 && bnum == 1) {
        f64 d = v_num_of(a) - v_num_of(b);
        if (d < 0.0) {
            d = 0.0 - d;
        }
        if (d < 0.0000000000000002220446049250313) {
            return(1);
        }
        return(0);
    }
    return(cmp_ord(a, b) == 0);
}

// ---------- fields ----------
fn fields_push_str(u8* s, u64 len) {
    u64 idx = awk:fields_len;
    if (idx >= awk:fields_cap) {
        u64 nb = grow_arr((u8*)awk:fields_ptr, awk:fields_cap, idx + 1, 16);
        awk:fields_ptr = nb;
        awk:fields_cap = awk:fields_cap * 2;
        if (awk:fields_cap < idx + 1) {
            awk:fields_cap = idx + 1;
        }
    }
    store_u64_at((u8*)awk:fields_ptr, idx * 2, (u64)str_dup8(s, len));
    store_u64_at((u8*)awk:fields_ptr, idx * 2 + 1, len);
    awk:fields_len = idx + 1;
}

fn rebuild_field0() {
    u64 tb = vblock(253);
    u64 nf = 0;
    u64 ofs_dyn = dyn_new();
    u64 joined = dyn_new();
    u64 i = 0;
    u64 lim = 0;
    cell_get_val("NF", tb);
    if (load_u64_at(tb, 0) == 0) {
        if (load_f64_at(tb, 1) < 0.0) {
            nf = 0;
        } else {
            nf = (u64)sat_i64(load_f64_at(tb, 1));
        }
    } else {
        nf = (u64)sat_i64(parse_num2((u8*)load_u64_at(tb, 2), load_u64_at(tb, 3)));
    }
    if (awk:fields_len <= nf) {
        while (awk:fields_len < nf + 1) {
            fields_push_str("", 0);
        }
    }
    var_text("OFS", ofs_dyn);
    lim = awk:fields_len - 1;
    if (nf < lim) {
        lim = nf;
    }
    i = 1;
    while (i <= lim) {
        if (i > 1) {
            db_append(joined, db_ptr(ofs_dyn), db_len(ofs_dyn));
        }
        db_append(joined, (u8*)load_u64_at((u8*)awk:fields_ptr, i * 2), load_u64_at((u8*)awk:fields_ptr, i * 2 + 1));
        i = i + 1;
    }
    if (awk:fields_len == 0) {
        fields_push_str(db_ptr(joined), db_len(joined));
    } else {
        store_u64_at((u8*)awk:fields_ptr, 0, (u64)str_dup8(db_ptr(joined), db_len(joined)));
        store_u64_at((u8*)awk:fields_ptr, 1, db_len(joined));
    }
    awk:field0_dirty = 0;
}

fn field_get(u64 idx, u8* dst) {
    if (idx == 0 && awk:field0_dirty == 1) {
        rebuild_field0();
    }
    if (idx == 0) {
        if (awk:fields_len > 0) {
            v_set_str(dst, (u8*)load_u64_at((u8*)awk:fields_ptr, 0), load_u64_at((u8*)awk:fields_ptr, 1));
        } else {
            v_set_str(dst, "", 0);
        }
        return;
    }
    if (idx < awk:fields_len) {
        v_set_str(dst, (u8*)load_u64_at((u8*)awk:fields_ptr, idx * 2), load_u64_at((u8*)awk:fields_ptr, idx * 2 + 1));
        return;
    }
    v_set_str(dst, "", 0);
}

fn set_record2(u8* line, u64 len) {
    u64 fpat_dyn = dyn_new();
    u64 fw_dyn = dyn_new();
    u64 parts_ptr = 0;
    u64 nparts = 0;
    var_text("FPAT", fpat_dyn);
    var_text("FIELDWIDTHS", fw_dyn);
    if (db_len(fpat_dyn) > 0) {
        parts_ptr = split_fpat2(line, len, db_ptr(fpat_dyn), db_len(fpat_dyn));
        nparts = load_u64_at(parts_ptr, 0);
        parts_ptr = parts_ptr + 8;
    } else if (db_len(fw_dyn) > 0) {
        parts_ptr = split_fieldwidths2(line, len, db_ptr(fw_dyn), db_len(fw_dyn));
        nparts = load_u64_at(parts_ptr, 0);
        parts_ptr = parts_ptr + 8;
    } else {
        u64 fs_dyn = dyn_new();
        var_text("FS", fs_dyn);
        parts_ptr = split_text2(line, len, db_ptr(fs_dyn), db_len(fs_dyn));
        nparts = load_u64_at(parts_ptr, 0);
        parts_ptr = parts_ptr + 8;
    }
    awk:fields_len = 0;
    fields_push_str(line, len);
    if (1) {
        u64 i = 0;
        while (i < nparts) {
            u8* pp = (u8*)load_u64_at((u8*)parts_ptr, i * 2);
            u64 pl = load_u64_at((u8*)parts_ptr, i * 2 + 1);
            fields_push_str(pp, pl);
            i = i + 1;
        }
    }
    if (1) {
        u64 tb = vblock(254);
        v_set_num(tb, (f64)(awk:fields_len - 1));
        set_cell_direct("NF", tb);
    }
    awk:field0_dirty = 0;
}

fn set_field_bytes(u64 idx, u8* s, u64 len) {
    u64 tb = vblock(255);
    if (idx == 0) {
        set_record2(s, len);
        return;
    }
    while (awk:fields_len <= idx) {
        fields_push_str("", 0);
    }
    store_u64_at((u8*)awk:fields_ptr, idx * 2, (u64)str_dup8(s, len));
    store_u64_at((u8*)awk:fields_ptr, idx * 2 + 1, len);
    v_set_num(tb, (f64)(awk:fields_len - 1));
    set_cell_direct("NF", tb);
    awk:field0_dirty = 1;
}

fn split_fieldwidths2(u8* s, u64 len, u8* spec, u64 speclen) -> u64 {
    u64 n = utf8_decode(s, len);
    u8* cps = (u8*)regex:dec_cps;
    u64 out = malloc(8192);
    u64 nout = 0;
    u64 idx = 0;
    u64 i = 0;
    u64 pos = 0;
    store_u64_at(out, 0, 0);
    while (i < speclen) {
        u64 w = 0;
        u64 any = 0;
        u64 end = 0;
        u64 k = 0;
        u64 cp = 0;
        while (i < speclen && (spec[i] == 32 || spec[i] == 9 || spec[i] == 10 || spec[i] == 13)) {
            i = i + 1;
        }
        if (i >= speclen) {
            break;
        }
        while (i < speclen && spec[i] >= 48 && spec[i] <= 57) {
            w = w * 10 + (u64)(spec[i] - 48);
            any = 1;
            i = i + 1;
        }
        while (i < speclen && (spec[i] != 32 && spec[i] != 9 && spec[i] != 10 && spec[i] != 13)) {
            i = i + 1;
        }
        if (any == 0) {
            continue;
        }
        if (idx >= n) {
            break;
        }
        end = idx + w;
        if (end > n) {
            end = n;
        }
        if (1) {
            u64 bstart = 0;
            u64 bend = 0;
            k = idx;
            while (k < n) {
                if (k == idx) {
                    bstart = load_u64_at((u8*)regex:dec_pos, k);
                }
                k = k + 1;
            }
            if (end >= n) {
                bend = len;
            } else {
                bend = load_u64_at((u8*)regex:dec_pos, end);
            }
            store_u64_at(out, 1 + nout * 2, (u64)(s + bstart));
            store_u64_at(out, 1 + nout * 2 + 1, bend - bstart);
            nout = nout + 1;
            cp = cp;
        }
        idx = end;
        pos = pos;
    }
    utf8_free();
    store_u64_at(out, 0, nout);
    return((u64)out);
}

fn split_fpat2(u8* s, u64 len, u8* pat, u64 plen) -> u64 {
    u8 errb[256];
    u64 out = malloc(65536);
    u64 nout = 0;
    u64 h = re_new(pat, plen, 1, errb*adr, 256);
    u64 from = 0;
    u8* capsb = malloc(4096);
    store_u64_at(out, 0, 0);
    if (h == 0) {
        return((u64)out);
    }
    while (from <= len) {
        u64 a = 0;
        u64 b = 0;
        u64 cl = 0;
        if (re_find_at(h, s, len, from, capsb) == 0) {
            break;
        }
        a = load_u64_at(capsb, 0);
        b = load_u64_at(capsb, 1);
        if (a == 18446744073709551615) {
            break;
        }
        if (b <= a) {
            if (from < len) {
                cl = utf8_charlen_at(s, from, len);
                from = from + cl;
            } else {
                break;
            }
            continue;
        }
        store_u64_at(out, 1 + nout * 2, (u64)(s + a));
        store_u64_at(out, 1 + nout * 2 + 1, b - a);
        nout = nout + 1;
        from = b;
    }
    store_u64_at(out, 0, nout);
    return((u64)out);
}

fn split_text2(u8* s, u64 len, u8* sep, u64 slen) -> u64 {
    u64 out = malloc(1048576);
    u64 nout = 0;
    store_u64_at(out, 0, 0);
    if (slen == 1 && sep[0] == 32) {
        u64 i = 0;
        while (i < len) {
            u64 start = 0;
            while (i < len && (s[i] == 32 || s[i] == 9 || s[i] == 10 || s[i] == 11 || s[i] == 12 || s[i] == 13)) {
                i = i + 1;
            }
            if (i >= len) {
                break;
            }
            start = i;
            while (i < len && (s[i] != 32 && s[i] != 9 && s[i] != 10 && s[i] != 11 && s[i] != 12 && s[i] != 13)) {
                i = i + 1;
            }
            store_u64_at(out, 1 + nout * 2, (u64)(s + start));
            store_u64_at(out, 1 + nout * 2 + 1, i - start);
            nout = nout + 1;
        }
        store_u64_at(out, 0, nout);
        return((u64)out);
    }
    if (slen == 1) {
        u64 start = 0;
        u64 i = 0;
        while (i < len) {
            if (s[i] == sep[0]) {
                store_u64_at(out, 1 + nout * 2, (u64)(s + start));
                store_u64_at(out, 1 + nout * 2 + 1, i - start);
                nout = nout + 1;
                start = i + 1;
            }
            i = i + 1;
        }
        store_u64_at(out, 1 + nout * 2, (u64)(s + start));
        store_u64_at(out, 1 + nout * 2 + 1, len - start);
        nout = nout + 1;
        store_u64_at(out, 0, nout);
        return((u64)out);
    }
    if (slen == 0) {
        u64 n = utf8_decode(s, len);
        u64 i = 0;
        while (i < n) {
            u64 bs = load_u64_at((u8*)regex:dec_pos, i);
            u64 be = load_u64_at((u8*)regex:dec_pos, i + 1);
            store_u64_at(out, 1 + nout * 2, (u64)(s + bs));
            store_u64_at(out, 1 + nout * 2 + 1, be - bs);
            nout = nout + 1;
            i = i + 1;
        }
        utf8_free();
        store_u64_at(out, 0, nout);
        return((u64)out);
    }
    if (1) {
        u8 errb[256];
        u64 h = re_new(sep, slen, 1, errb*adr, 256);
        u64 from = 0;
        u8* capsb = malloc(4096);
        if (h == 0) {
            store_u64_at(out, 1, (u64)s);
            store_u64_at(out, 2, len);
            store_u64_at(out, 0, 1);
            return((u64)out);
        }
        while (from <= len) {
            u64 a = 0;
            u64 b = 0;
            if (re_find_at(h, s, len, from, capsb) == 0) {
                break;
            }
            a = load_u64_at(capsb, 0);
            b = load_u64_at(capsb, 1);
            if (a == 18446744073709551615) {
                break;
            }
            if (b > a) {
                store_u64_at(out, 1 + nout * 2, (u64)(s + from));
                store_u64_at(out, 1 + nout * 2 + 1, a - from);
                nout = nout + 1;
                from = b;
            } else {
                u64 cl = 0;
                store_u64_at(out, 1 + nout * 2, (u64)(s + from));
                store_u64_at(out, 1 + nout * 2 + 1, a - from);
                nout = nout + 1;
                if (from < len) {
                    cl = utf8_charlen_at(s, from, len);
                    store_u64_at(out, (nout - 1) * 2 + 2, load_u64_at(out, (nout - 1) * 2 + 2) + cl);
                    from = from + cl;
                } else {
                    break;
                }
            }
        }
        store_u64_at(out, 1 + nout * 2, (u64)(s + from));
        store_u64_at(out, 1 + nout * 2 + 1, len - from);
        nout = nout + 1;
        store_u64_at(out, 0, nout);
        return((u64)out);
    }
}

fn utf8_charlen_at(u8* s, u64 pos, u64 len) -> u64 {
    u64 c = 0;
    if (pos >= len) {
        return(0);
    }
    c = (u64)s[pos];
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

fn is_cont_b2(u8 c) -> u64 {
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
            if (i + 1 >= len || is_cont_b2(s[i + 1]) == 0) {
                return(0);
            }
            i = i + 2;
        } else if (c == 224) {
            if (i + 2 >= len) {
                return(0);
            }
            c2 = s[i + 1];
            if (c2 < 160 || c2 > 191 || is_cont_b2(s[i + 2]) == 0) {
                return(0);
            }
            i = i + 3;
        } else if ((c >= 225 && c <= 236) || c == 238 || c == 239) {
            if (i + 2 >= len || is_cont_b2(s[i + 1]) == 0 || is_cont_b2(s[i + 2]) == 0) {
                return(0);
            }
            i = i + 3;
        } else if (c == 237) {
            if (i + 2 >= len) {
                return(0);
            }
            c2 = s[i + 1];
            if (c2 < 128 || c2 > 159 || is_cont_b2(s[i + 2]) == 0) {
                return(0);
            }
            i = i + 3;
        } else if (c == 240) {
            if (i + 3 >= len) {
                return(0);
            }
            c2 = s[i + 1];
            if (c2 < 144 || c2 > 191 || is_cont_b2(s[i + 2]) == 0 || is_cont_b2(s[i + 3]) == 0) {
                return(0);
            }
            i = i + 4;
        } else if (c >= 241 && c <= 243) {
            if (i + 3 >= len || is_cont_b2(s[i + 1]) == 0 || is_cont_b2(s[i + 2]) == 0 || is_cont_b2(s[i + 3]) == 0) {
                return(0);
            }
            i = i + 4;
        } else if (c == 244) {
            if (i + 3 >= len) {
                return(0);
            }
            c2 = s[i + 1];
            if (c2 < 128 || c2 > 143 || is_cont_b2(s[i + 2]) == 0 || is_cont_b2(s[i + 3]) == 0) {
                return(0);
            }
            i = i + 4;
        } else {
            return(0);
        }
    }
    return(1);
}


// ---------- arrays ----------
fn arr_find_entry(u64 cell_idx, u8* key, u64 klen) -> u64 {
    u8* arr = (u8*)load_u64_at((u8*)awk:vars_ptr, cell_idx * 8 + 6);
    u64 n = load_u64_at((u8*)awk:vars_ptr, cell_idx * 8 + 7);
    u64 i = 0;
    while (i < n) {
        u64 ek = load_u64_at(arr, i * 6);
        u64 ekl = load_u64_at(arr, i * 6 + 1);
        if (ekl == klen && memcmp((u8*)ek, key, klen) == 0) {
            return(i);
        }
        i = i + 1;
    }
    return(18446744073709551615);
}

fn arr_set_entry(u64 cell_idx, u8* key, u64 klen, u8* src) {
    u64 nb = 0;
    u8* arr = (u8*)load_u64_at((u8*)awk:vars_ptr, cell_idx * 8 + 6);
    u64 n = load_u64_at((u8*)awk:vars_ptr, cell_idx * 8 + 7);
    u64 cap = load_u64_at((u8*)awk:vars_ptr, cell_idx * 8 + 6);
    cap = cap;
    u64 e = arr_find_entry(cell_idx, key, klen);
    if (e == 18446744073709551615) {
        e = n;
        nb = grow_arr(arr, n, n + 1, 48);
        arr = (u8*)nb;
        store_u64_at((u8*)awk:vars_ptr, cell_idx * 8 + 6, nb);
        store_u64_at(arr, e * 6, (u64)str_dup8(key, klen));
        store_u64_at(arr, e * 6 + 1, klen);
        store_u64_at((u8*)awk:vars_ptr, cell_idx * 8 + 7, n + 1);
    }
    if (load_u64_at(src, 0) == 0) {
        store_u64_at(arr, e * 6 + 2, 0);
        store_f64_at(arr, e * 6 + 3, load_f64_at(src, 1));
        store_u64_at(arr, e * 6 + 4, 0);
        store_u64_at(arr, e * 6 + 5, 0);
        return;
    }
    store_u64_at(arr, e * 6 + 2, 1);
    store_u64_at(arr, e * 6 + 4, (u64)str_dup8((u8*)load_u64_at(src, 2), load_u64_at(src, 3)));
    store_u64_at(arr, e * 6 + 5, load_u64_at(src, 3));
}

fn arr_get_val(u8* name, u8* key, u64 klen, u8* dst) {
    u64 idx = cell_find(name);
    u64 e = 18446744073709551615;
    if (idx == 18446744073709551615 || load_u64_at((u8*)awk:vars_ptr, idx * 8 + 1) != 1) {
        v_set_str(dst, "", 0);
        return;
    }
    e = arr_find_entry(idx, key, klen);
    if (e == 18446744073709551615) {
        v_set_str(dst, "", 0);
        return;
    }
    if (1) {
        u8* arr = (u8*)load_u64_at((u8*)awk:vars_ptr, idx * 8 + 6);
        if (load_u64_at(arr, e * 6 + 2) == 0) {
            v_set_num(dst, load_f64_at(arr, e * 6 + 3));
            return;
        }
        v_set_str(dst, (u8*)load_u64_at(arr, e * 6 + 4), load_u64_at(arr, e * 6 + 5));
    }
}

fn arr_ensure(u8* name) -> u64 {
    u64 idx = cell_find(name);
    if (idx == 18446744073709551615) {
        idx = cell_new(str_dup8(name, strlen(name)));
        store_u64_at((u8*)awk:vars_ptr, idx * 8 + 1, 1);
        store_u64_at((u8*)awk:vars_ptr, idx * 8 + 6, (u64)malloc(4096));
        store_u64_at((u8*)awk:vars_ptr, idx * 8 + 7, 0);
        return(idx);
    }
    if (load_u64_at((u8*)awk:vars_ptr, idx * 8 + 1) != 1) {
        return(18446744073709551615);
    }
    return(idx);
}

fn cell_snapshot(u64 idx) -> u8* {
    u8* snap = malloc(64);
    u64 kind = load_u64_at((u8*)awk:vars_ptr, idx * 8 + 1);
    store_u64_at(snap, 0, kind);
    store_u64_at(snap, 1, load_u64_at((u8*)awk:vars_ptr, idx * 8 + 2));
    store_f64_at(snap, 2, load_f64_at((u8*)awk:vars_ptr, idx * 8 + 3));
    if (kind == 0) {
        if (load_u64_at((u8*)awk:vars_ptr, idx * 8 + 2) == 1) {
            u64 sl = load_u64_at((u8*)awk:vars_ptr, idx * 8 + 5);
            store_u64_at(snap, 3, (u64)str_dup8((u8*)load_u64_at((u8*)awk:vars_ptr, idx * 8 + 4), sl));
            store_u64_at(snap, 4, sl);
        }
        return(snap);
    }
    if (1) {
        u8* arr = (u8*)load_u64_at((u8*)awk:vars_ptr, idx * 8 + 6);
        u64 n = load_u64_at((u8*)awk:vars_ptr, idx * 8 + 7);
        u8* narr = malloc(n * 48 + 48);
        u64 i = 0;
        while (i < n) {
            store_u64_at(narr, i * 6, (u64)str_dup8((u8*)load_u64_at(arr, i * 6), load_u64_at(arr, i * 6 + 1)));
            store_u64_at(narr, i * 6 + 1, load_u64_at(arr, i * 6 + 1));
            store_u64_at(narr, i * 6 + 2, load_u64_at(arr, i * 6 + 2));
            store_f64_at(narr, i * 6 + 3, load_f64_at(arr, i * 6 + 3));
            if (load_u64_at(arr, i * 6 + 2) == 1) {
                store_u64_at(narr, i * 6 + 4, (u64)str_dup8((u8*)load_u64_at(arr, i * 6 + 4), load_u64_at(arr, i * 6 + 5)));
                store_u64_at(narr, i * 6 + 5, load_u64_at(arr, i * 6 + 5));
            }
            i = i + 1;
        }
        store_u64_at(snap, 5, (u64)narr);
        store_u64_at(snap, 6, n);
    }
    return(snap);
}

fn cell_restore(u8* name, u8* snap) {
    u64 idx = cell_find(name);
    if (snap == null) {
        if (idx != 18446744073709551615) {
            u64 i = idx;
            while (i + 1 < awk:vars_len) {
                memcpy((u8*)awk:vars_ptr + i * 64, (u8*)awk:vars_ptr + (i + 1) * 64, 64);
                i = i + 1;
            }
            awk:vars_len = awk:vars_len - 1;
        }
        return;
    }
    if (idx == 18446744073709551615) {
        idx = cell_new(str_dup8(name, strlen(name)));
    }
    store_u64_at((u8*)awk:vars_ptr, idx * 8 + 1, load_u64_at(snap, 0));
    store_u64_at((u8*)awk:vars_ptr, idx * 8 + 2, load_u64_at(snap, 1));
    store_f64_at((u8*)awk:vars_ptr, idx * 8 + 3, load_f64_at(snap, 2));
    if (load_u64_at(snap, 0) == 0) {
        if (load_u64_at(snap, 1) == 1) {
            store_u64_at((u8*)awk:vars_ptr, idx * 8 + 4, load_u64_at(snap, 3));
            store_u64_at((u8*)awk:vars_ptr, idx * 8 + 5, load_u64_at(snap, 4));
        }
        return;
    }
    store_u64_at((u8*)awk:vars_ptr, idx * 8 + 6, load_u64_at(snap, 5));
    store_u64_at((u8*)awk:vars_ptr, idx * 8 + 7, load_u64_at(snap, 6));
}

// ---------- getline / redirs ----------
fn exec_search2(u8* cmd, u64 envp, u64 errfd) {
    u8* path_env = getenv(envp, "PATH");
    u64 i = 0;
    u64 j = 0;
    u64 k = 0;
    u64 e = 0;
    u64 last_err = 2;
    u64 saw_acc = 0;
    u8 cand[4096];
    u8* fb[5];
    u8* sf = "sfsh";
    u64 r = 0;
    if (path_env == null) {
        path_env = "/bin:/usr/bin";
    }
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
        r = sys_execve(cand*adr, awk:av*adr, envp);
        if (syscall_error(r) == 0) {
            sys_exit_group(0);
        }
        e = 0 - r;
        if (e == 8) {
            fb[0] = "/bin/sh";
            fb[1] = cand*adr;
            fb[2] = "-c";
            fb[3] = cmd;
            fb[4] = null;
            r = sys_execve("/bin/sh", fb*adr, envp);
            if (syscall_error(r) == 0) {
                sys_exit_group(0);
            }
            e = 0 - r;
        }
        if (e == 13) {
            saw_acc = 1;
        }
        last_err = e;
        if (path_env[j] == 0) {
            break;
        }
        i = j + 1;
    }
    if (saw_acc == 1) {
        last_err = 13;
    }
    if (1) {
        u8 eb[8];
        eb[0] = (u8)(last_err & 255);
        eb[1] = (u8)((last_err >> 8) & 255);
        eb[2] = (u8)((last_err >> 16) & 255);
        eb[3] = (u8)((last_err >> 24) & 255);
        eb[4] = 0;
        eb[5] = 0;
        eb[6] = 0;
        eb[7] = 0;
        sys_write(errfd, eb*adr, 8);
    }
    sys_exit_group(127);
}

fn spawn_sfsh_capture(u8* cmd, u64 cmdlen, u64 out_dyn, u64* exec_err*o) -> u64 {
    u8 opipe[8];
    u8 epipe[8];
    u8* cmdstr = malloc(cmdlen + 1);
    u64 pid = 0;
    u64 orfd = 0;
    u64 owfd = 0;
    u64 erfd = 0;
    u64 ewfd = 0;
    u8 eb[8];
    u64 got = 0;
    u32 status = 0;
    u8 rbuf[8192];
    u64 n = 0;
    u64 i = 0;
    if (cmdstr == null) {
        exec_err = 12;
        return(0);
    }
    while (i < cmdlen) {
        cmdstr[i] = cmd[i];
        i = i + 1;
    }
    cmdstr[cmdlen] = 0;
    if (syscall_error(sys_pipe2(opipe*adr, 524288)) == 1) {
        exec_err = 12;
        return(0);
    }
    if (syscall_error(sys_pipe2(epipe*adr, 524288)) == 1) {
        exec_err = 12;
        return(0);
    }
    orfd = (u64)opipe[0] | (((u64)opipe[1]) << 8) | (((u64)opipe[2]) << 16) | (((u64)opipe[3]) << 24);
    owfd = (u64)opipe[4] | (((u64)opipe[5]) << 8) | (((u64)opipe[6]) << 16) | (((u64)opipe[7]) << 24);
    erfd = (u64)epipe[0] | (((u64)epipe[1]) << 8) | (((u64)epipe[2]) << 16) | (((u64)epipe[3]) << 24);
    ewfd = (u64)epipe[4] | (((u64)epipe[5]) << 8) | (((u64)epipe[6]) << 16) | (((u64)epipe[7]) << 24);
    awk:av[0] = "sfsh";
    awk:av[1] = "-c";
    awk:av[2] = cmdstr;
    awk:av[3] = null;
    pid = sys_fork();
    if (syscall_error(pid) == 1) {
        exec_err = 11;
        return(0);
    }
    if (pid == 0) {
        sys_close(orfd);
        sys_close(erfd);
        sys_dup2(owfd, 1);
        sys_close(owfd);
        exec_search2(cmdstr, awk:st_envp, ewfd);
        sys_exit_group(127);
    }
    sys_close(owfd);
    sys_close(ewfd);
    got = sys_read(erfd, eb*adr, 8);
    sys_close(erfd);
    db_clear(out_dyn);
    while (1) {
        n = sys_read(orfd, rbuf*adr, 8192);
        if (n == 0 || syscall_error(n) == 1) {
            break;
        }
        db_append(out_dyn, rbuf*adr, n);
    }
    sys_close(orfd);
    sys_wait4(pid, status*adr, 0, 0);
    if (got == 8) {
        exec_err = (u64)eb[0] | (((u64)eb[1]) << 8) | (((u64)eb[2]) << 16) | (((u64)eb[3]) << 24);
        return(0);
    }
    exec_err = 0;
    return(1);
}

fn spawn_sfsh_status(u8* cmd, u64 cmdlen) -> i64 {
    u8 epipe[8];
    u8* cmdstr = malloc(cmdlen + 1);
    u64 pid = 0;
    u64 erfd = 0;
    u64 ewfd = 0;
    u8 eb[8];
    u64 got = 0;
    u32 status = 0;
    u64 i = 0;
    if (cmdstr == null) {
        return(-1);
    }
    while (i < cmdlen) {
        cmdstr[i] = cmd[i];
        i = i + 1;
    }
    cmdstr[cmdlen] = 0;
    if (syscall_error(sys_pipe2(epipe*adr, 524288)) == 1) {
        return(-1);
    }
    erfd = (u64)epipe[0] | (((u64)epipe[1]) << 8) | (((u64)epipe[2]) << 16) | (((u64)epipe[3]) << 24);
    ewfd = (u64)epipe[4] | (((u64)epipe[5]) << 8) | (((u64)epipe[6]) << 16) | (((u64)epipe[7]) << 24);
    awk:av[0] = "sfsh";
    awk:av[1] = "-c";
    awk:av[2] = cmdstr;
    awk:av[3] = null;
    pid = sys_fork();
    if (syscall_error(pid) == 1) {
        return(-1);
    }
    if (pid == 0) {
        sys_close(erfd);
        exec_search2(cmdstr, awk:st_envp, ewfd);
        sys_exit_group(127);
    }
    sys_close(ewfd);
    got = sys_read(erfd, eb*adr, 8);
    sys_close(erfd);
    if (got == 8) {
        sys_wait4(pid, status*adr, 0, 0);
        return(-1);
    }
    sys_wait4(pid, status*adr, 0, 0);
    if ((status & 127) == 0) {
        return((i64)((status >> 8) & 255));
    }
    return(128 + (i64)(status & 127));
}

fn next_record2(u8* text, u64 len, u64 pos, u8* rs, u64 rslen, u64* rstart_o*o, u64* rlen_o*o, u64* next_o*o) -> u64 {
    u64 i = 0;
    u64 j = 0;
    u64 k = 0;
    if (pos >= len) {
        return(0);
    }
    if (rslen == 0) {
        i = pos;
        while (i < len && (text[i] == 10 || text[i] == 13)) {
            i = i + 1;
        }
        if (i >= len) {
            return(0);
        }
        j = i;
        while (j < len) {
            if (text[j] == 10) {
                u64 blank = 0;
                k = j + 1;
                while (k < len && (text[k] == 10 || text[k] == 13)) {
                    blank = 1;
                    k = k + 1;
                }
                if (blank == 1) {
                    rstart_o = i;
                    rlen_o = j - i;
                    next_o = k;
                    return(1);
                }
            }
            j = j + 1;
        }
        k = len;
        while (k > i && (text[k - 1] == 10 || text[k - 1] == 13)) {
            k = k - 1;
        }
        rstart_o = i;
        rlen_o = k - i;
        next_o = len;
        return(1);
    }
    if (rslen == 1 && rs[0] == 10) {
        u64 end = len;
        u64 next = len;
        u64 rend = 0;
        i = pos;
        while (i < len) {
            if (text[i] == 10) {
                end = i;
                next = i + 1;
                break;
            }
            i = i + 1;
        }
        rend = end;
        if (rend > pos && text[rend - 1] == 13) {
            rend = rend - 1;
        }
        rstart_o = pos;
        rlen_o = rend - pos;
        next_o = next;
        return(1);
    }
    if (1) {
        u64 ncp = utf8_decode(rs, rslen);
        if (ncp == 1) {
            u64 cp = load_u64_at((u8*)regex:dec_cps, 0);
            u64 clen = utf8_charlen_at(rs, 0, rslen);
            utf8_free();
            i = pos;
            while (i + clen <= len) {
                if (memcmp(text + i, rs, clen) == 0) {
                    rstart_o = pos;
                    rlen_o = i - pos;
                    next_o = i + clen;
                    return(1);
                }
                i = i + 1;
            }
            cp = cp;
            rstart_o = pos;
            rlen_o = len - pos;
            next_o = len;
            return(1);
        }
        utf8_free();
    }
    if (1) {
        u8 errb[256];
        u64 h = re_new(rs, rslen, 1, errb*adr, 256);
        u8* capsb = malloc(4096);
        if (h != 0 && capsb != null) {
            if (re_find_at(h, text, len, pos, capsb) == 1) {
                u64 a = load_u64_at(capsb, 0);
                u64 b = load_u64_at(capsb, 1);
                if (a != 18446744073709551615) {
                    rstart_o = pos;
                    rlen_o = a - pos;
                    next_o = b;
                    return(1);
                }
            }
        }
        rstart_o = pos;
        rlen_o = len - pos;
        next_o = len;
        return(1);
    }
}

fn getline_from_content(u64 content, u64 clen, u64 pos, u8* rs, u64 rslen, u64* rstart_o*o, u64* rlen_o*o, u64* next_o*o) -> u64 {
    return(next_record2(content, clen, pos, rs, rslen, rstart_o, rlen_o, next_o));
}

fn read_file_bytes(u8* path, u64* len_out*o, u64* err_out*o) -> u64 {
    u64 fd = sys_open(path, 0, 0);
    u64 base = dyn_new();
    u8 buf[8192];
    u64 got = 0;
    if (syscall_error(fd) == 1) {
        err_out = 0 - fd;
        return(0);
    }
    while (1) {
        got = sys_read(fd, buf*adr, 8192);
        if (syscall_error(got) == 1) {
            err_out = 0 - got;
            sys_close(fd);
            return(0);
        }
        if (got == 0) {
            break;
        }
        db_append(base, buf*adr, got);
    }
    sys_close(fd);
    if (utf8_valid_bytes(db_ptr(base), db_len(base)) == 0) {
        err_out = 18446744073709551615;
        return(0);
    }
    len_out = db_len(base);
    err_out = 0;
    return((u64)db_ptr(base));
}

fn eval_getline2(u64 varnode, u64 srcnode, u64 from_pipe, u8* dst, u64 depth) -> u64 {
    u64 rs_dyn = scratch_dyn(300 + depth * 2);
    u64 rstart = 0;
    u64 rlen = 0;
    u64 nextpos = 0;
    u64 tn = vblock((depth + 1) * 3);
    u64 tmpd = scratch_dyn(301 + depth * 2);
    db_clear(rs_dyn);
    var_text("RS", rs_dyn);
    if (srcnode != 18446744073709551615) {
        if (eval_expr(srcnode, tn, depth + 1) == 0) {
            return(0);
        }
        db_clear(tmpd);
        v_text_of(tn, tmpd);
        if (from_pipe == 1) {
            u64 keydyn = dyn_new();
            u64 gi = 0;
            u64 found = 18446744073709551615;
            u8* content = null;
            u64 clen = 0;
            u64 cpos = 0;
            u64 exec_err = 0;
            db_append_ch(keydyn, 124);
            db_append(keydyn, db_ptr(tmpd), db_len(tmpd));
            while (gi < awk:getline_len) {
                if (load_u64_at((u8*)awk:getline_ptr, gi * 5 + 1) == db_len(keydyn) && memcmp((u8*)load_u64_at((u8*)awk:getline_ptr, gi * 5), db_ptr(keydyn), db_len(keydyn)) == 0) {
                    found = gi;
                    break;
                }
                gi = gi + 1;
            }
            if (found == 18446744073709551615) {
                u64 outd = dyn_new();
                if (spawn_sfsh_capture(db_ptr(tmpd), db_len(tmpd), outd, exec_err*adr) == 0) {
                    v_set_num(dst, -1.0);
                    return(1);
                }
                if (1) {
                    u64 ld = dyn_new();
                    lossy_to_buf(ld, db_ptr(outd), db_len(outd));
                    content = db_ptr(ld);
                    clen = db_len(ld);
                }
                cpos = 0;
                getline_push(db_ptr(keydyn), db_len(keydyn), content, clen, cpos);
                found = awk:getline_len - 1;
            } else {
                content = (u8*)load_u64_at((u8*)awk:getline_ptr, found * 5 + 2);
                clen = load_u64_at((u8*)awk:getline_ptr, found * 5 + 3);
                cpos = load_u64_at((u8*)awk:getline_ptr, found * 5 + 4);
            }
            if (cpos >= clen) {
                v_set_num(dst, 0.0);
                return(1);
            }
            if (getline_from_content(content, clen, cpos, db_ptr(rs_dyn), db_len(rs_dyn), rstart*adr, rlen*adr, nextpos*adr) == 0) {
                v_set_num(dst, 0.0);
                return(1);
            }
            store_u64_at((u8*)awk:getline_ptr, found * 5 + 4, nextpos);
            if (varnode != 18446744073709551615) {
                u8* tb = vblock(240);
                v_set_str(tb, content + rstart, rlen);
                if (assign_target(varnode, tb, depth) == 0) {
                    return(0);
                }
                v_set_num(dst, 1.0);
                return(1);
            }
            awk:nr = awk:nr + 1;
            awk:fnr = awk:fnr + 1;
            set_cell_direct("NR", num_block(awk:nr));
            set_cell_direct("FNR", num_block(awk:fnr));
            set_record2(content + rstart, rlen);
            v_set_num(dst, 1.0);
            return(1);
        }
        if (1) {
            u64 gi = 0;
            u64 found = 18446744073709551615;
            u8* content = null;
            u64 clen = 0;
            u64 cpos = 0;
            u64 flen = 0;
            u64 ferr = 0;
            u64 fdata = 0;
            while (gi < awk:getline_len) {
                if (load_u64_at((u8*)awk:getline_ptr, gi * 5 + 1) == db_len(tmpd) && memcmp((u8*)load_u64_at((u8*)awk:getline_ptr, gi * 5), db_ptr(tmpd), db_len(tmpd)) == 0) {
                    found = gi;
                    break;
                }
                gi = gi + 1;
            }
            if (found == 18446744073709551615) {
                fdata = read_file_bytes(db_ptr(tmpd), flen*adr, ferr*adr);
                if (fdata == 0) {
                    v_set_num(dst, -1.0);
                    return(1);
                }
                content = (u8*)fdata;
                clen = flen;
                cpos = 0;
                getline_push(db_ptr(tmpd), db_len(tmpd), content, clen, cpos);
                found = awk:getline_len - 1;
            } else {
                content = (u8*)load_u64_at((u8*)awk:getline_ptr, found * 5 + 2);
                clen = load_u64_at((u8*)awk:getline_ptr, found * 5 + 3);
                cpos = load_u64_at((u8*)awk:getline_ptr, found * 5 + 4);
            }
            if (cpos >= clen) {
                v_set_num(dst, 0.0);
                return(1);
            }
            if (getline_from_content(content, clen, cpos, db_ptr(rs_dyn), db_len(rs_dyn), rstart*adr, rlen*adr, nextpos*adr) == 0) {
                v_set_num(dst, 0.0);
                return(1);
            }
            store_u64_at((u8*)awk:getline_ptr, found * 5 + 4, nextpos);
            if (varnode != 18446744073709551615) {
                u8* tb = vblock(241);
                v_set_str(tb, content + rstart, rlen);
                if (assign_target(varnode, tb, depth) == 0) {
                    return(0);
                }
                v_set_num(dst, 1.0);
                return(1);
            }
            awk:nr = awk:nr + 1;
            awk:fnr = awk:fnr + 1;
            set_cell_direct("NR", num_block(awk:nr));
            set_cell_direct("FNR", num_block(awk:fnr));
            set_record2(content + rstart, rlen);
            v_set_num(dst, 1.0);
            return(1);
        }
    }
    if (awk:input_pos >= awk:input_len) {
        v_set_num(dst, 0.0);
        return(1);
    }
    if (getline_from_content((u8*)awk:input_data, awk:input_len, awk:input_pos, db_ptr(rs_dyn), db_len(rs_dyn), rstart*adr, rlen*adr, nextpos*adr) == 0) {
        v_set_num(dst, 0.0);
        return(1);
    }
    awk:input_pos = nextpos;
    if (varnode != 18446744073709551615) {
        u8* tb = vblock(242);
        v_set_str(tb, (u8*)awk:input_data + rstart, rlen);
        if (assign_target(varnode, tb, depth) == 0) {
            return(0);
        }
        v_set_num(dst, 1.0);
        return(1);
    }
    awk:nr = awk:nr + 1;
    awk:fnr = awk:fnr + 1;
    set_cell_direct("NR", num_block(awk:nr));
    set_cell_direct("FNR", num_block(awk:fnr));
    set_cell_direct("FILENAME", str_block((u8*)awk:input_name));
    set_record2((u8*)awk:input_data + rstart, rlen);
    v_set_num(dst, 1.0);
    return(1);
}

fn num_block(u64 v) -> u8* {
    u8* b = vblock(243);
    v_set_num(b, (f64)v);
    return(b);
}

fn str_block(u8* s) -> u8* {
    u64 tb = vblock(244);
    if (s == null) {
        v_set_str(tb, "", 0);
        return(tb);
    }
    v_set_str(tb, s, strlen(s));
    return(tb);
}

fn getline_push(u8* key, u64 klen, u8* content, u64 clen, u64 pos) {
    u64 idx = awk:getline_len;
    if (idx >= awk:getline_cap) {
        u64 nb = grow_arr((u8*)awk:getline_ptr, awk:getline_cap, idx + 1, 40);
        awk:getline_ptr = nb;
        awk:getline_cap = awk:getline_cap * 2;
        if (awk:getline_cap < idx + 1) {
            awk:getline_cap = idx + 1;
        }
    }
    store_u64_at((u8*)awk:getline_ptr, idx * 5, (u64)str_dup8(key, klen));
    store_u64_at((u8*)awk:getline_ptr, idx * 5 + 1, klen);
    store_u64_at((u8*)awk:getline_ptr, idx * 5 + 2, (u64)content);
    store_u64_at((u8*)awk:getline_ptr, idx * 5 + 3, clen);
    store_u64_at((u8*)awk:getline_ptr, idx * 5 + 4, pos);
    awk:getline_len = idx + 1;
}

// ---------- eval ----------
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

fn v_append_str(u8* b, u8* data, u64 len) {
    u64 cap = load_u64_at(b, 4);
    u64 cur = load_u64_at(b, 3);
    u8* p = (u8*)load_u64_at(b, 2);
    u64 ncap = cap;
    if (cur + len + 1 > cap) {
        u8* nb = null;
        while (ncap < cur + len + 1) {
            ncap = ncap * 2;
        }
        if (ncap == 0) {
            ncap = 64;
        }
        nb = malloc(ncap);
        if (nb != null) {
            if (p != null) {
                memcpy(nb, p, cur);
                mfree(p);
            }
            p = nb;
            cap = ncap;
        }
    }
    if (p != null) {
        memcpy(p + cur, data, len);
        p[cur + len] = 0;
        store_u64_at(b, 2, (u64)p);
        store_u64_at(b, 3, cur + len);
        store_u64_at(b, 4, cap);
    }
    store_u64_at(b, 0, 1);
}

fn sat_i32(f64 x) -> i64 {
    i64 v = sat_i64(x);
    if (v > 2147483647) {
        return(2147483647);
    }
    if (v < -2147483648) {
        return(-2147483647 - 1);
    }
    return(v);
}

fn eval_subscript2(u64 node, u64 out_dyn, u64 depth) -> u64 {
    u64 kind = expr_field(node, 0);
    if (kind == 7 && expr_field(node, 1) == 44) {
        u64 sub = scratch_dyn(460 + depth * 2);
        if (eval_subscript2(expr_field(node, 2), out_dyn, depth + 1) == 0) {
            return(0);
        }
        db_clear(sub);
        var_text("SUBSEP", sub);
        db_append(out_dyn, db_ptr(sub), db_len(sub));
        if (eval_subscript2(expr_field(node, 3), out_dyn, depth + 1) == 0) {
            return(0);
        }
        return(1);
    }
    if (1) {
        u8* tmp = vblock((depth + 1) * 3);
        if (eval_expr(node, tmp, depth + 1) == 0) {
            return(0);
        }
        v_text_of(tmp, out_dyn);
        return(1);
    }
}

fn arr_set_main(u8* name, u8* key, u64 klen, u8* src) {
    u64 idx = cell_find(name);
    if (idx == 18446744073709551615) {
        idx = cell_new(str_dup8(name, strlen(name)));
        store_u64_at((u8*)awk:vars_ptr, idx * 8 + 1, 1);
        store_u64_at((u8*)awk:vars_ptr, idx * 8 + 6, (u64)malloc(4096));
        store_u64_at((u8*)awk:vars_ptr, idx * 8 + 7, 0);
    }
    if (load_u64_at((u8*)awk:vars_ptr, idx * 8 + 1) != 1) {
        return;
    }
    if (1) {
        u8* arr = (u8*)load_u64_at((u8*)awk:vars_ptr, idx * 8 + 6);
        u64 n = load_u64_at((u8*)awk:vars_ptr, idx * 8 + 7);
        u64 e = arr_find_entry(idx, key, klen);
        if (e == 18446744073709551615) {
            e = n;
            arr = (u8*)grow_arr(arr, n, n + 1, 48);
            store_u64_at((u8*)awk:vars_ptr, idx * 8 + 6, (u64)arr);
            store_u64_at(arr, e * 6, (u64)str_dup8(key, klen));
            store_u64_at(arr, e * 6 + 1, klen);
            store_u64_at((u8*)awk:vars_ptr, idx * 8 + 7, n + 1);
        }
        if (load_u64_at(src, 0) == 0) {
            store_u64_at(arr, e * 6 + 2, 0);
            store_f64_at(arr, e * 6 + 3, load_f64_at(src, 1));
            store_u64_at(arr, e * 6 + 4, 0);
            store_u64_at(arr, e * 6 + 5, 0);
            return;
        }
        store_u64_at(arr, e * 6 + 2, 1);
        store_u64_at(arr, e * 6 + 4, (u64)str_dup8((u8*)load_u64_at(src, 2), load_u64_at(src, 3)));
        store_u64_at(arr, e * 6 + 5, load_u64_at(src, 3));
    }
}

fn assign_target(u64 node, u8* src, u64 depth) -> u64 {
    u64 kind = expr_field(node, 0);
    u8* tmp = vblock((depth + 1) * 3);
    if (kind == 2) {
        set_cell((u8*)expr_field(node, 1), src);
        return(1);
    }
    if (kind == 4) {
        u64 kd = scratch_dyn(470 + depth * 2);
        db_clear(kd);
        if (eval_subscript2(expr_field(node, 2), kd, depth + 1) == 0) {
            return(0);
        }
        arr_set_main((u8*)expr_field(node, 1), db_ptr(kd), db_len(kd), src);
        return(1);
    }
    if (kind == 3) {
        u64 idx = 0;
        u64 vd = scratch_dyn(471 + depth * 2);
        if (eval_expr(expr_field(node, 1), tmp, depth + 1) == 0) {
            return(0);
        }
        if (v_num_of(tmp) < 0.0) {
            idx = 0;
        } else {
            idx = (u64)sat_i64(v_num_of(tmp));
        }
        db_clear(vd);
        val_to_str(src, vd);
        set_field_bytes(idx, db_ptr(vd), db_len(vd));
        return(1);
    }
    set_err("invalid assignment target");
    return(0);
}

fn fatal_divzero2(u8* op) {
    if (strcmp(op, "/=") == 0 || strcmp(op, "%=") == 0) {
        eprint("awk: cmd. line:1: fatal: division by zero attempted in `");
        eprint(op);
        eprint("'\n");
        sys_exit_group(2);
    }
    if (strcmp(op, "/") == 0) {
        eprint("awk: cmd. line:1: error: division by zero attempted\n");
    } else {
        eprint("awk: cmd. line:1: error: division by zero attempted in `");
        eprint(op);
        eprint("'\n");
    }
    sys_exit_group(1);
}

fn div_or_fatal2(f64 a, f64 b, u8* op) -> f64 {
    u64 oplen = strlen(op);
    if (b == 0.0) {
        fatal_divzero2(op);
    }
    if (op[oplen - 1] == 37) {
        return(fmod_f(a, b));
    }
    return(a / b);
}

fn apply_repl2(u8* repl, u64 rlen, u8* text, u64 tlen, u64 a, u64 b, u8* capsb, u64 ngroups, u64 out_dyn) {
    u64 i = 0;
    while (i < rlen) {
        u64 cp = (u64)repl[i];
        u64 clen = utf8_charlen_at(repl, i, rlen);
        if (clen == 0) {
            clen = 1;
        }
        if (cp == 38) {
            db_append(out_dyn, text + a, b - a);
            i = i + clen;
            continue;
        }
        if (cp == 92) {
            if (i + clen >= rlen) {
                db_append_ch(out_dyn, 92);
                i = i + clen;
                continue;
            }
            if (1) {
                u64 ei = i + clen;
                u64 ecp = (u64)repl[ei];
                u64 elen = utf8_charlen_at(repl, ei, rlen);
                if (ecp == 38) {
                    db_append_ch(out_dyn, 38);
                } else if (ecp == 48) {
                    db_append(out_dyn, text + a, b - a);
                } else if (ecp >= 49 && ecp <= 57) {
                    u64 gnum = ecp - 48;
                    if (gnum <= ngroups) {
                        u64 ga = load_u64_at(capsb, gnum * 2);
                        u64 gb = load_u64_at(capsb, gnum * 2 + 1);
                        if (ga != 18446744073709551615) {
                            db_append(out_dyn, text + ga, gb - ga);
                        }
                    }
                } else {
                    db_append(out_dyn, repl + ei, elen);
                }
                i = ei + elen;
                continue;
            }
        }
        db_append(out_dyn, repl + i, clen);
        i = i + clen;
    }
}

fn substitute_all2(u64 h, u8* text, u64 tlen, u8* repl, u64 rlen, u64 global, u64 out_dyn) -> u64 {
    u64 ngroups = load_u64_at((u8*)h, 2);
    u8* capsb = malloc((ngroups + 1) * 16);
    u64 from = 0;
    u64 count = 0;
    if (capsb == null) {
        return(0);
    }
    while (from <= tlen) {
        u64 a = 0;
        u64 b = 0;
        if (re_find_at(h, text, tlen, from, capsb) == 0) {
            break;
        }
        a = load_u64_at(capsb, 0);
        b = load_u64_at(capsb, 1);
        if (a == 18446744073709551615) {
            break;
        }
        db_append(out_dyn, text + from, a - from);
        apply_repl2(repl, rlen, text, tlen, a, b, capsb, ngroups, out_dyn);
        count = count + 1;
        from = b;
        if (global == 0 || b == a) {
            if (b == a && from < tlen) {
                u64 cl = utf8_charlen_at(text, from, tlen);
                db_append(out_dyn, text + from, cl);
                from = from + cl;
            } else {
                break;
            }
        }
    }
    if (from < tlen) {
        db_append(out_dyn, text + from, tlen - from);
    }
    mfree(capsb);
    return(count);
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

fn gensub_all2(u64 h, u8* text, u64 tlen, u8* repl, u64 rlen, u8* how, u64 out_dyn) -> u64 {
    u64 ngroups = load_u64_at((u8*)h, 2);
    u8* capsb = malloc((ngroups + 1) * 16);
    u64 global = 0;
    u64 nth = 18446744073709551615;
    u64 from = 0;
    u64 count = 0;
    u64 match_idx = 0;
    if (capsb == null) {
        return(0);
    }
    if (strcmp(how, "g") == 0 || strcmp(how, "G") == 0) {
        global = 1;
    } else {
        u64 v = parse_usize_bytes(how, strlen(how));
        if (v != 18446744073709551615 && v > 0) {
            nth = v;
        } else {
            db_append(out_dyn, text, tlen);
            mfree(capsb);
            return(0);
        }
    }
    while (from <= tlen) {
        u64 a = 0;
        u64 b = 0;
        if (re_find_at(h, text, tlen, from, capsb) == 0) {
            break;
        }
        a = load_u64_at(capsb, 0);
        b = load_u64_at(capsb, 1);
        if (a == 18446744073709551615) {
            break;
        }
        db_append(out_dyn, text + from, a - from);
        match_idx = match_idx + 1;
        if (global == 1 || match_idx == nth) {
            apply_repl2(repl, rlen, text, tlen, a, b, capsb, ngroups, out_dyn);
            count = count + 1;
        } else {
            db_append(out_dyn, text + a, b - a);
        }
        from = b;
        if (b == a) {
            if (from < tlen) {
                u64 cl = utf8_charlen_at(text, from, tlen);
                db_append(out_dyn, text + from, cl);
                from = from + cl;
            } else {
                break;
            }
        }
        if (global == 0 && match_idx == nth) {
            if (from < tlen) {
                db_append(out_dyn, text + from, tlen - from);
            }
            mfree(capsb);
            return(count);
        }
    }
    if (from < tlen) {
        db_append(out_dyn, text + from, tlen - from);
    }
    mfree(capsb);
    return(count);
}

fn format_printf2(u8* fmt, u64 flen, u8* vals, u64 nvals, u64 out_dyn) {
    u64 i = 0;
    u64 ai = 0;
    u8* specbuf = scratch_dyn(480);
    i64 wv = 0;
    i64 pv = 0;
    u64 tl3 = 0;
    while (i < flen) {
        u64 left = 0;
        u64 zero = 0;
        u64 signf = 0;
        u64 spacef = 0;
        u64 width = 0;
        u64 has_prec = 0;
        u64 prec = 6;
        u8 spec = 0;
        u8* v = null;
        u8* vzero = vblock(248);
        u64 w = 0;
        u64 p = 6;
        if (fmt[i] != 37) {
            u64 cp = (u64)fmt[i];
            encode_cp_to(out_dyn, cp);
            i = i + 1;
            continue;
        }
        i = i + 1;
        if (i < flen && fmt[i] == 37) {
            db_append_ch(out_dyn, 37);
            i = i + 1;
            continue;
        }
        while (i < flen && (fmt[i] == 45 || fmt[i] == 43 || fmt[i] == 32 || fmt[i] == 48 || fmt[i] == 35)) {
            if (fmt[i] == 45) {
                left = 1;
            } else if (fmt[i] == 48) {
                zero = 1;
            } else if (fmt[i] == 43) {
                signf = 1;
            } else if (fmt[i] == 32) {
                spacef = 1;
            }
            i = i + 1;
        }
        if (i < flen && fmt[i] == 42) {
            i = i + 1;
            wv = 0;
            if (ai < nvals) {
                v = vals + ai * 40;
                wv = sat_i64(v_num_of(v));
            }
            ai = ai + 1;
            if (wv < 0) {
                left = 1;
                width = (u64)(0 - wv);
            } else {
                width = (u64)wv;
            }
        } else {
            width = 0;
            while (i < flen && fmt[i] >= 48 && fmt[i] <= 57) {
                width = width * 10 + (u64)(fmt[i] - 48);
                i = i + 1;
            }
        }
        if (i < flen && fmt[i] == 46) {
            i = i + 1;
            has_prec = 1;
            if (i < flen && fmt[i] == 42) {
                i = i + 1;
                pv = 0;
                if (ai < nvals) {
                    v = vals + ai * 40;
                    pv = sat_i64(v_num_of(v));
                }
                ai = ai + 1;
                if (pv < 0) {
                    prec = 0;
                } else {
                    prec = (u64)pv;
                }
            } else {
                prec = 0;
                while (i < flen && fmt[i] >= 48 && fmt[i] <= 57) {
                    prec = prec * 10 + (u64)(fmt[i] - 48);
                    i = i + 1;
                }
            }
        }
        if (i >= flen) {
            break;
        }
        spec = fmt[i];
        i = i + 1;
        v = vzero;
        if (ai < nvals) {
            v = vals + ai * 40;
        }
        ai = ai + 1;
        w = width;
        p = prec;
        db_clear(specbuf);
        if (spec == 115) {
            u64 tb = scratch_dyn(481);
            db_clear(tb);
            v_text_of(v, tb);
            if (has_prec == 1) {
                u64 cnt = 0;
                u64 j = 0;
                u64 tend = db_len(tb);
                while (j < tend && cnt < prec) {
                    u64 cl = utf8_charlen_at(db_ptr(tb), j, tend);
                    if (cl == 0) {
                        cl = 1;
                    }
                    j = j + cl;
                    cnt = cnt + 1;
                }
                db_append(specbuf, db_ptr(tb), j);
            } else {
                db_append(specbuf, db_ptr(tb), db_len(tb));
            }
        } else if (spec == 100 || spec == 105) {
            i64 nv = sat_i64(v_num_of(v));
            u64 uv = 0;
            u8 nb[32];
            if (nv < 0) {
                uv = (u64)(0 - nv);
            } else {
                uv = (u64)nv;
            }
            utoa(uv, nb*adr);
            if (has_prec == 1) {
                if (strlen(nb*adr) < prec) {
                    u64 kk = strlen(nb*adr);
                    while (kk < prec) {
                        db_append_ch(specbuf, 48);
                        kk = kk + 1;
                    }
                    db_append(specbuf, nb*adr, strlen(nb*adr));
                } else if (prec == 0 && nv == 0) {
                } else {
                    db_append(specbuf, nb*adr, strlen(nb*adr));
                }
            } else {
                db_append(specbuf, nb*adr, strlen(nb*adr));
            }
            if (nv < 0) {
                u8* tmp = str_dup8(db_ptr(specbuf), db_len(specbuf));
                u64 tl = db_len(specbuf);
                db_clear(specbuf);
                db_append_ch(specbuf, 45);
                db_append(specbuf, tmp, tl);
            } else if (signf == 1) {
                u8* tmp = str_dup8(db_ptr(specbuf), db_len(specbuf));
                u64 tl = db_len(specbuf);
                db_clear(specbuf);
                db_append_ch(specbuf, 43);
                db_append(specbuf, tmp, tl);
            } else if (spacef == 1) {
                u8* tmp = str_dup8(db_ptr(specbuf), db_len(specbuf));
                u64 tl = db_len(specbuf);
                db_clear(specbuf);
                db_append_ch(specbuf, 32);
                db_append(specbuf, tmp, tl);
            }
        } else if (spec == 99) {
            if (load_u64_at(v, 0) == 0) {
                u64 cp = sat_u64(load_f64_at(v, 1));
                if (cp > 1114111 || (cp >= 55296 && cp <= 57343)) {
                    cp = 0;
                }
                encode_cp_to(specbuf, cp);
            } else {
                if (load_u64_at(v, 3) > 0) {
                    u64 cl = utf8_charlen_at((u8*)load_u64_at(v, 2), 0, load_u64_at(v, 3));
                    db_append(specbuf, (u8*)load_u64_at(v, 2), cl);
                }
            }
        } else if (spec == 102) {
            f64 nn = v_num_of(v);
            if (nn == 0.0) {
                nn = 0.0;
            }
            if (nn < 0.0) {
                fmt_fixed_exact(0.0 - nn, p, specbuf);
            } else {
                fmt_fixed_exact(nn, p, specbuf);
            }
            if (nn < 0.0 && nn != 0.0) {
                prepend_ch(specbuf, 45);
            } else if (signf == 1) {
                prepend_ch(specbuf, 43);
            } else if (spacef == 1) {
                prepend_ch(specbuf, 32);
            }
        } else if (spec == 101 || spec == 69) {
            f64 nn = v_num_of(v);
            if (nn == 0.0) {
                nn = 0.0;
            }
            if (nn < 0.0) {
                fmt_sci_pre(0.0 - nn, p, spec == 69, specbuf);
            } else {
                fmt_sci_pre(nn, p, spec == 69, specbuf);
            }
            if (nn < 0.0 && nn != 0.0) {
                prepend_ch(specbuf, 45);
            } else if (signf == 1) {
                prepend_ch(specbuf, 43);
            } else if (spacef == 1) {
                prepend_ch(specbuf, 32);
            }
        } else if (spec == 103 || spec == 71) {
            f64 nn = v_num_of(v);
            u64 pr = p;
            if (nn == 0.0) {
                nn = 0.0;
            }
            if (pr == 0) {
                pr = 1;
            }
            if (nn < 0.0) {
                fmt_g_core(0.0 - nn, pr, spec == 71, specbuf);
            } else {
                fmt_g_core(nn, pr, spec == 71, specbuf);
            }
            if (nn < 0.0 && nn != 0.0) {
                prepend_ch(specbuf, 45);
            } else if (signf == 1) {
                prepend_ch(specbuf, 43);
            } else if (spacef == 1) {
                prepend_ch(specbuf, 32);
            }
        } else if (spec == 111 || spec == 120 || spec == 88) {
            u64 uv = (u64)sat_i64(v_num_of(v));
            u64 base = 8;
            u8* digs = "0123456789abcdef";
            u8 tmpb[64];
            u64 tl2 = 0;
            u64 dd = 0;
            if (spec == 120 || spec == 88) {
                base = 16;
            }
            if (uv == 0) {
                db_append_ch(specbuf, 48);
            } else {
                while (uv > 0) {
                    dd = uv % base;
                    if (spec == 88 && dd >= 10) {
                        tmpb[tl2] = (u8)(55 + dd);
                    } else {
                        tmpb[tl2] = digs[dd];
                    }
                    tl2 = tl2 + 1;
                    uv = uv / base;
                }
                while (tl2 > 0) {
                    tl2 = tl2 - 1;
                    db_append_ch(specbuf, tmpb[tl2]);
                }
            }
        } else {
            encode_cp_to(specbuf, (u64)spec);
        }
        tl3 = db_len(specbuf);
            if (tl3 < w) {
                u64 pad = w - tl3;
                if (left == 1) {
                    db_append(out_dyn, db_ptr(specbuf), tl3);
                    pad_spaces(out_dyn, pad);
                } else if (zero == 1 && (spec == 100 || spec == 105 || spec == 111 || spec == 120 || spec == 88 || spec == 102 || spec == 101 || spec == 69 || spec == 103 || spec == 71) && (has_prec == 0 || spec == 102 || spec == 101 || spec == 69 || spec == 103 || spec == 71)) {
                    if (tl3 > 0 && (db_at(specbuf, 0) == 43 || db_at(specbuf, 0) == 45 || db_at(specbuf, 0) == 32)) {
                        db_append_ch(out_dyn, db_at(specbuf, 0));
                        pad_zeros(out_dyn, pad);
                        db_append(out_dyn, db_ptr(specbuf) + 1, tl3 - 1);
                    } else {
                        pad_zeros(out_dyn, pad);
                        db_append(out_dyn, db_ptr(specbuf), tl3);
                    }
                } else {
                    pad_spaces(out_dyn, pad);
                    db_append(out_dyn, db_ptr(specbuf), tl3);
                }
            } else {
                db_append(out_dyn, db_ptr(specbuf), tl3);
            }
    }
}

fn prepend_ch(u64 base, u8 ch) {
    u8* tmp = str_dup8(db_ptr(base), db_len(base));
    u64 tl = db_len(base);
    db_clear(base);
    db_append_ch(base, ch);
    db_append(base, tmp, tl);
}

fn pad_spaces(u64 base, u64 n) {
    u64 i = 0;
    while (i < n) {
        db_append_ch(base, 32);
        i = i + 1;
    }
}

fn pad_zeros(u64 base, u64 n) {
    u64 i = 0;
    while (i < n) {
        db_append_ch(base, 48);
        i = i + 1;
    }
}

// ---------- builtins ----------
fn strtonum_gnu2(u8* s, u64 len) -> f64 {
    u64 a = 0;
    u64 b = len;
    f64 sign = 1.0;
    u64 i = 0;
    while (a < b && (s[a] == 32 || s[a] == 9 || s[a] == 10 || s[a] == 13)) {
        a = a + 1;
    }
    while (b > a && (s[b - 1] == 32 || s[b - 1] == 9 || s[b - 1] == 10 || s[b - 1] == 13)) {
        b = b - 1;
    }
    if (a >= b) {
        return(0.0);
    }
    if (s[a] == 43) {
        a = a + 1;
    } else if (s[a] == 45) {
        sign = -1.0;
        a = a + 1;
    }
    if (b - a >= 2 && s[a] == 48 && (s[a + 1] == 120 || s[a + 1] == 88)) {
        i64 v = 0;
        i = a + 2;
        if (i >= b) {
            return(0.0);
        }
        while (i < b) {
            u64 d = 0;
            u8 c = s[i];
            if (c >= 48 && c <= 57) {
                d = (u64)(c - 48);
            } else if (c >= 97 && c <= 102) {
                d = (u64)(c - 87);
            } else if (c >= 65 && c <= 70) {
                d = (u64)(c - 55);
            } else {
                return(sign * (f64)v);
            }
            if (v > (9223372036854775807 - (i64)d) / 16) {
                v = 9223372036854775807;
            } else {
                v = v * 16 + (i64)d;
            }
            i = i + 1;
        }
        return(sign * (f64)v);
    }
    if (b - a > 1 && s[a] == 48) {
        u64 all_digit = 1;
        i = a;
        while (i < b) {
            if (s[i] < 48 || s[i] > 57) {
                all_digit = 0;
            }
            i = i + 1;
        }
        if (all_digit == 1) {
            i64 v = 0;
            i = a;
            while (i < b) {
                u8 c = s[i];
                if (c < 48 || c > 55) {
                    return(sign * (f64)v);
                }
                if (v > (9223372036854775807 - (i64)(c - 48)) / 8) {
                    v = 9223372036854775807;
                } else {
                    v = v * 8 + (i64)(c - 48);
                }
                i = i + 1;
            }
            return(sign * (f64)v);
        }
    }
    if (1) {
        f64 val = 0.0;
        if (parse_f64_full(s + a, b - a, val*adr) == 1) {
            return(sign * val);
        }
        return(0.0);
    }
}

fn sqrt_f2(f64 x) -> f64 {
    u64 eb = 0;
    f64 m = 0.0;
    f64 r = 0.0;
    i64 e = 0;
    u64 it = 0;
    if (x != x) {
        return(x);
    }
    if (x < 0.0) {
        return(0.0 / 0.0);
    }
    if (x == 0.0) {
        return(0.0);
    }
    if (is_inf_f(x) == 1) {
        return(x);
    }
    m = frexp2(x, eb*adr);
    e = (i64)eb;
    if ((e & 1) != 0) {
        m = m * 2.0;
        e = e - 1;
    }
    r = (m + 1.0) / 2.0;
    it = 0;
    while (it < 12) {
        r = (r + m / r) / 2.0;
        it = it + 1;
    }
    while (e > 0) {
        r = r * 2.0;
        e = e - 2;
    }
    while (e < 0) {
        r = r / 2.0;
        e = e + 2;
    }
    return(r);
}

fn sin_f2(f64 x) -> f64 {
    f64 twopi = 6.283185307179586;
    f64 k = floor_f(x / twopi + 0.5);
    f64 r = x - k * twopi;
    f64 term = r;
    f64 sum = r;
    f64 r2 = r * r;
    u64 i = 1;
    if (x != x) {
        return(x);
    }
    while (i < 16) {
        term = 0.0 - term * r2 / ((f64)(2 * i) * (f64)(2 * i + 1));
        sum = sum + term;
        i = i + 1;
    }
    return(sum);
}

fn cos_f2(f64 x) -> f64 {
    return(sin_f2(x + 1.5707963267948966));
}

fn now_secs2() -> i64 {
    u64 t = 0;
    sys_time(t*adr);
    return((i64)t);
}

fn arr_name_of(u64 node, u8* vals, u64 idx, u64 depth, u64* name_out*o) -> u64 {
    u64 kd = scratch_dyn(445 + depth * 2);
    if (expr_field(node, 0) == 2) {
        name_out = expr_field(node, 1);
        return(1);
    }
    db_clear(kd);
    v_text_of(vals + idx * 40, kd);
    db_append_ch(kd, 0);
    name_out = (u64)db_ptr(kd);
    return(1);
}

fn argnum(u8* vals, u64 nargs, u64 idx) -> f64 {
    if (idx < nargs) {
        return(v_num_of(vals + idx * 40));
    }
    return(0.0);
}

fn call_builtin(u8* name, u64 args_head, u64 nargs, u8* vals, u8* dst, u64 depth) -> u64 {
    u64 i = 0;
    u64 tb = dyn_new();
    u64 tb2 = dyn_new();
    u64 e = 0;
    if (eval_args_into(args_head, nargs, depth, vals) == 0) {
        return(0);
    }
    if (strcmp(name, "length") == 0) {
        if (nargs == 0) {
            field_get(0, vblock((depth + 1) * 3));
            db_clear(tb);
            v_text_of(vblock((depth + 1) * 3), tb);
            v_set_num(dst, (f64)utf8_decode(db_ptr(tb), db_len(tb)));
            utf8_free();
            return(1);
        }
        if (expr_field(args_head, 0) == 2) {
            u64 cidx = cell_find((u8*)expr_field(args_head, 1));
            if (cidx != 18446744073709551615 && load_u64_at((u8*)awk:vars_ptr, cidx * 8 + 1) == 1) {
                v_set_num(dst, (f64)load_u64_at((u8*)awk:vars_ptr, cidx * 8 + 7));
                return(1);
            }
        }
        v_text_of(vals, tb);
        v_set_num(dst, (f64)utf8_decode(db_ptr(tb), db_len(tb)));
        utf8_free();
        return(1);
    }
    if (strcmp(name, "substr") == 0) {
        u64 ncp = 0;
        u64 from = 0;
        u64 to = 0;
        i64 start = 1;
        db_clear(tb);
        if (nargs > 0) {
            v_text_of(vals, tb);
        }
        ncp = utf8_decode(db_ptr(tb), db_len(tb));
        if (nargs > 1) {
            start = sat_i64(v_num_of(vals + 40));
        }
        if (start < 1) {
            from = 0;
        } else {
            from = (u64)(start - 1);
        }
        if (from > ncp) {
            v_set_str(dst, "", 0);
            utf8_free();
            return(1);
        }
        if (nargs > 2) {
            i64 ln = sat_i64(v_num_of(vals + 80));
            if (ln < 0) {
                ln = 0;
            }
            to = from + (u64)ln;
            if (to > ncp) {
                to = ncp;
            }
        } else {
            to = ncp;
        }
        if (1) {
            u64 bs = load_u64_at((u8*)regex:dec_pos, from);
            u64 be = load_u64_at((u8*)regex:dec_pos, to);
            v_set_str(dst, db_ptr(tb) + bs, be - bs);
        }
        utf8_free();
        return(1);
    }
    if (strcmp(name, "index") == 0) {
        u64 hay_dyn = dyn_new();
        u64 nee_dyn = dyn_new();
        u64 hl = 0;
        u64 nl = 0;
        u64 found = 18446744073709551615;
        u64 p = 0;
        if (nargs > 0) {
            v_text_of(vals, hay_dyn);
        }
        if (nargs > 1) {
            v_text_of(vals + 40, nee_dyn);
        }
        hl = db_len(hay_dyn);
        nl = db_len(nee_dyn);
        if (nl == 0) {
            v_set_num(dst, 1.0);
            return(1);
        }
        while (p + nl <= hl) {
            if (memcmp(db_ptr(hay_dyn) + p, db_ptr(nee_dyn), nl) == 0) {
                found = p;
                break;
            }
            p = p + 1;
        }
        if (found == 18446744073709551615) {
            v_set_num(dst, 0.0);
            return(1);
        }
        v_set_num(dst, (f64)(utf8_decode(db_ptr(hay_dyn), found) + 1));
        utf8_free();
        return(1);
    }
    if (strcmp(name, "split") == 0) {
        u64 sep_dyn = dyn_new();
        u64 parts = 0;
        u64 nparts = 0;
        u64 arr_name = 0;
        if (nargs > 2) {
            if (expr_field(arg_node_at(args_head, 2), 0) == 5) {
                u64 nd = arg_node_at(args_head, 2);
                db_append(sep_dyn, (u8*)expr_field(nd, 1), expr_field(nd, 2));
            } else {
                v_text_of(vals + 80, sep_dyn);
            }
        } else {
            var_text("FS", sep_dyn);
        }
        db_clear(tb);
        if (nargs > 0) {
            v_text_of(vals, tb);
        }
        parts = split_text2(db_ptr(tb), db_len(tb), db_ptr(sep_dyn), db_len(sep_dyn));
        nparts = load_u64_at(parts, 0);
        if (nargs > 1) {
            arr_name_of(arg_node_at(args_head, 1), vals, 1, depth, arr_name*adr);
            fill_array_from_parts(arr_name, parts + 8, nparts);
        }
        v_set_num(dst, (f64)nparts);
        return(1);
    }
    if (strcmp(name, "patsplit") == 0) {
        return(call_patsplit(args_head, nargs, vals, dst, depth));
    }
    if (strcmp(name, "sub") == 0 || strcmp(name, "gsub") == 0) {
        return(call_sub(name, args_head, nargs, vals, dst, depth));
    }
    if (strcmp(name, "gensub") == 0) {
        u8 errb2[256];
        u64 pat_dyn = dyn_new();
        u64 repl_dyn = dyn_new();
        u64 how_dyn = dyn_new();
        u64 tgt_dyn = dyn_new();
        u64 outd = dyn_new();
        u64 h = 0;
        if (expr_field(args_head, 0) == 5) {
            db_append(pat_dyn, (u8*)expr_field(args_head, 1), expr_field(args_head, 2));
        } else if (nargs > 0) {
            v_text_of(vals, pat_dyn);
        }
        if (nargs > 1) {
            v_text_of(vals + 40, repl_dyn);
        }
        if (nargs > 2) {
            v_text_of(vals + 80, how_dyn);
        } else {
            db_append(how_dyn, "G", 1);
        }
        db_append_ch(how_dyn, 0);
        if (nargs > 3) {
            v_text_of(vals + 120, tgt_dyn);
        } else {
            field_get(0, vblock((depth + 1) * 3));
            v_text_of(vblock((depth + 1) * 3), tgt_dyn);
        }
        h = re_new(db_ptr(pat_dyn), db_len(pat_dyn), 1, errb2*adr, 256);
        if (h == 0) {
            set_err("invalid regex: ");
            append_err_str(errb2*adr);
            return(0);
        }
        gensub_all2(h, db_ptr(tgt_dyn), db_len(tgt_dyn), db_ptr(repl_dyn), db_len(repl_dyn), db_ptr(how_dyn), outd);
        v_set_str(dst, db_ptr(outd), db_len(outd));
        return(1);
    }
    if (strcmp(name, "match") == 0) {
        return(call_match(args_head, nargs, vals, dst, depth));
    }
    if (strcmp(name, "asort") == 0 || strcmp(name, "asorti") == 0) {
        return(call_asort(name, args_head, nargs, vals, dst, depth));
    }
    if (strcmp(name, "toupper") == 0) {
        db_clear(tb);
        if (nargs > 0) {
            v_text_of(vals, tb);
        }
        str_upper_into(tb);
        v_set_str(dst, db_ptr(tb), db_len(tb));
        return(1);
    }
    if (strcmp(name, "tolower") == 0) {
        db_clear(tb);
        if (nargs > 0) {
            v_text_of(vals, tb);
        }
        str_lower_into(tb);
        v_set_str(dst, db_ptr(tb), db_len(tb));
        return(1);
    }
    if (strcmp(name, "int") == 0) {
        v_set_num(dst, trunc_f(argnum(vals, nargs, 0)));
        return(1);
    }
    if (strcmp(name, "sqrt") == 0) {
        v_set_num(dst, sqrt_f2(argnum(vals, nargs, 0)));
        return(1);
    }
    if (strcmp(name, "exp") == 0) {
        v_set_num(dst, exp_f(argnum(vals, nargs, 0)));
        return(1);
    }
    if (strcmp(name, "log") == 0) {
        v_set_num(dst, log_f(argnum(vals, nargs, 0)));
        return(1);
    }
    if (strcmp(name, "sin") == 0) {
        v_set_num(dst, sin_f2(argnum(vals, nargs, 0)));
        return(1);
    }
    if (strcmp(name, "cos") == 0) {
        v_set_num(dst, cos_f2(argnum(vals, nargs, 0)));
        return(1);
    }
    if (strcmp(name, "atan2") == 0) {
        f64 yv = 0.0;
        f64 xv = 1.0;
        if (nargs > 0) {
            yv = v_num_of(vals);
        }
        if (nargs > 1) {
            xv = v_num_of(vals + 40);
        }
        v_set_num(dst, atan2_f(yv, xv));
        return(1);
    }
    if (strcmp(name, "rand") == 0) {
        awk:rng = awk:rng * 6364136223846793005 + 1;
        v_set_num(dst, (f64)(awk:rng >> 33) / 2147483648.0);
        return(1);
    }
    if (strcmp(name, "srand") == 0) {
        u64 seed = 0;
        if (nargs > 0) {
            seed = sat_u64(v_num_of(vals));
        } else {
            seed = (u64)now_secs2();
        }
        if (seed < 1) {
            seed = 1;
        }
        awk:rng = seed;
        v_set_num(dst, 0.0);
        return(1);
    }
    if (strcmp(name, "systime") == 0) {
        v_set_num(dst, (f64)now_secs2());
        return(1);
    }
    if (strcmp(name, "strftime") == 0) {
        i64 secs = 0;
        db_clear(tb);
        if (nargs > 0) {
            v_text_of(vals, tb);
        }
        if (nargs > 1) {
            secs = sat_i64(v_num_of(vals + 40));
        } else {
            secs = now_secs2();
        }
        format_time2(db_ptr(tb), db_len(tb), secs, awk:st_envp, tb2);
        v_set_str(dst, db_ptr(tb2), db_len(tb2));
        return(1);
    }
    if (strcmp(name, "mktime") == 0) {
        db_clear(tb);
        if (nargs > 0) {
            val_to_str(vals, tb);
        }
        v_set_num(dst, (f64)parse_mktime2(db_ptr(tb), db_len(tb), awk:st_envp));
        return(1);
    }
    if (strcmp(name, "system") == 0) {
        db_clear(tb);
        if (nargs > 0) {
            val_to_str(vals, tb);
        }
        v_set_num(dst, (f64)spawn_sfsh_status(db_ptr(tb), db_len(tb)));
        return(1);
    }
    if (strcmp(name, "getline") == 0) {
        v_set_num(dst, -1.0);
        return(1);
    }
    if (strcmp(name, "strtonum") == 0) {
        db_clear(tb);
        if (nargs > 0) {
            v_text_of(vals, tb);
        }
        v_set_num(dst, strtonum_gnu2(db_ptr(tb), db_len(tb)));
        return(1);
    }
    if (strcmp(name, "typeof") == 0) {
        if (nargs > 0 && expr_field(args_head, 0) == 2) {
            u64 cidx = cell_find((u8*)expr_field(args_head, 1));
            if (cidx == 18446744073709551615) {
                v_set_str(dst, "unassigned", 10);
                return(1);
            }
            if (load_u64_at((u8*)awk:vars_ptr, cidx * 8 + 1) == 1) {
                v_set_str(dst, "array", 5);
                return(1);
            }
            if (load_u64_at((u8*)awk:vars_ptr, cidx * 8 + 2) == 0) {
                v_set_str(dst, "number", 6);
                return(1);
            }
            v_set_str(dst, "string", 6);
            return(1);
        }
        if (nargs > 0) {
            if (load_u64_at(vals, 0) == 0) {
                v_set_str(dst, "number", 6);
            } else {
                v_set_str(dst, "string", 6);
            }
            return(1);
        }
        v_set_str(dst, "unassigned", 10);
        return(1);
    }
    if (strcmp(name, "isarray") == 0) {
        if (nargs > 0 && expr_field(args_head, 0) == 2) {
            u64 cidx = cell_find((u8*)expr_field(args_head, 1));
            if (cidx != 18446744073709551615 && load_u64_at((u8*)awk:vars_ptr, cidx * 8 + 1) == 1) {
                v_set_num(dst, 1.0);
                return(1);
            }
        }
        v_set_num(dst, 0.0);
        return(1);
    }
    v_set_str(dst, "", 0);
    return(1);
}

fn str_upper_into(u64 base) {
    u64 i = 0;
    u8* p = db_ptr(base);
    while (i < db_len(base)) {
        if (p[i] >= 97 && p[i] <= 122) {
            p[i] = (u8)(p[i] - 32);
        }
        i = i + 1;
    }
}

fn str_lower_into(u64 base) {
    u64 i = 0;
    u8* p = db_ptr(base);
    while (i < db_len(base)) {
        if (p[i] >= 65 && p[i] <= 90) {
            p[i] = (u8)(p[i] + 32);
        }
        i = i + 1;
    }
}

fn fill_array_from_parts(u64 arr_name, u64 parts, u64 nparts) {
    u64 cidx = arr_ensure(arr_name);
    u8* tmp = vblock(245);
    u64 i = 0;
    if (cidx == 18446744073709551615) {
        return;
    }
    store_u64_at((u8*)awk:vars_ptr, cidx * 8 + 7, 0);
    while (i < nparts) {
        u64 pp = load_u64_at((u8*)parts, i * 2);
        u64 pl = load_u64_at((u8*)parts, i * 2 + 1);
        u8 kb[32];
        utoa(i + 1, kb*adr);
        v_set_str(tmp, (u8*)pp, pl);
        arr_set_entry(cidx, kb*adr, strlen(kb*adr), tmp);
        i = i + 1;
    }
}

fn call_patsplit(u64 args_head, u64 nargs, u8* vals, u8* dst, u64 depth) -> u64 {
    u64 tb = dyn_new();
    u64 pat_dyn = dyn_new();
    u64 fields_out = malloc(1048576);
    u64 seps_out = malloc(1048576);
    u64 nfields = 0;
    u64 nseps = 0;
    u64 arr_name = 0;
    u64 seps_name = 0;
    u64 have_seps = 0;
    u8 errb2[256];
    u64 h = 0;
    u64 from = 0;
    u64 last_end = 0;
    u8* capsb = malloc(4096);
    if (nargs > 2) {
        if (expr_field(arg_node_at(args_head, 2), 0) == 5) {
            u64 nd = arg_node_at(args_head, 2);
            db_append(pat_dyn, (u8*)expr_field(nd, 1), expr_field(nd, 2));
        } else {
            v_text_of(vals + 80, pat_dyn);
        }
    } else {
        var_text("FPAT", pat_dyn);
    }
    if (nargs > 0) {
        v_text_of(vals, tb);
    }
    if (db_len(pat_dyn) > 0) {
        h = re_new(db_ptr(pat_dyn), db_len(pat_dyn), 1, errb2*adr, 256);
        if (h != 0) {
            while (from <= db_len(tb)) {
                u64 a = 0;
                u64 b = 0;
                if (re_find_at(h, db_ptr(tb), db_len(tb), from, capsb) == 0) {
                    break;
                }
                a = load_u64_at(capsb, 0);
                b = load_u64_at(capsb, 1);
                if (a == 18446744073709551615) {
                    break;
                }
                if (b <= a) {
                    if (from < db_len(tb)) {
                        from = from + utf8_charlen_at(db_ptr(tb), from, db_len(tb));
                    } else {
                        break;
                    }
                    continue;
                }
                store_u64_at(seps_out, nseps * 2, (u64)(db_ptr(tb) + last_end));
                store_u64_at(seps_out, nseps * 2 + 1, a - last_end);
                nseps = nseps + 1;
                store_u64_at(fields_out, nfields * 2, (u64)(db_ptr(tb) + a));
                store_u64_at(fields_out, nfields * 2 + 1, b - a);
                nfields = nfields + 1;
                last_end = b;
                from = b;
            }
            store_u64_at(seps_out, nseps * 2, (u64)(db_ptr(tb) + last_end));
            store_u64_at(seps_out, nseps * 2 + 1, db_len(tb) - last_end);
            nseps = nseps + 1;
        }
    }
    if (nargs > 1) {
        u64 parts = malloc(1048576);
        u64 i = 0;
        store_u64_at(parts, 0, nfields);
        while (i <= nfields) {
            store_u64_at(parts, 1 + i * 2, load_u64_at(fields_out, i * 2));
            store_u64_at(parts, 1 + i * 2 + 1, load_u64_at(fields_out, i * 2 + 1));
            i = i + 1;
        }
        arr_name_of(arg_node_at(args_head, 1), vals, 1, depth, arr_name*adr);
        fill_array_from_parts(arr_name, parts + 8, nfields);
    }
    if (nargs > 3) {
        have_seps = 1;
        if (expr_field(arg_node_at(args_head, 3), 0) == 2) {
            seps_name = expr_field(arg_node_at(args_head, 3), 1);
        } else {
            u64 kd = scratch_dyn(442 + depth * 2);
            db_clear(kd);
            v_text_of(vals + 120, kd);
            db_append_ch(kd, 0);
            seps_name = (u64)db_ptr(kd);
        }
        if (1) {
            u64 cidx = arr_ensure((u8*)seps_name);
            if (cidx != 18446744073709551615) {
                u8* tmp = vblock(246);
                u64 i = 0;
                store_u64_at((u8*)awk:vars_ptr, cidx * 8 + 7, 0);
                while (i < nseps) {
                    u8 kb[32];
                    utoa(i, kb*adr);
                    v_set_str(tmp, (u8*)load_u64_at(seps_out, i * 2), load_u64_at(seps_out, i * 2 + 1));
                    arr_set_entry(cidx, kb*adr, strlen(kb*adr), tmp);
                    i = i + 1;
                }
            }
        }
    }
    have_seps = have_seps;
    v_set_num(dst, (f64)nfields);
    return(1);
}

fn call_sub(u8* name, u64 args_head, u64 nargs, u8* vals, u8* dst, u64 depth) -> u64 {
    u8 errb2[256];
    u64 pat_dyn = dyn_new();
    u64 repl_dyn = dyn_new();
    u64 txt_dyn = dyn_new();
    u64 outd = dyn_new();
    u64 h = 0;
    u64 cnt = 0;
    u64 global = 0;
    if (strcmp(name, "gsub") == 0) {
        global = 1;
    }
    if (expr_field(args_head, 0) == 5) {
        db_append(pat_dyn, (u8*)expr_field(args_head, 1), expr_field(args_head, 2));
    } else if (nargs > 0) {
        v_text_of(vals, pat_dyn);
    }
    if (nargs > 1) {
        v_text_of(vals + 40, repl_dyn);
    }
    if (nargs > 2) {
        v_text_of(vals + 80, txt_dyn);
    } else {
        field_get(0, vblock((depth + 1) * 3));
        v_text_of(vblock((depth + 1) * 3), txt_dyn);
    }
    h = re_new(db_ptr(pat_dyn), db_len(pat_dyn), 1, errb2*adr, 256);
    if (h == 0) {
        set_err("invalid regex: ");
        append_err_str(errb2*adr);
        return(0);
    }
    cnt = substitute_all2(h, db_ptr(txt_dyn), db_len(txt_dyn), db_ptr(repl_dyn), db_len(repl_dyn), global, outd);
    if (nargs > 2) {
        u64 anode = arg_node_at(args_head, 2);
        if (expr_field(anode, 0) == 2) {
            u8* tb = vblock((depth + 1) * 3 + 1);
            v_set_str(tb, db_ptr(outd), db_len(outd));
            set_cell((u8*)expr_field(anode, 1), tb);
        } else if (expr_field(anode, 0) == 3) {
            u64 tmp2 = vblock((depth + 1) * 3 + 2);
            u64 findex = 0;
            if (eval_expr(expr_field(anode, 1), tmp2, depth + 1) == 0) {
                return(0);
            }
            if (v_num_of(tmp2) < 0.0) {
                findex = 0;
            } else {
                findex = (u64)sat_i64(v_num_of(tmp2));
            }
            set_field_bytes(findex, db_ptr(outd), db_len(outd));
        } else {
            set_field_bytes(0, db_ptr(outd), db_len(outd));
        }
    } else {
        set_field_bytes(0, db_ptr(outd), db_len(outd));
    }
    v_set_num(dst, (f64)cnt);
    return(1);
}

fn call_match(u64 args_head, u64 nargs, u8* vals, u8* dst, u64 depth) -> u64 {
    u8 errb2[256];
    u64 s_dyn = dyn_new();
    u64 pat_dyn = dyn_new();
    u8* capsb = malloc(65536);
    u64 h = 0;
    u64 ngroups = 0;
    u64 found = 0;
    if (nargs > 0) {
        v_text_of(vals, s_dyn);
    }
    if (nargs > 1) {
        if (expr_field(arg_node_at(args_head, 1), 0) == 5) {
            u64 nd = arg_node_at(args_head, 1);
            db_append(pat_dyn, (u8*)expr_field(nd, 1), expr_field(nd, 2));
        } else {
            v_text_of(vals + 40, pat_dyn);
        }
    }
    h = re_new(db_ptr(pat_dyn), db_len(pat_dyn), 1, errb2*adr, 256);
    if (h == 0) {
        set_err("invalid regex: ");
        append_err_str(errb2*adr);
        return(0);
    }
    ngroups = load_u64_at((u8*)h, 2);
    found = re_find_at(h, db_ptr(s_dyn), db_len(s_dyn), 0, capsb);
    if (found == 1) {
        u64 a = load_u64_at(capsb, 0);
        u64 b = load_u64_at(capsb, 1);
        u64 start = 0;
        u64 mlen = 0;
        u8* tb = vblock(247);
        start = utf8_decode(db_ptr(s_dyn), a) + 1;
        utf8_free();
        mlen = utf8_decode(db_ptr(s_dyn) + a, b - a);
        utf8_free();
        v_set_num(tb, (f64)start);
        set_cell_direct("RSTART", tb);
        v_set_num(tb, (f64)mlen);
        set_cell_direct("RLENGTH", tb);
        if (nargs > 2) {
            u64 arr_name = 0;
            u64 cidx = 0;
            if (expr_field(arg_node_at(args_head, 2), 0) == 2) {
                arr_name = expr_field(arg_node_at(args_head, 2), 1);
            } else {
                u64 kd = scratch_dyn(443 + depth * 2);
                db_clear(kd);
                v_text_of(vals + 80, kd);
                db_append_ch(kd, 0);
                arr_name = (u64)db_ptr(kd);
            }
            cidx = cell_find((u8*)arr_name);
            if (cidx == 18446744073709551615) {
                cidx = cell_new(str_dup8((u8*)arr_name, strlen((u8*)arr_name)));
            }
            store_u64_at((u8*)awk:vars_ptr, cidx * 8 + 1, 1);
            if (load_u64_at((u8*)awk:vars_ptr, cidx * 8 + 6) == 0) {
                store_u64_at((u8*)awk:vars_ptr, cidx * 8 + 6, (u64)malloc(4096));
            }
            store_u64_at((u8*)awk:vars_ptr, cidx * 8 + 7, 0);
            if (1) {
                u64 gi = 0;
                while (gi <= ngroups) {
                    u64 ga = load_u64_at(capsb, gi * 2);
                    u64 gb = load_u64_at(capsb, gi * 2 + 1);
                    if (ga != 18446744073709551615) {
                        u8 kb[32];
                        utoa(gi, kb*adr);
                        v_set_str(tb, db_ptr(s_dyn) + ga, gb - ga);
                        arr_set_entry(cidx, kb*adr, strlen(kb*adr), tb);
                    }
                    gi = gi + 1;
                }
            }
        }
        v_set_num(dst, (f64)start);
        return(1);
    }
    if (1) {
        u8* tb = vblock(247);
        v_set_num(tb, 0.0);
        set_cell_direct("RSTART", tb);
        v_set_num(tb, -1.0);
        set_cell_direct("RLENGTH", tb);
    }
    if (nargs > 2) {
        u64 arr_name = 0;
        u64 cidx = 0;
        if (expr_field(arg_node_at(args_head, 2), 0) == 2) {
            arr_name = expr_field(arg_node_at(args_head, 2), 1);
        } else {
            u64 kd = scratch_dyn(444 + depth * 2);
            db_clear(kd);
            v_text_of(vals + 80, kd);
            db_append_ch(kd, 0);
            arr_name = (u64)db_ptr(kd);
        }
        cidx = cell_find((u8*)arr_name);
        if (cidx == 18446744073709551615) {
            cidx = cell_new(str_dup8((u8*)arr_name, strlen((u8*)arr_name)));
        }
        store_u64_at((u8*)awk:vars_ptr, cidx * 8 + 1, 1);
        if (load_u64_at((u8*)awk:vars_ptr, cidx * 8 + 6) == 0) {
            store_u64_at((u8*)awk:vars_ptr, cidx * 8 + 6, (u64)malloc(4096));
        }
        store_u64_at((u8*)awk:vars_ptr, cidx * 8 + 7, 0);
    }
    v_set_num(dst, 0.0);
    return(1);
}

fn call_asort(u8* name, u64 args_head, u64 nargs, u8* vals, u8* dst, u64 depth) -> u64 {
    u64 src_name = 0;
    u64 dest_name = 0;
    u64 has_dest = 0;
    u64 is_asorti = 0;
    u8* items = null;
    u64 nitems = 0;
    u64 i = 0;
    u64 j = 0;
    u64 cidx = 0;
    if (strcmp(name, "asorti") == 0) {
        is_asorti = 1;
    }
    if (nargs > 0) {
        if (expr_field(args_head, 0) == 2) {
            src_name = expr_field(args_head, 1);
        } else {
            u64 kd = scratch_dyn(445 + depth * 2);
            db_clear(kd);
            v_text_of(vals, kd);
            db_append_ch(kd, 0);
            src_name = (u64)db_ptr(kd);
        }
    }
    if (nargs > 1) {
        u64 anode = arg_node_at(args_head, 1);
        if (expr_field(anode, 0) == 2) {
            dest_name = expr_field(anode, 1);
            has_dest = 1;
        } else {
            u64 kd = scratch_dyn(446 + depth * 2);
            db_clear(kd);
            v_text_of(vals + 40, kd);
            if (db_len(kd) > 0) {
                db_append_ch(kd, 0);
                dest_name = (u64)db_ptr(kd);
                has_dest = 1;
            }
        }
    }
    if (has_dest == 0) {
        dest_name = src_name;
    }
    cidx = cell_find((u8*)src_name);
    items = malloc(1048576);
    if (items == null) {
        v_set_num(dst, 0.0);
        return(1);
    }
    if (cidx != 18446744073709551615 && load_u64_at((u8*)awk:vars_ptr, cidx * 8 + 1) == 1) {
        u8* arr = (u8*)load_u64_at((u8*)awk:vars_ptr, cidx * 8 + 6);
        u64 n = load_u64_at((u8*)awk:vars_ptr, cidx * 8 + 7);
        i = 0;
        while (i < n) {
            u8* vb = malloc(40);
            if (load_u64_at(arr, i * 6 + 2) == 0) {
                v_set_num(vb, load_f64_at(arr, i * 6 + 3));
            } else {
                v_set_str(vb, (u8*)load_u64_at(arr, i * 6 + 4), load_u64_at(arr, i * 6 + 5));
            }
            store_u64_at(items, nitems * 3, (u64)str_dup8((u8*)load_u64_at(arr, i * 6), load_u64_at(arr, i * 6 + 1)));
            store_u64_at(items, nitems * 3 + 1, (u64)vb);
            if (1) {
                u64 sd = dyn_new();
                if (is_asorti == 1) {
                    db_append(sd, (u8*)load_u64_at(arr, i * 6), load_u64_at(arr, i * 6 + 1));
                } else {
                    val_to_str(vb, sd);
                }
                db_append_ch(sd, 0);
                store_u64_at(items, nitems * 3 + 2, (u64)db_ptr(sd));
            }
            nitems = nitems + 1;
            i = i + 1;
        }
    }
    i = 1;
    while (i < nitems) {
        u64 curk = load_u64_at(items, i * 3);
        u64 curv = load_u64_at(items, i * 3 + 1);
        u64 curs = load_u64_at(items, i * 3 + 2);
        j = i;
        while (j > 0 && strcmp((u8*)load_u64_at(items, (j - 1) * 3 + 2), (u8*)curs) > 0) {
            store_u64_at(items, j * 3, load_u64_at(items, (j - 1) * 3));
            store_u64_at(items, j * 3 + 1, load_u64_at(items, (j - 1) * 3 + 1));
            store_u64_at(items, j * 3 + 2, load_u64_at(items, (j - 1) * 3 + 2));
            j = j - 1;
        }
        store_u64_at(items, j * 3, curk);
        store_u64_at(items, j * 3 + 1, curv);
        store_u64_at(items, j * 3 + 2, curs);
        i = i + 1;
    }
    if (1) {
        u64 dcidx = arr_ensure((u8*)dest_name);
        if (dcidx != 18446744073709551615) {
            u8* tmp = vblock(246);
            u64 kb[32];
            store_u64_at((u8*)awk:vars_ptr, dcidx * 8 + 7, 0);
            i = 0;
            while (i < nitems) {
                utoa(i + 1, (u8*)kb);
                if (is_asorti == 1) {
                    v_set_str(tmp, (u8*)load_u64_at(items, i * 3), strlen((u8*)load_u64_at(items, i * 3)));
                } else {
                    v_copy(tmp, (u8*)load_u64_at(items, i * 3 + 1));
                }
                arr_set_entry(dcidx, (u8*)kb, strlen((u8*)kb), tmp);
                i = i + 1;
            }
        }
    }
    v_set_num(dst, (f64)nitems);
    return(1);
}

fn io_err_str(u64 e, u8* buf) {
    u8* es = strerror(e);
    u64 o = 0;
    u64 i = 0;
    u8 nb[32];
    u8* mid = null;
    while (es[i] != 0) {
        buf[o] = es[i];
        o = o + 1;
        i = i + 1;
    }
    mid = " (os error ";
    i = 0;
    while (mid[i] != 0) {
        buf[o] = mid[i];
        o = o + 1;
        i = i + 1;
    }
    utoa(e, nb*adr);
    i = 0;
    while (nb[i] != 0) {
        buf[o] = nb[i];
        o = o + 1;
        i = i + 1;
    }
    buf[o] = 41;
    o = o + 1;
    buf[o] = 0;
}



// ---------- evaluator ----------
fn eval_expr(u64 node, u8* dst, u64 depth) -> u64 {
    u64 kind = expr_field(node, 0);
    u8* t0 = vblock((depth + 1) * 3);
    u8* t1 = vblock((depth + 1) * 3 + 1);
    u64 op = 0;
    u64 a = 0;
    u64 b = 0;
    u64 c = 0;
    if (kind == 0) {
        v_set_num(dst, load_f64_at((u8*)awk:pool_ptr, node * 8 + 1));
        return(1);
    }
    if (kind == 1) {
        v_set_str(dst, (u8*)expr_field(node, 1), expr_field(node, 2));
        return(1);
    }
    if (kind == 2) {
        cell_get_val((u8*)expr_field(node, 1), dst);
        return(1);
    }
    if (kind == 3) {
        i64 nn = 0;
        if (eval_expr(expr_field(node, 1), t0, depth + 1) == 0) {
            return(0);
        }
        nn = sat_i64(v_num_of(t0));
        if (nn < 0) {
            v_set_str(dst, "", 0);
            return(1);
        }
        field_get((u64)nn, dst);
        return(1);
    }
    if (kind == 4) {
        u64 kd = scratch_dyn(430 + depth * 2);
        db_clear(kd);
        if (eval_subscript2(expr_field(node, 2), kd, depth + 1) == 0) {
            return(0);
        }
        arr_get_val((u8*)expr_field(node, 1), db_ptr(kd), db_len(kd), dst);
        return(1);
    }
    if (kind == 5) {
        u64 tb = scratch_dyn(431 + depth * 2);
        u8 errb2[256];
        u64 h = 0;
        db_clear(tb);
        field_get(0, t0);
        v_text_of(t0, tb);
        h = re_new((u8*)expr_field(node, 1), expr_field(node, 2), 1, errb2*adr, 256);
        if (h == 0) {
            set_err("invalid regex: ");
            append_err_str(errb2*adr);
            return(0);
        }
        if (re_is_match(h, db_ptr(tb), db_len(tb)) == 1) {
            v_set_num(dst, 1.0);
        } else {
            v_set_num(dst, 0.0);
        }
        return(1);
    }
    if (kind == 6) {
        op = expr_field(node, 1);
        if (eval_expr(expr_field(node, 2), t0, depth + 1) == 0) {
            return(0);
        }
        if (op == 45) {
            v_set_num(dst, 0.0 - v_num_of(t0));
        } else if (op == 43) {
            v_set_num(dst, v_num_of(t0));
        } else if (op == 33) {
            if (v_truthy(t0) == 1) {
                v_set_num(dst, 0.0);
            } else {
                v_set_num(dst, 1.0);
            }
        } else {
            v_copy(dst, t0);
        }
        return(1);
    }
    if (kind == 9) {
        if (eval_expr(expr_field(node, 1), t0, depth + 1) == 0) {
            return(0);
        }
        if (v_truthy(t0) == 1) {
            return(eval_expr(expr_field(node, 2), dst, depth + 1));
        }
        return(eval_expr(expr_field(node, 3), dst, depth + 1));
    }
    if (kind == 11) {
        u64 kd = scratch_dyn(432 + depth * 2);
        u64 idx = 0;
        db_clear(kd);
        if (eval_subscript2(expr_field(node, 1), kd, depth + 1) == 0) {
            return(0);
        }
        idx = cell_find((u8*)expr_field(node, 2));
        if (idx != 18446744073709551615 && load_u64_at((u8*)awk:vars_ptr, idx * 8 + 1) == 1) {
            if (arr_find_entry(idx, db_ptr(kd), db_len(kd)) != 18446744073709551615) {
                v_set_num(dst, 1.0);
                return(1);
            }
        }
        v_set_num(dst, 0.0);
        return(1);
    }
    if (kind == 12) {
        i64 delta = (i64)expr_field(node, 3);
        f64 nv = 0.0;
        if (eval_expr(expr_field(node, 1), t0, depth + 1) == 0) {
            return(0);
        }
        nv = v_num_of(t0) + (f64)delta;
        v_copy(dst, t0);
        v_set_num(t1, nv);
        if (assign_target(expr_field(node, 1), t1, depth + 1) == 0) {
            return(0);
        }
        return(1);
    }
    if (kind == 13) {
        return(eval_getline2(expr_field(node, 1), expr_field(node, 2), expr_field(node, 3), dst, depth));
    }
    if (kind == 10) {
        return(call_function((u8*)expr_field(node, 1), expr_field(node, 2), dst, depth));
    }
    if (kind == 8) {
        op = expr_field(node, 1);
        a = expr_field(node, 2);
        b = expr_field(node, 3);
        if (eval_expr(b, t0, depth + 1) == 0) {
            return(0);
        }
        if (eval_expr(a, t1, depth + 1) == 0) {
            return(0);
        }
        if (op == 61) {
            v_copy(dst, t0);
        } else if (op == 43) {
            v_set_num(dst, v_num_of(t1) + v_num_of(t0));
        } else if (op == 45) {
            v_set_num(dst, v_num_of(t1) - v_num_of(t0));
        } else if (op == 42) {
            v_set_num(dst, v_num_of(t1) * v_num_of(t0));
        } else if (op == 47) {
            v_set_num(dst, div_or_fatal2(v_num_of(t1), v_num_of(t0), "/="));
        } else if (op == 37) {
            v_set_num(dst, div_or_fatal2(v_num_of(t1), v_num_of(t0), "%="));
        } else if (op == 94) {
            v_set_num(dst, pow_f(v_num_of(t1), v_num_of(t0)));
        } else {
            v_copy(dst, t0);
        }
        return(assign_target(a, dst, depth + 1));
    }
    if (kind == 7) {
        op = expr_field(node, 1);
        a = expr_field(node, 2);
        b = expr_field(node, 3);
        if (op == 32) {
            u64 da = scratch_dyn(433 + depth * 2);
            u64 db2 = scratch_dyn(434 + depth * 2);
            if (eval_expr(a, t0, depth + 1) == 0) {
                return(0);
            }
            if (eval_expr(b, t1, depth + 1) == 0) {
                return(0);
            }
            db_clear(da);
            db_clear(db2);
            val_to_str(t0, da);
            val_to_str(t1, db2);
            v_set_str(dst, db_ptr(da), db_len(da));
            v_append_str(dst, db_ptr(db2), db_len(db2));
            return(1);
        }
        if (op == 126 || op == 78) {
            u64 ta = scratch_dyn(435 + depth * 2);
            u8* pat = null;
            u64 plen = 0;
            u8 errb2[256];
            u64 h = 0;
            u64 hit = 0;
            db_clear(ta);
            if (eval_expr(a, t0, depth + 1) == 0) {
                return(0);
            }
            v_text_of(t0, ta);
            if (expr_field(b, 0) == 5) {
                pat = (u8*)expr_field(b, 1);
                plen = expr_field(b, 2);
            } else {
                u64 tb2 = scratch_dyn(436 + depth * 2);
                db_clear(tb2);
                if (eval_expr(b, t1, depth + 1) == 0) {
                    return(0);
                }
                v_text_of(t1, tb2);
                pat = db_ptr(tb2);
                plen = db_len(tb2);
            }
            h = re_new(pat, plen, 1, errb2*adr, 256);
            if (h == 0) {
                set_err("invalid regex: ");
                append_err_str(errb2*adr);
                return(0);
            }
            hit = re_is_match(h, db_ptr(ta), db_len(ta));
            if ((op == 126) == (hit == 1)) {
                v_set_num(dst, 1.0);
            } else {
                v_set_num(dst, 0.0);
            }
            return(1);
        }
        if (eval_expr(a, t0, depth + 1) == 0) {
            return(0);
        }
        if (eval_expr(b, t1, depth + 1) == 0) {
            return(0);
        }
        c = c;
        if (op == 43) {
            v_set_num(dst, v_num_of(t0) + v_num_of(t1));
        } else if (op == 45) {
            v_set_num(dst, v_num_of(t0) - v_num_of(t1));
        } else if (op == 42) {
            v_set_num(dst, v_num_of(t0) * v_num_of(t1));
        } else if (op == 47) {
            v_set_num(dst, div_or_fatal2(v_num_of(t0), v_num_of(t1), "/"));
        } else if (op == 37) {
            v_set_num(dst, div_or_fatal2(v_num_of(t0), v_num_of(t1), "%"));
        } else if (op == 94) {
            v_set_num(dst, pow_f(v_num_of(t0), v_num_of(t1)));
        } else if (op == 38) {
            if (v_truthy(t0) == 1 && v_truthy(t1) == 1) {
                v_set_num(dst, 1.0);
            } else {
                v_set_num(dst, 0.0);
            }
        } else if (op == 124) {
            if (v_truthy(t0) == 1 || v_truthy(t1) == 1) {
                v_set_num(dst, 1.0);
            } else {
                v_set_num(dst, 0.0);
            }
        } else if (op == 60) {
            if (cmp_ord(t0, t1) < 0) {
                v_set_num(dst, 1.0);
            } else {
                v_set_num(dst, 0.0);
            }
        } else if (op == 108) {
            if (cmp_ord(t0, t1) <= 0) {
                v_set_num(dst, 1.0);
            } else {
                v_set_num(dst, 0.0);
            }
        } else if (op == 62) {
            if (cmp_ord(t0, t1) > 0) {
                v_set_num(dst, 1.0);
            } else {
                v_set_num(dst, 0.0);
            }
        } else if (op == 103) {
            if (cmp_ord(t0, t1) >= 0) {
                v_set_num(dst, 1.0);
            } else {
                v_set_num(dst, 0.0);
            }
        } else if (op == 61) {
            if (cmp_eq2(t0, t1) == 1) {
                v_set_num(dst, 1.0);
            } else {
                v_set_num(dst, 0.0);
            }
        } else if (op == 110) {
            if (cmp_eq2(t0, t1) == 0) {
                v_set_num(dst, 1.0);
            } else {
                v_set_num(dst, 0.0);
            }
        } else {
            v_set_num(dst, 0.0);
        }
        return(1);
    }
    v_set_str(dst, "", 0);
    return(1);
}

fn append_err_str(u8* s) {
    u64 o = strlen(awk:errmsg*adr);
    u64 i = 0;
    while (s[i] != 0 && o < 500) {
        awk:errmsg[o] = s[i];
        o = o + 1;
        i = i + 1;
    }
    awk:errmsg[o] = 0;
}

fn count_args(u64 head) -> u64 {
    u64 n = 0;
    u64 cur = head;
    while (cur != 18446744073709551615) {
        n = n + 1;
        cur = expr_field(cur, 5);
    }
    return(n);
}

fn arg_node_at(u64 head, u64 idx) -> u64 {
    u64 cur = head;
    u64 i = 0;
    while (cur != 18446744073709551615 && i < idx) {
        cur = expr_field(cur, 5);
        i = i + 1;
    }
    return(cur);
}

fn funcs_find(u8* name) -> u64 {
    u64 i = 0;
    while (i < awk:rules_len) {
        u8* rn = (u8*)awk:rules_ptr;
        if (load_u64_at(rn, i * 5) == 4 && strcmp((u8*)load_u64_at(rn, i * 5 + 1), name) == 0) {
            return(i);
        }
        i = i + 1;
    }
    return(18446744073709551615);
}

fn eval_args_into(u64 head, u64 nargs, u64 depth, u8* vals) -> u64 {
    u64 cur = head;
    u64 i = 0;
    while (i < nargs) {
        if (eval_expr(cur, vals + i * 40, depth + 1) == 0) {
            return(0);
        }
        cur = expr_field(cur, 5);
        i = i + 1;
    }
    return(1);
}

fn call_function(u8* name, u64 args_head, u8* dst, u64 depth) -> u64 {
    u64 nargs = count_args(args_head);
    u8* vals = malloc(nargs * 40 + 64);
    u64 ri = 0;
    u64 fi = 0;
    u8* tmp = null;
    if (vals == null) {
        v_set_str(dst, "", 0);
        return(1);
    }
    if (strcmp(name, "__printf") == 0 || strcmp(name, "sprintf") == 0) {
        u64 is_sprintf = 0;
        u64 fmt_dyn = dyn_new();
        u64 out_dyn = dyn_new();
        if (strcmp(name, "sprintf") == 0) {
            is_sprintf = 1;
        }
        if (eval_args_into(args_head, nargs, depth, vals) == 0) {
            return(0);
        }
        if (nargs == 0) {
            v_set_str(dst, "", 0);
            return(1);
        }
        v_text_of(vals, fmt_dyn);
        if (nargs > 1) {
            format_printf2(db_ptr(fmt_dyn), db_len(fmt_dyn), vals + 40, nargs - 1, out_dyn);
        }
        if (is_sprintf == 1) {
            v_set_str(dst, db_ptr(out_dyn), db_len(out_dyn));
            return(1);
        }
        out_append(db_ptr(out_dyn), db_len(out_dyn));
        v_set_num(dst, (f64)db_len(out_dyn));
        return(1);
    }
    if (strcmp(name, "close") == 0) {
        u64 nd = dyn_new();
        i64 code = -1;
        db_clear(nd);
        if (nargs > 0) {
            if (eval_expr(args_head, vblock((depth + 1) * 3), depth + 1) == 0) {
                return(0);
            }
            v_text_of(vblock((depth + 1) * 3), nd);
        }
        code = close_file2(db_ptr(nd), db_len(nd));
        v_set_num(dst, (f64)code);
        return(1);
    }
    fi = funcs_find(name);
    if (fi != 18446744073709551615) {
        u8* rn = (u8*)awk:rules_ptr;
        u8* params = (u8*)load_u64_at(rn, fi * 5 + 3);
        u64 nparams = load_u64_at(rn, fi * 5 + 4);
        u64 body = load_u64_at(rn, fi * 5 + 2);
        u8* snaps = malloc(nparams * 8 + 8);
        u8* vsave = malloc(163840);
        u8* resultv = malloc(40);
        u64 pi = 0;
        u64 saved_flow = 0;
        if (snaps == null) {
            v_set_str(dst, "", 0);
            return(1);
        }
        while (pi < nparams) {
            u8* pname = (u8*)load_u64_at(params, pi);
            u64 cidx = cell_find(pname);
            if (cidx != 18446744073709551615) {
                store_u64_at(snaps, pi, (u64)cell_snapshot(cidx));
            } else {
                store_u64_at(snaps, pi, 0);
            }
            pi = pi + 1;
        }
        pi = 0;
        while (pi < nparams) {
            u8* pname = (u8*)load_u64_at(params, pi);
            tmp = vblock((depth + 1) * 3);
            if (pi < nargs) {
                u64 anode = arg_node_at(args_head, pi);
                if (eval_expr(anode, tmp, depth + 1) == 0) {
                    return(0);
                }
                set_cell_direct(pname, tmp);
            } else {
                v_set_str(tmp, "", 0);
                set_cell_direct(pname, tmp);
            }
            pi = pi + 1;
        }
        // Statement evaluation inside the body restarts at depth 0 and
        // would clobber the caller's vpool temps (recursion broke).
        // Snapshot the whole pool across the body call.
        memcpy(vsave, (u8*)awkval:vpool, 163840);
        exec_block(body);
        if (awk:flow_kind == 6) {
            v_copy(resultv, (u8*)awk:flow_val);
        }
        memcpy((u8*)awkval:vpool, vsave, 163840);
        if (awk:flow_kind == 6) {
            v_copy(dst, resultv);
        } else {
            v_set_str(dst, "", 0);
        }
        saved_flow = awk:flow_kind;
        saved_flow = saved_flow;
        pi = 0;
        while (pi < nparams) {
            u8* pname = (u8*)load_u64_at(params, pi);
            u8* snap = (u8*)load_u64_at(snaps, pi);
            if (snap == null) {
                remove_cell(pname);
            } else {
                cell_restore(pname, snap);
            }
            pi = pi + 1;
        }
        awk:flow_kind = 0;
        awk:flow_code = 0;
        return(1);
    }
    return(call_builtin(name, args_head, nargs, vals, dst, depth));
}

fn remove_cell(u8* name) {
    u64 idx = cell_find(name);
    u64 i = 0;
    if (idx == 18446744073709551615) {
        return;
    }
    i = idx;
    while (i + 1 < awk:vars_len) {
        memcpy((u8*)awk:vars_ptr + i * 64, (u8*)awk:vars_ptr + (i + 1) * 64, 64);
        i = i + 1;
    }
    awk:vars_len = awk:vars_len - 1;
}

fn close_file2(u8* name, u64 nlen) -> i64 {
    u64 i = 0;
    u64 found = 18446744073709551615;
    u64 found_kind = 0;
    u64 pid = 0;
    while (i < awk:getline_len) {
        u8* k = (u8*)load_u64_at((u8*)awk:getline_ptr, i * 5);
        u64 kl = load_u64_at((u8*)awk:getline_ptr, i * 5 + 1);
        if ((kl == nlen && memcmp(k, name, nlen) == 0) || (kl == nlen + 1 && k[0] == 124 && memcmp(k + 1, name, nlen) == 0)) {
            u64 j = i;
            while (j + 1 < awk:getline_len) {
                memcpy((u8*)awk:getline_ptr + j * 40, (u8*)awk:getline_ptr + (j + 1) * 40, 40);
                j = j + 1;
            }
            awk:getline_len = awk:getline_len - 1;
            continue;
        }
        i = i + 1;
    }
    i = 0;
    while (i < awk:redirf_len) {
        if (strcmp((u8*)load_u64_at((u8*)awk:redirf_ptr, i * 2), (u8*)name) == 0) {
            found = i;
            found_kind = 1;
            break;
        }
        i = i + 1;
    }
    if (found_kind == 1) {
        sys_close(load_u64_at((u8*)awk:redirf_ptr, found * 2 + 1));
        remove_pair(awk:redirf_ptr*adr, awk:redirf_len*adr, found, 2);
        return(0);
    }
    i = 0;
    while (i < awk:redirp_len) {
        if (strcmp((u8*)load_u64_at((u8*)awk:redirp_ptr, i * 3), (u8*)name) == 0) {
            found = i;
            found_kind = 2;
            break;
        }
        i = i + 1;
    }
    if (found_kind == 2) {
        u32 status = 0;
        u64 r = 0;
        pid = load_u64_at((u8*)awk:redirp_ptr, found * 3 + 1);
        sys_close(load_u64_at((u8*)awk:redirp_ptr, found * 3 + 2));
        remove_pair(awk:redirp_ptr*adr, awk:redirp_len*adr, found, 3);
        r = sys_wait4(pid, status*adr, 0, 0);
        if (syscall_error(r) == 1) {
            return(-1);
        }
        if ((status & 127) == 0) {
            return((i64)((status >> 8) & 255));
        }
        return(127);
    }
    return(-1);
}

fn remove_pair(u8* arr_addr, u8* len_addr, u64 idx, u64 stride_words) {
    u8* arr = (u8*)load_u64_at(arr_addr, 0);
    u64 len = load_u64_at(len_addr, 0);
    u64 j = idx;
    while (j + 1 < len) {
        memcpy(arr + j * stride_words * 8, arr + (j + 1) * stride_words * 8, stride_words * 8);
        j = j + 1;
    }
    store_u64_at(len_addr, 0, len - 1);
}

fn flush_redirs2() {
    u64 i = 0;
    while (i < awk:redirf_len) {
        sys_close(load_u64_at((u8*)awk:redirf_ptr, i * 2 + 1));
        i = i + 1;
    }
    awk:redirf_len = 0;
    i = 0;
    while (i < awk:redirp_len) {
        u32 status = 0;
        sys_close(load_u64_at((u8*)awk:redirp_ptr, i * 3 + 2));
        sys_wait4(load_u64_at((u8*)awk:redirp_ptr, i * 3 + 1), status*adr, 0, 0);
        i = i + 1;
    }
    awk:redirp_len = 0;
}

fn write_redirected2(u64 redir_node, u8* line, u64 llen, u8* ors, u64 olen, u64 depth) -> u64 {
    u64 kind = 0;
    u64 expr = 0;
    u8* tmp = vblock((depth + 1) * 3);
    u64 nd = dyn_new();
    u8 eb[160];
    u64 i = 0;
    u64 found = 18446744073709551615;
    u64 fd = 0;
    u64 pid = 0;
    u8 opipe[8];
    u8 epipe[8];
    u64 orfd = 0;
    u64 owfd = 0;
    u64 erfd = 0;
    u64 ewfd = 0;
    u8 ebuf[8];
    u64 got = 0;
    if (redir_node == 18446744073709551615) {
        out_append(line, llen);
        out_append(ors, olen);
        return(1);
    }
    kind = stmt_field(redir_node, 1);
    expr = stmt_field(redir_node, 2);
    if (eval_expr(expr, tmp, depth + 1) == 0) {
        return(0);
    }
    v_text_of(tmp, nd);
    db_append_ch(nd, 0);
    if (kind == 1 || kind == 0) {
        while (i < awk:redirf_len) {
            if (strcmp((u8*)load_u64_at((u8*)awk:redirf_ptr, i * 2), db_ptr(nd)) == 0) {
                found = i;
                break;
            }
            i = i + 1;
        }
        if (found == 18446744073709551615) {
            u64 flags = 577;
            if (kind == 1) {
                flags = 1089;
            }
            fd = sys_open(db_ptr(nd), flags, 438);
            if (syscall_error(fd) == 1) {
                io_err_str(0 - fd, eb*adr);
                set_err(db_ptr(nd));
                append_err_str(": ");
                append_err_str(eb*adr);
                return(0);
            }
            if (awk:redirf_len >= awk:redirf_cap) {
                u64 nb = grow_arr((u8*)awk:redirf_ptr, awk:redirf_cap, awk:redirf_len + 1, 16);
                awk:redirf_ptr = nb;
                awk:redirf_cap = awk:redirf_cap * 2;
            }
            found = awk:redirf_len;
            store_u64_at((u8*)awk:redirf_ptr, found * 2, (u64)str_dup8(db_ptr(nd), db_len(nd) - 1));
            store_u64_at((u8*)awk:redirf_ptr, found * 2 + 1, fd);
            awk:redirf_len = found + 1;
        }
        fd = load_u64_at((u8*)awk:redirf_ptr, found * 2 + 1);
        if (write_all_fd(fd, line, llen) == 0 || write_all_fd(fd, ors, olen) == 0) {
            io_err_str(5, eb*adr);
            set_err(eb*adr);
            return(0);
        }
        return(1);
    }
    while (i < awk:redirp_len) {
        if (strcmp((u8*)load_u64_at((u8*)awk:redirp_ptr, i * 3), db_ptr(nd)) == 0) {
            found = i;
            break;
        }
        i = i + 1;
    }
    if (found == 18446744073709551615) {
        u64 execut = 0;
        execut = execut;
        if (syscall_error(sys_pipe2(opipe*adr, 524288)) == 1) {
            io_err_str(12, eb*adr);
            set_err(db_ptr(nd));
            append_err_str(": ");
            append_err_str(eb*adr);
            return(0);
        }
        if (syscall_error(sys_pipe2(epipe*adr, 524288)) == 1) {
            io_err_str(12, eb*adr);
            set_err(db_ptr(nd));
            append_err_str(": ");
            append_err_str(eb*adr);
            return(0);
        }
        orfd = (u64)opipe[0] | (((u64)opipe[1]) << 8) | (((u64)opipe[2]) << 16) | (((u64)opipe[3]) << 24);
        owfd = (u64)opipe[4] | (((u64)opipe[5]) << 8) | (((u64)opipe[6]) << 16) | (((u64)opipe[7]) << 24);
        erfd = (u64)epipe[0] | (((u64)epipe[1]) << 8) | (((u64)epipe[2]) << 16) | (((u64)epipe[3]) << 24);
        ewfd = (u64)epipe[4] | (((u64)epipe[5]) << 8) | (((u64)epipe[6]) << 16) | (((u64)epipe[7]) << 24);
        awk:av[0] = "sfsh";
        awk:av[1] = "-c";
        awk:av[2] = db_ptr(nd);
        awk:av[3] = null;
        pid = sys_fork();
        if (syscall_error(pid) == 1) {
            io_err_str(11, eb*adr);
            set_err(db_ptr(nd));
            append_err_str(": ");
            append_err_str(eb*adr);
            return(0);
        }
        if (pid == 0) {
            sys_close(owfd);
            sys_close(erfd);
            sys_dup2(orfd, 0);
            sys_close(orfd);
            exec_search2(db_ptr(nd), awk:st_envp, ewfd);
            sys_exit_group(127);
        }
        sys_close(orfd);
        sys_close(ewfd);
        got = sys_read(erfd, ebuf*adr, 8);
        sys_close(erfd);
        if (got == 8) {
            u64 ev = (u64)ebuf[0] | (((u64)ebuf[1]) << 8) | (((u64)ebuf[2]) << 16) | (((u64)ebuf[3]) << 24);
            u32 status = 0;
            io_err_str(ev, eb*adr);
            set_err(db_ptr(nd));
            append_err_str(": ");
            append_err_str(eb*adr);
            sys_wait4(pid, status*adr, 0, 0);
            return(0);
        }
        if (awk:redirp_len >= awk:redirp_cap) {
            u64 nb = grow_arr((u8*)awk:redirp_ptr, awk:redirp_cap, awk:redirp_len + 1, 24);
            awk:redirp_ptr = nb;
            awk:redirp_cap = awk:redirp_cap * 2;
        }
        found = awk:redirp_len;
        store_u64_at((u8*)awk:redirp_ptr, found * 3, (u64)str_dup8(db_ptr(nd), db_len(nd) - 1));
        store_u64_at((u8*)awk:redirp_ptr, found * 3 + 1, pid);
        store_u64_at((u8*)awk:redirp_ptr, found * 3 + 2, owfd);
        awk:redirp_len = found + 1;
    }
    fd = load_u64_at((u8*)awk:redirp_ptr, found * 3 + 2);
    if (write_all_fd(fd, line, llen) == 0 || write_all_fd(fd, ors, olen) == 0) {
        io_err_str(5, eb*adr);
        set_err(eb*adr);
        return(0);
    }
    return(1);
}

// ---------- exec ----------
fn flow_set(u64 kind, i64 code) {
    awk:flow_kind = kind;
    awk:flow_code = (u64)code;
}

fn exec_block(u64 head) {
    u64 cur = head;
    awk:flow_kind = 0;
    while (cur != 18446744073709551615) {
        exec_stmt(cur);
        if (awk:flow_kind != 0) {
            return;
        }
        cur = stmt_field(cur, 5);
    }
}

fn exec_stmt(u64 node) {
    u64 kind = stmt_field(node, 0);
    u8* tmp = vblock(0);
    u64 i = 0;
    if (kind == 18) {
        return;
    }
    if (kind == 0) {
        exec_block(stmt_field(node, 1));
        return;
    }
    if (kind == 14) {
        if (eval_expr(stmt_field(node, 1), tmp, 0) == 0) {
            eprint("awk: ");
            eprint(awk:errmsg*adr);
            eprint("\n");
            flow_set(5, 2);
        }
        return;
    }
    if (kind == 1) {
        u64 line_dyn = scratch_dyn(490);
        u64 ofs_dyn = scratch_dyn(491);
        u64 ors_dyn = scratch_dyn(492);
        u64 head = stmt_field(node, 1);
        u64 cur = head;
        u64 first = 1;
        db_clear(line_dyn);
        db_clear(ofs_dyn);
        var_text("OFS", ofs_dyn);
        db_clear(ors_dyn);
        var_text("ORS", ors_dyn);
        if (cur == 18446744073709551615) {
            field_get(0, tmp);
            v_text_of(tmp, line_dyn);
        } else {
            while (cur != 18446744073709551615) {
                if (eval_expr(cur, tmp, 0) == 0) {
                    eprint("awk: ");
                    eprint(awk:errmsg*adr);
                    eprint("\n");
                    flow_set(5, 2);
                    return;
                }
                if (first == 0) {
                    db_append(line_dyn, db_ptr(ofs_dyn), db_len(ofs_dyn));
                }
                first = 0;
                if (load_u64_at(tmp, 0) == 0) {
                    u64 ofmt_dyn = scratch_dyn(493);
                    db_clear(ofmt_dyn);
                    var_text("OFMT", ofmt_dyn);
                    db_append_ch(ofmt_dyn, 0);
                    format_num_fmt2(load_f64_at(tmp, 1), db_ptr(ofmt_dyn), line_dyn);
                } else {
                    db_append(line_dyn, (u8*)load_u64_at(tmp, 2), load_u64_at(tmp, 3));
                }
                cur = expr_field(cur, 5);
            }
        }
        if (write_redirected2(stmt_field(node, 2), db_ptr(line_dyn), db_len(line_dyn), db_ptr(ors_dyn), db_len(ors_dyn), 0) == 0) {
            eprint("awk: ");
            eprint(awk:errmsg*adr);
            eprint("\n");
            flow_set(5, 2);
        }
        return;
    }
    if (kind == 2) {
        u64 fmt_dyn = dyn_new();
        u64 out_dyn = dyn_new();
        u64 args_head = stmt_field(node, 2);
        u64 nargs = count_args(args_head);
        u8* vals = malloc(nargs * 40 + 64);
        u64 cur = args_head;
        u64 vi = 0;
        if (eval_expr(stmt_field(node, 1), tmp, 0) == 0) {
            eprint("awk: ");
            eprint(awk:errmsg*adr);
            eprint("\n");
            flow_set(5, 2);
            return;
        }
        v_text_of(tmp, fmt_dyn);
        while (cur != 18446744073709551615) {
            if (eval_expr(cur, vals + vi * 40, 1) == 0) {
                eprint("awk: ");
                eprint(awk:errmsg*adr);
                eprint("\n");
                flow_set(5, 2);
                return;
            }
            vi = vi + 1;
            cur = expr_field(cur, 5);
        }
        format_printf2(db_ptr(fmt_dyn), db_len(fmt_dyn), vals, nargs, out_dyn);
        if (write_redirected2(stmt_field(node, 3), db_ptr(out_dyn), db_len(out_dyn), "", 0, 0) == 0) {
            eprint("awk: ");
            eprint(awk:errmsg*adr);
            eprint("\n");
            flow_set(5, 2);
        }
        return;
    }
    if (kind == 3) {
        u64 hit = 0;
        if (eval_expr(stmt_field(node, 1), tmp, 0) == 1 && v_truthy(tmp) == 1) {
            hit = 1;
        }
        if (hit == 1) {
            exec_stmt(stmt_field(node, 2));
            return;
        }
        if (stmt_field(node, 3) != 18446744073709551615) {
            exec_stmt(stmt_field(node, 3));
        }
        return;
    }
    if (kind == 4) {
        while (1) {
            u64 hit = 0;
            if (eval_expr(stmt_field(node, 1), tmp, 0) == 1 && v_truthy(tmp) == 1) {
                hit = 1;
            }
            if (hit == 0) {
                break;
            }
            exec_stmt(stmt_field(node, 2));
            if (awk:flow_kind == 1) {
                awk:flow_kind = 0;
                break;
            }
            if (awk:flow_kind != 0 && awk:flow_kind != 2) {
                return;
            }
            awk:flow_kind = 0;
        }
        return;
    }
    if (kind == 5) {
        while (1) {
            u64 hit = 0;
            u64 c2 = 0;
            exec_stmt(stmt_field(node, 1));
            if (awk:flow_kind == 1) {
                awk:flow_kind = 0;
                break;
            }
            if (awk:flow_kind != 0 && awk:flow_kind != 2) {
                return;
            }
            awk:flow_kind = 0;
            if (eval_expr(stmt_field(node, 2), tmp, 0) == 1 && v_truthy(tmp) == 1) {
                hit = 1;
            }
            c2 = c2;
            if (hit == 0) {
                break;
            }
        }
        return;
    }
    if (kind == 6) {
        u64 init = stmt_field(node, 1);
        u64 cond = stmt_field(node, 2);
        u64 incr = stmt_field(node, 3);
        u64 body = stmt_field(node, 4);
        if (init != 18446744073709551615) {
            exec_stmt(init);
            if (awk:flow_kind != 0) {
                return;
            }
        }
        while (1) {
            u64 hit = 1;
            if (cond != 18446744073709551615) {
                hit = 0;
                if (eval_expr(cond, tmp, 0) == 1 && v_truthy(tmp) == 1) {
                    hit = 1;
                }
            }
            if (hit == 0) {
                break;
            }
            exec_stmt(body);
            if (awk:flow_kind == 1) {
                awk:flow_kind = 0;
                break;
            }
            if (awk:flow_kind != 0 && awk:flow_kind != 2) {
                return;
            }
            awk:flow_kind = 0;
            if (incr != 18446744073709551615) {
                eval_expr(incr, tmp, 0);
            }
        }
        return;
    }
    if (kind == 7) {
        u8* varname = (u8*)stmt_field(node, 1);
        u8* arrname = (u8*)stmt_field(node, 2);
        u64 body = stmt_field(node, 3);
        u64 cidx = cell_find(arrname);
        u64* keys = malloc(1048576);
        u64 nkeys = 0;
        u64 ki = 0;
        u64 kj = 0;
        u64 kk = 0;
        if (cidx != 18446744073709551615 && load_u64_at((u8*)awk:vars_ptr, cidx * 8 + 1) == 1) {
            u8* arr = (u8*)load_u64_at((u8*)awk:vars_ptr, cidx * 8 + 6);
            u64 n = load_u64_at((u8*)awk:vars_ptr, cidx * 8 + 7);
            ki = 0;
            while (ki < n) {
                store_u64_at(keys, nkeys * 2, load_u64_at(arr, ki * 6));
                store_u64_at(keys, nkeys * 2 + 1, load_u64_at(arr, ki * 6 + 1));
                nkeys = nkeys + 1;
                ki = ki + 1;
            }
        }
        ki = 1;
        while (ki < nkeys) {
            u64 curk = load_u64_at(keys, ki * 2);
            u64 curl = load_u64_at(keys, ki * 2 + 1);
            kj = ki;
            while (kj > 0) {
                u64 pk = load_u64_at(keys, (kj - 1) * 2);
                u64 pl = load_u64_at(keys, (kj - 1) * 2 + 1);
                u64 m = pl;
                u64 cmp = 0;
                u64 x = 0;
                if (curl < m) {
                    m = curl;
                }
                while (x < m) {
                    u8 ca = u64_byte(pk, x);
                    u8 cb = u64_byte(curk, x);
                    if (ca != cb) {
                        if (ca > cb) {
                            cmp = 1;
                        }
                        break;
                    }
                    x = x + 1;
                }
                if (cmp == 0 && pl > curl) {
                    cmp = 1;
                }
                if (cmp == 0) {
                    break;
                }
                store_u64_at(keys, kj * 2, pk);
                store_u64_at(keys, kj * 2 + 1, pl);
                kj = kj - 1;
            }
            store_u64_at(keys, kj * 2, curk);
            store_u64_at(keys, kj * 2 + 1, curl);
            ki = ki + 1;
        }
        kk = 0;
        while (kk < nkeys) {
            v_set_str(tmp, (u8*)load_u64_at(keys, kk * 2), load_u64_at(keys, kk * 2 + 1));
            set_cell_direct(varname, tmp);
            exec_stmt(body);
            if (awk:flow_kind == 1) {
                awk:flow_kind = 0;
                break;
            }
            if (awk:flow_kind != 0 && awk:flow_kind != 2) {
                return;
            }
            awk:flow_kind = 0;
            kk = kk + 1;
        }
        return;
    }
    if (kind == 8) {
        flow_set(1, 0);
        return;
    }
    if (kind == 9) {
        flow_set(2, 0);
        return;
    }
    if (kind == 10) {
        flow_set(3, 0);
        return;
    }
    if (kind == 11) {
        flow_set(4, 0);
        return;
    }
    if (kind == 12) {
        i64 code = 0;
        if (stmt_field(node, 1) != 18446744073709551615) {
            if (eval_expr(stmt_field(node, 1), tmp, 0) == 1) {
                code = sat_i32(v_num_of(tmp));
            }
        }
        flow_set(5, code);
        return;
    }
    if (kind == 13) {
        u8* fv = vblock(249);
        if (stmt_field(node, 1) != 18446744073709551615) {
            if (eval_expr(stmt_field(node, 1), fv, 0) == 0) {
                v_set_str(fv, "", 0);
            }
        } else {
            v_set_str(fv, "", 0);
        }
        awk:flow_val = (u64)fv;
        flow_set(6, 0);
        return;
    }
    if (kind == 15) {
        u64 kd = scratch_dyn(494);
        u64 cidx = 0;
        db_clear(kd);
        if (eval_subscript2(stmt_field(node, 2), kd, 0) == 0) {
            db_clear(kd);
        }
        cidx = cell_find((u8*)stmt_field(node, 1));
        if (cidx != 18446744073709551615 && load_u64_at((u8*)awk:vars_ptr, cidx * 8 + 1) == 1) {
            u64 e = arr_find_entry(cidx, db_ptr(kd), db_len(kd));
            if (e != 18446744073709551615) {
                u8* arr = (u8*)load_u64_at((u8*)awk:vars_ptr, cidx * 8 + 6);
                u64 n = load_u64_at((u8*)awk:vars_ptr, cidx * 8 + 7);
                u64 j = e;
                while (j + 1 < n) {
                    memcpy(arr + j * 48, arr + (j + 1) * 48, 48);
                    j = j + 1;
                }
                store_u64_at((u8*)awk:vars_ptr, cidx * 8 + 7, n - 1);
            }
        }
        return;
    }
    if (kind == 16) {
        u64 cidx = cell_find((u8*)stmt_field(node, 1));
        if (cidx == 18446744073709551615) {
            cidx = cell_new(str_dup8((u8*)stmt_field(node, 1), strlen((u8*)stmt_field(node, 1))));
        }
        store_u64_at((u8*)awk:vars_ptr, cidx * 8 + 1, 1);
        store_u64_at((u8*)awk:vars_ptr, cidx * 8 + 6, (u64)malloc(4096));
        store_u64_at((u8*)awk:vars_ptr, cidx * 8 + 7, 0);
        return;
    }
    if (kind == 17) {
        u8* sv = vblock(1);
        u64 cases = stmt_field(node, 2);
        u64 start = 18446744073709551615;
        u64 cur = cases;
        u64 idx = 0;
        if (eval_expr(stmt_field(node, 1), sv, 0) == 0) {
            eprint("awk: ");
            eprint(awk:errmsg*adr);
            eprint("\n");
            flow_set(5, 2);
            return;
        }
        while (cur != 18446744073709551615) {
            if (stmt_field(cur, 0) == 19) {
                u8* cv = vblock(2);
                if (eval_expr(stmt_field(cur, 1), cv, 1) == 0) {
                    eprint("awk: ");
                    eprint(awk:errmsg*adr);
                    eprint("\n");
                    flow_set(5, 2);
                    return;
                }
                if (cmp_eq2(sv, cv) == 1) {
                    start = idx;
                    break;
                }
            }
            cur = stmt_field(cur, 5);
            idx = idx + 1;
        }
        if (start == 18446744073709551615) {
            cur = cases;
            idx = 0;
            while (cur != 18446744073709551615) {
                if (stmt_field(cur, 0) == 20) {
                    start = idx;
                    break;
                }
                cur = stmt_field(cur, 5);
                idx = idx + 1;
            }
        }
        if (start != 18446744073709551615) {
            cur = cases;
            idx = 0;
            while (idx < start) {
                cur = stmt_field(cur, 5);
                idx = idx + 1;
            }
            while (cur != 18446744073709551615) {
                if (stmt_field(cur, 0) == 19) {
                    exec_block(stmt_field(cur, 2));
                } else {
                    exec_block(stmt_field(cur, 1));
                }
                if (awk:flow_kind == 1) {
                    awk:flow_kind = 0;
                    return;
                }
                if (awk:flow_kind != 0 && awk:flow_kind != 2) {
                    return;
                }
                awk:flow_kind = 0;
                cur = stmt_field(cur, 5);
            }
        }
        return;
    }
    i = i;
}

sect.awkrange
    u64 ptr = 0;
EOS

fn process_input2(u8* data, u64 len, u8* name) -> u64 {
    u64 rs_dyn = scratch_dyn(495);
    u64 rstart = 0;
    u64 rlen = 0;
    u64 nextpos = 0;
    u64 ridx = 0;
    u8* tb = vblock(3);
    awk:input_data = (u64)data;
    awk:input_len = len;
    awk:input_pos = 0;
    awk:input_name = (u64)name;
    awk:fnr = 0;
    while (1) {
        db_clear(rs_dyn);
        var_text("RS", rs_dyn);
        if (next_record2(data, len, awk:input_pos, db_ptr(rs_dyn), db_len(rs_dyn), rstart*adr, rlen*adr, nextpos*adr) == 0) {
            break;
        }
        awk:input_pos = nextpos;
        awk:nr = awk:nr + 1;
        awk:fnr = awk:fnr + 1;
        v_set_num(tb, (f64)awk:nr);
        set_cell_direct("NR", tb);
        v_set_num(tb, (f64)awk:fnr);
        set_cell_direct("FNR", tb);
        v_set_str(tb, name, strlen(name));
        set_cell_direct("FILENAME", tb);
        set_record2(data + rstart, rlen);
        ridx = 0;
        while (ridx < awk:rules_len) {
            u8* rule = (u8*)awk:rules_ptr + ridx * 40;
            u64 rkind = load_u64_at(rule, 0);
            u64 matched = 0;
            u64 body = 0;
            if (rkind == 2) {
                u64 pat = load_u64_at(rule, 1);
                body = load_u64_at(rule, 2);
                if (pat == 18446744073709551615) {
                    matched = 1;
                } else if (expr_field(pat, 0) == 5) {
                    u64 td = scratch_dyn(496);
                    u8 errb2[256];
                    u64 h = re_new((u8*)expr_field(pat, 1), expr_field(pat, 2), 1, errb2*adr, 256);
                    db_clear(td);
                    field_get(0, tb);
                    v_text_of(tb, td);
                    if (h != 0 && re_is_match(h, db_ptr(td), db_len(td)) == 1) {
                        matched = 1;
                    }
                } else {
                    if (eval_expr(pat, tb, 0) == 1 && v_truthy(tb) == 1) {
                        matched = 1;
                    }
                }
            } else if (rkind == 3) {
                u64 active = load_u64_at((u8*)awkrange:ptr, ridx);
                u64 startn = load_u64_at(rule, 1);
                u64 endn = load_u64_at(rule, 2);
                body = load_u64_at(rule, 3);
                if (active == 1) {
                    u64 done = 0;
                    if (eval_expr(endn, tb, 0) == 1 && v_truthy(tb) == 1) {
                        done = 1;
                    }
                    if (done == 1) {
                        store_u64_at((u8*)awkrange:ptr, ridx, 0);
                    }
                    matched = 1;
                } else {
                    u64 sh = 0;
                    if (eval_expr(startn, tb, 0) == 1 && v_truthy(tb) == 1) {
                        sh = 1;
                    }
                    if (sh == 1) {
                        u64 done = 0;
                        if (eval_expr(endn, tb, 0) == 1 && v_truthy(tb) == 1) {
                            done = 1;
                        }
                        if (done == 0) {
                            store_u64_at((u8*)awkrange:ptr, ridx, 1);
                        }
                        matched = 1;
                    }
                }
            } else {
                ridx = ridx + 1;
                continue;
            }
            if (matched == 1) {
                exec_block(body);
                if (awk:flow_kind == 3 || awk:flow_kind == 1 || awk:flow_kind == 2) {
                    awk:flow_kind = 0;
                    break;
                }
                if (awk:flow_kind == 4) {
                    awk:flow_kind = 0;
                    return(4);
                }
                if (awk:flow_kind == 5) {
                    awk:exit_code = awk:flow_code;
                    return(5);
                }
                if (awk:flow_kind == 6) {
                    set_cell_direct("__return", (u8*)awk:flow_val);
                    awk:flow_kind = 0;
                    break;
                }
            }
            ridx = ridx + 1;
        }
    }
    return(0);
}

fn unescape_value2(u8* s, u64 len, u64 out_base) {
    u64 i = 0;
    db_clear(out_base);
    while (i < len) {
        u8 c = s[i];
        if (c != 92) {
            db_append_ch(out_base, c);
            i = i + 1;
            continue;
        }
        if (i + 1 >= len) {
            db_append_ch(out_base, 92);
            i = i + 1;
            continue;
        }
        if (1) {
            u8 e = s[i + 1];
            i = i + 2;
            if (e == 110) {
                db_append_ch(out_base, 10);
            } else if (e == 116) {
                db_append_ch(out_base, 9);
            } else if (e == 114) {
                db_append_ch(out_base, 13);
            } else if (e == 92) {
                db_append_ch(out_base, 92);
            } else if (e == 34) {
                db_append_ch(out_base, 34);
            } else {
                db_append_ch(out_base, e);
            }
        }
    }
}

fn write_all_out(u8* data, u64 len) {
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

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 i = 1;
    u8* a = null;
    u64 alen = 0;
    u8* program = null;
    u64 have_prog = 0;
    u64 files_q = 0;
    u64 vars_q = 0;
    u64 tb = 0;
    u64 ridx = 0;
    mem_init(1073741824);
    files_q = q_new2();
    vars_q = q_new2();
    awk:tok_ptr = (u64)malloc(4096 * 32);
    awk:tok_cap = 4096;
    awk:pool_ptr = (u64)malloc(4096 * 64);
    awk:pool_cap = 4096;
    awk:stmt_ptr = (u64)malloc(4096 * 64);
    awk:stmt_cap = 4096;
    awk:rules_ptr = (u64)malloc(4096 * 40);
    awk:rules_cap = 4096;
    awk:output_dyn = dyn_new();
    awkval:vpool = (u64)malloc(4096 * 40);
    if (1) {
        u64 z = 0;
        while (z < 4096 * 5) {
            store_u64_at((u8*)awkval:vpool, z, 0);
            z = z + 1;
        }
    }
    awk:st_envp = envp;
    vars_init();
    if (1) {
        u64 dflt = 0;
        dflt = dflt;
    }
    set_cell_direct("FS", str_block2(" "));
    set_cell_direct("OFS", str_block2(" "));
    set_cell_direct("ORS", str_block2("\n"));
    set_cell_direct("RS", str_block2("\n"));
    set_cell_direct("SUBSEP", str_block2("\034"));
    set_cell_direct("CONVFMT", str_block2("%.6g"));
    set_cell_direct("OFMT", str_block2("%.6g"));
    set_cell_direct("NR", num_block(0));
    set_cell_direct("FNR", num_block(0));
    set_cell_direct("NF", num_block(0));
    set_cell_direct("FILENAME", str_block2(""));
    set_cell_direct("ARGIND", num_block(0));
    set_cell_direct("FPAT", str_block2(""));
    set_cell_direct("FIELDWIDTHS", str_block2(""));
    set_cell_direct("RSTART", num_block(0));
    set_cell_direct("RLENGTH", num_block(0));
    awk:fields_ptr = (u64)malloc(4096);
    awk:fields_cap = 256;
    awk:fields_len = 0;
    awk:getline_ptr = (u64)malloc(4096);
    awk:getline_cap = 102;
    awk:redirf_ptr = (u64)malloc(4096);
    awk:redirf_cap = 256;
    awk:redirp_ptr = (u64)malloc(4096);
    awk:redirp_cap = 170;
    while (i < argc) {
        a = get_arg(argv, i);
        alen = strlen(a);
        if (strcmp(a, "--help") == 0) {
            if (1) {
                u8* help = "Usage: awk [-F sepstring] [-v var=value] [--] 'program' [file...]\n";
                write_all_out(help, strlen(help));
            }
            return(0);
        }
        if (strcmp(a, "--version") == 0) {
            write_all_out("awk (sfc coreutils) 1.6.0\n", 26);
            return(0);
        }
        if (strcmp(a, "--") == 0) {
            i = i + 1;
            while (i < argc) {
                q_push2(files_q, (u64)str_dup8(get_arg(argv, i), strlen(get_arg(argv, i))));
                i = i + 1;
            }
            break;
        }
        if (strcmp(a, "-F") == 0) {
            i = i + 1;
            if (i >= argc) {
                eprint("awk: option requires an argument -- F\n");
                return(2);
            }
            q_push2(vars_q, (u64)str_dup8("FS", 2));
            q_push2(vars_q, (u64)str_dup8(get_arg(argv, i), strlen(get_arg(argv, i))));
        } else if (strcmp(a, "-v") == 0) {
            u64 vn = 0;
            u64 vv = 0;
            i = i + 1;
            if (i >= argc) {
                eprint("awk: option requires an argument -- v\n");
                return(2);
            }
            if (split_var_arg(get_arg(argv, i), vn*adr, vv*adr) == 0) {
                eprint("awk: option -v requires an argument of the form name=value\n");
                return(2);
            }
            q_push2(vars_q, vn);
            q_push2(vars_q, vv);
        } else if (alen > 2 && a[0] == 45 && a[1] == 70) {
            q_push2(vars_q, (u64)str_dup8("FS", 2));
            q_push2(vars_q, (u64)str_dup8(a + 2, alen - 2));
        } else if (alen > 2 && a[0] == 45 && a[1] == 118) {
            u64 vn = 0;
            u64 vv = 0;
            if (split_var_arg(a + 2, vn*adr, vv*adr) == 0) {
                eprint("awk: option -v requires an argument of the form name=value\n");
                return(2);
            }
            q_push2(vars_q, vn);
            q_push2(vars_q, vv);
        } else if (alen > 1 && a[0] == 45) {
            eprint("awk: invalid option -- '");
            eprint(a + 1);
            eprint("'\n");
            return(2);
        } else {
            if (have_prog == 0) {
                program = a;
                have_prog = 1;
            } else {
                q_push2(files_q, (u64)str_dup8(a, alen));
            }
        }
        i = i + 1;
    }
    if (have_prog == 0) {
        eprint("awk: no program specified\n");
        return(2);
    }
    tokenize_prog(program, strlen(program));
    awkpar:pos = 0;
    awkpar:err = 0;
    if (parse_program2() == 0) {
        eprint("awk: syntax error: ");
        eprint(awk:errmsg*adr);
        eprint("\n");
        return(2);
    }
    awkrange:ptr = (u64)malloc(awk:rules_len * 8 + 64);
    if (1) {
        u64 z2 = 0;
        while (z2 < awk:rules_len) {
            store_u64_at((u8*)awkrange:ptr, z2, 0);
            z2 = z2 + 1;
        }
    }
    if (1) {
        u64 vi = 0;
        while (vi * 2 + 1 < load_u64_at((u8*)vars_q, 1)) {
            u8* vn = (u8*)load_u64_at((u8*)load_u64_at((u8*)vars_q, 0), vi * 2);
            u8* vv = (u8*)load_u64_at((u8*)load_u64_at((u8*)vars_q, 0), vi * 2 + 1);
            u8* tb2 = vblock(248);
            v_set_str(tb2, vv, strlen(vv));
            set_cell(vn, tb2);
            vi = vi + 1;
        }
    }
    if (1) {
        u64 cidx = cell_new(str_dup8("ARGV", 4));
        u8* tb2 = vblock(248);
        store_u64_at((u8*)awk:vars_ptr, cidx * 8 + 1, 1);
        store_u64_at((u8*)awk:vars_ptr, cidx * 8 + 6, (u64)malloc(4096));
        store_u64_at((u8*)awk:vars_ptr, cidx * 8 + 7, 0);
        v_set_str(tb2, "awk", 3);
        arr_set_entry(cidx, "0", 1, tb2);
        if (1) {
            u64 fi2 = 0;
            while (fi2 < load_u64_at((u8*)files_q, 1)) {
                u8* fv = (u8*)load_u64_at((u8*)load_u64_at((u8*)files_q, 0), fi2);
                u8 kb[32];
                utoa(fi2 + 1, kb*adr);
                v_set_str(tb2, fv, strlen(fv));
                arr_set_entry(cidx, kb*adr, strlen(kb*adr), tb2);
                fi2 = fi2 + 1;
            }
        }
        v_set_num(tb2, (f64)(load_u64_at((u8*)files_q, 1) + 1));
        set_cell("ARGC", tb2);
    }
    ridx = 0;
    while (ridx < awk:rules_len) {
        u8* rule = (u8*)awk:rules_ptr + ridx * 40;
        if (load_u64_at(rule, 0) == 0) {
            exec_block(load_u64_at(rule, 2));
            if (awk:flow_kind == 5) {
                awk:exit_code = awk:flow_code;
                flush_redirs2();
                write_all_out(db_ptr(awk:output_dyn), db_len(awk:output_dyn));
                return(awk:exit_code);
            }
            awk:flow_kind = 0;
        }
        ridx = ridx + 1;
    }
    awk:nr = 0;
    if (1) {
        u8* argv_files = malloc(8192);
        u64 nregions = 0;
        u64 argc_num = 0;
        u64 tb2i = 0;
        tb2i = tb2i;
        if (1) {
            u8* tb2 = vblock(248);
            cell_get_val("ARGC", tb2);
            argc_num = (u64)sat_i64(v_num_of(tb2));
            if (argc_num < 1) {
                argc_num = 1;
            }
        }
        tb = tb;
        i = 1;
        while (i < argc_num) {
            u8* kb2 = str_dup8("0", 1);
            kb2[0] = (u8)(48 + i);
            if (i >= 10) {
                u8 nb3[32];
                utoa(i, nb3*adr);
                kb2 = str_dup8(nb3*adr, strlen(nb3*adr));
            }
            if (1) {
                u64 cidx = cell_find("ARGV");
                u8* tv = vblock(248);
                if (cidx != 18446744073709551615 && load_u64_at((u8*)awk:vars_ptr, cidx * 8 + 1) == 1) {
                    u64 e = arr_find_entry(cidx, kb2, strlen(kb2));
                    if (e != 18446744073709551615) {
                        u8* arr = (u8*)load_u64_at((u8*)awk:vars_ptr, cidx * 8 + 6);
                        if (load_u64_at(arr, e * 6 + 2) == 0) {
                            u8 nb4[32];
                            utoa((u64)load_f64_at(arr, e * 6 + 3), nb4*adr);
                            store_u64_at(argv_files, nregions * 2, (u64)str_dup8(nb4*adr, strlen(nb4*adr)));
                        } else {
                            store_u64_at(argv_files, nregions * 2, (u64)str_dup8((u8*)load_u64_at(arr, e * 6 + 4), load_u64_at(arr, e * 6 + 5)));
                        }
                        tv = tv;
                        store_u64_at(argv_files, nregions * 2 + 1, 0);
                        nregions = nregions + 1;
                    }
                }
            }
            i = i + 1;
        }
        if (nregions == 0) {
            u64 in_dyn = dyn_new();
            u64 got = 0;
            u8 rbuf[8192];
            while (1) {
                got = sys_read(0, rbuf*adr, 8192);
                if (got == 0 || syscall_error(got) == 1) {
                    break;
                }
                db_append(in_dyn, rbuf*adr, got);
            }
            if (utf8_valid_bytes(db_ptr(in_dyn), db_len(in_dyn)) == 0) {
                db_clear(in_dyn);
            }
            set_cell_direct("ARGIND", num_block(1));
            process_input2(db_ptr(in_dyn), db_len(in_dyn), "");
        } else {
            u64 fi2 = 0;
            while (fi2 < nregions) {
                u8* path = (u8*)load_u64_at(argv_files, fi2 * 2);
                set_cell_direct("ARGIND", num_block(fi2 + 1));
                if (strcmp(path, "-") == 0) {
                    u64 in_dyn = dyn_new();
                    u64 got = 0;
                    u8 rbuf[8192];
                    while (1) {
                        got = sys_read(0, rbuf*adr, 8192);
                        if (got == 0 || syscall_error(got) == 1) {
                            break;
                        }
                        db_append(in_dyn, rbuf*adr, got);
                    }
                    if (utf8_valid_bytes(db_ptr(in_dyn), db_len(in_dyn)) == 0) {
                        db_clear(in_dyn);
                    }
                    if (process_input2(db_ptr(in_dyn), db_len(in_dyn), "-") == 5) {
                        break;
                    }
                } else {
                    u64 flen = 0;
                    u64 ferr = 0;
                    u64 fdata = read_file_bytes(path, flen*adr, ferr*adr);
                    if (fdata == 0) {
                        u8 eb[160];
                        eprint("awk: ");
                        eprint(path);
                        eprint(": ");
                        if (ferr == 18446744073709551615) {
                            eprint("stream did not contain valid UTF-8\n");
                        } else {
                            io_err_str(ferr, eb*adr);
                            eprint(eb*adr);
                            eprint("\n");
                        }
                        awk:exit_code = 2;
                    } else {
                        if (1) {
                            u64 fl = process_input2((u8*)fdata, flen, path);
                            if (fl == 5) {
                                break;
                            }
                            if (fl == 4) {
                                fi2 = fi2 + 1;
                                continue;
                            }
                        }
                    }
                }
                fi2 = fi2 + 1;
            }
        }
    }
    ridx = 0;
    while (ridx < awk:rules_len) {
        u8* rule = (u8*)awk:rules_ptr + ridx * 40;
        if (load_u64_at(rule, 0) == 1) {
            exec_block(load_u64_at(rule, 2));
            if (awk:flow_kind == 5) {
                awk:exit_code = awk:flow_code;
            }
            awk:flow_kind = 0;
        }
        ridx = ridx + 1;
    }
    flush_redirs2();
    write_all_out(db_ptr(awk:output_dyn), db_len(awk:output_dyn));
    return(awk:exit_code);
}

fn q_new2() -> u64 {
    u8* b = malloc(24);
    u8* p = malloc(128);
    if (b == null || p == null) {
        return(0);
    }
    store_u64_at(b, 0, (u64)p);
    store_u64_at(b, 1, 0);
    store_u64_at(b, 2, 16);
    return((u64)b);
}

fn q_push2(u64 base, u64 v) {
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

fn str_block2(u8* s) -> u8* {
    u8* b = vblock(248);
    v_set_str(b, s, strlen(s));
    return(b);
}

fn split_var_arg(u8* arg, u64* name_out*o, u64* val_out*o) -> u64 {
    u64 i = 0;
    u64 vd = dyn_new();
    while (arg[i] != 0 && arg[i] != 61) {
        i = i + 1;
    }
    if (arg[i] != 61) {
        return(0);
    }
    unescape_value2(arg + i + 1, strlen(arg + i + 1), vd);
    name_out = (u64)str_dup8(arg, i);
    val_out = (u64)str_dup8(db_ptr(vd), db_len(vd));
    return(1);
}
