sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>

sect.ewil_sha1
    u32 h[5];
    u32 w[80];
    u32 mv[4];
    u32 out1[4];
    u8 block[64];
    u64 blen = 0;
    u64 total = 0;
EOS

fn rotl(u32 x, u64 n) -> u32 {
    return((x << n) | (x >> (32 - n)));
}

fn sha1_init() {
    ewil_sha1:h[0] = 0x67452301; ewil_sha1:h[1] = 0xefcdab89; ewil_sha1:h[2] = 0x98badcfe;
    ewil_sha1:h[3] = 0x10325476; ewil_sha1:h[4] = 0xc3d2e1f0;
    ewil_sha1:blen = 0;
    ewil_sha1:total = 0;
}

fn sha1_block() {
    u32 a = 0;
    u32 b = 0;
    u32 c = 0;
    u32 d = 0;
    u32 e = 0;
    u32 f = 0;
    u32 tmp = 0;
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
    u32 w64 = 0;
    u32 w65 = 0;
    u32 w66 = 0;
    u32 w67 = 0;
    u32 w68 = 0;
    u32 w69 = 0;
    u32 w70 = 0;
    u32 w71 = 0;
    u32 w72 = 0;
    u32 w73 = 0;
    u32 w74 = 0;
    u32 w75 = 0;
    u32 w76 = 0;
    u32 w77 = 0;
    u32 w78 = 0;
    u32 w79 = 0;
    u8* blk = ewil_sha1:block*adr;
    u8* pmv = null;
    u8* pout = null;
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
    w16 = ((w13 ^ w8 ^ w2 ^ w0) << 1) | ((w13 ^ w8 ^ w2 ^ w0) >> 31);
    w17 = ((w14 ^ w9 ^ w3 ^ w1) << 1) | ((w14 ^ w9 ^ w3 ^ w1) >> 31);
    w18 = ((w15 ^ w10 ^ w4 ^ w2) << 1) | ((w15 ^ w10 ^ w4 ^ w2) >> 31);
    w19 = ((w16 ^ w11 ^ w5 ^ w3) << 1) | ((w16 ^ w11 ^ w5 ^ w3) >> 31);
    w20 = ((w17 ^ w12 ^ w6 ^ w4) << 1) | ((w17 ^ w12 ^ w6 ^ w4) >> 31);
    w21 = ((w18 ^ w13 ^ w7 ^ w5) << 1) | ((w18 ^ w13 ^ w7 ^ w5) >> 31);
    w22 = ((w19 ^ w14 ^ w8 ^ w6) << 1) | ((w19 ^ w14 ^ w8 ^ w6) >> 31);
    w23 = ((w20 ^ w15 ^ w9 ^ w7) << 1) | ((w20 ^ w15 ^ w9 ^ w7) >> 31);
    w24 = ((w21 ^ w16 ^ w10 ^ w8) << 1) | ((w21 ^ w16 ^ w10 ^ w8) >> 31);
    w25 = ((w22 ^ w17 ^ w11 ^ w9) << 1) | ((w22 ^ w17 ^ w11 ^ w9) >> 31);
    w26 = ((w23 ^ w18 ^ w12 ^ w10) << 1) | ((w23 ^ w18 ^ w12 ^ w10) >> 31);
    w27 = ((w24 ^ w19 ^ w13 ^ w11) << 1) | ((w24 ^ w19 ^ w13 ^ w11) >> 31);
    w28 = ((w25 ^ w20 ^ w14 ^ w12) << 1) | ((w25 ^ w20 ^ w14 ^ w12) >> 31);
    w29 = ((w26 ^ w21 ^ w15 ^ w13) << 1) | ((w26 ^ w21 ^ w15 ^ w13) >> 31);
    w30 = ((w27 ^ w22 ^ w16 ^ w14) << 1) | ((w27 ^ w22 ^ w16 ^ w14) >> 31);
    w31 = ((w28 ^ w23 ^ w17 ^ w15) << 1) | ((w28 ^ w23 ^ w17 ^ w15) >> 31);
    w32 = ((w29 ^ w24 ^ w18 ^ w16) << 1) | ((w29 ^ w24 ^ w18 ^ w16) >> 31);
    w33 = ((w30 ^ w25 ^ w19 ^ w17) << 1) | ((w30 ^ w25 ^ w19 ^ w17) >> 31);
    w34 = ((w31 ^ w26 ^ w20 ^ w18) << 1) | ((w31 ^ w26 ^ w20 ^ w18) >> 31);
    w35 = ((w32 ^ w27 ^ w21 ^ w19) << 1) | ((w32 ^ w27 ^ w21 ^ w19) >> 31);
    w36 = ((w33 ^ w28 ^ w22 ^ w20) << 1) | ((w33 ^ w28 ^ w22 ^ w20) >> 31);
    w37 = ((w34 ^ w29 ^ w23 ^ w21) << 1) | ((w34 ^ w29 ^ w23 ^ w21) >> 31);
    w38 = ((w35 ^ w30 ^ w24 ^ w22) << 1) | ((w35 ^ w30 ^ w24 ^ w22) >> 31);
    w39 = ((w36 ^ w31 ^ w25 ^ w23) << 1) | ((w36 ^ w31 ^ w25 ^ w23) >> 31);
    w40 = ((w37 ^ w32 ^ w26 ^ w24) << 1) | ((w37 ^ w32 ^ w26 ^ w24) >> 31);
    w41 = ((w38 ^ w33 ^ w27 ^ w25) << 1) | ((w38 ^ w33 ^ w27 ^ w25) >> 31);
    w42 = ((w39 ^ w34 ^ w28 ^ w26) << 1) | ((w39 ^ w34 ^ w28 ^ w26) >> 31);
    w43 = ((w40 ^ w35 ^ w29 ^ w27) << 1) | ((w40 ^ w35 ^ w29 ^ w27) >> 31);
    w44 = ((w41 ^ w36 ^ w30 ^ w28) << 1) | ((w41 ^ w36 ^ w30 ^ w28) >> 31);
    w45 = ((w42 ^ w37 ^ w31 ^ w29) << 1) | ((w42 ^ w37 ^ w31 ^ w29) >> 31);
    w46 = ((w43 ^ w38 ^ w32 ^ w30) << 1) | ((w43 ^ w38 ^ w32 ^ w30) >> 31);
    w47 = ((w44 ^ w39 ^ w33 ^ w31) << 1) | ((w44 ^ w39 ^ w33 ^ w31) >> 31);
    w48 = ((w45 ^ w40 ^ w34 ^ w32) << 1) | ((w45 ^ w40 ^ w34 ^ w32) >> 31);
    w49 = ((w46 ^ w41 ^ w35 ^ w33) << 1) | ((w46 ^ w41 ^ w35 ^ w33) >> 31);
    w50 = ((w47 ^ w42 ^ w36 ^ w34) << 1) | ((w47 ^ w42 ^ w36 ^ w34) >> 31);
    w51 = ((w48 ^ w43 ^ w37 ^ w35) << 1) | ((w48 ^ w43 ^ w37 ^ w35) >> 31);
    w52 = ((w49 ^ w44 ^ w38 ^ w36) << 1) | ((w49 ^ w44 ^ w38 ^ w36) >> 31);
    w53 = ((w50 ^ w45 ^ w39 ^ w37) << 1) | ((w50 ^ w45 ^ w39 ^ w37) >> 31);
    w54 = ((w51 ^ w46 ^ w40 ^ w38) << 1) | ((w51 ^ w46 ^ w40 ^ w38) >> 31);
    w55 = ((w52 ^ w47 ^ w41 ^ w39) << 1) | ((w52 ^ w47 ^ w41 ^ w39) >> 31);
    w56 = ((w53 ^ w48 ^ w42 ^ w40) << 1) | ((w53 ^ w48 ^ w42 ^ w40) >> 31);
    w57 = ((w54 ^ w49 ^ w43 ^ w41) << 1) | ((w54 ^ w49 ^ w43 ^ w41) >> 31);
    w58 = ((w55 ^ w50 ^ w44 ^ w42) << 1) | ((w55 ^ w50 ^ w44 ^ w42) >> 31);
    w59 = ((w56 ^ w51 ^ w45 ^ w43) << 1) | ((w56 ^ w51 ^ w45 ^ w43) >> 31);
    w60 = ((w57 ^ w52 ^ w46 ^ w44) << 1) | ((w57 ^ w52 ^ w46 ^ w44) >> 31);
    w61 = ((w58 ^ w53 ^ w47 ^ w45) << 1) | ((w58 ^ w53 ^ w47 ^ w45) >> 31);
    w62 = ((w59 ^ w54 ^ w48 ^ w46) << 1) | ((w59 ^ w54 ^ w48 ^ w46) >> 31);
    w63 = ((w60 ^ w55 ^ w49 ^ w47) << 1) | ((w60 ^ w55 ^ w49 ^ w47) >> 31);
    w64 = ((w61 ^ w56 ^ w50 ^ w48) << 1) | ((w61 ^ w56 ^ w50 ^ w48) >> 31);
    w65 = ((w62 ^ w57 ^ w51 ^ w49) << 1) | ((w62 ^ w57 ^ w51 ^ w49) >> 31);
    w66 = ((w63 ^ w58 ^ w52 ^ w50) << 1) | ((w63 ^ w58 ^ w52 ^ w50) >> 31);
    w67 = ((w64 ^ w59 ^ w53 ^ w51) << 1) | ((w64 ^ w59 ^ w53 ^ w51) >> 31);
    w68 = ((w65 ^ w60 ^ w54 ^ w52) << 1) | ((w65 ^ w60 ^ w54 ^ w52) >> 31);
    w69 = ((w66 ^ w61 ^ w55 ^ w53) << 1) | ((w66 ^ w61 ^ w55 ^ w53) >> 31);
    w70 = ((w67 ^ w62 ^ w56 ^ w54) << 1) | ((w67 ^ w62 ^ w56 ^ w54) >> 31);
    w71 = ((w68 ^ w63 ^ w57 ^ w55) << 1) | ((w68 ^ w63 ^ w57 ^ w55) >> 31);
    w72 = ((w69 ^ w64 ^ w58 ^ w56) << 1) | ((w69 ^ w64 ^ w58 ^ w56) >> 31);
    w73 = ((w70 ^ w65 ^ w59 ^ w57) << 1) | ((w70 ^ w65 ^ w59 ^ w57) >> 31);
    w74 = ((w71 ^ w66 ^ w60 ^ w58) << 1) | ((w71 ^ w66 ^ w60 ^ w58) >> 31);
    w75 = ((w72 ^ w67 ^ w61 ^ w59) << 1) | ((w72 ^ w67 ^ w61 ^ w59) >> 31);
    w76 = ((w73 ^ w68 ^ w62 ^ w60) << 1) | ((w73 ^ w68 ^ w62 ^ w60) >> 31);
    w77 = ((w74 ^ w69 ^ w63 ^ w61) << 1) | ((w74 ^ w69 ^ w63 ^ w61) >> 31);
    w78 = ((w75 ^ w70 ^ w64 ^ w62) << 1) | ((w75 ^ w70 ^ w64 ^ w62) >> 31);
    w79 = ((w76 ^ w71 ^ w65 ^ w63) << 1) | ((w76 ^ w71 ^ w65 ^ w63) >> 31);
    a = ewil_sha1:h[0]; b = ewil_sha1:h[1]; c = ewil_sha1:h[2]; d = ewil_sha1:h[3]; e = ewil_sha1:h[4];
    pmv = ewil_sha1:mv*adr;
    pout = ewil_sha1:out1*adr;
    tmp = ((a << 30) | (a >> 2));
    ewil_sha1:mv[3] = e + w0;
    ewil_sha1:mv[2] = w1;
    ewil_sha1:mv[1] = w2;
    ewil_sha1:mv[0] = w3;
    ::nasm::{
        mov eax, [a]
        pinsrd xmm1, eax, 3
        mov eax, [b]
        pinsrd xmm1, eax, 2
        mov eax, [c]
        pinsrd xmm1, eax, 1
        mov eax, [d]
        pinsrd xmm1, eax, 0
        mov rax, [pmv]
        movdqu xmm2, [rax]
        sha1rnds4 xmm1, xmm2, 0
        mov rax, [pout]
        movdqu [rax], xmm1
    }
    a = ewil_sha1:out1[3];
    b = ewil_sha1:out1[2];
    c = ewil_sha1:out1[1];
    d = ewil_sha1:out1[0];
    e = tmp;
    tmp = ((a << 30) | (a >> 2));
    ewil_sha1:mv[3] = e + w4;
    ewil_sha1:mv[2] = w5;
    ewil_sha1:mv[1] = w6;
    ewil_sha1:mv[0] = w7;
    ::nasm::{
        mov eax, [a]
        pinsrd xmm1, eax, 3
        mov eax, [b]
        pinsrd xmm1, eax, 2
        mov eax, [c]
        pinsrd xmm1, eax, 1
        mov eax, [d]
        pinsrd xmm1, eax, 0
        mov rax, [pmv]
        movdqu xmm2, [rax]
        sha1rnds4 xmm1, xmm2, 0
        mov rax, [pout]
        movdqu [rax], xmm1
    }
    a = ewil_sha1:out1[3];
    b = ewil_sha1:out1[2];
    c = ewil_sha1:out1[1];
    d = ewil_sha1:out1[0];
    e = tmp;
    tmp = ((a << 30) | (a >> 2));
    ewil_sha1:mv[3] = e + w8;
    ewil_sha1:mv[2] = w9;
    ewil_sha1:mv[1] = w10;
    ewil_sha1:mv[0] = w11;
    ::nasm::{
        mov eax, [a]
        pinsrd xmm1, eax, 3
        mov eax, [b]
        pinsrd xmm1, eax, 2
        mov eax, [c]
        pinsrd xmm1, eax, 1
        mov eax, [d]
        pinsrd xmm1, eax, 0
        mov rax, [pmv]
        movdqu xmm2, [rax]
        sha1rnds4 xmm1, xmm2, 0
        mov rax, [pout]
        movdqu [rax], xmm1
    }
    a = ewil_sha1:out1[3];
    b = ewil_sha1:out1[2];
    c = ewil_sha1:out1[1];
    d = ewil_sha1:out1[0];
    e = tmp;
    tmp = ((a << 30) | (a >> 2));
    ewil_sha1:mv[3] = e + w12;
    ewil_sha1:mv[2] = w13;
    ewil_sha1:mv[1] = w14;
    ewil_sha1:mv[0] = w15;
    ::nasm::{
        mov eax, [a]
        pinsrd xmm1, eax, 3
        mov eax, [b]
        pinsrd xmm1, eax, 2
        mov eax, [c]
        pinsrd xmm1, eax, 1
        mov eax, [d]
        pinsrd xmm1, eax, 0
        mov rax, [pmv]
        movdqu xmm2, [rax]
        sha1rnds4 xmm1, xmm2, 0
        mov rax, [pout]
        movdqu [rax], xmm1
    }
    a = ewil_sha1:out1[3];
    b = ewil_sha1:out1[2];
    c = ewil_sha1:out1[1];
    d = ewil_sha1:out1[0];
    e = tmp;
    tmp = ((a << 30) | (a >> 2));
    ewil_sha1:mv[3] = e + w16;
    ewil_sha1:mv[2] = w17;
    ewil_sha1:mv[1] = w18;
    ewil_sha1:mv[0] = w19;
    ::nasm::{
        mov eax, [a]
        pinsrd xmm1, eax, 3
        mov eax, [b]
        pinsrd xmm1, eax, 2
        mov eax, [c]
        pinsrd xmm1, eax, 1
        mov eax, [d]
        pinsrd xmm1, eax, 0
        mov rax, [pmv]
        movdqu xmm2, [rax]
        sha1rnds4 xmm1, xmm2, 0
        mov rax, [pout]
        movdqu [rax], xmm1
    }
    a = ewil_sha1:out1[3];
    b = ewil_sha1:out1[2];
    c = ewil_sha1:out1[1];
    d = ewil_sha1:out1[0];
    e = tmp;
    tmp = ((a << 30) | (a >> 2));
    ewil_sha1:mv[3] = e + w20;
    ewil_sha1:mv[2] = w21;
    ewil_sha1:mv[1] = w22;
    ewil_sha1:mv[0] = w23;
    ::nasm::{
        mov eax, [a]
        pinsrd xmm1, eax, 3
        mov eax, [b]
        pinsrd xmm1, eax, 2
        mov eax, [c]
        pinsrd xmm1, eax, 1
        mov eax, [d]
        pinsrd xmm1, eax, 0
        mov rax, [pmv]
        movdqu xmm2, [rax]
        sha1rnds4 xmm1, xmm2, 1
        mov rax, [pout]
        movdqu [rax], xmm1
    }
    a = ewil_sha1:out1[3];
    b = ewil_sha1:out1[2];
    c = ewil_sha1:out1[1];
    d = ewil_sha1:out1[0];
    e = tmp;
    tmp = ((a << 30) | (a >> 2));
    ewil_sha1:mv[3] = e + w24;
    ewil_sha1:mv[2] = w25;
    ewil_sha1:mv[1] = w26;
    ewil_sha1:mv[0] = w27;
    ::nasm::{
        mov eax, [a]
        pinsrd xmm1, eax, 3
        mov eax, [b]
        pinsrd xmm1, eax, 2
        mov eax, [c]
        pinsrd xmm1, eax, 1
        mov eax, [d]
        pinsrd xmm1, eax, 0
        mov rax, [pmv]
        movdqu xmm2, [rax]
        sha1rnds4 xmm1, xmm2, 1
        mov rax, [pout]
        movdqu [rax], xmm1
    }
    a = ewil_sha1:out1[3];
    b = ewil_sha1:out1[2];
    c = ewil_sha1:out1[1];
    d = ewil_sha1:out1[0];
    e = tmp;
    tmp = ((a << 30) | (a >> 2));
    ewil_sha1:mv[3] = e + w28;
    ewil_sha1:mv[2] = w29;
    ewil_sha1:mv[1] = w30;
    ewil_sha1:mv[0] = w31;
    ::nasm::{
        mov eax, [a]
        pinsrd xmm1, eax, 3
        mov eax, [b]
        pinsrd xmm1, eax, 2
        mov eax, [c]
        pinsrd xmm1, eax, 1
        mov eax, [d]
        pinsrd xmm1, eax, 0
        mov rax, [pmv]
        movdqu xmm2, [rax]
        sha1rnds4 xmm1, xmm2, 1
        mov rax, [pout]
        movdqu [rax], xmm1
    }
    a = ewil_sha1:out1[3];
    b = ewil_sha1:out1[2];
    c = ewil_sha1:out1[1];
    d = ewil_sha1:out1[0];
    e = tmp;
    tmp = ((a << 30) | (a >> 2));
    ewil_sha1:mv[3] = e + w32;
    ewil_sha1:mv[2] = w33;
    ewil_sha1:mv[1] = w34;
    ewil_sha1:mv[0] = w35;
    ::nasm::{
        mov eax, [a]
        pinsrd xmm1, eax, 3
        mov eax, [b]
        pinsrd xmm1, eax, 2
        mov eax, [c]
        pinsrd xmm1, eax, 1
        mov eax, [d]
        pinsrd xmm1, eax, 0
        mov rax, [pmv]
        movdqu xmm2, [rax]
        sha1rnds4 xmm1, xmm2, 1
        mov rax, [pout]
        movdqu [rax], xmm1
    }
    a = ewil_sha1:out1[3];
    b = ewil_sha1:out1[2];
    c = ewil_sha1:out1[1];
    d = ewil_sha1:out1[0];
    e = tmp;
    tmp = ((a << 30) | (a >> 2));
    ewil_sha1:mv[3] = e + w36;
    ewil_sha1:mv[2] = w37;
    ewil_sha1:mv[1] = w38;
    ewil_sha1:mv[0] = w39;
    ::nasm::{
        mov eax, [a]
        pinsrd xmm1, eax, 3
        mov eax, [b]
        pinsrd xmm1, eax, 2
        mov eax, [c]
        pinsrd xmm1, eax, 1
        mov eax, [d]
        pinsrd xmm1, eax, 0
        mov rax, [pmv]
        movdqu xmm2, [rax]
        sha1rnds4 xmm1, xmm2, 1
        mov rax, [pout]
        movdqu [rax], xmm1
    }
    a = ewil_sha1:out1[3];
    b = ewil_sha1:out1[2];
    c = ewil_sha1:out1[1];
    d = ewil_sha1:out1[0];
    e = tmp;
    tmp = ((a << 30) | (a >> 2));
    ewil_sha1:mv[3] = e + w40;
    ewil_sha1:mv[2] = w41;
    ewil_sha1:mv[1] = w42;
    ewil_sha1:mv[0] = w43;
    ::nasm::{
        mov eax, [a]
        pinsrd xmm1, eax, 3
        mov eax, [b]
        pinsrd xmm1, eax, 2
        mov eax, [c]
        pinsrd xmm1, eax, 1
        mov eax, [d]
        pinsrd xmm1, eax, 0
        mov rax, [pmv]
        movdqu xmm2, [rax]
        sha1rnds4 xmm1, xmm2, 2
        mov rax, [pout]
        movdqu [rax], xmm1
    }
    a = ewil_sha1:out1[3];
    b = ewil_sha1:out1[2];
    c = ewil_sha1:out1[1];
    d = ewil_sha1:out1[0];
    e = tmp;
    tmp = ((a << 30) | (a >> 2));
    ewil_sha1:mv[3] = e + w44;
    ewil_sha1:mv[2] = w45;
    ewil_sha1:mv[1] = w46;
    ewil_sha1:mv[0] = w47;
    ::nasm::{
        mov eax, [a]
        pinsrd xmm1, eax, 3
        mov eax, [b]
        pinsrd xmm1, eax, 2
        mov eax, [c]
        pinsrd xmm1, eax, 1
        mov eax, [d]
        pinsrd xmm1, eax, 0
        mov rax, [pmv]
        movdqu xmm2, [rax]
        sha1rnds4 xmm1, xmm2, 2
        mov rax, [pout]
        movdqu [rax], xmm1
    }
    a = ewil_sha1:out1[3];
    b = ewil_sha1:out1[2];
    c = ewil_sha1:out1[1];
    d = ewil_sha1:out1[0];
    e = tmp;
    tmp = ((a << 30) | (a >> 2));
    ewil_sha1:mv[3] = e + w48;
    ewil_sha1:mv[2] = w49;
    ewil_sha1:mv[1] = w50;
    ewil_sha1:mv[0] = w51;
    ::nasm::{
        mov eax, [a]
        pinsrd xmm1, eax, 3
        mov eax, [b]
        pinsrd xmm1, eax, 2
        mov eax, [c]
        pinsrd xmm1, eax, 1
        mov eax, [d]
        pinsrd xmm1, eax, 0
        mov rax, [pmv]
        movdqu xmm2, [rax]
        sha1rnds4 xmm1, xmm2, 2
        mov rax, [pout]
        movdqu [rax], xmm1
    }
    a = ewil_sha1:out1[3];
    b = ewil_sha1:out1[2];
    c = ewil_sha1:out1[1];
    d = ewil_sha1:out1[0];
    e = tmp;
    tmp = ((a << 30) | (a >> 2));
    ewil_sha1:mv[3] = e + w52;
    ewil_sha1:mv[2] = w53;
    ewil_sha1:mv[1] = w54;
    ewil_sha1:mv[0] = w55;
    ::nasm::{
        mov eax, [a]
        pinsrd xmm1, eax, 3
        mov eax, [b]
        pinsrd xmm1, eax, 2
        mov eax, [c]
        pinsrd xmm1, eax, 1
        mov eax, [d]
        pinsrd xmm1, eax, 0
        mov rax, [pmv]
        movdqu xmm2, [rax]
        sha1rnds4 xmm1, xmm2, 2
        mov rax, [pout]
        movdqu [rax], xmm1
    }
    a = ewil_sha1:out1[3];
    b = ewil_sha1:out1[2];
    c = ewil_sha1:out1[1];
    d = ewil_sha1:out1[0];
    e = tmp;
    tmp = ((a << 30) | (a >> 2));
    ewil_sha1:mv[3] = e + w56;
    ewil_sha1:mv[2] = w57;
    ewil_sha1:mv[1] = w58;
    ewil_sha1:mv[0] = w59;
    ::nasm::{
        mov eax, [a]
        pinsrd xmm1, eax, 3
        mov eax, [b]
        pinsrd xmm1, eax, 2
        mov eax, [c]
        pinsrd xmm1, eax, 1
        mov eax, [d]
        pinsrd xmm1, eax, 0
        mov rax, [pmv]
        movdqu xmm2, [rax]
        sha1rnds4 xmm1, xmm2, 2
        mov rax, [pout]
        movdqu [rax], xmm1
    }
    a = ewil_sha1:out1[3];
    b = ewil_sha1:out1[2];
    c = ewil_sha1:out1[1];
    d = ewil_sha1:out1[0];
    e = tmp;
    tmp = ((a << 30) | (a >> 2));
    ewil_sha1:mv[3] = e + w60;
    ewil_sha1:mv[2] = w61;
    ewil_sha1:mv[1] = w62;
    ewil_sha1:mv[0] = w63;
    ::nasm::{
        mov eax, [a]
        pinsrd xmm1, eax, 3
        mov eax, [b]
        pinsrd xmm1, eax, 2
        mov eax, [c]
        pinsrd xmm1, eax, 1
        mov eax, [d]
        pinsrd xmm1, eax, 0
        mov rax, [pmv]
        movdqu xmm2, [rax]
        sha1rnds4 xmm1, xmm2, 3
        mov rax, [pout]
        movdqu [rax], xmm1
    }
    a = ewil_sha1:out1[3];
    b = ewil_sha1:out1[2];
    c = ewil_sha1:out1[1];
    d = ewil_sha1:out1[0];
    e = tmp;
    tmp = ((a << 30) | (a >> 2));
    ewil_sha1:mv[3] = e + w64;
    ewil_sha1:mv[2] = w65;
    ewil_sha1:mv[1] = w66;
    ewil_sha1:mv[0] = w67;
    ::nasm::{
        mov eax, [a]
        pinsrd xmm1, eax, 3
        mov eax, [b]
        pinsrd xmm1, eax, 2
        mov eax, [c]
        pinsrd xmm1, eax, 1
        mov eax, [d]
        pinsrd xmm1, eax, 0
        mov rax, [pmv]
        movdqu xmm2, [rax]
        sha1rnds4 xmm1, xmm2, 3
        mov rax, [pout]
        movdqu [rax], xmm1
    }
    a = ewil_sha1:out1[3];
    b = ewil_sha1:out1[2];
    c = ewil_sha1:out1[1];
    d = ewil_sha1:out1[0];
    e = tmp;
    tmp = ((a << 30) | (a >> 2));
    ewil_sha1:mv[3] = e + w68;
    ewil_sha1:mv[2] = w69;
    ewil_sha1:mv[1] = w70;
    ewil_sha1:mv[0] = w71;
    ::nasm::{
        mov eax, [a]
        pinsrd xmm1, eax, 3
        mov eax, [b]
        pinsrd xmm1, eax, 2
        mov eax, [c]
        pinsrd xmm1, eax, 1
        mov eax, [d]
        pinsrd xmm1, eax, 0
        mov rax, [pmv]
        movdqu xmm2, [rax]
        sha1rnds4 xmm1, xmm2, 3
        mov rax, [pout]
        movdqu [rax], xmm1
    }
    a = ewil_sha1:out1[3];
    b = ewil_sha1:out1[2];
    c = ewil_sha1:out1[1];
    d = ewil_sha1:out1[0];
    e = tmp;
    tmp = ((a << 30) | (a >> 2));
    ewil_sha1:mv[3] = e + w72;
    ewil_sha1:mv[2] = w73;
    ewil_sha1:mv[1] = w74;
    ewil_sha1:mv[0] = w75;
    ::nasm::{
        mov eax, [a]
        pinsrd xmm1, eax, 3
        mov eax, [b]
        pinsrd xmm1, eax, 2
        mov eax, [c]
        pinsrd xmm1, eax, 1
        mov eax, [d]
        pinsrd xmm1, eax, 0
        mov rax, [pmv]
        movdqu xmm2, [rax]
        sha1rnds4 xmm1, xmm2, 3
        mov rax, [pout]
        movdqu [rax], xmm1
    }
    a = ewil_sha1:out1[3];
    b = ewil_sha1:out1[2];
    c = ewil_sha1:out1[1];
    d = ewil_sha1:out1[0];
    e = tmp;
    tmp = ((a << 30) | (a >> 2));
    ewil_sha1:mv[3] = e + w76;
    ewil_sha1:mv[2] = w77;
    ewil_sha1:mv[1] = w78;
    ewil_sha1:mv[0] = w79;
    ::nasm::{
        mov eax, [a]
        pinsrd xmm1, eax, 3
        mov eax, [b]
        pinsrd xmm1, eax, 2
        mov eax, [c]
        pinsrd xmm1, eax, 1
        mov eax, [d]
        pinsrd xmm1, eax, 0
        mov rax, [pmv]
        movdqu xmm2, [rax]
        sha1rnds4 xmm1, xmm2, 3
        mov rax, [pout]
        movdqu [rax], xmm1
    }
    a = ewil_sha1:out1[3];
    b = ewil_sha1:out1[2];
    c = ewil_sha1:out1[1];
    d = ewil_sha1:out1[0];
    e = tmp;
    ewil_sha1:h[0] = ewil_sha1:h[0] + a; ewil_sha1:h[1] = ewil_sha1:h[1] + b;
    ewil_sha1:h[2] = ewil_sha1:h[2] + c; ewil_sha1:h[3] = ewil_sha1:h[3] + d;
    ewil_sha1:h[4] = ewil_sha1:h[4] + e;
    ewil_sha1:blen = 0;
}

fn sha1_update(u8* data, u64 n) {
    u64 i = 0;
    u64 j = 0;
    ewil_sha1:total = ewil_sha1:total + n;
    while (i < n) {
        if (ewil_sha1:blen == 0 && n - i >= 64) {
            memcpy(ewil_sha1:block*adr, data + i, 64);
            sha1_block();
            i = i + 64;
        } else {
            ewil_sha1:block[ewil_sha1:blen] = data[i];
            ewil_sha1:blen = ewil_sha1:blen + 1;
            i = i + 1;
            if (ewil_sha1:blen == 64) { sha1_block(); }
        }
    }
}

fn sha1_final() {
    u64 bits = ewil_sha1:total * 8;
    u64 i = 0;
    ewil_sha1:block[ewil_sha1:blen] = 0x80;
    ewil_sha1:blen = ewil_sha1:blen + 1;
    if (ewil_sha1:blen > 56) {
        while (ewil_sha1:blen < 64) { ewil_sha1:block[ewil_sha1:blen] = 0; ewil_sha1:blen = ewil_sha1:blen + 1; }
        sha1_block();
    }
    while (ewil_sha1:blen < 56) { ewil_sha1:block[ewil_sha1:blen] = 0; ewil_sha1:blen = ewil_sha1:blen + 1; }
    i = 0;
    while (i < 8) { ewil_sha1:block[56 + i] = (u8)(bits >> (56 - i * 8)); i = i + 1; }
    ewil_sha1:blen = 64;
    sha1_block();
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

fn sha1_print() {
    u64 i = 0;
    while (i < 5) { print_hex32(ewil_sha1:h[i]); i = i + 1; }
}

fn hash_fd(u64 fd, u8* name) -> u64 {
    u8 buf[32768];
    i64 n = 0;
    sha1_init();
    while (1) {
        n = sys_read(fd, buf*adr, 32768);
        if (n < 0) { return(1); }
        if (n == 0) { break; }
        sha1_update(buf*adr, (u64)n);
    }
    sha1_final();
    sha1_print();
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
        if (a[0] == 45 && a[1] != 0) { eprint("sha1sum: unsupported option\n"); return(1); }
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
                eprint("sha1sum: ");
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
