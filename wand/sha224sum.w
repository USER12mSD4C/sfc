sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>

sect.ewil_sha
    u32 h[8];
    u32 w[64];
    u32 wk[64];
    u32 out1[4];
    u32 out2[4];
    u32 k[64];
    u64 k_ready = 0;
    u8 block[64];
    u64 blen = 0;
    u64 total = 0;
EOS

fn sha_k_init() {
    if (ewil_sha:k_ready == 1) { return; }
    ewil_sha:k_ready = 1;
    ewil_sha:k[0] = 0x428a2f98; ewil_sha:k[1] = 0x71374491; ewil_sha:k[2] = 0xb5c0fbcf; ewil_sha:k[3] = 0xe9b5dba5;
    ewil_sha:k[4] = 0x3956c25b; ewil_sha:k[5] = 0x59f111f1; ewil_sha:k[6] = 0x923f82a4; ewil_sha:k[7] = 0xab1c5ed5;
    ewil_sha:k[8] = 0xd807aa98; ewil_sha:k[9] = 0x12835b01; ewil_sha:k[10] = 0x243185be; ewil_sha:k[11] = 0x550c7dc3;
    ewil_sha:k[12] = 0x72be5d74; ewil_sha:k[13] = 0x80deb1fe; ewil_sha:k[14] = 0x9bdc06a7; ewil_sha:k[15] = 0xc19bf174;
    ewil_sha:k[16] = 0xe49b69c1; ewil_sha:k[17] = 0xefbe4786; ewil_sha:k[18] = 0x0fc19dc6; ewil_sha:k[19] = 0x240ca1cc;
    ewil_sha:k[20] = 0x2de92c6f; ewil_sha:k[21] = 0x4a7484aa; ewil_sha:k[22] = 0x5cb0a9dc; ewil_sha:k[23] = 0x76f988da;
    ewil_sha:k[24] = 0x983e5152; ewil_sha:k[25] = 0xa831c66d; ewil_sha:k[26] = 0xb00327c8; ewil_sha:k[27] = 0xbf597fc7;
    ewil_sha:k[28] = 0xc6e00bf3; ewil_sha:k[29] = 0xd5a79147; ewil_sha:k[30] = 0x06ca6351; ewil_sha:k[31] = 0x14292967;
    ewil_sha:k[32] = 0x27b70a85; ewil_sha:k[33] = 0x2e1b2138; ewil_sha:k[34] = 0x4d2c6dfc; ewil_sha:k[35] = 0x53380d13;
    ewil_sha:k[36] = 0x650a7354; ewil_sha:k[37] = 0x766a0abb; ewil_sha:k[38] = 0x81c2c92e; ewil_sha:k[39] = 0x92722c85;
    ewil_sha:k[40] = 0xa2bfe8a1; ewil_sha:k[41] = 0xa81a664b; ewil_sha:k[42] = 0xc24b8b70; ewil_sha:k[43] = 0xc76c51a3;
    ewil_sha:k[44] = 0xd192e819; ewil_sha:k[45] = 0xd6990624; ewil_sha:k[46] = 0xf40e3585; ewil_sha:k[47] = 0x106aa070;
    ewil_sha:k[48] = 0x19a4c116; ewil_sha:k[49] = 0x1e376c08; ewil_sha:k[50] = 0x2748774c; ewil_sha:k[51] = 0x34b0bcb5;
    ewil_sha:k[52] = 0x391c0cb3; ewil_sha:k[53] = 0x4ed8aa4a; ewil_sha:k[54] = 0x5b9cca4f; ewil_sha:k[55] = 0x682e6ff3;
    ewil_sha:k[56] = 0x748f82ee; ewil_sha:k[57] = 0x78a5636f; ewil_sha:k[58] = 0x84c87814; ewil_sha:k[59] = 0x8cc70208;
    ewil_sha:k[60] = 0x90befffa; ewil_sha:k[61] = 0xa4506ceb; ewil_sha:k[62] = 0xbef9a3f7; ewil_sha:k[63] = 0xc67178f2;
}

fn rotr(u32 x, u64 n) -> u32 {
    return((x >> n) | (x << (32 - n)));
}

fn sha_init() {
    sha_k_init();
    ewil_sha:h[0] = 0xc1059ed8; ewil_sha:h[1] = 0x367cd507; ewil_sha:h[2] = 0x3070dd17; ewil_sha:h[3] = 0xf70e5939;
    ewil_sha:h[4] = 0xffc00b31; ewil_sha:h[5] = 0x68581511; ewil_sha:h[6] = 0x64f98fa7; ewil_sha:h[7] = 0xbefa4fa4;
    ewil_sha:blen = 0;
    ewil_sha:total = 0;
}

fn sha_block() {
    u32 a = 0;
    u32 b = 0;
    u32 c = 0;
    u32 d = 0;
    u32 e = 0;
    u32 f = 0;
    u32 g = 0;
    u32 hh = 0;
    u32 s0 = 0;
    u32 s1 = 0;
    u32 ch = 0;
    u32 maj = 0;
    u32 t1 = 0;
    u32 t2 = 0;
    u32 w0 = 0;
    u32 w1 = 0;
    u32 w2 = 0;
    u32 w3 = 0;
    u32 w4 = 0;
    u32 w5 = 0;
    u32 w6 = 0;
    u32 w7 = 0;
    u32 w8 = 0;
    u32 w9 = 0;
    u32 w10 = 0;
    u32 w11 = 0;
    u32 w12 = 0;
    u32 w13 = 0;
    u32 w14 = 0;
    u32 w15 = 0;
    u32 w16 = 0;
    u32 w17 = 0;
    u32 w18 = 0;
    u32 w19 = 0;
    u32 w20 = 0;
    u32 w21 = 0;
    u32 w22 = 0;
    u32 w23 = 0;
    u32 w24 = 0;
    u32 w25 = 0;
    u32 w26 = 0;
    u32 w27 = 0;
    u32 w28 = 0;
    u32 w29 = 0;
    u32 w30 = 0;
    u32 w31 = 0;
    u32 w32 = 0;
    u32 w33 = 0;
    u32 w34 = 0;
    u32 w35 = 0;
    u32 w36 = 0;
    u32 w37 = 0;
    u32 w38 = 0;
    u32 w39 = 0;
    u32 w40 = 0;
    u32 w41 = 0;
    u32 w42 = 0;
    u32 w43 = 0;
    u32 w44 = 0;
    u32 w45 = 0;
    u32 w46 = 0;
    u32 w47 = 0;
    u32 w48 = 0;
    u32 w49 = 0;
    u32 w50 = 0;
    u32 w51 = 0;
    u32 w52 = 0;
    u32 w53 = 0;
    u32 w54 = 0;
    u32 w55 = 0;
    u32 w56 = 0;
    u32 w57 = 0;
    u32 w58 = 0;
    u32 w59 = 0;
    u32 w60 = 0;
    u32 w61 = 0;
    u32 w62 = 0;
    u32 w63 = 0;
    u8* blk = ewil_sha:block*adr;
    u8* pwk = null;
    u8* po1 = null;
    u8* po2 = null;
    w0 = ((u32)blk[0] << 24) | ((u32)blk[1] << 16) | ((u32)blk[2] << 8) | (u32)blk[3];
    w1 = ((u32)blk[4] << 24) | ((u32)blk[5] << 16) | ((u32)blk[6] << 8) | (u32)blk[7];
    w2 = ((u32)blk[8] << 24) | ((u32)blk[9] << 16) | ((u32)blk[10] << 8) | (u32)blk[11];
    w3 = ((u32)blk[12] << 24) | ((u32)blk[13] << 16) | ((u32)blk[14] << 8) | (u32)blk[15];
    w4 = ((u32)blk[16] << 24) | ((u32)blk[17] << 16) | ((u32)blk[18] << 8) | (u32)blk[19];
    w5 = ((u32)blk[20] << 24) | ((u32)blk[21] << 16) | ((u32)blk[22] << 8) | (u32)blk[23];
    w6 = ((u32)blk[24] << 24) | ((u32)blk[25] << 16) | ((u32)blk[26] << 8) | (u32)blk[27];
    w7 = ((u32)blk[28] << 24) | ((u32)blk[29] << 16) | ((u32)blk[30] << 8) | (u32)blk[31];
    w8 = ((u32)blk[32] << 24) | ((u32)blk[33] << 16) | ((u32)blk[34] << 8) | (u32)blk[35];
    w9 = ((u32)blk[36] << 24) | ((u32)blk[37] << 16) | ((u32)blk[38] << 8) | (u32)blk[39];
    w10 = ((u32)blk[40] << 24) | ((u32)blk[41] << 16) | ((u32)blk[42] << 8) | (u32)blk[43];
    w11 = ((u32)blk[44] << 24) | ((u32)blk[45] << 16) | ((u32)blk[46] << 8) | (u32)blk[47];
    w12 = ((u32)blk[48] << 24) | ((u32)blk[49] << 16) | ((u32)blk[50] << 8) | (u32)blk[51];
    w13 = ((u32)blk[52] << 24) | ((u32)blk[53] << 16) | ((u32)blk[54] << 8) | (u32)blk[55];
    w14 = ((u32)blk[56] << 24) | ((u32)blk[57] << 16) | ((u32)blk[58] << 8) | (u32)blk[59];
    w15 = ((u32)blk[60] << 24) | ((u32)blk[61] << 16) | ((u32)blk[62] << 8) | (u32)blk[63];
    s0 = ((w1 >> 7) | (w1 << 25)) ^ ((w1 >> 18) | (w1 << 14)) ^ (w1 >> 3);
    s1 = ((w14 >> 17) | (w14 << 15)) ^ ((w14 >> 19) | (w14 << 13)) ^ (w14 >> 10);
    w16 = w0 + s0 + w9 + s1;
    s0 = ((w2 >> 7) | (w2 << 25)) ^ ((w2 >> 18) | (w2 << 14)) ^ (w2 >> 3);
    s1 = ((w15 >> 17) | (w15 << 15)) ^ ((w15 >> 19) | (w15 << 13)) ^ (w15 >> 10);
    w17 = w1 + s0 + w10 + s1;
    s0 = ((w3 >> 7) | (w3 << 25)) ^ ((w3 >> 18) | (w3 << 14)) ^ (w3 >> 3);
    s1 = ((w16 >> 17) | (w16 << 15)) ^ ((w16 >> 19) | (w16 << 13)) ^ (w16 >> 10);
    w18 = w2 + s0 + w11 + s1;
    s0 = ((w4 >> 7) | (w4 << 25)) ^ ((w4 >> 18) | (w4 << 14)) ^ (w4 >> 3);
    s1 = ((w17 >> 17) | (w17 << 15)) ^ ((w17 >> 19) | (w17 << 13)) ^ (w17 >> 10);
    w19 = w3 + s0 + w12 + s1;
    s0 = ((w5 >> 7) | (w5 << 25)) ^ ((w5 >> 18) | (w5 << 14)) ^ (w5 >> 3);
    s1 = ((w18 >> 17) | (w18 << 15)) ^ ((w18 >> 19) | (w18 << 13)) ^ (w18 >> 10);
    w20 = w4 + s0 + w13 + s1;
    s0 = ((w6 >> 7) | (w6 << 25)) ^ ((w6 >> 18) | (w6 << 14)) ^ (w6 >> 3);
    s1 = ((w19 >> 17) | (w19 << 15)) ^ ((w19 >> 19) | (w19 << 13)) ^ (w19 >> 10);
    w21 = w5 + s0 + w14 + s1;
    s0 = ((w7 >> 7) | (w7 << 25)) ^ ((w7 >> 18) | (w7 << 14)) ^ (w7 >> 3);
    s1 = ((w20 >> 17) | (w20 << 15)) ^ ((w20 >> 19) | (w20 << 13)) ^ (w20 >> 10);
    w22 = w6 + s0 + w15 + s1;
    s0 = ((w8 >> 7) | (w8 << 25)) ^ ((w8 >> 18) | (w8 << 14)) ^ (w8 >> 3);
    s1 = ((w21 >> 17) | (w21 << 15)) ^ ((w21 >> 19) | (w21 << 13)) ^ (w21 >> 10);
    w23 = w7 + s0 + w16 + s1;
    s0 = ((w9 >> 7) | (w9 << 25)) ^ ((w9 >> 18) | (w9 << 14)) ^ (w9 >> 3);
    s1 = ((w22 >> 17) | (w22 << 15)) ^ ((w22 >> 19) | (w22 << 13)) ^ (w22 >> 10);
    w24 = w8 + s0 + w17 + s1;
    s0 = ((w10 >> 7) | (w10 << 25)) ^ ((w10 >> 18) | (w10 << 14)) ^ (w10 >> 3);
    s1 = ((w23 >> 17) | (w23 << 15)) ^ ((w23 >> 19) | (w23 << 13)) ^ (w23 >> 10);
    w25 = w9 + s0 + w18 + s1;
    s0 = ((w11 >> 7) | (w11 << 25)) ^ ((w11 >> 18) | (w11 << 14)) ^ (w11 >> 3);
    s1 = ((w24 >> 17) | (w24 << 15)) ^ ((w24 >> 19) | (w24 << 13)) ^ (w24 >> 10);
    w26 = w10 + s0 + w19 + s1;
    s0 = ((w12 >> 7) | (w12 << 25)) ^ ((w12 >> 18) | (w12 << 14)) ^ (w12 >> 3);
    s1 = ((w25 >> 17) | (w25 << 15)) ^ ((w25 >> 19) | (w25 << 13)) ^ (w25 >> 10);
    w27 = w11 + s0 + w20 + s1;
    s0 = ((w13 >> 7) | (w13 << 25)) ^ ((w13 >> 18) | (w13 << 14)) ^ (w13 >> 3);
    s1 = ((w26 >> 17) | (w26 << 15)) ^ ((w26 >> 19) | (w26 << 13)) ^ (w26 >> 10);
    w28 = w12 + s0 + w21 + s1;
    s0 = ((w14 >> 7) | (w14 << 25)) ^ ((w14 >> 18) | (w14 << 14)) ^ (w14 >> 3);
    s1 = ((w27 >> 17) | (w27 << 15)) ^ ((w27 >> 19) | (w27 << 13)) ^ (w27 >> 10);
    w29 = w13 + s0 + w22 + s1;
    s0 = ((w15 >> 7) | (w15 << 25)) ^ ((w15 >> 18) | (w15 << 14)) ^ (w15 >> 3);
    s1 = ((w28 >> 17) | (w28 << 15)) ^ ((w28 >> 19) | (w28 << 13)) ^ (w28 >> 10);
    w30 = w14 + s0 + w23 + s1;
    s0 = ((w16 >> 7) | (w16 << 25)) ^ ((w16 >> 18) | (w16 << 14)) ^ (w16 >> 3);
    s1 = ((w29 >> 17) | (w29 << 15)) ^ ((w29 >> 19) | (w29 << 13)) ^ (w29 >> 10);
    w31 = w15 + s0 + w24 + s1;
    s0 = ((w17 >> 7) | (w17 << 25)) ^ ((w17 >> 18) | (w17 << 14)) ^ (w17 >> 3);
    s1 = ((w30 >> 17) | (w30 << 15)) ^ ((w30 >> 19) | (w30 << 13)) ^ (w30 >> 10);
    w32 = w16 + s0 + w25 + s1;
    s0 = ((w18 >> 7) | (w18 << 25)) ^ ((w18 >> 18) | (w18 << 14)) ^ (w18 >> 3);
    s1 = ((w31 >> 17) | (w31 << 15)) ^ ((w31 >> 19) | (w31 << 13)) ^ (w31 >> 10);
    w33 = w17 + s0 + w26 + s1;
    s0 = ((w19 >> 7) | (w19 << 25)) ^ ((w19 >> 18) | (w19 << 14)) ^ (w19 >> 3);
    s1 = ((w32 >> 17) | (w32 << 15)) ^ ((w32 >> 19) | (w32 << 13)) ^ (w32 >> 10);
    w34 = w18 + s0 + w27 + s1;
    s0 = ((w20 >> 7) | (w20 << 25)) ^ ((w20 >> 18) | (w20 << 14)) ^ (w20 >> 3);
    s1 = ((w33 >> 17) | (w33 << 15)) ^ ((w33 >> 19) | (w33 << 13)) ^ (w33 >> 10);
    w35 = w19 + s0 + w28 + s1;
    s0 = ((w21 >> 7) | (w21 << 25)) ^ ((w21 >> 18) | (w21 << 14)) ^ (w21 >> 3);
    s1 = ((w34 >> 17) | (w34 << 15)) ^ ((w34 >> 19) | (w34 << 13)) ^ (w34 >> 10);
    w36 = w20 + s0 + w29 + s1;
    s0 = ((w22 >> 7) | (w22 << 25)) ^ ((w22 >> 18) | (w22 << 14)) ^ (w22 >> 3);
    s1 = ((w35 >> 17) | (w35 << 15)) ^ ((w35 >> 19) | (w35 << 13)) ^ (w35 >> 10);
    w37 = w21 + s0 + w30 + s1;
    s0 = ((w23 >> 7) | (w23 << 25)) ^ ((w23 >> 18) | (w23 << 14)) ^ (w23 >> 3);
    s1 = ((w36 >> 17) | (w36 << 15)) ^ ((w36 >> 19) | (w36 << 13)) ^ (w36 >> 10);
    w38 = w22 + s0 + w31 + s1;
    s0 = ((w24 >> 7) | (w24 << 25)) ^ ((w24 >> 18) | (w24 << 14)) ^ (w24 >> 3);
    s1 = ((w37 >> 17) | (w37 << 15)) ^ ((w37 >> 19) | (w37 << 13)) ^ (w37 >> 10);
    w39 = w23 + s0 + w32 + s1;
    s0 = ((w25 >> 7) | (w25 << 25)) ^ ((w25 >> 18) | (w25 << 14)) ^ (w25 >> 3);
    s1 = ((w38 >> 17) | (w38 << 15)) ^ ((w38 >> 19) | (w38 << 13)) ^ (w38 >> 10);
    w40 = w24 + s0 + w33 + s1;
    s0 = ((w26 >> 7) | (w26 << 25)) ^ ((w26 >> 18) | (w26 << 14)) ^ (w26 >> 3);
    s1 = ((w39 >> 17) | (w39 << 15)) ^ ((w39 >> 19) | (w39 << 13)) ^ (w39 >> 10);
    w41 = w25 + s0 + w34 + s1;
    s0 = ((w27 >> 7) | (w27 << 25)) ^ ((w27 >> 18) | (w27 << 14)) ^ (w27 >> 3);
    s1 = ((w40 >> 17) | (w40 << 15)) ^ ((w40 >> 19) | (w40 << 13)) ^ (w40 >> 10);
    w42 = w26 + s0 + w35 + s1;
    s0 = ((w28 >> 7) | (w28 << 25)) ^ ((w28 >> 18) | (w28 << 14)) ^ (w28 >> 3);
    s1 = ((w41 >> 17) | (w41 << 15)) ^ ((w41 >> 19) | (w41 << 13)) ^ (w41 >> 10);
    w43 = w27 + s0 + w36 + s1;
    s0 = ((w29 >> 7) | (w29 << 25)) ^ ((w29 >> 18) | (w29 << 14)) ^ (w29 >> 3);
    s1 = ((w42 >> 17) | (w42 << 15)) ^ ((w42 >> 19) | (w42 << 13)) ^ (w42 >> 10);
    w44 = w28 + s0 + w37 + s1;
    s0 = ((w30 >> 7) | (w30 << 25)) ^ ((w30 >> 18) | (w30 << 14)) ^ (w30 >> 3);
    s1 = ((w43 >> 17) | (w43 << 15)) ^ ((w43 >> 19) | (w43 << 13)) ^ (w43 >> 10);
    w45 = w29 + s0 + w38 + s1;
    s0 = ((w31 >> 7) | (w31 << 25)) ^ ((w31 >> 18) | (w31 << 14)) ^ (w31 >> 3);
    s1 = ((w44 >> 17) | (w44 << 15)) ^ ((w44 >> 19) | (w44 << 13)) ^ (w44 >> 10);
    w46 = w30 + s0 + w39 + s1;
    s0 = ((w32 >> 7) | (w32 << 25)) ^ ((w32 >> 18) | (w32 << 14)) ^ (w32 >> 3);
    s1 = ((w45 >> 17) | (w45 << 15)) ^ ((w45 >> 19) | (w45 << 13)) ^ (w45 >> 10);
    w47 = w31 + s0 + w40 + s1;
    s0 = ((w33 >> 7) | (w33 << 25)) ^ ((w33 >> 18) | (w33 << 14)) ^ (w33 >> 3);
    s1 = ((w46 >> 17) | (w46 << 15)) ^ ((w46 >> 19) | (w46 << 13)) ^ (w46 >> 10);
    w48 = w32 + s0 + w41 + s1;
    s0 = ((w34 >> 7) | (w34 << 25)) ^ ((w34 >> 18) | (w34 << 14)) ^ (w34 >> 3);
    s1 = ((w47 >> 17) | (w47 << 15)) ^ ((w47 >> 19) | (w47 << 13)) ^ (w47 >> 10);
    w49 = w33 + s0 + w42 + s1;
    s0 = ((w35 >> 7) | (w35 << 25)) ^ ((w35 >> 18) | (w35 << 14)) ^ (w35 >> 3);
    s1 = ((w48 >> 17) | (w48 << 15)) ^ ((w48 >> 19) | (w48 << 13)) ^ (w48 >> 10);
    w50 = w34 + s0 + w43 + s1;
    s0 = ((w36 >> 7) | (w36 << 25)) ^ ((w36 >> 18) | (w36 << 14)) ^ (w36 >> 3);
    s1 = ((w49 >> 17) | (w49 << 15)) ^ ((w49 >> 19) | (w49 << 13)) ^ (w49 >> 10);
    w51 = w35 + s0 + w44 + s1;
    s0 = ((w37 >> 7) | (w37 << 25)) ^ ((w37 >> 18) | (w37 << 14)) ^ (w37 >> 3);
    s1 = ((w50 >> 17) | (w50 << 15)) ^ ((w50 >> 19) | (w50 << 13)) ^ (w50 >> 10);
    w52 = w36 + s0 + w45 + s1;
    s0 = ((w38 >> 7) | (w38 << 25)) ^ ((w38 >> 18) | (w38 << 14)) ^ (w38 >> 3);
    s1 = ((w51 >> 17) | (w51 << 15)) ^ ((w51 >> 19) | (w51 << 13)) ^ (w51 >> 10);
    w53 = w37 + s0 + w46 + s1;
    s0 = ((w39 >> 7) | (w39 << 25)) ^ ((w39 >> 18) | (w39 << 14)) ^ (w39 >> 3);
    s1 = ((w52 >> 17) | (w52 << 15)) ^ ((w52 >> 19) | (w52 << 13)) ^ (w52 >> 10);
    w54 = w38 + s0 + w47 + s1;
    s0 = ((w40 >> 7) | (w40 << 25)) ^ ((w40 >> 18) | (w40 << 14)) ^ (w40 >> 3);
    s1 = ((w53 >> 17) | (w53 << 15)) ^ ((w53 >> 19) | (w53 << 13)) ^ (w53 >> 10);
    w55 = w39 + s0 + w48 + s1;
    s0 = ((w41 >> 7) | (w41 << 25)) ^ ((w41 >> 18) | (w41 << 14)) ^ (w41 >> 3);
    s1 = ((w54 >> 17) | (w54 << 15)) ^ ((w54 >> 19) | (w54 << 13)) ^ (w54 >> 10);
    w56 = w40 + s0 + w49 + s1;
    s0 = ((w42 >> 7) | (w42 << 25)) ^ ((w42 >> 18) | (w42 << 14)) ^ (w42 >> 3);
    s1 = ((w55 >> 17) | (w55 << 15)) ^ ((w55 >> 19) | (w55 << 13)) ^ (w55 >> 10);
    w57 = w41 + s0 + w50 + s1;
    s0 = ((w43 >> 7) | (w43 << 25)) ^ ((w43 >> 18) | (w43 << 14)) ^ (w43 >> 3);
    s1 = ((w56 >> 17) | (w56 << 15)) ^ ((w56 >> 19) | (w56 << 13)) ^ (w56 >> 10);
    w58 = w42 + s0 + w51 + s1;
    s0 = ((w44 >> 7) | (w44 << 25)) ^ ((w44 >> 18) | (w44 << 14)) ^ (w44 >> 3);
    s1 = ((w57 >> 17) | (w57 << 15)) ^ ((w57 >> 19) | (w57 << 13)) ^ (w57 >> 10);
    w59 = w43 + s0 + w52 + s1;
    s0 = ((w45 >> 7) | (w45 << 25)) ^ ((w45 >> 18) | (w45 << 14)) ^ (w45 >> 3);
    s1 = ((w58 >> 17) | (w58 << 15)) ^ ((w58 >> 19) | (w58 << 13)) ^ (w58 >> 10);
    w60 = w44 + s0 + w53 + s1;
    s0 = ((w46 >> 7) | (w46 << 25)) ^ ((w46 >> 18) | (w46 << 14)) ^ (w46 >> 3);
    s1 = ((w59 >> 17) | (w59 << 15)) ^ ((w59 >> 19) | (w59 << 13)) ^ (w59 >> 10);
    w61 = w45 + s0 + w54 + s1;
    s0 = ((w47 >> 7) | (w47 << 25)) ^ ((w47 >> 18) | (w47 << 14)) ^ (w47 >> 3);
    s1 = ((w60 >> 17) | (w60 << 15)) ^ ((w60 >> 19) | (w60 << 13)) ^ (w60 >> 10);
    w62 = w46 + s0 + w55 + s1;
    s0 = ((w48 >> 7) | (w48 << 25)) ^ ((w48 >> 18) | (w48 << 14)) ^ (w48 >> 3);
    s1 = ((w61 >> 17) | (w61 << 15)) ^ ((w61 >> 19) | (w61 << 13)) ^ (w61 >> 10);
    w63 = w47 + s0 + w56 + s1;
    a = ewil_sha:h[0]; b = ewil_sha:h[1]; c = ewil_sha:h[2]; d = ewil_sha:h[3];
    e = ewil_sha:h[4]; f = ewil_sha:h[5]; g = ewil_sha:h[6]; hh = ewil_sha:h[7];
    ewil_sha:wk[0] = w0 + ewil_sha:k[0];
    ewil_sha:wk[1] = w1 + ewil_sha:k[1];
    ewil_sha:wk[2] = w2 + ewil_sha:k[2];
    ewil_sha:wk[3] = w3 + ewil_sha:k[3];
    ewil_sha:wk[4] = w4 + ewil_sha:k[4];
    ewil_sha:wk[5] = w5 + ewil_sha:k[5];
    ewil_sha:wk[6] = w6 + ewil_sha:k[6];
    ewil_sha:wk[7] = w7 + ewil_sha:k[7];
    ewil_sha:wk[8] = w8 + ewil_sha:k[8];
    ewil_sha:wk[9] = w9 + ewil_sha:k[9];
    ewil_sha:wk[10] = w10 + ewil_sha:k[10];
    ewil_sha:wk[11] = w11 + ewil_sha:k[11];
    ewil_sha:wk[12] = w12 + ewil_sha:k[12];
    ewil_sha:wk[13] = w13 + ewil_sha:k[13];
    ewil_sha:wk[14] = w14 + ewil_sha:k[14];
    ewil_sha:wk[15] = w15 + ewil_sha:k[15];
    ewil_sha:wk[16] = w16 + ewil_sha:k[16];
    ewil_sha:wk[17] = w17 + ewil_sha:k[17];
    ewil_sha:wk[18] = w18 + ewil_sha:k[18];
    ewil_sha:wk[19] = w19 + ewil_sha:k[19];
    ewil_sha:wk[20] = w20 + ewil_sha:k[20];
    ewil_sha:wk[21] = w21 + ewil_sha:k[21];
    ewil_sha:wk[22] = w22 + ewil_sha:k[22];
    ewil_sha:wk[23] = w23 + ewil_sha:k[23];
    ewil_sha:wk[24] = w24 + ewil_sha:k[24];
    ewil_sha:wk[25] = w25 + ewil_sha:k[25];
    ewil_sha:wk[26] = w26 + ewil_sha:k[26];
    ewil_sha:wk[27] = w27 + ewil_sha:k[27];
    ewil_sha:wk[28] = w28 + ewil_sha:k[28];
    ewil_sha:wk[29] = w29 + ewil_sha:k[29];
    ewil_sha:wk[30] = w30 + ewil_sha:k[30];
    ewil_sha:wk[31] = w31 + ewil_sha:k[31];
    ewil_sha:wk[32] = w32 + ewil_sha:k[32];
    ewil_sha:wk[33] = w33 + ewil_sha:k[33];
    ewil_sha:wk[34] = w34 + ewil_sha:k[34];
    ewil_sha:wk[35] = w35 + ewil_sha:k[35];
    ewil_sha:wk[36] = w36 + ewil_sha:k[36];
    ewil_sha:wk[37] = w37 + ewil_sha:k[37];
    ewil_sha:wk[38] = w38 + ewil_sha:k[38];
    ewil_sha:wk[39] = w39 + ewil_sha:k[39];
    ewil_sha:wk[40] = w40 + ewil_sha:k[40];
    ewil_sha:wk[41] = w41 + ewil_sha:k[41];
    ewil_sha:wk[42] = w42 + ewil_sha:k[42];
    ewil_sha:wk[43] = w43 + ewil_sha:k[43];
    ewil_sha:wk[44] = w44 + ewil_sha:k[44];
    ewil_sha:wk[45] = w45 + ewil_sha:k[45];
    ewil_sha:wk[46] = w46 + ewil_sha:k[46];
    ewil_sha:wk[47] = w47 + ewil_sha:k[47];
    ewil_sha:wk[48] = w48 + ewil_sha:k[48];
    ewil_sha:wk[49] = w49 + ewil_sha:k[49];
    ewil_sha:wk[50] = w50 + ewil_sha:k[50];
    ewil_sha:wk[51] = w51 + ewil_sha:k[51];
    ewil_sha:wk[52] = w52 + ewil_sha:k[52];
    ewil_sha:wk[53] = w53 + ewil_sha:k[53];
    ewil_sha:wk[54] = w54 + ewil_sha:k[54];
    ewil_sha:wk[55] = w55 + ewil_sha:k[55];
    ewil_sha:wk[56] = w56 + ewil_sha:k[56];
    ewil_sha:wk[57] = w57 + ewil_sha:k[57];
    ewil_sha:wk[58] = w58 + ewil_sha:k[58];
    ewil_sha:wk[59] = w59 + ewil_sha:k[59];
    ewil_sha:wk[60] = w60 + ewil_sha:k[60];
    ewil_sha:wk[61] = w61 + ewil_sha:k[61];
    ewil_sha:wk[62] = w62 + ewil_sha:k[62];
    ewil_sha:wk[63] = w63 + ewil_sha:k[63];
    pwk = ewil_sha:wk*adr;
    po1 = ewil_sha:out1*adr;
    po2 = ewil_sha:out2*adr;
    ::nasm::{
        mov eax, [c]
        pinsrd xmm1, eax, 3
        mov eax, [d]
        pinsrd xmm1, eax, 2
        mov eax, [g]
        pinsrd xmm1, eax, 1
        mov eax, [hh]
        pinsrd xmm1, eax, 0
        mov eax, [a]
        pinsrd xmm2, eax, 3
        mov eax, [b]
        pinsrd xmm2, eax, 2
        mov eax, [e]
        pinsrd xmm2, eax, 1
        mov eax, [f]
        pinsrd xmm2, eax, 0
        mov rax, [pwk]
        movdqu xmm0, [rax+0]
        sha256rnds2 xmm1, xmm2, xmm0
        movdqu xmm0, [rax+8]
        sha256rnds2 xmm2, xmm1, xmm0
        movdqu xmm0, [rax+16]
        sha256rnds2 xmm1, xmm2, xmm0
        movdqu xmm0, [rax+24]
        sha256rnds2 xmm2, xmm1, xmm0
        movdqu xmm0, [rax+32]
        sha256rnds2 xmm1, xmm2, xmm0
        movdqu xmm0, [rax+40]
        sha256rnds2 xmm2, xmm1, xmm0
        movdqu xmm0, [rax+48]
        sha256rnds2 xmm1, xmm2, xmm0
        movdqu xmm0, [rax+56]
        sha256rnds2 xmm2, xmm1, xmm0
        movdqu xmm0, [rax+64]
        sha256rnds2 xmm1, xmm2, xmm0
        movdqu xmm0, [rax+72]
        sha256rnds2 xmm2, xmm1, xmm0
        movdqu xmm0, [rax+80]
        sha256rnds2 xmm1, xmm2, xmm0
        movdqu xmm0, [rax+88]
        sha256rnds2 xmm2, xmm1, xmm0
        movdqu xmm0, [rax+96]
        sha256rnds2 xmm1, xmm2, xmm0
        movdqu xmm0, [rax+104]
        sha256rnds2 xmm2, xmm1, xmm0
        movdqu xmm0, [rax+112]
        sha256rnds2 xmm1, xmm2, xmm0
        movdqu xmm0, [rax+120]
        sha256rnds2 xmm2, xmm1, xmm0
        movdqu xmm0, [rax+128]
        sha256rnds2 xmm1, xmm2, xmm0
        movdqu xmm0, [rax+136]
        sha256rnds2 xmm2, xmm1, xmm0
        movdqu xmm0, [rax+144]
        sha256rnds2 xmm1, xmm2, xmm0
        movdqu xmm0, [rax+152]
        sha256rnds2 xmm2, xmm1, xmm0
        movdqu xmm0, [rax+160]
        sha256rnds2 xmm1, xmm2, xmm0
        movdqu xmm0, [rax+168]
        sha256rnds2 xmm2, xmm1, xmm0
        movdqu xmm0, [rax+176]
        sha256rnds2 xmm1, xmm2, xmm0
        movdqu xmm0, [rax+184]
        sha256rnds2 xmm2, xmm1, xmm0
        movdqu xmm0, [rax+192]
        sha256rnds2 xmm1, xmm2, xmm0
        movdqu xmm0, [rax+200]
        sha256rnds2 xmm2, xmm1, xmm0
        movdqu xmm0, [rax+208]
        sha256rnds2 xmm1, xmm2, xmm0
        movdqu xmm0, [rax+216]
        sha256rnds2 xmm2, xmm1, xmm0
        movdqu xmm0, [rax+224]
        sha256rnds2 xmm1, xmm2, xmm0
        movdqu xmm0, [rax+232]
        sha256rnds2 xmm2, xmm1, xmm0
        movdqu xmm0, [rax+240]
        sha256rnds2 xmm1, xmm2, xmm0
        movdqu xmm0, [rax+248]
        sha256rnds2 xmm2, xmm1, xmm0
        mov rax, [po1]
        movdqu [rax], xmm1
        mov rax, [po2]
        movdqu [rax], xmm2
    }
    a = ewil_sha:out2[3];
    b = ewil_sha:out2[2];
    c = ewil_sha:out1[3];
    d = ewil_sha:out1[2];
    e = ewil_sha:out2[1];
    f = ewil_sha:out2[0];
    g = ewil_sha:out1[1];
    hh = ewil_sha:out1[0];
    ewil_sha:h[0] = ewil_sha:h[0] + a; ewil_sha:h[1] = ewil_sha:h[1] + b;
    ewil_sha:h[2] = ewil_sha:h[2] + c; ewil_sha:h[3] = ewil_sha:h[3] + d;
    ewil_sha:h[4] = ewil_sha:h[4] + e; ewil_sha:h[5] = ewil_sha:h[5] + f;
    ewil_sha:h[6] = ewil_sha:h[6] + g; ewil_sha:h[7] = ewil_sha:h[7] + hh;
    ewil_sha:blen = 0;
}

fn sha_update(u8* data, u64 n) {
    u64 i = 0;
    u64 j = 0;
    ewil_sha:total = ewil_sha:total + n;
    while (i < n) {
        if (ewil_sha:blen == 0 && n - i >= 64) {
            memcpy(ewil_sha:block*adr, data + i, 64);
            sha_block();
            i = i + 64;
        } else {
            ewil_sha:block[ewil_sha:blen] = data[i];
            ewil_sha:blen = ewil_sha:blen + 1;
            i = i + 1;
            if (ewil_sha:blen == 64) { sha_block(); }
        }
    }
}

fn sha_final() {
    u64 bits = ewil_sha:total * 8;
    u64 i = 0;
    ewil_sha:block[ewil_sha:blen] = 0x80;
    ewil_sha:blen = ewil_sha:blen + 1;
    if (ewil_sha:blen > 56) {
        while (ewil_sha:blen < 64) { ewil_sha:block[ewil_sha:blen] = 0; ewil_sha:blen = ewil_sha:blen + 1; }
        sha_block();
    }
    while (ewil_sha:blen < 56) { ewil_sha:block[ewil_sha:blen] = 0; ewil_sha:blen = ewil_sha:blen + 1; }
    i = 0;
    while (i < 8) { ewil_sha:block[56 + i] = (u8)(bits >> (56 - i * 8)); i = i + 1; }
    ewil_sha:blen = 64;
    sha_block();
}

fn print_hex32(u32 v) {
    u8 d[8];
    u64 i = 0;
    u64 n = 0;
    while (i < 8) {
        u64 sh = 28 - i * 4;
        u64 nib = (v >> sh) & 15;
        if (nib < 10) { d[i] = (u8)(48 + nib); } else { d[i] = (u8)(97 + nib - 10); }
        i = i + 1;
    }
    while (n < 8) { print_char(d[n]); n = n + 1; }
}

fn sha_print() {
    u64 i = 0;
    while (i < 7) { print_hex32(ewil_sha:h[i]); i = i + 1; }
}

fn hash_fd(u64 fd, u8* name) -> u64 {
    u8 buf[32768];
    i64 n = 0;
    sha_init();
    while (1) {
        n = sys_read(fd, buf*adr, 32768);
        if (n < 0) { return(1); }
        if (n == 0) { break; }
        sha_update(buf*adr, (u64)n);
    }
    sha_final();
    sha_print();
    print_string("  ");
    print_string(name);
    print_char(10);
    return(0);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 i = 1;
    u64 first = argc;
    u64 rc = 0;
    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "--") == 0) { i = i + 1; first = i; break; }
        if (a[0] == 45 && a[1] != 0) { eprint("sha224sum: unsupported option\n"); return(1); }
        first = i;
        break;
    }
    if (first >= argc) {
        rc = hash_fd(0, "-");
        out_flush();
        return(rc);
    }
    while (first < argc) {
        u8* path = get_arg(argv, first);
        if (strcmp(path, "-") == 0) { rc = rc | hash_fd(0, "-"); }
        else {
            u64 fd = sys_open(path, O_RDONLY, 0);
            if (syscall_error(fd) == 1) {
                eprint("sha256sum: ");
                eprint(path);
                eprint(": cannot open\n");
                rc = 1;
            } else {
                rc = rc | hash_fd(fd, path);
                sys_close(fd);
            }
        }
        first = first + 1;
    }
    out_flush();
    return(rc);
}
