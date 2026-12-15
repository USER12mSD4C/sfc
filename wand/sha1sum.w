sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>

sect.ewil_sha1
    u32 h[5];
    u32 w[80];
    u8 bswap[16];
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
    u8* pw = null;
    u8* pswp = null;
    u8* pout = null;
    ewil_sha1:bswap[0] = 3;
    ewil_sha1:bswap[1] = 2;
    ewil_sha1:bswap[2] = 1;
    ewil_sha1:bswap[3] = 0;
    ewil_sha1:bswap[4] = 7;
    ewil_sha1:bswap[5] = 6;
    ewil_sha1:bswap[6] = 5;
    ewil_sha1:bswap[7] = 4;
    ewil_sha1:bswap[8] = 11;
    ewil_sha1:bswap[9] = 10;
    ewil_sha1:bswap[10] = 9;
    ewil_sha1:bswap[11] = 8;
    ewil_sha1:bswap[12] = 15;
    ewil_sha1:bswap[13] = 14;
    ewil_sha1:bswap[14] = 13;
    ewil_sha1:bswap[15] = 12;
    pw = ewil_sha1:w*adr;
    pswp = ewil_sha1:bswap*adr;
    ::nasm::{
        mov rax, [blk]
        movdqu xmm0, [rax+0]
        movdqu xmm1, [rax+16]
        movdqu xmm2, [rax+32]
        movdqu xmm3, [rax+48]
        mov rax, [pswp]
        movdqu xmm5, [rax]
        pshufb xmm0, xmm5
        pshufb xmm1, xmm5
        pshufb xmm2, xmm5
        pshufb xmm3, xmm5
        pshufd xmm0, xmm0, 27
        pshufd xmm1, xmm1, 27
        pshufd xmm2, xmm2, 27
        pshufd xmm3, xmm3, 27
        mov rax, [pw]
        pshufd xmm4, xmm0, 27
        movdqu [rax+0], xmm4
        pshufd xmm4, xmm1, 27
        movdqu [rax+16], xmm4
        pshufd xmm4, xmm2, 27
        movdqu [rax+32], xmm4
        pshufd xmm4, xmm3, 27
        movdqu [rax+48], xmm4
        sha1msg1 xmm0, xmm1
        pxor xmm0, xmm2
        sha1msg1 xmm1, xmm2
        sha1msg2 xmm0, xmm3
        pxor xmm1, xmm3
        sha1msg1 xmm2, xmm3
        sha1msg2 xmm1, xmm0
        pxor xmm2, xmm0
        sha1msg1 xmm3, xmm0
        sha1msg2 xmm2, xmm1
        pxor xmm3, xmm1
        sha1msg2 xmm3, xmm2
        pshufd xmm4, xmm0, 27
        movdqu [rax+64], xmm4
        pshufd xmm4, xmm1, 27
        movdqu [rax+80], xmm4
        pshufd xmm4, xmm2, 27
        movdqu [rax+96], xmm4
        pshufd xmm4, xmm3, 27
        movdqu [rax+112], xmm4
        sha1msg1 xmm0, xmm1
        pxor xmm0, xmm2
        sha1msg1 xmm1, xmm2
        sha1msg2 xmm0, xmm3
        pxor xmm1, xmm3
        sha1msg1 xmm2, xmm3
        sha1msg2 xmm1, xmm0
        pxor xmm2, xmm0
        sha1msg1 xmm3, xmm0
        sha1msg2 xmm2, xmm1
        pxor xmm3, xmm1
        sha1msg2 xmm3, xmm2
        pshufd xmm4, xmm0, 27
        movdqu [rax+128], xmm4
        pshufd xmm4, xmm1, 27
        movdqu [rax+144], xmm4
        pshufd xmm4, xmm2, 27
        movdqu [rax+160], xmm4
        pshufd xmm4, xmm3, 27
        movdqu [rax+176], xmm4
        sha1msg1 xmm0, xmm1
        pxor xmm0, xmm2
        sha1msg1 xmm1, xmm2
        sha1msg2 xmm0, xmm3
        pxor xmm1, xmm3
        sha1msg1 xmm2, xmm3
        sha1msg2 xmm1, xmm0
        pxor xmm2, xmm0
        sha1msg1 xmm3, xmm0
        sha1msg2 xmm2, xmm1
        pxor xmm3, xmm1
        sha1msg2 xmm3, xmm2
        pshufd xmm4, xmm0, 27
        movdqu [rax+192], xmm4
        pshufd xmm4, xmm1, 27
        movdqu [rax+208], xmm4
        pshufd xmm4, xmm2, 27
        movdqu [rax+224], xmm4
        pshufd xmm4, xmm3, 27
        movdqu [rax+240], xmm4
        sha1msg1 xmm0, xmm1
        pxor xmm0, xmm2
        sha1msg1 xmm1, xmm2
        sha1msg2 xmm0, xmm3
        pxor xmm1, xmm3
        sha1msg1 xmm2, xmm3
        sha1msg2 xmm1, xmm0
        pxor xmm2, xmm0
        sha1msg1 xmm3, xmm0
        sha1msg2 xmm2, xmm1
        pxor xmm3, xmm1
        sha1msg2 xmm3, xmm2
        pshufd xmm4, xmm0, 27
        movdqu [rax+256], xmm4
        pshufd xmm4, xmm1, 27
        movdqu [rax+272], xmm4
        pshufd xmm4, xmm2, 27
        movdqu [rax+288], xmm4
        pshufd xmm4, xmm3, 27
        movdqu [rax+304], xmm4
    }
    a = ewil_sha1:h[0]; b = ewil_sha1:h[1]; c = ewil_sha1:h[2]; d = ewil_sha1:h[3]; e = ewil_sha1:h[4];
    pmv = ewil_sha1:mv*adr;
    pout = ewil_sha1:out1*adr;
    tmp = ((a << 30) | (a >> 2));
    ewil_sha1:mv[3] = e + ewil_sha1:w[0];
    ewil_sha1:mv[2] = ewil_sha1:w[1];
    ewil_sha1:mv[1] = ewil_sha1:w[2];
    ewil_sha1:mv[0] = ewil_sha1:w[3];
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
    ewil_sha1:mv[3] = e + ewil_sha1:w[4];
    ewil_sha1:mv[2] = ewil_sha1:w[5];
    ewil_sha1:mv[1] = ewil_sha1:w[6];
    ewil_sha1:mv[0] = ewil_sha1:w[7];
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
    ewil_sha1:mv[3] = e + ewil_sha1:w[8];
    ewil_sha1:mv[2] = ewil_sha1:w[9];
    ewil_sha1:mv[1] = ewil_sha1:w[10];
    ewil_sha1:mv[0] = ewil_sha1:w[11];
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
    ewil_sha1:mv[3] = e + ewil_sha1:w[12];
    ewil_sha1:mv[2] = ewil_sha1:w[13];
    ewil_sha1:mv[1] = ewil_sha1:w[14];
    ewil_sha1:mv[0] = ewil_sha1:w[15];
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
    ewil_sha1:mv[3] = e + ewil_sha1:w[16];
    ewil_sha1:mv[2] = ewil_sha1:w[17];
    ewil_sha1:mv[1] = ewil_sha1:w[18];
    ewil_sha1:mv[0] = ewil_sha1:w[19];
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
    ewil_sha1:mv[3] = e + ewil_sha1:w[20];
    ewil_sha1:mv[2] = ewil_sha1:w[21];
    ewil_sha1:mv[1] = ewil_sha1:w[22];
    ewil_sha1:mv[0] = ewil_sha1:w[23];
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
    ewil_sha1:mv[3] = e + ewil_sha1:w[24];
    ewil_sha1:mv[2] = ewil_sha1:w[25];
    ewil_sha1:mv[1] = ewil_sha1:w[26];
    ewil_sha1:mv[0] = ewil_sha1:w[27];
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
    ewil_sha1:mv[3] = e + ewil_sha1:w[28];
    ewil_sha1:mv[2] = ewil_sha1:w[29];
    ewil_sha1:mv[1] = ewil_sha1:w[30];
    ewil_sha1:mv[0] = ewil_sha1:w[31];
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
    ewil_sha1:mv[3] = e + ewil_sha1:w[32];
    ewil_sha1:mv[2] = ewil_sha1:w[33];
    ewil_sha1:mv[1] = ewil_sha1:w[34];
    ewil_sha1:mv[0] = ewil_sha1:w[35];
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
    ewil_sha1:mv[3] = e + ewil_sha1:w[36];
    ewil_sha1:mv[2] = ewil_sha1:w[37];
    ewil_sha1:mv[1] = ewil_sha1:w[38];
    ewil_sha1:mv[0] = ewil_sha1:w[39];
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
    ewil_sha1:mv[3] = e + ewil_sha1:w[40];
    ewil_sha1:mv[2] = ewil_sha1:w[41];
    ewil_sha1:mv[1] = ewil_sha1:w[42];
    ewil_sha1:mv[0] = ewil_sha1:w[43];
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
    ewil_sha1:mv[3] = e + ewil_sha1:w[44];
    ewil_sha1:mv[2] = ewil_sha1:w[45];
    ewil_sha1:mv[1] = ewil_sha1:w[46];
    ewil_sha1:mv[0] = ewil_sha1:w[47];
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
    ewil_sha1:mv[3] = e + ewil_sha1:w[48];
    ewil_sha1:mv[2] = ewil_sha1:w[49];
    ewil_sha1:mv[1] = ewil_sha1:w[50];
    ewil_sha1:mv[0] = ewil_sha1:w[51];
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
    ewil_sha1:mv[3] = e + ewil_sha1:w[52];
    ewil_sha1:mv[2] = ewil_sha1:w[53];
    ewil_sha1:mv[1] = ewil_sha1:w[54];
    ewil_sha1:mv[0] = ewil_sha1:w[55];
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
    ewil_sha1:mv[3] = e + ewil_sha1:w[56];
    ewil_sha1:mv[2] = ewil_sha1:w[57];
    ewil_sha1:mv[1] = ewil_sha1:w[58];
    ewil_sha1:mv[0] = ewil_sha1:w[59];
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
    ewil_sha1:mv[3] = e + ewil_sha1:w[60];
    ewil_sha1:mv[2] = ewil_sha1:w[61];
    ewil_sha1:mv[1] = ewil_sha1:w[62];
    ewil_sha1:mv[0] = ewil_sha1:w[63];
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
    ewil_sha1:mv[3] = e + ewil_sha1:w[64];
    ewil_sha1:mv[2] = ewil_sha1:w[65];
    ewil_sha1:mv[1] = ewil_sha1:w[66];
    ewil_sha1:mv[0] = ewil_sha1:w[67];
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
    ewil_sha1:mv[3] = e + ewil_sha1:w[68];
    ewil_sha1:mv[2] = ewil_sha1:w[69];
    ewil_sha1:mv[1] = ewil_sha1:w[70];
    ewil_sha1:mv[0] = ewil_sha1:w[71];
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
    ewil_sha1:mv[3] = e + ewil_sha1:w[72];
    ewil_sha1:mv[2] = ewil_sha1:w[73];
    ewil_sha1:mv[1] = ewil_sha1:w[74];
    ewil_sha1:mv[0] = ewil_sha1:w[75];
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
    ewil_sha1:mv[3] = e + ewil_sha1:w[76];
    ewil_sha1:mv[2] = ewil_sha1:w[77];
    ewil_sha1:mv[1] = ewil_sha1:w[78];
    ewil_sha1:mv[0] = ewil_sha1:w[79];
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
