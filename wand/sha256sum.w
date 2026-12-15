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
    u32 maskL3[4];
    u8 bswap[16];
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
    ewil_sha:maskL3[0] = 0; ewil_sha:maskL3[1] = 0; ewil_sha:maskL3[2] = 0; ewil_sha:maskL3[3] = 0xffffffff;
    ewil_sha:bswap[0] = 3; ewil_sha:bswap[1] = 2; ewil_sha:bswap[2] = 1; ewil_sha:bswap[3] = 0;
    ewil_sha:bswap[4] = 7; ewil_sha:bswap[5] = 6; ewil_sha:bswap[6] = 5; ewil_sha:bswap[7] = 4;
    ewil_sha:bswap[8] = 11; ewil_sha:bswap[9] = 10; ewil_sha:bswap[10] = 9; ewil_sha:bswap[11] = 8;
    ewil_sha:bswap[12] = 15; ewil_sha:bswap[13] = 14; ewil_sha:bswap[14] = 13; ewil_sha:bswap[15] = 12;
}

fn rotr(u32 x, u64 n) -> u32 {
    return((x >> n) | (x << (32 - n)));
}

fn sha_init() {
    sha_k_init();
    ewil_sha:h[0] = 0x6a09e667; ewil_sha:h[1] = 0xbb67ae85; ewil_sha:h[2] = 0x3c6ef372; ewil_sha:h[3] = 0xa54ff53a;
    ewil_sha:h[4] = 0x510e527f; ewil_sha:h[5] = 0x9b05688c; ewil_sha:h[6] = 0x1f83d9ab; ewil_sha:h[7] = 0x5be0cd19;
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
    u8* pswp = null;
    u8* pmask = null;
    u8* pk = null;
    u8* po1 = null;
    u8* po2 = null;
    pswp = ewil_sha:bswap*adr;
    pmask = ewil_sha:maskL3*adr;
    pk = ewil_sha:k*adr;
    pwk = ewil_sha:wk*adr;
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
        mov rax, [pk]
        mov r8, [pmask]
        mov r9, [pwk]
        movdqu xmm4, [rax+0]
        paddd xmm4, xmm0
        movdqu [r9+0], xmm4
        movdqu xmm4, [rax+16]
        paddd xmm4, xmm1
        movdqu [r9+16], xmm4
        movdqu xmm4, [rax+32]
        paddd xmm4, xmm2
        movdqu [r9+32], xmm4
        movdqu xmm4, [rax+48]
        paddd xmm4, xmm3
        movdqu [r9+48], xmm4
        sha256msg1 xmm0, xmm1
        pshufd xmm4, xmm2, 249
        paddd xmm0, xmm4
        pshufd xmm4, xmm3, 0
        pshufd xmm5, xmm2, 255
        psubd xmm4, xmm5
        movdqu xmm5, [r8+0]
        pand xmm4, xmm5
        paddd xmm0, xmm4
        sha256msg2 xmm0, xmm3
        movdqu xmm4, [rax+64]
        paddd xmm4, xmm0
        movdqu [r9+64], xmm4
        sha256msg1 xmm1, xmm2
        pshufd xmm4, xmm3, 249
        paddd xmm1, xmm4
        pshufd xmm4, xmm0, 0
        pshufd xmm5, xmm3, 255
        psubd xmm4, xmm5
        movdqu xmm5, [r8+0]
        pand xmm4, xmm5
        paddd xmm1, xmm4
        sha256msg2 xmm1, xmm0
        movdqu xmm4, [rax+80]
        paddd xmm4, xmm1
        movdqu [r9+80], xmm4
        sha256msg1 xmm2, xmm3
        pshufd xmm4, xmm0, 249
        paddd xmm2, xmm4
        pshufd xmm4, xmm1, 0
        pshufd xmm5, xmm0, 255
        psubd xmm4, xmm5
        movdqu xmm5, [r8+0]
        pand xmm4, xmm5
        paddd xmm2, xmm4
        sha256msg2 xmm2, xmm1
        movdqu xmm4, [rax+96]
        paddd xmm4, xmm2
        movdqu [r9+96], xmm4
        sha256msg1 xmm3, xmm0
        pshufd xmm4, xmm1, 249
        paddd xmm3, xmm4
        pshufd xmm4, xmm2, 0
        pshufd xmm5, xmm1, 255
        psubd xmm4, xmm5
        movdqu xmm5, [r8+0]
        pand xmm4, xmm5
        paddd xmm3, xmm4
        sha256msg2 xmm3, xmm2
        movdqu xmm4, [rax+112]
        paddd xmm4, xmm3
        movdqu [r9+112], xmm4
        sha256msg1 xmm0, xmm1
        pshufd xmm4, xmm2, 249
        paddd xmm0, xmm4
        pshufd xmm4, xmm3, 0
        pshufd xmm5, xmm2, 255
        psubd xmm4, xmm5
        movdqu xmm5, [r8+0]
        pand xmm4, xmm5
        paddd xmm0, xmm4
        sha256msg2 xmm0, xmm3
        movdqu xmm4, [rax+128]
        paddd xmm4, xmm0
        movdqu [r9+128], xmm4
        sha256msg1 xmm1, xmm2
        pshufd xmm4, xmm3, 249
        paddd xmm1, xmm4
        pshufd xmm4, xmm0, 0
        pshufd xmm5, xmm3, 255
        psubd xmm4, xmm5
        movdqu xmm5, [r8+0]
        pand xmm4, xmm5
        paddd xmm1, xmm4
        sha256msg2 xmm1, xmm0
        movdqu xmm4, [rax+144]
        paddd xmm4, xmm1
        movdqu [r9+144], xmm4
        sha256msg1 xmm2, xmm3
        pshufd xmm4, xmm0, 249
        paddd xmm2, xmm4
        pshufd xmm4, xmm1, 0
        pshufd xmm5, xmm0, 255
        psubd xmm4, xmm5
        movdqu xmm5, [r8+0]
        pand xmm4, xmm5
        paddd xmm2, xmm4
        sha256msg2 xmm2, xmm1
        movdqu xmm4, [rax+160]
        paddd xmm4, xmm2
        movdqu [r9+160], xmm4
        sha256msg1 xmm3, xmm0
        pshufd xmm4, xmm1, 249
        paddd xmm3, xmm4
        pshufd xmm4, xmm2, 0
        pshufd xmm5, xmm1, 255
        psubd xmm4, xmm5
        movdqu xmm5, [r8+0]
        pand xmm4, xmm5
        paddd xmm3, xmm4
        sha256msg2 xmm3, xmm2
        movdqu xmm4, [rax+176]
        paddd xmm4, xmm3
        movdqu [r9+176], xmm4
        sha256msg1 xmm0, xmm1
        pshufd xmm4, xmm2, 249
        paddd xmm0, xmm4
        pshufd xmm4, xmm3, 0
        pshufd xmm5, xmm2, 255
        psubd xmm4, xmm5
        movdqu xmm5, [r8+0]
        pand xmm4, xmm5
        paddd xmm0, xmm4
        sha256msg2 xmm0, xmm3
        movdqu xmm4, [rax+192]
        paddd xmm4, xmm0
        movdqu [r9+192], xmm4
        sha256msg1 xmm1, xmm2
        pshufd xmm4, xmm3, 249
        paddd xmm1, xmm4
        pshufd xmm4, xmm0, 0
        pshufd xmm5, xmm3, 255
        psubd xmm4, xmm5
        movdqu xmm5, [r8+0]
        pand xmm4, xmm5
        paddd xmm1, xmm4
        sha256msg2 xmm1, xmm0
        movdqu xmm4, [rax+208]
        paddd xmm4, xmm1
        movdqu [r9+208], xmm4
        sha256msg1 xmm2, xmm3
        pshufd xmm4, xmm0, 249
        paddd xmm2, xmm4
        pshufd xmm4, xmm1, 0
        pshufd xmm5, xmm0, 255
        psubd xmm4, xmm5
        movdqu xmm5, [r8+0]
        pand xmm4, xmm5
        paddd xmm2, xmm4
        sha256msg2 xmm2, xmm1
        movdqu xmm4, [rax+224]
        paddd xmm4, xmm2
        movdqu [r9+224], xmm4
        sha256msg1 xmm3, xmm0
        pshufd xmm4, xmm1, 249
        paddd xmm3, xmm4
        pshufd xmm4, xmm2, 0
        pshufd xmm5, xmm1, 255
        psubd xmm4, xmm5
        movdqu xmm5, [r8+0]
        pand xmm4, xmm5
        paddd xmm3, xmm4
        sha256msg2 xmm3, xmm2
        movdqu xmm4, [rax+240]
        paddd xmm4, xmm3
        movdqu [r9+240], xmm4
    }
    a = ewil_sha:h[0]; b = ewil_sha:h[1]; c = ewil_sha:h[2]; d = ewil_sha:h[3];
    e = ewil_sha:h[4]; f = ewil_sha:h[5]; g = ewil_sha:h[6]; hh = ewil_sha:h[7];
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
    while (i < 8) { print_hex32(ewil_sha:h[i]); i = i + 1; }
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
        if (a[0] == 45 && a[1] != 0) { eprint("sha256sum: unsupported option\n"); return(1); }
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
