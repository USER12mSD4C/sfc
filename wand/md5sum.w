sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <mem>

sect.ewil_md5
    u32 h[4];
    u32 m[16];
    u32 k[64];
    u32 sht[64];
    u32 gt[64];
    u64 k_ready = 0;
    u8 block[64];
    u64 blen = 0;
    u64 total = 0;
    u64 hash_err = 0;
    u8 rdbuf[16384];
    u64 rd_len = 0;
    u64 rd_pos = 0;
    u64 rd_fd = 0;
    u64 line_ptr = 0;
    u64 line_len = 0;
    u64 line_cap = 0;
    u64 ck_valid = 0;
    u64 ck_malformed = 0;
    u64 ck_mismatch = 0;
    u64 ck_unreadable = 0;
    u64 ck_lineno = 0;
    u8 exp_hash[33];
    u64 opt_binary = 0;
    u64 opt_binary_set = 0;
    u64 opt_check = 0;
    u64 opt_tag = 0;
    u64 opt_zero = 0;
    u64 opt_status = 0;
    u64 opt_quiet = 0;
    u64 opt_warn = 0;
    u64 opt_strict = 0;
    u64 files[2048];
    u64 nfiles = 0;
EOS

fn md5_k_init() {
    if (ewil_md5:k_ready == 1) { return; }
    ewil_md5:k_ready = 1;
    ewil_md5:k[0] = 0xd76aa478; ewil_md5:k[1] = 0xe8c7b756; ewil_md5:k[2] = 0x242070db; ewil_md5:k[3] = 0xc1bdceee;
    ewil_md5:k[4] = 0xf57c0faf; ewil_md5:k[5] = 0x4787c62a; ewil_md5:k[6] = 0xa8304613; ewil_md5:k[7] = 0xfd469501;
    ewil_md5:k[8] = 0x698098d8; ewil_md5:k[9] = 0x8b44f7af; ewil_md5:k[10] = 0xffff5bb1; ewil_md5:k[11] = 0x895cd7be;
    ewil_md5:k[12] = 0x6b901122; ewil_md5:k[13] = 0xfd987193; ewil_md5:k[14] = 0xa679438e; ewil_md5:k[15] = 0x49b40821;
    ewil_md5:k[16] = 0xf61e2562; ewil_md5:k[17] = 0xc040b340; ewil_md5:k[18] = 0x265e5a51; ewil_md5:k[19] = 0xe9b6c7aa;
    ewil_md5:k[20] = 0xd62f105d; ewil_md5:k[21] = 0x02441453; ewil_md5:k[22] = 0xd8a1e681; ewil_md5:k[23] = 0xe7d3fbc8;
    ewil_md5:k[24] = 0x21e1cde6; ewil_md5:k[25] = 0xc33707d6; ewil_md5:k[26] = 0xf4d50d87; ewil_md5:k[27] = 0x455a14ed;
    ewil_md5:k[28] = 0xa9e3e905; ewil_md5:k[29] = 0xfcefa3f8; ewil_md5:k[30] = 0x676f02d9; ewil_md5:k[31] = 0x8d2a4c8a;
    ewil_md5:k[32] = 0xfffa3942; ewil_md5:k[33] = 0x8771f681; ewil_md5:k[34] = 0x6d9d6122; ewil_md5:k[35] = 0xfde5380c;
    ewil_md5:k[36] = 0xa4beea44; ewil_md5:k[37] = 0x4bdecfa9; ewil_md5:k[38] = 0xf6bb4b60; ewil_md5:k[39] = 0xbebfbc70;
    ewil_md5:k[40] = 0x289b7ec6; ewil_md5:k[41] = 0xeaa127fa; ewil_md5:k[42] = 0xd4ef3085; ewil_md5:k[43] = 0x04881d05;
    ewil_md5:k[44] = 0xd9d4d039; ewil_md5:k[45] = 0xe6db99e5; ewil_md5:k[46] = 0x1fa27cf8; ewil_md5:k[47] = 0xc4ac5665;
    ewil_md5:k[48] = 0xf4292244; ewil_md5:k[49] = 0x432aff97; ewil_md5:k[50] = 0xab9423a7; ewil_md5:k[51] = 0xfc93a039;
    ewil_md5:k[52] = 0x655b59c3; ewil_md5:k[53] = 0x8f0ccc92; ewil_md5:k[54] = 0xffeff47d; ewil_md5:k[55] = 0x85845dd1;
    ewil_md5:k[56] = 0x6fa87e4f; ewil_md5:k[57] = 0xfe2ce6e0; ewil_md5:k[58] = 0xa3014314; ewil_md5:k[59] = 0x4e0811a1;
    ewil_md5:k[60] = 0xf7537e82; ewil_md5:k[61] = 0xbd3af235; ewil_md5:k[62] = 0x2ad7d2bb; ewil_md5:k[63] = 0xeb86d391;
    if (1) {
        u64 ti = 0;
        while (ti < 64) {
            ewil_md5:sht[ti] = (u32)md5_shift(ti);
            if (ti < 16) { ewil_md5:gt[ti] = (u32)ti; }
            else if (ti < 32) { ewil_md5:gt[ti] = (u32)((5 * ti + 1) % 16); }
            else if (ti < 48) { ewil_md5:gt[ti] = (u32)((3 * ti + 5) % 16); }
            else { ewil_md5:gt[ti] = (u32)((7 * ti) % 16); }
            ti = ti + 1;
        }
    }
}

fn rotl(u32 x, u64 n) -> u32 {
    return((x << n) | (x >> (32 - n)));
}

fn md5_shift(u64 i) -> u64 {
    u64 j = i % 4;
    if (i < 16) {
        if (j == 0) { return(7); }
        if (j == 1) { return(12); }
        if (j == 2) { return(17); }
        return(22);
    }
    if (i < 32) {
        if (j == 0) { return(5); }
        if (j == 1) { return(9); }
        if (j == 2) { return(14); }
        return(20);
    }
    if (i < 48) {
        if (j == 0) { return(4); }
        if (j == 1) { return(11); }
        if (j == 2) { return(16); }
        return(23);
    }
    if (j == 0) { return(6); }
    if (j == 1) { return(10); }
    if (j == 2) { return(15); }
    return(21);
}

fn md5_init() {
    md5_k_init();
    ewil_md5:h[0] = 0x67452301; ewil_md5:h[1] = 0xefcdab89;
    ewil_md5:h[2] = 0x98badcfe; ewil_md5:h[3] = 0x10325476;
    ewil_md5:blen = 0;
    ewil_md5:total = 0;
}

fn md5_block() {
    u32 a = 0;
    u32 b = 0;
    u32 c = 0;
    u32 d = 0;
    u32 f = 0;
    u32 tmp = 0;
    u32 x = 0;
    u32 m0 = 0;
    u32 m1 = 0;
    u32 m2 = 0;
    u32 m3 = 0;
    u32 m4 = 0;
    u32 m5 = 0;
    u32 m6 = 0;
    u32 m7 = 0;
    u32 m8 = 0;
    u32 m9 = 0;
    u32 m10 = 0;
    u32 m11 = 0;
    u32 m12 = 0;
    u32 m13 = 0;
    u32 m14 = 0;
    u32 m15 = 0;
    u32* bp = (u32*)ewil_md5:block*adr;
    m0 = bp[0];
    m1 = bp[1];
    m2 = bp[2];
    m3 = bp[3];
    m4 = bp[4];
    m5 = bp[5];
    m6 = bp[6];
    m7 = bp[7];
    m8 = bp[8];
    m9 = bp[9];
    m10 = bp[10];
    m11 = bp[11];
    m12 = bp[12];
    m13 = bp[13];
    m14 = bp[14];
    m15 = bp[15];
    a = ewil_md5:h[0]; b = ewil_md5:h[1]; c = ewil_md5:h[2]; d = ewil_md5:h[3];
    f = (b & c) | ((b ^ 0xffffffff) & d);
    x = a + f + 0xd76aa478 + m0;
    tmp = d; d = c; c = b;
    b = b + ((x << 7) | (x >> 25));
    a = tmp;
    f = (b & c) | ((b ^ 0xffffffff) & d);
    x = a + f + 0xe8c7b756 + m1;
    tmp = d; d = c; c = b;
    b = b + ((x << 12) | (x >> 20));
    a = tmp;
    f = (b & c) | ((b ^ 0xffffffff) & d);
    x = a + f + 0x242070db + m2;
    tmp = d; d = c; c = b;
    b = b + ((x << 17) | (x >> 15));
    a = tmp;
    f = (b & c) | ((b ^ 0xffffffff) & d);
    x = a + f + 0xc1bdceee + m3;
    tmp = d; d = c; c = b;
    b = b + ((x << 22) | (x >> 10));
    a = tmp;
    f = (b & c) | ((b ^ 0xffffffff) & d);
    x = a + f + 0xf57c0faf + m4;
    tmp = d; d = c; c = b;
    b = b + ((x << 7) | (x >> 25));
    a = tmp;
    f = (b & c) | ((b ^ 0xffffffff) & d);
    x = a + f + 0x4787c62a + m5;
    tmp = d; d = c; c = b;
    b = b + ((x << 12) | (x >> 20));
    a = tmp;
    f = (b & c) | ((b ^ 0xffffffff) & d);
    x = a + f + 0xa8304613 + m6;
    tmp = d; d = c; c = b;
    b = b + ((x << 17) | (x >> 15));
    a = tmp;
    f = (b & c) | ((b ^ 0xffffffff) & d);
    x = a + f + 0xfd469501 + m7;
    tmp = d; d = c; c = b;
    b = b + ((x << 22) | (x >> 10));
    a = tmp;
    f = (b & c) | ((b ^ 0xffffffff) & d);
    x = a + f + 0x698098d8 + m8;
    tmp = d; d = c; c = b;
    b = b + ((x << 7) | (x >> 25));
    a = tmp;
    f = (b & c) | ((b ^ 0xffffffff) & d);
    x = a + f + 0x8b44f7af + m9;
    tmp = d; d = c; c = b;
    b = b + ((x << 12) | (x >> 20));
    a = tmp;
    f = (b & c) | ((b ^ 0xffffffff) & d);
    x = a + f + 0xffff5bb1 + m10;
    tmp = d; d = c; c = b;
    b = b + ((x << 17) | (x >> 15));
    a = tmp;
    f = (b & c) | ((b ^ 0xffffffff) & d);
    x = a + f + 0x895cd7be + m11;
    tmp = d; d = c; c = b;
    b = b + ((x << 22) | (x >> 10));
    a = tmp;
    f = (b & c) | ((b ^ 0xffffffff) & d);
    x = a + f + 0x6b901122 + m12;
    tmp = d; d = c; c = b;
    b = b + ((x << 7) | (x >> 25));
    a = tmp;
    f = (b & c) | ((b ^ 0xffffffff) & d);
    x = a + f + 0xfd987193 + m13;
    tmp = d; d = c; c = b;
    b = b + ((x << 12) | (x >> 20));
    a = tmp;
    f = (b & c) | ((b ^ 0xffffffff) & d);
    x = a + f + 0xa679438e + m14;
    tmp = d; d = c; c = b;
    b = b + ((x << 17) | (x >> 15));
    a = tmp;
    f = (b & c) | ((b ^ 0xffffffff) & d);
    x = a + f + 0x49b40821 + m15;
    tmp = d; d = c; c = b;
    b = b + ((x << 22) | (x >> 10));
    a = tmp;
    f = (d & b) | ((d ^ 0xffffffff) & c);
    x = a + f + 0xf61e2562 + m1;
    tmp = d; d = c; c = b;
    b = b + ((x << 5) | (x >> 27));
    a = tmp;
    f = (d & b) | ((d ^ 0xffffffff) & c);
    x = a + f + 0xc040b340 + m6;
    tmp = d; d = c; c = b;
    b = b + ((x << 9) | (x >> 23));
    a = tmp;
    f = (d & b) | ((d ^ 0xffffffff) & c);
    x = a + f + 0x265e5a51 + m11;
    tmp = d; d = c; c = b;
    b = b + ((x << 14) | (x >> 18));
    a = tmp;
    f = (d & b) | ((d ^ 0xffffffff) & c);
    x = a + f + 0xe9b6c7aa + m0;
    tmp = d; d = c; c = b;
    b = b + ((x << 20) | (x >> 12));
    a = tmp;
    f = (d & b) | ((d ^ 0xffffffff) & c);
    x = a + f + 0xd62f105d + m5;
    tmp = d; d = c; c = b;
    b = b + ((x << 5) | (x >> 27));
    a = tmp;
    f = (d & b) | ((d ^ 0xffffffff) & c);
    x = a + f + 0x02441453 + m10;
    tmp = d; d = c; c = b;
    b = b + ((x << 9) | (x >> 23));
    a = tmp;
    f = (d & b) | ((d ^ 0xffffffff) & c);
    x = a + f + 0xd8a1e681 + m15;
    tmp = d; d = c; c = b;
    b = b + ((x << 14) | (x >> 18));
    a = tmp;
    f = (d & b) | ((d ^ 0xffffffff) & c);
    x = a + f + 0xe7d3fbc8 + m4;
    tmp = d; d = c; c = b;
    b = b + ((x << 20) | (x >> 12));
    a = tmp;
    f = (d & b) | ((d ^ 0xffffffff) & c);
    x = a + f + 0x21e1cde6 + m9;
    tmp = d; d = c; c = b;
    b = b + ((x << 5) | (x >> 27));
    a = tmp;
    f = (d & b) | ((d ^ 0xffffffff) & c);
    x = a + f + 0xc33707d6 + m14;
    tmp = d; d = c; c = b;
    b = b + ((x << 9) | (x >> 23));
    a = tmp;
    f = (d & b) | ((d ^ 0xffffffff) & c);
    x = a + f + 0xf4d50d87 + m3;
    tmp = d; d = c; c = b;
    b = b + ((x << 14) | (x >> 18));
    a = tmp;
    f = (d & b) | ((d ^ 0xffffffff) & c);
    x = a + f + 0x455a14ed + m8;
    tmp = d; d = c; c = b;
    b = b + ((x << 20) | (x >> 12));
    a = tmp;
    f = (d & b) | ((d ^ 0xffffffff) & c);
    x = a + f + 0xa9e3e905 + m13;
    tmp = d; d = c; c = b;
    b = b + ((x << 5) | (x >> 27));
    a = tmp;
    f = (d & b) | ((d ^ 0xffffffff) & c);
    x = a + f + 0xfcefa3f8 + m2;
    tmp = d; d = c; c = b;
    b = b + ((x << 9) | (x >> 23));
    a = tmp;
    f = (d & b) | ((d ^ 0xffffffff) & c);
    x = a + f + 0x676f02d9 + m7;
    tmp = d; d = c; c = b;
    b = b + ((x << 14) | (x >> 18));
    a = tmp;
    f = (d & b) | ((d ^ 0xffffffff) & c);
    x = a + f + 0x8d2a4c8a + m12;
    tmp = d; d = c; c = b;
    b = b + ((x << 20) | (x >> 12));
    a = tmp;
    f = b ^ c ^ d;
    x = a + f + 0xfffa3942 + m5;
    tmp = d; d = c; c = b;
    b = b + ((x << 4) | (x >> 28));
    a = tmp;
    f = b ^ c ^ d;
    x = a + f + 0x8771f681 + m8;
    tmp = d; d = c; c = b;
    b = b + ((x << 11) | (x >> 21));
    a = tmp;
    f = b ^ c ^ d;
    x = a + f + 0x6d9d6122 + m11;
    tmp = d; d = c; c = b;
    b = b + ((x << 16) | (x >> 16));
    a = tmp;
    f = b ^ c ^ d;
    x = a + f + 0xfde5380c + m14;
    tmp = d; d = c; c = b;
    b = b + ((x << 23) | (x >> 9));
    a = tmp;
    f = b ^ c ^ d;
    x = a + f + 0xa4beea44 + m1;
    tmp = d; d = c; c = b;
    b = b + ((x << 4) | (x >> 28));
    a = tmp;
    f = b ^ c ^ d;
    x = a + f + 0x4bdecfa9 + m4;
    tmp = d; d = c; c = b;
    b = b + ((x << 11) | (x >> 21));
    a = tmp;
    f = b ^ c ^ d;
    x = a + f + 0xf6bb4b60 + m7;
    tmp = d; d = c; c = b;
    b = b + ((x << 16) | (x >> 16));
    a = tmp;
    f = b ^ c ^ d;
    x = a + f + 0xbebfbc70 + m10;
    tmp = d; d = c; c = b;
    b = b + ((x << 23) | (x >> 9));
    a = tmp;
    f = b ^ c ^ d;
    x = a + f + 0x289b7ec6 + m13;
    tmp = d; d = c; c = b;
    b = b + ((x << 4) | (x >> 28));
    a = tmp;
    f = b ^ c ^ d;
    x = a + f + 0xeaa127fa + m0;
    tmp = d; d = c; c = b;
    b = b + ((x << 11) | (x >> 21));
    a = tmp;
    f = b ^ c ^ d;
    x = a + f + 0xd4ef3085 + m3;
    tmp = d; d = c; c = b;
    b = b + ((x << 16) | (x >> 16));
    a = tmp;
    f = b ^ c ^ d;
    x = a + f + 0x04881d05 + m6;
    tmp = d; d = c; c = b;
    b = b + ((x << 23) | (x >> 9));
    a = tmp;
    f = b ^ c ^ d;
    x = a + f + 0xd9d4d039 + m9;
    tmp = d; d = c; c = b;
    b = b + ((x << 4) | (x >> 28));
    a = tmp;
    f = b ^ c ^ d;
    x = a + f + 0xe6db99e5 + m12;
    tmp = d; d = c; c = b;
    b = b + ((x << 11) | (x >> 21));
    a = tmp;
    f = b ^ c ^ d;
    x = a + f + 0x1fa27cf8 + m15;
    tmp = d; d = c; c = b;
    b = b + ((x << 16) | (x >> 16));
    a = tmp;
    f = b ^ c ^ d;
    x = a + f + 0xc4ac5665 + m2;
    tmp = d; d = c; c = b;
    b = b + ((x << 23) | (x >> 9));
    a = tmp;
    f = c ^ (b | (d ^ 0xffffffff));
    x = a + f + 0xf4292244 + m0;
    tmp = d; d = c; c = b;
    b = b + ((x << 6) | (x >> 26));
    a = tmp;
    f = c ^ (b | (d ^ 0xffffffff));
    x = a + f + 0x432aff97 + m7;
    tmp = d; d = c; c = b;
    b = b + ((x << 10) | (x >> 22));
    a = tmp;
    f = c ^ (b | (d ^ 0xffffffff));
    x = a + f + 0xab9423a7 + m14;
    tmp = d; d = c; c = b;
    b = b + ((x << 15) | (x >> 17));
    a = tmp;
    f = c ^ (b | (d ^ 0xffffffff));
    x = a + f + 0xfc93a039 + m5;
    tmp = d; d = c; c = b;
    b = b + ((x << 21) | (x >> 11));
    a = tmp;
    f = c ^ (b | (d ^ 0xffffffff));
    x = a + f + 0x655b59c3 + m12;
    tmp = d; d = c; c = b;
    b = b + ((x << 6) | (x >> 26));
    a = tmp;
    f = c ^ (b | (d ^ 0xffffffff));
    x = a + f + 0x8f0ccc92 + m3;
    tmp = d; d = c; c = b;
    b = b + ((x << 10) | (x >> 22));
    a = tmp;
    f = c ^ (b | (d ^ 0xffffffff));
    x = a + f + 0xffeff47d + m10;
    tmp = d; d = c; c = b;
    b = b + ((x << 15) | (x >> 17));
    a = tmp;
    f = c ^ (b | (d ^ 0xffffffff));
    x = a + f + 0x85845dd1 + m1;
    tmp = d; d = c; c = b;
    b = b + ((x << 21) | (x >> 11));
    a = tmp;
    f = c ^ (b | (d ^ 0xffffffff));
    x = a + f + 0x6fa87e4f + m8;
    tmp = d; d = c; c = b;
    b = b + ((x << 6) | (x >> 26));
    a = tmp;
    f = c ^ (b | (d ^ 0xffffffff));
    x = a + f + 0xfe2ce6e0 + m15;
    tmp = d; d = c; c = b;
    b = b + ((x << 10) | (x >> 22));
    a = tmp;
    f = c ^ (b | (d ^ 0xffffffff));
    x = a + f + 0xa3014314 + m6;
    tmp = d; d = c; c = b;
    b = b + ((x << 15) | (x >> 17));
    a = tmp;
    f = c ^ (b | (d ^ 0xffffffff));
    x = a + f + 0x4e0811a1 + m13;
    tmp = d; d = c; c = b;
    b = b + ((x << 21) | (x >> 11));
    a = tmp;
    f = c ^ (b | (d ^ 0xffffffff));
    x = a + f + 0xf7537e82 + m4;
    tmp = d; d = c; c = b;
    b = b + ((x << 6) | (x >> 26));
    a = tmp;
    f = c ^ (b | (d ^ 0xffffffff));
    x = a + f + 0xbd3af235 + m11;
    tmp = d; d = c; c = b;
    b = b + ((x << 10) | (x >> 22));
    a = tmp;
    f = c ^ (b | (d ^ 0xffffffff));
    x = a + f + 0x2ad7d2bb + m2;
    tmp = d; d = c; c = b;
    b = b + ((x << 15) | (x >> 17));
    a = tmp;
    f = c ^ (b | (d ^ 0xffffffff));
    x = a + f + 0xeb86d391 + m9;
    tmp = d; d = c; c = b;
    b = b + ((x << 21) | (x >> 11));
    a = tmp;
    ewil_md5:h[0] = ewil_md5:h[0] + a; ewil_md5:h[1] = ewil_md5:h[1] + b;
    ewil_md5:h[2] = ewil_md5:h[2] + c; ewil_md5:h[3] = ewil_md5:h[3] + d;
    ewil_md5:blen = 0;
}

fn md5_update(u8* data, u64 n) {
    u64 i = 0;
    u64 j = 0;
    ewil_md5:total = ewil_md5:total + n;
    while (i < n) {
        if (ewil_md5:blen == 0 && n - i >= 64) {
            memcpy(ewil_md5:block*adr, data + i, 64);
            md5_block();
            i = i + 64;
        } else {
            ewil_md5:block[ewil_md5:blen] = data[i];
            ewil_md5:blen = ewil_md5:blen + 1;
            i = i + 1;
            if (ewil_md5:blen == 64) { md5_block(); }
        }
    }
}

fn md5_final() {
    u64 bits = ewil_md5:total * 8;
    u64 i = 0;
    ewil_md5:block[ewil_md5:blen] = 0x80;
    ewil_md5:blen = ewil_md5:blen + 1;
    if (ewil_md5:blen > 56) {
        while (ewil_md5:blen < 64) { ewil_md5:block[ewil_md5:blen] = 0; ewil_md5:blen = ewil_md5:blen + 1; }
        md5_block();
    }
    while (ewil_md5:blen < 56) { ewil_md5:block[ewil_md5:blen] = 0; ewil_md5:blen = ewil_md5:blen + 1; }
    i = 0;
    // MD5 length is little-endian.
    while (i < 8) { ewil_md5:block[56 + i] = (u8)(bits >> (i * 8)); i = i + 1; }
    ewil_md5:blen = 64;
    md5_block();
}

fn print_hex32(u32 v) {
    u8 d[8];
    u64 i = 0;
    u64 n = 0;
    while (i < 8) {
        u64 sh = 28 - i * 4;
        u64 nib = ((u64)v >> sh) & 15;
        if (nib < 10) { d[i] = (u8)(48 + nib); } else { d[i] = (u8)(97 + nib - 10); }
        i = i + 1;
    }
    while (n < 8) { print_char(d[n]); n = n + 1; }
}

fn print_hex8(u8 b) {
    u8 hi = b >> 4;
    u8 lo = b & 15;
    if (hi < 10) { print_char((u8)(48 + hi)); } else { print_char((u8)(97 + hi - 10)); }
    if (lo < 10) { print_char((u8)(48 + lo)); } else { print_char((u8)(97 + lo - 10)); }
}

fn md5_print() {
    // MD5 words are printed as little-endian bytes.
    u64 i = 0;
    u64 j = 0;
    while (i < 4) {
        j = 0;
        while (j < 4) { print_hex8((u8)(ewil_md5:h[i] >> (j * 8))); j = j + 1; }
        i = i + 1;
    }
}

fn hash_fd_hex(u64 fd, u8* out) -> u64 {
    u8 buf[32768];
    i64 n = 0;
    u64 i = 0;
    u64 j = 0;
    u8* hexd = "0123456789abcdef";
    md5_init();
    while (1) {
        n = sys_read(fd, buf*adr, 32768);
        if (n < 0) {
            ewil_md5:hash_err = (u64)(0 - n);
            return(1);
        }
        if (n == 0) { break; }
        md5_update(buf*adr, (u64)n);
    }
    md5_final();
    i = 0;
    while (i < 4) {
        j = 0;
        while (j < 4) {
            u8 b = (u8)(ewil_md5:h[i] >> (j * 8));
            out[i * 8 + j * 2] = hexd[b >> 4];
            out[i * 8 + j * 2 + 1] = hexd[b & 15];
            j = j + 1;
        }
        i = i + 1;
    }
    out[32] = 0;
    return(0);
}

fn print_octal_err(u64 e) {
    eprint(strerror(e));
}

fn name_needs_escape(u8* name) -> u64 {
    u64 i = 0;
    while (name[i] != 0) {
        if (name[i] == 92 || name[i] == 10) { return(1); }
        i = i + 1;
    }
    return(0);
}

fn print_name_escaped(u8* name) {
    u64 i = 0;
    while (name[i] != 0) {
        if (name[i] == 92) {
            print_char(92);
            print_char(92);
        } else if (name[i] == 10) {
            print_char(92);
            print_char(110);
        } else {
            print_char(name[i]);
        }
        i = i + 1;
    }
}

fn hash_one(u64 fd, u8* name) -> u64 {
    u8 hex[33];
    u64 esc = 0;
    if (ewil_md5:opt_zero == 0) {
        esc = name_needs_escape(name);
    }
    if (hash_fd_hex(fd, hex*adr) == 1) {
        eprint("md5sum: ");
        eprint(name);
        eprint(": ");
        print_octal_err(ewil_md5:hash_err);
        eprint("\n");
        return(1);
    }
    if (ewil_md5:opt_tag == 1) {
        if (esc == 1) { print_char(92); }
        print_string("MD5 (");
        if (ewil_md5:opt_zero == 1) {
            print_string(name);
        } else {
            print_name_escaped(name);
        }
        print_string(") = ");
        print_string(hex*adr);
    } else {
        if (esc == 1) { print_char(92); }
        print_string(hex*adr);
        if (ewil_md5:opt_binary == 1) {
            print_string(" *");
        } else {
            print_string("  ");
        }
        if (ewil_md5:opt_zero == 1) {
            print_string(name);
        } else {
            print_name_escaped(name);
        }
    }
    if (ewil_md5:opt_zero == 1) {
        print_char(0);
    } else {
        print_char(10);
    }
    return(0);
}

// ---------- buffered line reader for --check ----------
fn rd_fill() -> u64 {
    i64 n = sys_read(ewil_md5:rd_fd, ewil_md5:rdbuf*adr, 16384);
    if (n < 0) {
        ewil_md5:hash_err = (u64)(0 - n);
        ewil_md5:rd_len = 0;
        ewil_md5:rd_pos = 0;
        return(0);
    }
    if (n == 0) {
        ewil_md5:rd_len = 0;
        ewil_md5:rd_pos = 0;
        return(0);
    }
    ewil_md5:rd_len = (u64)n;
    ewil_md5:rd_pos = 0;
    return(1);
}

fn line_reserve(u64 need) {
    u64 ncap = ewil_md5:line_cap;
    u8* nb = null;
    if (need <= ncap) { return; }
    if (ncap == 0) { ncap = 1024; }
    while (ncap < need) { ncap = ncap * 2; }
    nb = malloc(ncap);
    if (nb == null) { return; }
    if (ewil_md5:line_ptr != 0) {
        memcpy(nb, (u8*)ewil_md5:line_ptr, ewil_md5:line_len);
    }
    ewil_md5:line_ptr = (u64)nb;
    ewil_md5:line_cap = ncap;
}

// Returns line length, or -1 at EOF with no data.
fn rd_line() -> i64 {
    u8 c = 0;
    u64 got = 0;
    ewil_md5:line_len = 0;
    while (1) {
        if (ewil_md5:rd_pos >= ewil_md5:rd_len) {
            if (rd_fill() == 0) { break; }
        }
        c = ewil_md5:rdbuf[ewil_md5:rd_pos];
        ewil_md5:rd_pos = ewil_md5:rd_pos + 1;
        if (c == 10) {
            got = 1;
            break;
        }
        line_reserve(ewil_md5:line_len + 2);
        u8* lb = (u8*)ewil_md5:line_ptr;
        lb[ewil_md5:line_len] = c;
        ewil_md5:line_len = ewil_md5:line_len + 1;
        got = 1;
    }
    line_reserve(ewil_md5:line_len + 1);
    if (ewil_md5:line_ptr != 0) {
        u8* lb2 = (u8*)ewil_md5:line_ptr;
        lb2[ewil_md5:line_len] = 0;
    }
    if (got == 0) { return(-1); }
    return((i64)ewil_md5:line_len);
}

fn is_hex(u8 c) -> u64 {
    if (c >= 48 && c <= 57) { return(1); }
    if (c >= 97 && c <= 102) { return(1); }
    if (c >= 65 && c <= 70) { return(1); }
    return(0);
}

fn hex_lower(u8 c) -> u8 {
    if (c >= 65 && c <= 70) { return((u8)(c + 32)); }
    return(c);
}

// Parse one check line. On success sets exp_hash and returns name
// offset/length via sect line buffer (unescaped in place when needed).
// Returns 1 on success, 0 on malformed.
fn parse_check_line() -> u64 {
    u8* line = (u8*)ewil_md5:line_ptr;
    u64 len = ewil_md5:line_len;
    u64 start = 0;
    u64 escaped = 0;
    u64 i = 0;
    if (len == 0) { return(0); }
    if (line[0] == 92) {
        escaped = 1;
        start = 1;
    }
    // BSD tag format: MD5 (name) = hash
    if (len - start >= 5 && memcmp(line + start, "MD5 (", 5) == 0) {
        u64 name_b = start + 5;
        u64 j = name_b;
        u64 name_e = 0;
        u64 hash_b = 0;
        while (j + 3 < len) {
            if (line[j] == 41 && line[j + 1] == 32 && line[j + 2] == 61 && line[j + 3] == 32) {
                name_e = j;
                hash_b = j + 4;
                break;
            }
            j = j + 1;
        }
        if (hash_b == 0) { return(0); }
        if (len - hash_b != 32) { return(0); }
        i = 0;
        while (i < 32) {
            if (is_hex(line[hash_b + i]) == 0) { return(0); }
            ewil_md5:exp_hash[i] = hex_lower(line[hash_b + i]);
            i = i + 1;
        }
        ewil_md5:exp_hash[32] = 0;
        if (name_e <= name_b) { return(0); }
        return(check_unescape(name_b, name_e, escaped));
    }
    // GNU format: HASH SP MODECHAR NAME
    if (len - start < 35) { return(0); }
    i = 0;
    while (i < 32) {
        if (is_hex(line[start + i]) == 0) { return(0); }
        ewil_md5:exp_hash[i] = hex_lower(line[start + i]);
        i = i + 1;
    }
    ewil_md5:exp_hash[32] = 0;
    if (line[start + 32] != 32) { return(0); }
    if (line[start + 33] != 32 && line[start + 33] != 42) { return(0); }
    if (len - (start + 34) == 0) { return(0); }
    return(check_unescape(start + 34, len, escaped));
}

// Unescape name in place if needed; compact and NUL-terminate.
// Returns 1 (name ready at its offset; offset stored in line_ptr window).
fn check_unescape(u64 nb, u64 ne, u64 escaped) -> u64 {
    u8* line = (u8*)ewil_md5:line_ptr;
    u64 w = nb;
    u64 r = nb;
    if (escaped == 1) {
        while (r < ne) {
            if (line[r] == 92 && r + 1 < ne) {
                u8 c = line[r + 1];
                if (c == 92) {
                    line[w] = 92;
                } else if (c == 110) {
                    line[w] = 10;
                } else if (c == 114) {
                    line[w] = 13;
                } else if (c == 116) {
                    line[w] = 9;
                } else {
                    line[w] = 92;
                    w = w + 1;
                    line[w] = c;
                }
                w = w + 1;
                r = r + 2;
            } else {
                line[w] = line[r];
                w = w + 1;
                r = r + 1;
            }
        }
        ne = w;
    }
    line[ne] = 0;
    ewil_md5:line_len = ne;
    // stash name offset in rd_pos-independent globals via exp_hash area? use hash_err no.
    // Store offset into a dedicated reuse: encode in line_cap high? Instead return via ck_lineno? No:
    // We pass the offset back through ewil_md5:total (unused during check).
    ewil_md5:total = nb;
    return(1);
}

fn check_stream(u64 fd, u8* source, u64 is_stdin) -> u64 {
    u64 failed = 0;
    i64 llen = 0;
    u8 hex[33];
    ewil_md5:rd_fd = fd;
    ewil_md5:rd_len = 0;
    ewil_md5:rd_pos = 0;
    ewil_md5:ck_valid = 0;
    ewil_md5:ck_malformed = 0;
    ewil_md5:ck_mismatch = 0;
    ewil_md5:ck_unreadable = 0;
    ewil_md5:ck_lineno = 0;
    while (1) {
        llen = rd_line();
        if (llen < 0) { break; }
        ewil_md5:ck_lineno = ewil_md5:ck_lineno + 1;
        if (parse_check_line() == 0) {
            ewil_md5:ck_malformed = ewil_md5:ck_malformed + 1;
            if (ewil_md5:opt_warn == 1 && ewil_md5:opt_status == 0) {
                eprint("md5sum: ");
                if (is_stdin == 1) {
                    eprint("'standard input'");
                } else {
                    eprint(source);
                }
                eprint(": ");
                if (1) {
                    u8 nb[24];
                    utoa(ewil_md5:ck_lineno, nb*adr);
                    eprint(nb*adr);
                }
                eprint(": improperly formatted MD5 checksum line\n");
            }
            continue;
        }
        ewil_md5:ck_valid = ewil_md5:ck_valid + 1;
        if (1) {
            u8* line = (u8*)ewil_md5:line_ptr;
            u8* name = line + ewil_md5:total;
            u64 hfd = 0;
            u64 herr = 0;
            u64 is_stdin_name = 0;
            if (name[0] == 45 && name[1] == 0) {
                is_stdin_name = 1;
                hfd = 0;
            } else {
                hfd = sys_open(name, O_RDONLY, 0);
                if (syscall_error(hfd) == 1) {
                    herr = 0 - hfd;
                }
            }
            if (herr == 0 && hash_fd_hex(hfd, hex*adr) == 1) {
                herr = ewil_md5:hash_err;
            }
            if (is_stdin_name == 0 && herr == 0) {
                sys_close(hfd);
            }
            if (herr != 0) {
                ewil_md5:ck_unreadable = ewil_md5:ck_unreadable + 1;
                failed = 1;
                if (ewil_md5:opt_status == 0) {
                    print_result_name(name);
                    print_string(": FAILED open or read\n");
                    eprint("md5sum: ");
                    eprint(name);
                    eprint(": ");
                    print_octal_err(herr);
                    eprint("\n");
                }
            } else if (strcmp(hex*adr, ewil_md5:exp_hash*adr) == 0) {
                if (ewil_md5:opt_status == 0 && ewil_md5:opt_quiet == 0) {
                    print_result_name(name);
                    print_string(": OK\n");
                }
            } else {
                ewil_md5:ck_mismatch = ewil_md5:ck_mismatch + 1;
                failed = 1;
                if (ewil_md5:opt_status == 0) {
                    print_result_name(name);
                    print_string(": FAILED\n");
                }
            }
        }
    }
    if (ewil_md5:opt_status == 0) {
        if (ewil_md5:ck_valid == 0) {
            eprint("md5sum: ");
            if (is_stdin == 1) {
                eprint("'standard input'");
            } else {
                eprint(source);
            }
            eprint(": no properly formatted checksum lines found\n");
            failed = 1;
        } else {
            if (ewil_md5:ck_malformed > 0) {
                eprint("md5sum: WARNING: ");
                if (1) {
                    u8 nb[24];
                    utoa(ewil_md5:ck_malformed, nb*adr);
                    eprint(nb*adr);
                }
                if (ewil_md5:ck_malformed == 1) {
                    eprint(" line is improperly formatted\n");
                } else {
                    eprint(" lines are improperly formatted\n");
                }
                if (ewil_md5:opt_strict == 1) {
                    failed = 1;
                }
            }
            if (ewil_md5:ck_unreadable > 0) {
                eprint("md5sum: WARNING: ");
                if (1) {
                    u8 nb[24];
                    utoa(ewil_md5:ck_unreadable, nb*adr);
                    eprint(nb*adr);
                }
                if (ewil_md5:ck_unreadable == 1) {
                    eprint(" listed file could not be read\n");
                } else {
                    eprint(" listed files could not be read\n");
                }
            }
            if (ewil_md5:ck_mismatch > 0) {
                eprint("md5sum: WARNING: ");
                if (1) {
                    u8 nb[24];
                    utoa(ewil_md5:ck_mismatch, nb*adr);
                    eprint(nb*adr);
                }
                if (ewil_md5:ck_mismatch == 1) {
                    eprint(" computed checksum did NOT match\n");
                } else {
                    eprint(" computed checksums did NOT match\n");
                }
            }
        }
    } else {
        if (ewil_md5:ck_valid == 0) {
            failed = 1;
        }
        if (ewil_md5:opt_strict == 1 && ewil_md5:ck_malformed > 0) {
            failed = 1;
        }
    }
    return(failed);
}


fn name_is_safe_byte(u8 c) -> u64 {
    if (c >= 48 && c <= 57) { return(1); }
    if (c >= 65 && c <= 90) { return(1); }
    if (c >= 97 && c <= 122) { return(1); }
    if (c >= 128) { return(1); }
    if (c == 95 || c == 64 || c == 37 || c == 43 || c == 61 || c == 58 || c == 44 || c == 46 || c == 47 || c == 45) { return(1); }
    return(0);
}

// GNU quotearg (shell-escape) styling for --check result filenames.
fn print_result_name(u8* name) {
    u64 i = 0;
    u64 all_safe = 1;
    u64 has_ctrl = 0;
    u64 has_quote = 0;
    u8 c = 0;
    while (name[i] != 0) {
        c = name[i];
        if (name_is_safe_byte(c) == 0) { all_safe = 0; }
        if (c < 32 || c == 127) { has_ctrl = 1; }
        if (c == 39) { has_quote = 1; }
        i = i + 1;
    }
    if (all_safe == 1) {
        print_string(name);
        return;
    }
    if (has_quote == 1 && has_ctrl == 0) {
        print_char(34);
        i = 0;
        while (name[i] != 0) {
            c = name[i];
            if (c == 92 || c == 34 || c == 36 || c == 96) { print_char(92); }
            print_char(c);
            i = i + 1;
        }
        print_char(34);
        return;
    }
    print_char(39);
    i = 0;
    while (name[i] != 0) {
        c = name[i];
        if (c == 39) {
            print_char(39);
            print_char(34);
            print_char(39);
            print_char(34);
            print_char(39);
        } else if (c == 10) {
            print_char(39);
            print_char(36);
            print_char(39);
            print_char(92);
            print_char(110);
            print_char(39);
            print_char(39);
        } else if (c == 9) {
            print_char(39);
            print_char(36);
            print_char(39);
            print_char(92);
            print_char(116);
            print_char(39);
            print_char(39);
        } else if (c == 13) {
            print_char(39);
            print_char(36);
            print_char(39);
            print_char(92);
            print_char(114);
            print_char(39);
            print_char(39);
        } else if (c < 32 || c == 127) {
            u8 hx[3];
            u8* hd = "0123456789abcdef";
            hx[0] = hd[c >> 4];
            hx[1] = hd[c & 15];
            hx[2] = 0;
            print_char(39);
            print_char(36);
            print_char(39);
            print_char(92);
            print_char(120);
            print_string(hx*adr);
            print_char(39);
            print_char(39);
        } else {
            print_char(c);
        }
        i = i + 1;
    }
    print_char(39);
}

fn print_help() {
    print_string("Usage: md5sum [OPTION]... [FILE]...\nPrint MD5 (128-bit) checksums.\n\n  -b, --binary      read in binary mode (no-op on this platform)\n  -c, --check       read checksums from the FILEs and check them\n      --tag         create a BSD-style checksum\n  -t, --text        read in text mode (default)\n  -z, --zero        end each output line with NUL, not newline\n      --status      suppress all output except for errors\n      --quiet       suppress progress output, only print failures\n      --warn        warn about improperly formatted lines\n      --strict      exit nonzero if any line is improperly formatted\n      --help     display this help and exit\n      --version  output version information and exit\n\nWith no FILE, or when FILE is -, read standard input.");
}

fn err_unrecognized(u8* arg) -> u64 {
    eprint("md5sum: unrecognized option '");
    eprint(arg);
    eprint("'\nTry 'md5sum --help' for more information.\n");
    return(1);
}

fn err_invalid_short(u8 c) -> u64 {
    eprint("md5sum: invalid option -- '");
    print_char_err(c);
    eprint("'\nTry 'md5sum --help' for more information.\n");
    return(1);
}

fn print_char_err(u8 c) {
    u8 b[2];
    b[0] = c;
    b[1] = 0;
    eprint(b*adr);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 i = 1;
    u64 rc = 0;
    u64 end_of_opts = 0;
    mem_init(1073741824);
    ewil_md5:opt_binary = 0;
    ewil_md5:opt_binary_set = 0;
    ewil_md5:opt_check = 0;
    ewil_md5:opt_tag = 0;
    ewil_md5:opt_zero = 0;
    ewil_md5:opt_status = 0;
    ewil_md5:opt_quiet = 0;
    ewil_md5:opt_warn = 0;
    ewil_md5:opt_strict = 0;
    ewil_md5:nfiles = 0;
    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (end_of_opts == 0 && a[0] == 45 && a[1] != 0) {
            if (strcmp(a, "--") == 0) {
                end_of_opts = 1;
            } else if (strcmp(a, "--binary") == 0) {
                ewil_md5:opt_binary = 1;
                ewil_md5:opt_binary_set = 1;
            } else if (strcmp(a, "--text") == 0) {
                ewil_md5:opt_binary = 0;
                ewil_md5:opt_binary_set = 1;
            } else if (strcmp(a, "--check") == 0) {
                ewil_md5:opt_check = 1;
            } else if (strcmp(a, "--tag") == 0) {
                ewil_md5:opt_tag = 1;
            } else if (strcmp(a, "--zero") == 0) {
                ewil_md5:opt_zero = 1;
            } else if (strcmp(a, "--status") == 0) {
                ewil_md5:opt_status = 1;
            } else if (strcmp(a, "--quiet") == 0) {
                ewil_md5:opt_quiet = 1;
            } else if (strcmp(a, "--warn") == 0) {
                ewil_md5:opt_warn = 1;
            } else if (strcmp(a, "--strict") == 0) {
                ewil_md5:opt_strict = 1;
            } else if (strcmp(a, "--help") == 0) {
                print_help();
                out_flush();
                return(0);
            } else if (strcmp(a, "--version") == 0) {
                print_string("md5sum (sfc coreutils) 1.6.0\n");
                out_flush();
                return(0);
            } else if (a[1] != 45) {
                u64 j = 1;
                u64 badc = 0;
                while (a[j] != 0) {
                    if (a[j] == 98) {
                        ewil_md5:opt_binary = 1;
                        ewil_md5:opt_binary_set = 1;
                    } else if (a[j] == 116) {
                        ewil_md5:opt_binary = 0;
                        ewil_md5:opt_binary_set = 1;
                    } else if (a[j] == 99) {
                        ewil_md5:opt_check = 1;
                    } else if (a[j] == 122) {
                        ewil_md5:opt_zero = 1;
                    } else {
                        badc = (u64)a[j];
                        break;
                    }
                    j = j + 1;
                }
                if (badc != 0) {
                    rc = err_invalid_short((u8)badc);
                    out_flush();
                    return(rc);
                }
            } else {
                rc = err_unrecognized(a);
                out_flush();
                return(rc);
            }
        } else {
            if (ewil_md5:nfiles < 2048) {
                ewil_md5:files[ewil_md5:nfiles] = (u64)a;
                ewil_md5:nfiles = ewil_md5:nfiles + 1;
            }
        }
        i = i + 1;
    }
    if (ewil_md5:opt_check == 1 && ewil_md5:opt_zero == 1) {
        eprint("md5sum: the --zero option is not supported when verifying checksums\nTry 'md5sum --help' for more information.\n");
        out_flush();
        return(1);
    }
    if (ewil_md5:opt_check == 1 && ewil_md5:opt_binary_set == 1) {
        eprint("md5sum: the --binary and --text options are meaningless when verifying checksums\nTry 'md5sum --help' for more information.\n");
        out_flush();
        return(1);
    }
    if (ewil_md5:opt_check == 1) {
        if (ewil_md5:nfiles == 0) {
            rc = rc | check_stream(0, "-", 1);
        } else {
            u64 fi = 0;
            while (fi < ewil_md5:nfiles) {
                u8* path = (u8*)ewil_md5:files[fi];
                if (strcmp(path, "-") == 0) {
                    rc = rc | check_stream(0, "-", 1);
                } else {
                    u64 fd = sys_open(path, O_RDONLY, 0);
                    if (syscall_error(fd) == 1) {
                        if (ewil_md5:opt_status == 0) {
                            eprint("md5sum: ");
                            eprint(path);
                            eprint(": ");
                            print_octal_err(0 - fd);
                            eprint("\n");
                        }
                        rc = 1;
                    } else {
                        rc = rc | check_stream(fd, path, 0);
                        sys_close(fd);
                    }
                }
                fi = fi + 1;
            }
        }
        out_flush();
        return(rc);
    }
    if (ewil_md5:nfiles == 0) {
        rc = rc | hash_one(0, "-");
    } else {
        u64 fi = 0;
        while (fi < ewil_md5:nfiles) {
            u8* path = (u8*)ewil_md5:files[fi];
            if (strcmp(path, "-") == 0) {
                rc = rc | hash_one(0, "-");
            } else {
                u64 fd = sys_open(path, O_RDONLY, 0);
                if (syscall_error(fd) == 1) {
                    eprint("md5sum: ");
                    eprint(path);
                    eprint(": ");
                    print_octal_err(0 - fd);
                    eprint("\n");
                    rc = 1;
                } else {
                    rc = rc | hash_one(fd, path);
                    sys_close(fd);
                }
            }
            fi = fi + 1;
        }
    }
    out_flush();
    return(rc);
}
