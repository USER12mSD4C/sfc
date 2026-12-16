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
    a = ewil_sha1:h[0]; b = ewil_sha1:h[1]; c = ewil_sha1:h[2]; d = ewil_sha1:h[3]; e = ewil_sha1:h[4];
    pout = ewil_sha1:out1*adr;
    tmp = e;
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
        mov eax, [a]
        pinsrd xmm5, eax, 3
        mov eax, [b]
        pinsrd xmm5, eax, 2
        mov eax, [c]
        pinsrd xmm5, eax, 1
        mov eax, [d]
        pinsrd xmm5, eax, 0
        mov r8d, [e]
        movdqa xmm6, xmm0
        pshufd xmm7, xmm5, 27
        movd edx, xmm7
        rol edx, 30
        pshufd xmm7, xmm0, 255
        movd eax, xmm7
        add eax, r8d
        pinsrd xmm6, eax, 3
        mov r8d, edx
        sha1rnds4 xmm5, xmm6, 0
        movdqa xmm6, xmm1
        pshufd xmm7, xmm5, 27
        movd edx, xmm7
        rol edx, 30
        pshufd xmm7, xmm1, 255
        movd eax, xmm7
        add eax, r8d
        pinsrd xmm6, eax, 3
        mov r8d, edx
        sha1rnds4 xmm5, xmm6, 0
        movdqa xmm6, xmm2
        pshufd xmm7, xmm5, 27
        movd edx, xmm7
        rol edx, 30
        pshufd xmm7, xmm2, 255
        movd eax, xmm7
        add eax, r8d
        pinsrd xmm6, eax, 3
        mov r8d, edx
        sha1rnds4 xmm5, xmm6, 0
        movdqa xmm6, xmm3
        pshufd xmm7, xmm5, 27
        movd edx, xmm7
        rol edx, 30
        pshufd xmm7, xmm3, 255
        movd eax, xmm7
        add eax, r8d
        pinsrd xmm6, eax, 3
        mov r8d, edx
        sha1rnds4 xmm5, xmm6, 0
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
        movdqa xmm6, xmm0
        pshufd xmm7, xmm5, 27
        movd edx, xmm7
        rol edx, 30
        pshufd xmm7, xmm0, 255
        movd eax, xmm7
        add eax, r8d
        pinsrd xmm6, eax, 3
        mov r8d, edx
        sha1rnds4 xmm5, xmm6, 0
        movdqa xmm6, xmm1
        pshufd xmm7, xmm5, 27
        movd edx, xmm7
        rol edx, 30
        pshufd xmm7, xmm1, 255
        movd eax, xmm7
        add eax, r8d
        pinsrd xmm6, eax, 3
        mov r8d, edx
        sha1rnds4 xmm5, xmm6, 1
        movdqa xmm6, xmm2
        pshufd xmm7, xmm5, 27
        movd edx, xmm7
        rol edx, 30
        pshufd xmm7, xmm2, 255
        movd eax, xmm7
        add eax, r8d
        pinsrd xmm6, eax, 3
        mov r8d, edx
        sha1rnds4 xmm5, xmm6, 1
        movdqa xmm6, xmm3
        pshufd xmm7, xmm5, 27
        movd edx, xmm7
        rol edx, 30
        pshufd xmm7, xmm3, 255
        movd eax, xmm7
        add eax, r8d
        pinsrd xmm6, eax, 3
        mov r8d, edx
        sha1rnds4 xmm5, xmm6, 1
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
        movdqa xmm6, xmm0
        pshufd xmm7, xmm5, 27
        movd edx, xmm7
        rol edx, 30
        pshufd xmm7, xmm0, 255
        movd eax, xmm7
        add eax, r8d
        pinsrd xmm6, eax, 3
        mov r8d, edx
        sha1rnds4 xmm5, xmm6, 1
        movdqa xmm6, xmm1
        pshufd xmm7, xmm5, 27
        movd edx, xmm7
        rol edx, 30
        pshufd xmm7, xmm1, 255
        movd eax, xmm7
        add eax, r8d
        pinsrd xmm6, eax, 3
        mov r8d, edx
        sha1rnds4 xmm5, xmm6, 1
        movdqa xmm6, xmm2
        pshufd xmm7, xmm5, 27
        movd edx, xmm7
        rol edx, 30
        pshufd xmm7, xmm2, 255
        movd eax, xmm7
        add eax, r8d
        pinsrd xmm6, eax, 3
        mov r8d, edx
        sha1rnds4 xmm5, xmm6, 2
        movdqa xmm6, xmm3
        pshufd xmm7, xmm5, 27
        movd edx, xmm7
        rol edx, 30
        pshufd xmm7, xmm3, 255
        movd eax, xmm7
        add eax, r8d
        pinsrd xmm6, eax, 3
        mov r8d, edx
        sha1rnds4 xmm5, xmm6, 2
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
        movdqa xmm6, xmm0
        pshufd xmm7, xmm5, 27
        movd edx, xmm7
        rol edx, 30
        pshufd xmm7, xmm0, 255
        movd eax, xmm7
        add eax, r8d
        pinsrd xmm6, eax, 3
        mov r8d, edx
        sha1rnds4 xmm5, xmm6, 2
        movdqa xmm6, xmm1
        pshufd xmm7, xmm5, 27
        movd edx, xmm7
        rol edx, 30
        pshufd xmm7, xmm1, 255
        movd eax, xmm7
        add eax, r8d
        pinsrd xmm6, eax, 3
        mov r8d, edx
        sha1rnds4 xmm5, xmm6, 2
        movdqa xmm6, xmm2
        pshufd xmm7, xmm5, 27
        movd edx, xmm7
        rol edx, 30
        pshufd xmm7, xmm2, 255
        movd eax, xmm7
        add eax, r8d
        pinsrd xmm6, eax, 3
        mov r8d, edx
        sha1rnds4 xmm5, xmm6, 2
        movdqa xmm6, xmm3
        pshufd xmm7, xmm5, 27
        movd edx, xmm7
        rol edx, 30
        pshufd xmm7, xmm3, 255
        movd eax, xmm7
        add eax, r8d
        pinsrd xmm6, eax, 3
        mov r8d, edx
        sha1rnds4 xmm5, xmm6, 3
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
        movdqa xmm6, xmm0
        pshufd xmm7, xmm5, 27
        movd edx, xmm7
        rol edx, 30
        pshufd xmm7, xmm0, 255
        movd eax, xmm7
        add eax, r8d
        pinsrd xmm6, eax, 3
        mov r8d, edx
        sha1rnds4 xmm5, xmm6, 3
        movdqa xmm6, xmm1
        pshufd xmm7, xmm5, 27
        movd edx, xmm7
        rol edx, 30
        pshufd xmm7, xmm1, 255
        movd eax, xmm7
        add eax, r8d
        pinsrd xmm6, eax, 3
        mov r8d, edx
        sha1rnds4 xmm5, xmm6, 3
        movdqa xmm6, xmm2
        pshufd xmm7, xmm5, 27
        movd edx, xmm7
        rol edx, 30
        pshufd xmm7, xmm2, 255
        movd eax, xmm7
        add eax, r8d
        pinsrd xmm6, eax, 3
        mov r8d, edx
        sha1rnds4 xmm5, xmm6, 3
        movdqa xmm6, xmm3
        pshufd xmm7, xmm5, 27
        movd edx, xmm7
        rol edx, 30
        mov [tmp], edx
        pshufd xmm7, xmm3, 255
        movd eax, xmm7
        add eax, r8d
        pinsrd xmm6, eax, 3
        mov r8d, edx
        sha1rnds4 xmm5, xmm6, 3
        mov rax, [pout]
        movdqu [rax], xmm5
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
