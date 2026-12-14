sc.true
// sha512crypt - SHA-512 and SHA512-crypt ($6$) implementation for Wand
// programs (passwd). Constants are loaded from byte strings generated
// from the fractional parts of sqrt/cbrt of the first primes.

#import <string>

sect.sha512crypt
    u8 Kbytes[640];
    u8 H0bytes[64];
    u64 consts_loaded = 0;
    u64 st[8];
    u8 buf[128];
    u64 buflen = 0;
    u64 total = 0;
    u8 db[64];
    u8 da[64];
    u8 dc[64];
    u8 tmpd[64];
    u8 pdig[64];
    u8 sdig[64];
    u8 dpseq[8256];
    u8 dsseq[16];
    u8 tmap[64];
EOS

fn copy_bytes(u8* dst, u64 off, u8* src, u64 n) {
    u64 i = 0;
    while (i < n) {
        dst[off + i] = src[i];
        i = i + 1;
    }
}

fn sha_load_consts() {
    u8* tmap_s = "\052\025\000\001\053\026\027\002\054\055\030\003\004\056\031\032\005\057\060\033\006\007\061\034\035\010\062\063\036\011\012\064\037\040\013\065\066\041\014\015\067\042\043\016\070\071\044\017\020\072\045\046\021\073\074\047\022\023\075\050\051\024\076\077";
    u64 i = 0;
    if (sha512crypt:consts_loaded == 1) {
        return;
    }
    sha512crypt:consts_loaded = 1;
    copy_bytes(sha512crypt:Kbytes*adr, 0, "\102\212\057\230\327\050\256\042\161\067\104\221\043\357\145\315\265\300\373\317\354\115\073\057\351\265\333\245\201\211\333\274\071\126\302\133\363\110\265\070\131\361\021\361\266\005\320\031\222\077\202\244\257\031\117\233\253\034\136\325\332\155\201\030\330\007\252\230\243\003\002\102\022\203\133\001\105\160\157\276\044\061\205\276\116\344\262\214\125\014\175\303\325\377\264\342\162\276\135\164\362\173\211\157\200\336\261\376\073\026\226\261\233\334\006\247\045\307\022\065\301\233\361\164\317\151\046\224\344\233\151\301\236\361\112\322\357\276\107\206\070\117\045\343\017\301\235\306\213\214\325\265\044\014\241\314\167\254\234\145", 160);
    copy_bytes(sha512crypt:Kbytes*adr, 160, "\055\351\054\157\131\053\002\165\112\164\204\252\156\246\344\203\134\260\251\334\275\101\373\324\166\371\210\332\203\021\123\265\230\076\121\122\356\146\337\253\250\061\306\155\055\264\062\020\260\003\047\310\230\373\041\077\277\131\177\307\276\357\016\344\306\340\013\363\075\250\217\302\325\247\221\107\223\012\247\045\006\312\143\121\340\003\202\157\024\051\051\147\012\016\156\160\047\267\012\205\106\322\057\374\056\033\041\070\134\046\311\046\115\054\155\374\132\304\052\355\123\070\015\023\235\225\263\337\145\012\163\124\213\257\143\336\166\152\012\273\074\167\262\250\201\302\311\056\107\355\256\346\222\162\054\205\024\202\065\073", 160);
    copy_bytes(sha512crypt:Kbytes*adr, 320, "\242\277\350\241\114\361\003\144\250\032\146\113\274\102\060\001\302\113\213\160\320\370\227\221\307\154\121\243\006\124\276\060\321\222\350\031\326\357\122\030\326\231\006\044\125\145\251\020\364\016\065\205\127\161\040\052\020\152\240\160\062\273\321\270\031\244\301\026\270\322\320\310\036\067\154\010\121\101\253\123\047\110\167\114\337\216\353\231\064\260\274\265\341\233\110\250\071\034\014\263\305\311\132\143\116\330\252\112\343\101\212\313\133\234\312\117\167\143\343\163\150\056\157\363\326\262\270\243\164\217\202\356\135\357\262\374\170\245\143\157\103\027\057\140\204\310\170\024\241\360\253\162\214\307\002\010\032\144\071\354", 160);
    copy_bytes(sha512crypt:Kbytes*adr, 480, "\220\276\377\372\043\143\036\050\244\120\154\353\336\202\275\351\276\371\243\367\262\306\171\025\306\161\170\362\343\162\123\053\312\047\076\316\352\046\141\234\321\206\270\307\041\300\302\007\352\332\175\326\315\340\353\036\365\175\117\177\356\156\321\170\006\360\147\252\162\027\157\272\012\143\175\305\242\310\230\246\021\077\230\004\276\371\015\256\033\161\013\065\023\034\107\033\050\333\167\365\043\004\175\204\062\312\253\173\100\307\044\223\074\236\276\012\025\311\276\274\103\035\147\304\234\020\015\114\114\305\324\276\313\076\102\266\131\177\051\234\374\145\176\052\137\313\157\253\072\326\372\354\154\104\031\214\112\107\130\027", 160);
    copy_bytes(sha512crypt:H0bytes*adr, 0, "\152\011\346\147\363\274\311\010\273\147\256\205\204\312\247\073\074\156\363\162\376\224\370\053\245\117\365\072\137\035\066\361\121\016\122\177\255\346\202\321\233\005\150\214\053\076\154\037\037\203\331\253\373\101\275\153\133\340\315\031\023\176\041\171", 64);
    while (i < 64) {
        sha512crypt:tmap[i] = tmap_s[i];
        i = i + 1;
    }
}

fn load_be64(u8* p, u64 off) -> u64 {
    return(((u64)p[off]) << 56 | ((u64)p[off + 1]) << 48 | ((u64)p[off + 2]) << 40 | ((u64)p[off + 3]) << 32 | ((u64)p[off + 4]) << 24 | ((u64)p[off + 5]) << 16 | ((u64)p[off + 6]) << 8 | (u64)p[off + 7]);
}

fn rotr64(u64 x, u64 n) -> u64 {
    return((x >> n) | (x << (64 - n)));
}

fn sha_init() {
    u64 i = 0;
    while (i < 8) {
        store_state(i, load_be64(sha512crypt:H0bytes*adr, i * 8));
        i = i + 1;
    }
    sha512crypt:buflen = 0;
    sha512crypt:total = 0;
}

fn store_state(u64 idx, u64 v) {
    sha512crypt:st[idx] = v;
}

fn load_state(u64 idx) -> u64 {
    return(sha512crypt:st[idx]);
}

fn sha_compress() {
    u64 w[80];
    u64 i = 0;
    u64 a = 0;
    u64 b = 0;
    u64 c2 = 0;
    u64 d = 0;
    u64 e = 0;
    u64 f = 0;
    u64 g = 0;
    u64 h = 0;
    u64 s0 = 0;
    u64 s1 = 0;
    u64 ch = 0;
    u64 maj = 0;
    u64 t1 = 0;
    u64 t2 = 0;
    while (i < 16) {
        w[i] = load_be64(sha512crypt:buf*adr, i * 8);
        i = i + 1;
    }
    while (i < 80) {
        s0 = rotr64(w[i - 15], 1) ^ rotr64(w[i - 15], 8) ^ (w[i - 15] >> 7);
        s1 = rotr64(w[i - 2], 19) ^ rotr64(w[i - 2], 61) ^ (w[i - 2] >> 6);
        w[i] = w[i - 16] + s0 + w[i - 7] + s1;
        i = i + 1;
    }
    a = load_state(0);
    b = load_state(1);
    c2 = load_state(2);
    d = load_state(3);
    e = load_state(4);
    f = load_state(5);
    g = load_state(6);
    h = load_state(7);
    i = 0;
    while (i < 80) {
        s1 = rotr64(e, 14) ^ rotr64(e, 18) ^ rotr64(e, 41);
        ch = (e & f) ^ ((~e) & g);
        t1 = h + s1 + ch + load_be64(sha512crypt:Kbytes*adr, i * 8) + w[i];
        s0 = rotr64(a, 28) ^ rotr64(a, 34) ^ rotr64(a, 39);
        maj = (a & b) ^ (a & c2) ^ (b & c2);
        t2 = s0 + maj;
        h = g;
        g = f;
        f = e;
        e = d + t1;
        d = c2;
        c2 = b;
        b = a;
        a = t1 + t2;
        i = i + 1;
    }
    store_state(0, load_state(0) + a);
    store_state(1, load_state(1) + b);
    store_state(2, load_state(2) + c2);
    store_state(3, load_state(3) + d);
    store_state(4, load_state(4) + e);
    store_state(5, load_state(5) + f);
    store_state(6, load_state(6) + g);
    store_state(7, load_state(7) + h);
}

fn sha_update(u8* data, u64 len) {
    u64 i = 0;
    u64 take = 0;
    while (i < len) {
        take = 128 - sha512crypt:buflen;
        if (take > len - i) {
            take = len - i;
        }
        copy_bytes(sha512crypt:buf*adr, sha512crypt:buflen, data + i, take);
        sha512crypt:buflen = sha512crypt:buflen + take;
        sha512crypt:total = sha512crypt:total + take;
        i = i + take;
        if (sha512crypt:buflen == 128) {
            sha_compress();
            sha512crypt:buflen = 0;
        }
    }
}

fn sha_final(u8* out) {
    u64 bitlen_lo = sha512crypt:total * 8;
    u64 bitlen_hi = 0;
    u64 i = 0;
    sha512crypt:buf[sha512crypt:buflen] = 128;
    sha512crypt:buflen = sha512crypt:buflen + 1;
    if (sha512crypt:buflen > 112) {
        while (sha512crypt:buflen < 128) {
            sha512crypt:buf[sha512crypt:buflen] = 0;
            sha512crypt:buflen = sha512crypt:buflen + 1;
        }
        sha_compress();
        sha512crypt:buflen = 0;
    }
    while (sha512crypt:buflen < 112) {
        sha512crypt:buf[sha512crypt:buflen] = 0;
        sha512crypt:buflen = sha512crypt:buflen + 1;
    }
    i = 0;
    while (i < 8) {
        sha512crypt:buf[112 + i] = (u8)((bitlen_hi >> (56 - i * 8)) & 255);
        i = i + 1;
    }
    i = 0;
    while (i < 8) {
        sha512crypt:buf[120 + i] = (u8)((bitlen_lo >> (56 - i * 8)) & 255);
        i = i + 1;
    }
    sha_compress();
    i = 0;
    while (i < 8) {
        u64 v = load_state(i);
        out[i * 8] = (u8)((v >> 56) & 255);
        out[i * 8 + 1] = (u8)((v >> 48) & 255);
        out[i * 8 + 2] = (u8)((v >> 40) & 255);
        out[i * 8 + 3] = (u8)((v >> 32) & 255);
        out[i * 8 + 4] = (u8)((v >> 24) & 255);
        out[i * 8 + 5] = (u8)((v >> 16) & 255);
        out[i * 8 + 6] = (u8)((v >> 8) & 255);
        out[i * 8 + 7] = (u8)(v & 255);
        i = i + 1;
    }
}

fn b64_at(u64 idx) -> u8 {
    u8* table = "./0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
    return(table[idx]);
}

// Core $6$ computation. salt16 is the (already truncated) salt bytes.
// Writes the 64-byte final digest to dc_out and returns 1.
fn crypt6_digest(u8* pw, u64 pwlen, u8* salt16, u64 saltlen, u64 rounds, u8* dc_out) -> u64 {
    u64 rem = 0;
    u64 take = 0;
    u64 n = 0;
    u64 i = 0;
    u64 rep = 0;
    sha_load_consts();
    // B = H(P || S || P)
    sha_init();
    sha_update(pw, pwlen);
    sha_update(salt16, saltlen);
    sha_update(pw, pwlen);
    sha_final(sha512crypt:db*adr);
    // A = H(P || S || B*len(P) || bit-loop(B|P))
    sha_init();
    sha_update(pw, pwlen);
    sha_update(salt16, saltlen);
    rem = pwlen;
    while (rem > 0) {
        take = rem;
        if (take > 64) {
            take = 64;
        }
        sha_update(sha512crypt:db*adr, take);
        rem = rem - take;
    }
    n = pwlen;
    while (n > 0) {
        if ((n & 1) == 1) {
            sha_update(sha512crypt:db*adr, 64);
        } else {
            sha_update(pw, pwlen);
        }
        n = n >> 1;
    }
    sha_final(sha512crypt:da*adr);
    copy_bytes(sha512crypt:dc*adr, 0, sha512crypt:da*adr, 64);
    // Pseq
    if (pwlen > 0) {
        sha_init();
        i = 0;
        while (i < pwlen) {
            sha_update(pw, pwlen);
            i = i + 1;
        }
        sha_final(sha512crypt:pdig*adr);
        i = 0;
        while (i < pwlen) {
            sha512crypt:dpseq[i] = sha512crypt:pdig[i % 64];
            i = i + 1;
        }
    }
    // Sseq = H(S * (16 + da[0]))[:saltlen]
    sha_init();
    rep = 16 + (u64)sha512crypt:da[0];
    i = 0;
    while (i < rep) {
        sha_update(salt16, saltlen);
        i = i + 1;
    }
    sha_final(sha512crypt:sdig*adr);
    i = 0;
    while (i < saltlen) {
        sha512crypt:dsseq[i] = sha512crypt:sdig[i];
        i = i + 1;
    }
    // Rounds
    i = 0;
    while (i < rounds) {
        sha_init();
        if ((i & 1) == 1) {
            sha_update(sha512crypt:dpseq*adr, pwlen);
        } else {
            sha_update(sha512crypt:dc*adr, 64);
        }
        if (i % 3 != 0) {
            sha_update(sha512crypt:dsseq*adr, saltlen);
        }
        if (i % 7 != 0) {
            sha_update(sha512crypt:dpseq*adr, pwlen);
        }
        if ((i & 1) == 1) {
            sha_update(sha512crypt:dc*adr, 64);
        } else {
            sha_update(sha512crypt:dpseq*adr, pwlen);
        }
        sha_final(sha512crypt:tmpd*adr);
        copy_bytes(sha512crypt:dc*adr, 0, sha512crypt:tmpd*adr, 64);
        i = i + 1;
    }
    copy_bytes(dc_out, 0, sha512crypt:dc*adr, 64);
    return(1);
}

fn crypt6_encode(u8* dc, u8* out) -> u64 {
    u64 o = 0;
    u64 k = 0;
    u64 w = 0;
    u64 a = 0;
    u64 b = 0;
    u64 c = 0;
    while (k < 63) {
        a = (u64)sha512crypt:tmap[k + 2];
        b = (u64)sha512crypt:tmap[k + 1];
        c = (u64)sha512crypt:tmap[k];
        w = (dc[a] << 16) | (dc[b] << 8) | (u64)dc[c];
        out[o] = b64_at(w & 63);
        o = o + 1;
        out[o] = b64_at((w >> 6) & 63);
        o = o + 1;
        out[o] = b64_at((w >> 12) & 63);
        o = o + 1;
        out[o] = b64_at((w >> 18) & 63);
        o = o + 1;
        k = k + 3;
    }
    w = (u64)dc[63];
    out[o] = b64_at(w & 63);
    o = o + 1;
    out[o] = b64_at((w >> 6) & 63);
    o = o + 1;
    out[o] = 0;
    return(o);
}

// Parse a $6$ setting prefix: "$6$" then optional "rounds=N$", then salt
// up to the next '$' or end. Returns total parsed setting length (without
// any trailing checksum), or 0 when malformed. Outputs via pointers:
// rounds_out, salt_full (ptr+len into setting), rounds_given.
fn crypt6_parse_setting(u8* setting, u64* rounds_out*o, u64* salt_ptrout*o, u64* salt_len*o, u64* rounds_given*o) -> u64 {
    u64 i = 3;
    u64 v = 0;
    u64 any = 0;
    u64 start = 0;
    if (setting[0] != 36 || setting[1] != 54 || setting[2] != 36) {
        return(0);
    }
    rounds_given = 0;
    rounds_out = 5000;
    if (setting[i] == 114 && setting[i + 1] == 111 && setting[i + 2] == 117 && setting[i + 3] == 110 && setting[i + 4] == 100 && setting[i + 5] == 115 && setting[i + 6] == 61) {
        i = i + 7;
        while (setting[i] >= 48 && setting[i] <= 57) {
            any = 1;
            if (v > (18446744073709551615 - (u64)(setting[i] - 48)) / 10) {
                return(0);
            }
            v = v * 10 + (u64)(setting[i] - 48);
            i = i + 1;
        }
        if (any == 0 || setting[i] != 36) {
            return(0);
        }
        if (v < 1000 || v > 999999999) {
            return(0);
        }
        rounds_out = v;
        rounds_given = 1;
        i = i + 1;
    }
    start = i;
    while (setting[i] != 0 && setting[i] != 36) {
        i = i + 1;
    }
    salt_ptrout = (u64)(setting + start);
    salt_len = i - start;
    return(i);
}

// Full hash: writes "$6$[rounds=N$]salt$<86 chars>" for pw under setting
// (setting may be a full stored hash or just the prefix). Returns length
// written, or 0 on failure (malformed setting / out-of-range rounds).
fn crypt6_hash(u8* pw, u64 pwlen, u8* setting, u8* out) -> u64 {
    u64 rounds = 5000;
    u64 salt_addr = 0;
    u8* salt_ptr = null;
    u64 salt_len = 0;
    u64 rounds_given = 0;
    u64 salt16_len = 0;
    u8 dc[64];
    u64 o = 0;
    u64 i = 0;
    u8* pre6 = "$6$";
    u8* pre_r = "rounds=";
    u8 nb[32];
    if (crypt6_parse_setting(setting, rounds*adr, salt_addr*adr, salt_len*adr, rounds_given*adr) == 0) {
        return(0);
    }
    salt_ptr = (u8*)salt_addr;
    salt16_len = salt_len;
    if (salt16_len > 16) {
        salt16_len = 16;
    }
    crypt6_digest(pw, pwlen, salt_ptr, salt16_len, rounds, dc*adr);
    while (i < 3) {
        out[o] = pre6[i];
        o = o + 1;
        i = i + 1;
    }
    if (rounds_given == 1) {
        i = 0;
        while (pre_r[i] != 0) {
            out[o] = pre_r[i];
            o = o + 1;
            i = i + 1;
        }
        utoa(rounds, nb*adr);
        i = 0;
        while (nb[i] != 0) {
            out[o] = nb[i];
            o = o + 1;
            i = i + 1;
        }
        out[o] = 36;
        o = o + 1;
    }
    i = 0;
    while (i < salt_len) {
        out[o] = salt_ptr[i];
        o = o + 1;
        i = i + 1;
    }
    out[o] = 36;
    o = o + 1;
    o = o + crypt6_encode(dc*adr, out + o);
    out[o] = 0;
    return(o);
}

// Convenience: SHA-512 of a buffer, hex-encoded (32..64 bytes -> 128 hex
// chars max; here always 64 bytes in, 128 hex chars out). For tests.
fn sha512_hex(u8* data, u64 len, u8* out) {
    u8 dig[64];
    u64 i = 0;
    u8* hexd = "0123456789abcdef";
    sha_load_consts();
    sha_init();
    sha_update(data, len);
    sha_final(dig*adr);
    while (i < 64) {
        out[i * 2] = hexd[(dig[i] >> 4) & 15];
        out[i * 2 + 1] = hexd[dig[i] & 15];
        i = i + 1;
    }
    out[128] = 0;
}
