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
    u8* pw = null;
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
    ewil_sha1:w[0] = w0;
    ewil_sha1:w[1] = w1;
    ewil_sha1:w[2] = w2;
    ewil_sha1:w[3] = w3;
    ewil_sha1:w[4] = w4;
    ewil_sha1:w[5] = w5;
    ewil_sha1:w[6] = w6;
    ewil_sha1:w[7] = w7;
    ewil_sha1:w[8] = w8;
    ewil_sha1:w[9] = w9;
    ewil_sha1:w[10] = w10;
    ewil_sha1:w[11] = w11;
    ewil_sha1:w[12] = w12;
    ewil_sha1:w[13] = w13;
    ewil_sha1:w[14] = w14;
    ewil_sha1:w[15] = w15;
    pw = ewil_sha1:w*adr;
    ::nasm::{
        mov rax, [pw]
        mov ecx, [rax+52]
        mov edx, [rax+32]
        xor ecx, edx
        mov edx, [rax+8]
        xor ecx, edx
        mov edx, [rax+0]
        xor ecx, edx
        rol ecx, 1
        mov [rax+64], ecx
        mov ecx, [rax+56]
        mov edx, [rax+36]
        xor ecx, edx
        mov edx, [rax+12]
        xor ecx, edx
        mov edx, [rax+4]
        xor ecx, edx
        rol ecx, 1
        mov [rax+68], ecx
        mov ecx, [rax+60]
        mov edx, [rax+40]
        xor ecx, edx
        mov edx, [rax+16]
        xor ecx, edx
        mov edx, [rax+8]
        xor ecx, edx
        rol ecx, 1
        mov [rax+72], ecx
        mov ecx, [rax+64]
        mov edx, [rax+44]
        xor ecx, edx
        mov edx, [rax+20]
        xor ecx, edx
        mov edx, [rax+12]
        xor ecx, edx
        rol ecx, 1
        mov [rax+76], ecx
        mov ecx, [rax+68]
        mov edx, [rax+48]
        xor ecx, edx
        mov edx, [rax+24]
        xor ecx, edx
        mov edx, [rax+16]
        xor ecx, edx
        rol ecx, 1
        mov [rax+80], ecx
        mov ecx, [rax+72]
        mov edx, [rax+52]
        xor ecx, edx
        mov edx, [rax+28]
        xor ecx, edx
        mov edx, [rax+20]
        xor ecx, edx
        rol ecx, 1
        mov [rax+84], ecx
        mov ecx, [rax+76]
        mov edx, [rax+56]
        xor ecx, edx
        mov edx, [rax+32]
        xor ecx, edx
        mov edx, [rax+24]
        xor ecx, edx
        rol ecx, 1
        mov [rax+88], ecx
        mov ecx, [rax+80]
        mov edx, [rax+60]
        xor ecx, edx
        mov edx, [rax+36]
        xor ecx, edx
        mov edx, [rax+28]
        xor ecx, edx
        rol ecx, 1
        mov [rax+92], ecx
        mov ecx, [rax+84]
        mov edx, [rax+64]
        xor ecx, edx
        mov edx, [rax+40]
        xor ecx, edx
        mov edx, [rax+32]
        xor ecx, edx
        rol ecx, 1
        mov [rax+96], ecx
        mov ecx, [rax+88]
        mov edx, [rax+68]
        xor ecx, edx
        mov edx, [rax+44]
        xor ecx, edx
        mov edx, [rax+36]
        xor ecx, edx
        rol ecx, 1
        mov [rax+100], ecx
        mov ecx, [rax+92]
        mov edx, [rax+72]
        xor ecx, edx
        mov edx, [rax+48]
        xor ecx, edx
        mov edx, [rax+40]
        xor ecx, edx
        rol ecx, 1
        mov [rax+104], ecx
        mov ecx, [rax+96]
        mov edx, [rax+76]
        xor ecx, edx
        mov edx, [rax+52]
        xor ecx, edx
        mov edx, [rax+44]
        xor ecx, edx
        rol ecx, 1
        mov [rax+108], ecx
        mov ecx, [rax+100]
        mov edx, [rax+80]
        xor ecx, edx
        mov edx, [rax+56]
        xor ecx, edx
        mov edx, [rax+48]
        xor ecx, edx
        rol ecx, 1
        mov [rax+112], ecx
        mov ecx, [rax+104]
        mov edx, [rax+84]
        xor ecx, edx
        mov edx, [rax+60]
        xor ecx, edx
        mov edx, [rax+52]
        xor ecx, edx
        rol ecx, 1
        mov [rax+116], ecx
        mov ecx, [rax+108]
        mov edx, [rax+88]
        xor ecx, edx
        mov edx, [rax+64]
        xor ecx, edx
        mov edx, [rax+56]
        xor ecx, edx
        rol ecx, 1
        mov [rax+120], ecx
        mov ecx, [rax+112]
        mov edx, [rax+92]
        xor ecx, edx
        mov edx, [rax+68]
        xor ecx, edx
        mov edx, [rax+60]
        xor ecx, edx
        rol ecx, 1
        mov [rax+124], ecx
        mov ecx, [rax+116]
        mov edx, [rax+96]
        xor ecx, edx
        mov edx, [rax+72]
        xor ecx, edx
        mov edx, [rax+64]
        xor ecx, edx
        rol ecx, 1
        mov [rax+128], ecx
        mov ecx, [rax+120]
        mov edx, [rax+100]
        xor ecx, edx
        mov edx, [rax+76]
        xor ecx, edx
        mov edx, [rax+68]
        xor ecx, edx
        rol ecx, 1
        mov [rax+132], ecx
        mov ecx, [rax+124]
        mov edx, [rax+104]
        xor ecx, edx
        mov edx, [rax+80]
        xor ecx, edx
        mov edx, [rax+72]
        xor ecx, edx
        rol ecx, 1
        mov [rax+136], ecx
        mov ecx, [rax+128]
        mov edx, [rax+108]
        xor ecx, edx
        mov edx, [rax+84]
        xor ecx, edx
        mov edx, [rax+76]
        xor ecx, edx
        rol ecx, 1
        mov [rax+140], ecx
        mov ecx, [rax+132]
        mov edx, [rax+112]
        xor ecx, edx
        mov edx, [rax+88]
        xor ecx, edx
        mov edx, [rax+80]
        xor ecx, edx
        rol ecx, 1
        mov [rax+144], ecx
        mov ecx, [rax+136]
        mov edx, [rax+116]
        xor ecx, edx
        mov edx, [rax+92]
        xor ecx, edx
        mov edx, [rax+84]
        xor ecx, edx
        rol ecx, 1
        mov [rax+148], ecx
        mov ecx, [rax+140]
        mov edx, [rax+120]
        xor ecx, edx
        mov edx, [rax+96]
        xor ecx, edx
        mov edx, [rax+88]
        xor ecx, edx
        rol ecx, 1
        mov [rax+152], ecx
        mov ecx, [rax+144]
        mov edx, [rax+124]
        xor ecx, edx
        mov edx, [rax+100]
        xor ecx, edx
        mov edx, [rax+92]
        xor ecx, edx
        rol ecx, 1
        mov [rax+156], ecx
        mov ecx, [rax+148]
        mov edx, [rax+128]
        xor ecx, edx
        mov edx, [rax+104]
        xor ecx, edx
        mov edx, [rax+96]
        xor ecx, edx
        rol ecx, 1
        mov [rax+160], ecx
        mov ecx, [rax+152]
        mov edx, [rax+132]
        xor ecx, edx
        mov edx, [rax+108]
        xor ecx, edx
        mov edx, [rax+100]
        xor ecx, edx
        rol ecx, 1
        mov [rax+164], ecx
        mov ecx, [rax+156]
        mov edx, [rax+136]
        xor ecx, edx
        mov edx, [rax+112]
        xor ecx, edx
        mov edx, [rax+104]
        xor ecx, edx
        rol ecx, 1
        mov [rax+168], ecx
        mov ecx, [rax+160]
        mov edx, [rax+140]
        xor ecx, edx
        mov edx, [rax+116]
        xor ecx, edx
        mov edx, [rax+108]
        xor ecx, edx
        rol ecx, 1
        mov [rax+172], ecx
        mov ecx, [rax+164]
        mov edx, [rax+144]
        xor ecx, edx
        mov edx, [rax+120]
        xor ecx, edx
        mov edx, [rax+112]
        xor ecx, edx
        rol ecx, 1
        mov [rax+176], ecx
        mov ecx, [rax+168]
        mov edx, [rax+148]
        xor ecx, edx
        mov edx, [rax+124]
        xor ecx, edx
        mov edx, [rax+116]
        xor ecx, edx
        rol ecx, 1
        mov [rax+180], ecx
        mov ecx, [rax+172]
        mov edx, [rax+152]
        xor ecx, edx
        mov edx, [rax+128]
        xor ecx, edx
        mov edx, [rax+120]
        xor ecx, edx
        rol ecx, 1
        mov [rax+184], ecx
        mov ecx, [rax+176]
        mov edx, [rax+156]
        xor ecx, edx
        mov edx, [rax+132]
        xor ecx, edx
        mov edx, [rax+124]
        xor ecx, edx
        rol ecx, 1
        mov [rax+188], ecx
        mov ecx, [rax+180]
        mov edx, [rax+160]
        xor ecx, edx
        mov edx, [rax+136]
        xor ecx, edx
        mov edx, [rax+128]
        xor ecx, edx
        rol ecx, 1
        mov [rax+192], ecx
        mov ecx, [rax+184]
        mov edx, [rax+164]
        xor ecx, edx
        mov edx, [rax+140]
        xor ecx, edx
        mov edx, [rax+132]
        xor ecx, edx
        rol ecx, 1
        mov [rax+196], ecx
        mov ecx, [rax+188]
        mov edx, [rax+168]
        xor ecx, edx
        mov edx, [rax+144]
        xor ecx, edx
        mov edx, [rax+136]
        xor ecx, edx
        rol ecx, 1
        mov [rax+200], ecx
        mov ecx, [rax+192]
        mov edx, [rax+172]
        xor ecx, edx
        mov edx, [rax+148]
        xor ecx, edx
        mov edx, [rax+140]
        xor ecx, edx
        rol ecx, 1
        mov [rax+204], ecx
        mov ecx, [rax+196]
        mov edx, [rax+176]
        xor ecx, edx
        mov edx, [rax+152]
        xor ecx, edx
        mov edx, [rax+144]
        xor ecx, edx
        rol ecx, 1
        mov [rax+208], ecx
        mov ecx, [rax+200]
        mov edx, [rax+180]
        xor ecx, edx
        mov edx, [rax+156]
        xor ecx, edx
        mov edx, [rax+148]
        xor ecx, edx
        rol ecx, 1
        mov [rax+212], ecx
        mov ecx, [rax+204]
        mov edx, [rax+184]
        xor ecx, edx
        mov edx, [rax+160]
        xor ecx, edx
        mov edx, [rax+152]
        xor ecx, edx
        rol ecx, 1
        mov [rax+216], ecx
        mov ecx, [rax+208]
        mov edx, [rax+188]
        xor ecx, edx
        mov edx, [rax+164]
        xor ecx, edx
        mov edx, [rax+156]
        xor ecx, edx
        rol ecx, 1
        mov [rax+220], ecx
        mov ecx, [rax+212]
        mov edx, [rax+192]
        xor ecx, edx
        mov edx, [rax+168]
        xor ecx, edx
        mov edx, [rax+160]
        xor ecx, edx
        rol ecx, 1
        mov [rax+224], ecx
        mov ecx, [rax+216]
        mov edx, [rax+196]
        xor ecx, edx
        mov edx, [rax+172]
        xor ecx, edx
        mov edx, [rax+164]
        xor ecx, edx
        rol ecx, 1
        mov [rax+228], ecx
        mov ecx, [rax+220]
        mov edx, [rax+200]
        xor ecx, edx
        mov edx, [rax+176]
        xor ecx, edx
        mov edx, [rax+168]
        xor ecx, edx
        rol ecx, 1
        mov [rax+232], ecx
        mov ecx, [rax+224]
        mov edx, [rax+204]
        xor ecx, edx
        mov edx, [rax+180]
        xor ecx, edx
        mov edx, [rax+172]
        xor ecx, edx
        rol ecx, 1
        mov [rax+236], ecx
        mov ecx, [rax+228]
        mov edx, [rax+208]
        xor ecx, edx
        mov edx, [rax+184]
        xor ecx, edx
        mov edx, [rax+176]
        xor ecx, edx
        rol ecx, 1
        mov [rax+240], ecx
        mov ecx, [rax+232]
        mov edx, [rax+212]
        xor ecx, edx
        mov edx, [rax+188]
        xor ecx, edx
        mov edx, [rax+180]
        xor ecx, edx
        rol ecx, 1
        mov [rax+244], ecx
        mov ecx, [rax+236]
        mov edx, [rax+216]
        xor ecx, edx
        mov edx, [rax+192]
        xor ecx, edx
        mov edx, [rax+184]
        xor ecx, edx
        rol ecx, 1
        mov [rax+248], ecx
        mov ecx, [rax+240]
        mov edx, [rax+220]
        xor ecx, edx
        mov edx, [rax+196]
        xor ecx, edx
        mov edx, [rax+188]
        xor ecx, edx
        rol ecx, 1
        mov [rax+252], ecx
        mov ecx, [rax+244]
        mov edx, [rax+224]
        xor ecx, edx
        mov edx, [rax+200]
        xor ecx, edx
        mov edx, [rax+192]
        xor ecx, edx
        rol ecx, 1
        mov [rax+256], ecx
        mov ecx, [rax+248]
        mov edx, [rax+228]
        xor ecx, edx
        mov edx, [rax+204]
        xor ecx, edx
        mov edx, [rax+196]
        xor ecx, edx
        rol ecx, 1
        mov [rax+260], ecx
        mov ecx, [rax+252]
        mov edx, [rax+232]
        xor ecx, edx
        mov edx, [rax+208]
        xor ecx, edx
        mov edx, [rax+200]
        xor ecx, edx
        rol ecx, 1
        mov [rax+264], ecx
        mov ecx, [rax+256]
        mov edx, [rax+236]
        xor ecx, edx
        mov edx, [rax+212]
        xor ecx, edx
        mov edx, [rax+204]
        xor ecx, edx
        rol ecx, 1
        mov [rax+268], ecx
        mov ecx, [rax+260]
        mov edx, [rax+240]
        xor ecx, edx
        mov edx, [rax+216]
        xor ecx, edx
        mov edx, [rax+208]
        xor ecx, edx
        rol ecx, 1
        mov [rax+272], ecx
        mov ecx, [rax+264]
        mov edx, [rax+244]
        xor ecx, edx
        mov edx, [rax+220]
        xor ecx, edx
        mov edx, [rax+212]
        xor ecx, edx
        rol ecx, 1
        mov [rax+276], ecx
        mov ecx, [rax+268]
        mov edx, [rax+248]
        xor ecx, edx
        mov edx, [rax+224]
        xor ecx, edx
        mov edx, [rax+216]
        xor ecx, edx
        rol ecx, 1
        mov [rax+280], ecx
        mov ecx, [rax+272]
        mov edx, [rax+252]
        xor ecx, edx
        mov edx, [rax+228]
        xor ecx, edx
        mov edx, [rax+220]
        xor ecx, edx
        rol ecx, 1
        mov [rax+284], ecx
        mov ecx, [rax+276]
        mov edx, [rax+256]
        xor ecx, edx
        mov edx, [rax+232]
        xor ecx, edx
        mov edx, [rax+224]
        xor ecx, edx
        rol ecx, 1
        mov [rax+288], ecx
        mov ecx, [rax+280]
        mov edx, [rax+260]
        xor ecx, edx
        mov edx, [rax+236]
        xor ecx, edx
        mov edx, [rax+228]
        xor ecx, edx
        rol ecx, 1
        mov [rax+292], ecx
        mov ecx, [rax+284]
        mov edx, [rax+264]
        xor ecx, edx
        mov edx, [rax+240]
        xor ecx, edx
        mov edx, [rax+232]
        xor ecx, edx
        rol ecx, 1
        mov [rax+296], ecx
        mov ecx, [rax+288]
        mov edx, [rax+268]
        xor ecx, edx
        mov edx, [rax+244]
        xor ecx, edx
        mov edx, [rax+236]
        xor ecx, edx
        rol ecx, 1
        mov [rax+300], ecx
        mov ecx, [rax+292]
        mov edx, [rax+272]
        xor ecx, edx
        mov edx, [rax+248]
        xor ecx, edx
        mov edx, [rax+240]
        xor ecx, edx
        rol ecx, 1
        mov [rax+304], ecx
        mov ecx, [rax+296]
        mov edx, [rax+276]
        xor ecx, edx
        mov edx, [rax+252]
        xor ecx, edx
        mov edx, [rax+244]
        xor ecx, edx
        rol ecx, 1
        mov [rax+308], ecx
        mov ecx, [rax+300]
        mov edx, [rax+280]
        xor ecx, edx
        mov edx, [rax+256]
        xor ecx, edx
        mov edx, [rax+248]
        xor ecx, edx
        rol ecx, 1
        mov [rax+312], ecx
        mov ecx, [rax+304]
        mov edx, [rax+284]
        xor ecx, edx
        mov edx, [rax+260]
        xor ecx, edx
        mov edx, [rax+252]
        xor ecx, edx
        rol ecx, 1
        mov [rax+316], ecx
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
