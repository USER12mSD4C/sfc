sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>

sect.ewil_b2
    u64 h[8];
    u64 v[16];
    u64 m[16];
    u64 iv[8];
    u64 sig[10];
    u64 tmpidx[16];
    u64 init_ready = 0;
    u8 block[128];
    u64 blen = 0;
    u64 count = 0;
EOS

fn b2_init_tables() {
    if (ewil_b2:init_ready == 1) { return; }
    ewil_b2:init_ready = 1;
    ewil_b2:iv[0] = 0x6a09e667f3bcc908;
    ewil_b2:iv[1] = 0xbb67ae8584caa73b;
    ewil_b2:iv[2] = 0x3c6ef372fe94f82b;
    ewil_b2:iv[3] = 0xa54ff53a5f1d36f1;
    ewil_b2:iv[4] = 0x510e527fade682d1;
    ewil_b2:iv[5] = 0x9b05688c2b3e6c1f;
    ewil_b2:iv[6] = 0x1f83d9abfb41bd6b;
    ewil_b2:iv[7] = 0x5be0cd19137e2179;
    ewil_b2:sig[0] = 0xfedcba9876543210;
    ewil_b2:sig[1] = 0x357b20c16df984ae;
    ewil_b2:sig[2] = 0x491763eadf250c8b;
    ewil_b2:sig[3] = 0x8f04a562ebcd1397;
    ewil_b2:sig[4] = 0xd386cb1efa427509;
    ewil_b2:sig[5] = 0x91ef57d438b0a6c2;
    ewil_b2:sig[6] = 0xb8293670a4def15c;
    ewil_b2:sig[7] = 0xa2684f05931ce7bd;
    ewil_b2:sig[8] = 0x5a417d2c803b9ef6;
    ewil_b2:sig[9] = 0x0dc3e9bf5167482a;
}

fn rotr64(u64 x, u64 n) -> u64 {
    return((x >> n) | (x << (64 - n)));
}

fn b2_reset() {
    b2_init_tables();
    u64 i = 0;
    while (i < 8) { ewil_b2:h[i] = ewil_b2:iv[i]; i = i + 1; }
    // Parameter block: digest length 64, fanout 1, depth 1.
    ewil_b2:h[0] = ewil_b2:h[0] ^ 0x01010040;
    ewil_b2:blen = 0;
    ewil_b2:count = 0;
}

fn b2_g(u64 a, u64 b, u64 c, u64 d, u64 x, u64 y) {
    ewil_b2:v[a] = ewil_b2:v[a] + ewil_b2:v[b] + x;
    ewil_b2:v[d] = rotr64(ewil_b2:v[d] ^ ewil_b2:v[a], 32);
    ewil_b2:v[c] = ewil_b2:v[c] + ewil_b2:v[d];
    ewil_b2:v[b] = rotr64(ewil_b2:v[b] ^ ewil_b2:v[c], 24);
    ewil_b2:v[a] = ewil_b2:v[a] + ewil_b2:v[b] + y;
    ewil_b2:v[d] = rotr64(ewil_b2:v[d] ^ ewil_b2:v[a], 16);
    ewil_b2:v[c] = ewil_b2:v[c] + ewil_b2:v[d];
    ewil_b2:v[b] = rotr64(ewil_b2:v[b] ^ ewil_b2:v[c], 63);
}

fn b2_block(u64 final, u64 tbytes) {
    u64 v0 = 0;
    u64 v1 = 0;
    u64 v2 = 0;
    u64 v3 = 0;
    u64 v4 = 0;
    u64 v5 = 0;
    u64 v6 = 0;
    u64 v7 = 0;
    u64 v8 = 0;
    u64 v9 = 0;
    u64 v10 = 0;
    u64 v11 = 0;
    u64 v12 = 0;
    u64 v13 = 0;
    u64 v14 = 0;
    u64 v15 = 0;
    u64 m0 = 0;
    u64 m1 = 0;
    u64 m2 = 0;
    u64 m3 = 0;
    u64 m4 = 0;
    u64 m5 = 0;
    u64 m6 = 0;
    u64 m7 = 0;
    u64 m8 = 0;
    u64 m9 = 0;
    u64 m10 = 0;
    u64 m11 = 0;
    u64 m12 = 0;
    u64 m13 = 0;
    u64 m14 = 0;
    u64 m15 = 0;
    u64* bp = (u64*)ewil_b2:block*adr;
    u8* pv2 = null;
    u8* pblk2 = null;
    v0 = ewil_b2:h[0];
    v1 = ewil_b2:h[1];
    v2 = ewil_b2:h[2];
    v3 = ewil_b2:h[3];
    v4 = ewil_b2:h[4];
    v5 = ewil_b2:h[5];
    v6 = ewil_b2:h[6];
    v7 = ewil_b2:h[7];
    v8 = ewil_b2:iv[0];
    v9 = ewil_b2:iv[1];
    v10 = ewil_b2:iv[2];
    v11 = ewil_b2:iv[3];
    v12 = ewil_b2:iv[4];
    v13 = ewil_b2:iv[5];
    v14 = ewil_b2:iv[6];
    v15 = ewil_b2:iv[7];
    v12 = v12 ^ tbytes;
    if (final == 1) { v14 = v14 ^ 0xffffffffffffffff; }
    ewil_b2:v[0] = v0;
    ewil_b2:v[1] = v1;
    ewil_b2:v[2] = v2;
    ewil_b2:v[3] = v3;
    ewil_b2:v[4] = v4;
    ewil_b2:v[5] = v5;
    ewil_b2:v[6] = v6;
    ewil_b2:v[7] = v7;
    ewil_b2:v[8] = v8;
    ewil_b2:v[9] = v9;
    ewil_b2:v[10] = v10;
    ewil_b2:v[11] = v11;
    ewil_b2:v[12] = v12;
    ewil_b2:v[13] = v13;
    ewil_b2:v[14] = v14;
    ewil_b2:v[15] = v15;
    pv2 = ewil_b2:v*adr;
    pblk2 = ewil_b2:block*adr;
    ::nasm::{
        mov r14, [pv2]
        mov rax, [r14+0]
        mov rbx, [r14+8]
        mov rcx, [r14+16]
        mov rdx, [r14+24]
        mov rsi, [r14+32]
        mov rdi, [r14+40]
        mov r8, [r14+48]
        mov r9, [r14+56]
        mov r10, [r14+64]
        mov r11, [r14+72]
        mov r12, [r14+80]
        mov r13, [r14+88]
        mov r15, [pblk2]
        add rax, rsi
        add rax, [r15+0]
        mov r14, [r15-440]
        xor r14, rax
        ror r14, 32
        add r10, r14
        xor rsi, r10
        ror rsi, 24
        add rax, rsi
        add rax, [r15+8]
        xor r14, rax
        ror r14, 16
        mov [r15-440], r14
        add r10, r14
        xor rsi, r10
        ror rsi, 63
        add rbx, rdi
        add rbx, [r15+16]
        mov r14, [r15-432]
        xor r14, rbx
        ror r14, 32
        add r11, r14
        xor rdi, r11
        ror rdi, 24
        add rbx, rdi
        add rbx, [r15+24]
        xor r14, rbx
        ror r14, 16
        mov [r15-432], r14
        add r11, r14
        xor rdi, r11
        ror rdi, 63
        add rcx, r8
        add rcx, [r15+32]
        mov r14, [r15-424]
        xor r14, rcx
        ror r14, 32
        add r12, r14
        xor r8, r12
        ror r8, 24
        add rcx, r8
        add rcx, [r15+40]
        xor r14, rcx
        ror r14, 16
        mov [r15-424], r14
        add r12, r14
        xor r8, r12
        ror r8, 63
        add rdx, r9
        add rdx, [r15+48]
        mov r14, [r15-416]
        xor r14, rdx
        ror r14, 32
        add r13, r14
        xor r9, r13
        ror r9, 24
        add rdx, r9
        add rdx, [r15+56]
        xor r14, rdx
        ror r14, 16
        mov [r15-416], r14
        add r13, r14
        xor r9, r13
        ror r9, 63
        add rax, rdi
        add rax, [r15+64]
        mov r14, [r15-416]
        xor r14, rax
        ror r14, 32
        add r12, r14
        xor rdi, r12
        ror rdi, 24
        add rax, rdi
        add rax, [r15+72]
        xor r14, rax
        ror r14, 16
        mov [r15-416], r14
        add r12, r14
        xor rdi, r12
        ror rdi, 63
        add rbx, r8
        add rbx, [r15+80]
        mov r14, [r15-440]
        xor r14, rbx
        ror r14, 32
        add r13, r14
        xor r8, r13
        ror r8, 24
        add rbx, r8
        add rbx, [r15+88]
        xor r14, rbx
        ror r14, 16
        mov [r15-440], r14
        add r13, r14
        xor r8, r13
        ror r8, 63
        add rcx, r9
        add rcx, [r15+96]
        mov r14, [r15-432]
        xor r14, rcx
        ror r14, 32
        add r10, r14
        xor r9, r10
        ror r9, 24
        add rcx, r9
        add rcx, [r15+104]
        xor r14, rcx
        ror r14, 16
        mov [r15-432], r14
        add r10, r14
        xor r9, r10
        ror r9, 63
        add rdx, rsi
        add rdx, [r15+112]
        mov r14, [r15-424]
        xor r14, rdx
        ror r14, 32
        add r11, r14
        xor rsi, r11
        ror rsi, 24
        add rdx, rsi
        add rdx, [r15+120]
        xor r14, rdx
        ror r14, 16
        mov [r15-424], r14
        add r11, r14
        xor rsi, r11
        ror rsi, 63
        add rax, rsi
        add rax, [r15+112]
        mov r14, [r15-440]
        xor r14, rax
        ror r14, 32
        add r10, r14
        xor rsi, r10
        ror rsi, 24
        add rax, rsi
        add rax, [r15+80]
        xor r14, rax
        ror r14, 16
        mov [r15-440], r14
        add r10, r14
        xor rsi, r10
        ror rsi, 63
        add rbx, rdi
        add rbx, [r15+32]
        mov r14, [r15-432]
        xor r14, rbx
        ror r14, 32
        add r11, r14
        xor rdi, r11
        ror rdi, 24
        add rbx, rdi
        add rbx, [r15+64]
        xor r14, rbx
        ror r14, 16
        mov [r15-432], r14
        add r11, r14
        xor rdi, r11
        ror rdi, 63
        add rcx, r8
        add rcx, [r15+72]
        mov r14, [r15-424]
        xor r14, rcx
        ror r14, 32
        add r12, r14
        xor r8, r12
        ror r8, 24
        add rcx, r8
        add rcx, [r15+120]
        xor r14, rcx
        ror r14, 16
        mov [r15-424], r14
        add r12, r14
        xor r8, r12
        ror r8, 63
        add rdx, r9
        add rdx, [r15+104]
        mov r14, [r15-416]
        xor r14, rdx
        ror r14, 32
        add r13, r14
        xor r9, r13
        ror r9, 24
        add rdx, r9
        add rdx, [r15+48]
        xor r14, rdx
        ror r14, 16
        mov [r15-416], r14
        add r13, r14
        xor r9, r13
        ror r9, 63
        add rax, rdi
        add rax, [r15+8]
        mov r14, [r15-416]
        xor r14, rax
        ror r14, 32
        add r12, r14
        xor rdi, r12
        ror rdi, 24
        add rax, rdi
        add rax, [r15+96]
        xor r14, rax
        ror r14, 16
        mov [r15-416], r14
        add r12, r14
        xor rdi, r12
        ror rdi, 63
        add rbx, r8
        add rbx, [r15+0]
        mov r14, [r15-440]
        xor r14, rbx
        ror r14, 32
        add r13, r14
        xor r8, r13
        ror r8, 24
        add rbx, r8
        add rbx, [r15+16]
        xor r14, rbx
        ror r14, 16
        mov [r15-440], r14
        add r13, r14
        xor r8, r13
        ror r8, 63
        add rcx, r9
        add rcx, [r15+88]
        mov r14, [r15-432]
        xor r14, rcx
        ror r14, 32
        add r10, r14
        xor r9, r10
        ror r9, 24
        add rcx, r9
        add rcx, [r15+56]
        xor r14, rcx
        ror r14, 16
        mov [r15-432], r14
        add r10, r14
        xor r9, r10
        ror r9, 63
        add rdx, rsi
        add rdx, [r15+40]
        mov r14, [r15-424]
        xor r14, rdx
        ror r14, 32
        add r11, r14
        xor rsi, r11
        ror rsi, 24
        add rdx, rsi
        add rdx, [r15+24]
        xor r14, rdx
        ror r14, 16
        mov [r15-424], r14
        add r11, r14
        xor rsi, r11
        ror rsi, 63
        add rax, rsi
        add rax, [r15+88]
        mov r14, [r15-440]
        xor r14, rax
        ror r14, 32
        add r10, r14
        xor rsi, r10
        ror rsi, 24
        add rax, rsi
        add rax, [r15+64]
        xor r14, rax
        ror r14, 16
        mov [r15-440], r14
        add r10, r14
        xor rsi, r10
        ror rsi, 63
        add rbx, rdi
        add rbx, [r15+96]
        mov r14, [r15-432]
        xor r14, rbx
        ror r14, 32
        add r11, r14
        xor rdi, r11
        ror rdi, 24
        add rbx, rdi
        add rbx, [r15+0]
        xor r14, rbx
        ror r14, 16
        mov [r15-432], r14
        add r11, r14
        xor rdi, r11
        ror rdi, 63
        add rcx, r8
        add rcx, [r15+40]
        mov r14, [r15-424]
        xor r14, rcx
        ror r14, 32
        add r12, r14
        xor r8, r12
        ror r8, 24
        add rcx, r8
        add rcx, [r15+16]
        xor r14, rcx
        ror r14, 16
        mov [r15-424], r14
        add r12, r14
        xor r8, r12
        ror r8, 63
        add rdx, r9
        add rdx, [r15+120]
        mov r14, [r15-416]
        xor r14, rdx
        ror r14, 32
        add r13, r14
        xor r9, r13
        ror r9, 24
        add rdx, r9
        add rdx, [r15+104]
        xor r14, rdx
        ror r14, 16
        mov [r15-416], r14
        add r13, r14
        xor r9, r13
        ror r9, 63
        add rax, rdi
        add rax, [r15+80]
        mov r14, [r15-416]
        xor r14, rax
        ror r14, 32
        add r12, r14
        xor rdi, r12
        ror rdi, 24
        add rax, rdi
        add rax, [r15+112]
        xor r14, rax
        ror r14, 16
        mov [r15-416], r14
        add r12, r14
        xor rdi, r12
        ror rdi, 63
        add rbx, r8
        add rbx, [r15+24]
        mov r14, [r15-440]
        xor r14, rbx
        ror r14, 32
        add r13, r14
        xor r8, r13
        ror r8, 24
        add rbx, r8
        add rbx, [r15+48]
        xor r14, rbx
        ror r14, 16
        mov [r15-440], r14
        add r13, r14
        xor r8, r13
        ror r8, 63
        add rcx, r9
        add rcx, [r15+56]
        mov r14, [r15-432]
        xor r14, rcx
        ror r14, 32
        add r10, r14
        xor r9, r10
        ror r9, 24
        add rcx, r9
        add rcx, [r15+8]
        xor r14, rcx
        ror r14, 16
        mov [r15-432], r14
        add r10, r14
        xor r9, r10
        ror r9, 63
        add rdx, rsi
        add rdx, [r15+72]
        mov r14, [r15-424]
        xor r14, rdx
        ror r14, 32
        add r11, r14
        xor rsi, r11
        ror rsi, 24
        add rdx, rsi
        add rdx, [r15+32]
        xor r14, rdx
        ror r14, 16
        mov [r15-424], r14
        add r11, r14
        xor rsi, r11
        ror rsi, 63
        add rax, rsi
        add rax, [r15+56]
        mov r14, [r15-440]
        xor r14, rax
        ror r14, 32
        add r10, r14
        xor rsi, r10
        ror rsi, 24
        add rax, rsi
        add rax, [r15+72]
        xor r14, rax
        ror r14, 16
        mov [r15-440], r14
        add r10, r14
        xor rsi, r10
        ror rsi, 63
        add rbx, rdi
        add rbx, [r15+24]
        mov r14, [r15-432]
        xor r14, rbx
        ror r14, 32
        add r11, r14
        xor rdi, r11
        ror rdi, 24
        add rbx, rdi
        add rbx, [r15+8]
        xor r14, rbx
        ror r14, 16
        mov [r15-432], r14
        add r11, r14
        xor rdi, r11
        ror rdi, 63
        add rcx, r8
        add rcx, [r15+104]
        mov r14, [r15-424]
        xor r14, rcx
        ror r14, 32
        add r12, r14
        xor r8, r12
        ror r8, 24
        add rcx, r8
        add rcx, [r15+96]
        xor r14, rcx
        ror r14, 16
        mov [r15-424], r14
        add r12, r14
        xor r8, r12
        ror r8, 63
        add rdx, r9
        add rdx, [r15+88]
        mov r14, [r15-416]
        xor r14, rdx
        ror r14, 32
        add r13, r14
        xor r9, r13
        ror r9, 24
        add rdx, r9
        add rdx, [r15+112]
        xor r14, rdx
        ror r14, 16
        mov [r15-416], r14
        add r13, r14
        xor r9, r13
        ror r9, 63
        add rax, rdi
        add rax, [r15+16]
        mov r14, [r15-416]
        xor r14, rax
        ror r14, 32
        add r12, r14
        xor rdi, r12
        ror rdi, 24
        add rax, rdi
        add rax, [r15+48]
        xor r14, rax
        ror r14, 16
        mov [r15-416], r14
        add r12, r14
        xor rdi, r12
        ror rdi, 63
        add rbx, r8
        add rbx, [r15+40]
        mov r14, [r15-440]
        xor r14, rbx
        ror r14, 32
        add r13, r14
        xor r8, r13
        ror r8, 24
        add rbx, r8
        add rbx, [r15+80]
        xor r14, rbx
        ror r14, 16
        mov [r15-440], r14
        add r13, r14
        xor r8, r13
        ror r8, 63
        add rcx, r9
        add rcx, [r15+32]
        mov r14, [r15-432]
        xor r14, rcx
        ror r14, 32
        add r10, r14
        xor r9, r10
        ror r9, 24
        add rcx, r9
        add rcx, [r15+0]
        xor r14, rcx
        ror r14, 16
        mov [r15-432], r14
        add r10, r14
        xor r9, r10
        ror r9, 63
        add rdx, rsi
        add rdx, [r15+120]
        mov r14, [r15-424]
        xor r14, rdx
        ror r14, 32
        add r11, r14
        xor rsi, r11
        ror rsi, 24
        add rdx, rsi
        add rdx, [r15+64]
        xor r14, rdx
        ror r14, 16
        mov [r15-424], r14
        add r11, r14
        xor rsi, r11
        ror rsi, 63
        add rax, rsi
        add rax, [r15+72]
        mov r14, [r15-440]
        xor r14, rax
        ror r14, 32
        add r10, r14
        xor rsi, r10
        ror rsi, 24
        add rax, rsi
        add rax, [r15+0]
        xor r14, rax
        ror r14, 16
        mov [r15-440], r14
        add r10, r14
        xor rsi, r10
        ror rsi, 63
        add rbx, rdi
        add rbx, [r15+40]
        mov r14, [r15-432]
        xor r14, rbx
        ror r14, 32
        add r11, r14
        xor rdi, r11
        ror rdi, 24
        add rbx, rdi
        add rbx, [r15+56]
        xor r14, rbx
        ror r14, 16
        mov [r15-432], r14
        add r11, r14
        xor rdi, r11
        ror rdi, 63
        add rcx, r8
        add rcx, [r15+16]
        mov r14, [r15-424]
        xor r14, rcx
        ror r14, 32
        add r12, r14
        xor r8, r12
        ror r8, 24
        add rcx, r8
        add rcx, [r15+32]
        xor r14, rcx
        ror r14, 16
        mov [r15-424], r14
        add r12, r14
        xor r8, r12
        ror r8, 63
        add rdx, r9
        add rdx, [r15+80]
        mov r14, [r15-416]
        xor r14, rdx
        ror r14, 32
        add r13, r14
        xor r9, r13
        ror r9, 24
        add rdx, r9
        add rdx, [r15+120]
        xor r14, rdx
        ror r14, 16
        mov [r15-416], r14
        add r13, r14
        xor r9, r13
        ror r9, 63
        add rax, rdi
        add rax, [r15+112]
        mov r14, [r15-416]
        xor r14, rax
        ror r14, 32
        add r12, r14
        xor rdi, r12
        ror rdi, 24
        add rax, rdi
        add rax, [r15+8]
        xor r14, rax
        ror r14, 16
        mov [r15-416], r14
        add r12, r14
        xor rdi, r12
        ror rdi, 63
        add rbx, r8
        add rbx, [r15+88]
        mov r14, [r15-440]
        xor r14, rbx
        ror r14, 32
        add r13, r14
        xor r8, r13
        ror r8, 24
        add rbx, r8
        add rbx, [r15+96]
        xor r14, rbx
        ror r14, 16
        mov [r15-440], r14
        add r13, r14
        xor r8, r13
        ror r8, 63
        add rcx, r9
        add rcx, [r15+48]
        mov r14, [r15-432]
        xor r14, rcx
        ror r14, 32
        add r10, r14
        xor r9, r10
        ror r9, 24
        add rcx, r9
        add rcx, [r15+64]
        xor r14, rcx
        ror r14, 16
        mov [r15-432], r14
        add r10, r14
        xor r9, r10
        ror r9, 63
        add rdx, rsi
        add rdx, [r15+24]
        mov r14, [r15-424]
        xor r14, rdx
        ror r14, 32
        add r11, r14
        xor rsi, r11
        ror rsi, 24
        add rdx, rsi
        add rdx, [r15+104]
        xor r14, rdx
        ror r14, 16
        mov [r15-424], r14
        add r11, r14
        xor rsi, r11
        ror rsi, 63
        add rax, rsi
        add rax, [r15+16]
        mov r14, [r15-440]
        xor r14, rax
        ror r14, 32
        add r10, r14
        xor rsi, r10
        ror rsi, 24
        add rax, rsi
        add rax, [r15+96]
        xor r14, rax
        ror r14, 16
        mov [r15-440], r14
        add r10, r14
        xor rsi, r10
        ror rsi, 63
        add rbx, rdi
        add rbx, [r15+48]
        mov r14, [r15-432]
        xor r14, rbx
        ror r14, 32
        add r11, r14
        xor rdi, r11
        ror rdi, 24
        add rbx, rdi
        add rbx, [r15+80]
        xor r14, rbx
        ror r14, 16
        mov [r15-432], r14
        add r11, r14
        xor rdi, r11
        ror rdi, 63
        add rcx, r8
        add rcx, [r15+0]
        mov r14, [r15-424]
        xor r14, rcx
        ror r14, 32
        add r12, r14
        xor r8, r12
        ror r8, 24
        add rcx, r8
        add rcx, [r15+88]
        xor r14, rcx
        ror r14, 16
        mov [r15-424], r14
        add r12, r14
        xor r8, r12
        ror r8, 63
        add rdx, r9
        add rdx, [r15+64]
        mov r14, [r15-416]
        xor r14, rdx
        ror r14, 32
        add r13, r14
        xor r9, r13
        ror r9, 24
        add rdx, r9
        add rdx, [r15+24]
        xor r14, rdx
        ror r14, 16
        mov [r15-416], r14
        add r13, r14
        xor r9, r13
        ror r9, 63
        add rax, rdi
        add rax, [r15+32]
        mov r14, [r15-416]
        xor r14, rax
        ror r14, 32
        add r12, r14
        xor rdi, r12
        ror rdi, 24
        add rax, rdi
        add rax, [r15+104]
        xor r14, rax
        ror r14, 16
        mov [r15-416], r14
        add r12, r14
        xor rdi, r12
        ror rdi, 63
        add rbx, r8
        add rbx, [r15+56]
        mov r14, [r15-440]
        xor r14, rbx
        ror r14, 32
        add r13, r14
        xor r8, r13
        ror r8, 24
        add rbx, r8
        add rbx, [r15+40]
        xor r14, rbx
        ror r14, 16
        mov [r15-440], r14
        add r13, r14
        xor r8, r13
        ror r8, 63
        add rcx, r9
        add rcx, [r15+120]
        mov r14, [r15-432]
        xor r14, rcx
        ror r14, 32
        add r10, r14
        xor r9, r10
        ror r9, 24
        add rcx, r9
        add rcx, [r15+112]
        xor r14, rcx
        ror r14, 16
        mov [r15-432], r14
        add r10, r14
        xor r9, r10
        ror r9, 63
        add rdx, rsi
        add rdx, [r15+8]
        mov r14, [r15-424]
        xor r14, rdx
        ror r14, 32
        add r11, r14
        xor rsi, r11
        ror rsi, 24
        add rdx, rsi
        add rdx, [r15+72]
        xor r14, rdx
        ror r14, 16
        mov [r15-424], r14
        add r11, r14
        xor rsi, r11
        ror rsi, 63
        add rax, rsi
        add rax, [r15+96]
        mov r14, [r15-440]
        xor r14, rax
        ror r14, 32
        add r10, r14
        xor rsi, r10
        ror rsi, 24
        add rax, rsi
        add rax, [r15+40]
        xor r14, rax
        ror r14, 16
        mov [r15-440], r14
        add r10, r14
        xor rsi, r10
        ror rsi, 63
        add rbx, rdi
        add rbx, [r15+8]
        mov r14, [r15-432]
        xor r14, rbx
        ror r14, 32
        add r11, r14
        xor rdi, r11
        ror rdi, 24
        add rbx, rdi
        add rbx, [r15+120]
        xor r14, rbx
        ror r14, 16
        mov [r15-432], r14
        add r11, r14
        xor rdi, r11
        ror rdi, 63
        add rcx, r8
        add rcx, [r15+112]
        mov r14, [r15-424]
        xor r14, rcx
        ror r14, 32
        add r12, r14
        xor r8, r12
        ror r8, 24
        add rcx, r8
        add rcx, [r15+104]
        xor r14, rcx
        ror r14, 16
        mov [r15-424], r14
        add r12, r14
        xor r8, r12
        ror r8, 63
        add rdx, r9
        add rdx, [r15+32]
        mov r14, [r15-416]
        xor r14, rdx
        ror r14, 32
        add r13, r14
        xor r9, r13
        ror r9, 24
        add rdx, r9
        add rdx, [r15+80]
        xor r14, rdx
        ror r14, 16
        mov [r15-416], r14
        add r13, r14
        xor r9, r13
        ror r9, 63
        add rax, rdi
        add rax, [r15+0]
        mov r14, [r15-416]
        xor r14, rax
        ror r14, 32
        add r12, r14
        xor rdi, r12
        ror rdi, 24
        add rax, rdi
        add rax, [r15+56]
        xor r14, rax
        ror r14, 16
        mov [r15-416], r14
        add r12, r14
        xor rdi, r12
        ror rdi, 63
        add rbx, r8
        add rbx, [r15+48]
        mov r14, [r15-440]
        xor r14, rbx
        ror r14, 32
        add r13, r14
        xor r8, r13
        ror r8, 24
        add rbx, r8
        add rbx, [r15+24]
        xor r14, rbx
        ror r14, 16
        mov [r15-440], r14
        add r13, r14
        xor r8, r13
        ror r8, 63
        add rcx, r9
        add rcx, [r15+72]
        mov r14, [r15-432]
        xor r14, rcx
        ror r14, 32
        add r10, r14
        xor r9, r10
        ror r9, 24
        add rcx, r9
        add rcx, [r15+16]
        xor r14, rcx
        ror r14, 16
        mov [r15-432], r14
        add r10, r14
        xor r9, r10
        ror r9, 63
        add rdx, rsi
        add rdx, [r15+64]
        mov r14, [r15-424]
        xor r14, rdx
        ror r14, 32
        add r11, r14
        xor rsi, r11
        ror rsi, 24
        add rdx, rsi
        add rdx, [r15+88]
        xor r14, rdx
        ror r14, 16
        mov [r15-424], r14
        add r11, r14
        xor rsi, r11
        ror rsi, 63
        add rax, rsi
        add rax, [r15+104]
        mov r14, [r15-440]
        xor r14, rax
        ror r14, 32
        add r10, r14
        xor rsi, r10
        ror rsi, 24
        add rax, rsi
        add rax, [r15+88]
        xor r14, rax
        ror r14, 16
        mov [r15-440], r14
        add r10, r14
        xor rsi, r10
        ror rsi, 63
        add rbx, rdi
        add rbx, [r15+56]
        mov r14, [r15-432]
        xor r14, rbx
        ror r14, 32
        add r11, r14
        xor rdi, r11
        ror rdi, 24
        add rbx, rdi
        add rbx, [r15+112]
        xor r14, rbx
        ror r14, 16
        mov [r15-432], r14
        add r11, r14
        xor rdi, r11
        ror rdi, 63
        add rcx, r8
        add rcx, [r15+96]
        mov r14, [r15-424]
        xor r14, rcx
        ror r14, 32
        add r12, r14
        xor r8, r12
        ror r8, 24
        add rcx, r8
        add rcx, [r15+8]
        xor r14, rcx
        ror r14, 16
        mov [r15-424], r14
        add r12, r14
        xor r8, r12
        ror r8, 63
        add rdx, r9
        add rdx, [r15+24]
        mov r14, [r15-416]
        xor r14, rdx
        ror r14, 32
        add r13, r14
        xor r9, r13
        ror r9, 24
        add rdx, r9
        add rdx, [r15+72]
        xor r14, rdx
        ror r14, 16
        mov [r15-416], r14
        add r13, r14
        xor r9, r13
        ror r9, 63
        add rax, rdi
        add rax, [r15+40]
        mov r14, [r15-416]
        xor r14, rax
        ror r14, 32
        add r12, r14
        xor rdi, r12
        ror rdi, 24
        add rax, rdi
        add rax, [r15+0]
        xor r14, rax
        ror r14, 16
        mov [r15-416], r14
        add r12, r14
        xor rdi, r12
        ror rdi, 63
        add rbx, r8
        add rbx, [r15+120]
        mov r14, [r15-440]
        xor r14, rbx
        ror r14, 32
        add r13, r14
        xor r8, r13
        ror r8, 24
        add rbx, r8
        add rbx, [r15+32]
        xor r14, rbx
        ror r14, 16
        mov [r15-440], r14
        add r13, r14
        xor r8, r13
        ror r8, 63
        add rcx, r9
        add rcx, [r15+64]
        mov r14, [r15-432]
        xor r14, rcx
        ror r14, 32
        add r10, r14
        xor r9, r10
        ror r9, 24
        add rcx, r9
        add rcx, [r15+48]
        xor r14, rcx
        ror r14, 16
        mov [r15-432], r14
        add r10, r14
        xor r9, r10
        ror r9, 63
        add rdx, rsi
        add rdx, [r15+16]
        mov r14, [r15-424]
        xor r14, rdx
        ror r14, 32
        add r11, r14
        xor rsi, r11
        ror rsi, 24
        add rdx, rsi
        add rdx, [r15+80]
        xor r14, rdx
        ror r14, 16
        mov [r15-424], r14
        add r11, r14
        xor rsi, r11
        ror rsi, 63
        add rax, rsi
        add rax, [r15+48]
        mov r14, [r15-440]
        xor r14, rax
        ror r14, 32
        add r10, r14
        xor rsi, r10
        ror rsi, 24
        add rax, rsi
        add rax, [r15+120]
        xor r14, rax
        ror r14, 16
        mov [r15-440], r14
        add r10, r14
        xor rsi, r10
        ror rsi, 63
        add rbx, rdi
        add rbx, [r15+112]
        mov r14, [r15-432]
        xor r14, rbx
        ror r14, 32
        add r11, r14
        xor rdi, r11
        ror rdi, 24
        add rbx, rdi
        add rbx, [r15+72]
        xor r14, rbx
        ror r14, 16
        mov [r15-432], r14
        add r11, r14
        xor rdi, r11
        ror rdi, 63
        add rcx, r8
        add rcx, [r15+88]
        mov r14, [r15-424]
        xor r14, rcx
        ror r14, 32
        add r12, r14
        xor r8, r12
        ror r8, 24
        add rcx, r8
        add rcx, [r15+24]
        xor r14, rcx
        ror r14, 16
        mov [r15-424], r14
        add r12, r14
        xor r8, r12
        ror r8, 63
        add rdx, r9
        add rdx, [r15+0]
        mov r14, [r15-416]
        xor r14, rdx
        ror r14, 32
        add r13, r14
        xor r9, r13
        ror r9, 24
        add rdx, r9
        add rdx, [r15+64]
        xor r14, rdx
        ror r14, 16
        mov [r15-416], r14
        add r13, r14
        xor r9, r13
        ror r9, 63
        add rax, rdi
        add rax, [r15+96]
        mov r14, [r15-416]
        xor r14, rax
        ror r14, 32
        add r12, r14
        xor rdi, r12
        ror rdi, 24
        add rax, rdi
        add rax, [r15+16]
        xor r14, rax
        ror r14, 16
        mov [r15-416], r14
        add r12, r14
        xor rdi, r12
        ror rdi, 63
        add rbx, r8
        add rbx, [r15+104]
        mov r14, [r15-440]
        xor r14, rbx
        ror r14, 32
        add r13, r14
        xor r8, r13
        ror r8, 24
        add rbx, r8
        add rbx, [r15+56]
        xor r14, rbx
        ror r14, 16
        mov [r15-440], r14
        add r13, r14
        xor r8, r13
        ror r8, 63
        add rcx, r9
        add rcx, [r15+8]
        mov r14, [r15-432]
        xor r14, rcx
        ror r14, 32
        add r10, r14
        xor r9, r10
        ror r9, 24
        add rcx, r9
        add rcx, [r15+32]
        xor r14, rcx
        ror r14, 16
        mov [r15-432], r14
        add r10, r14
        xor r9, r10
        ror r9, 63
        add rdx, rsi
        add rdx, [r15+80]
        mov r14, [r15-424]
        xor r14, rdx
        ror r14, 32
        add r11, r14
        xor rsi, r11
        ror rsi, 24
        add rdx, rsi
        add rdx, [r15+40]
        xor r14, rdx
        ror r14, 16
        mov [r15-424], r14
        add r11, r14
        xor rsi, r11
        ror rsi, 63
        add rax, rsi
        add rax, [r15+80]
        mov r14, [r15-440]
        xor r14, rax
        ror r14, 32
        add r10, r14
        xor rsi, r10
        ror rsi, 24
        add rax, rsi
        add rax, [r15+16]
        xor r14, rax
        ror r14, 16
        mov [r15-440], r14
        add r10, r14
        xor rsi, r10
        ror rsi, 63
        add rbx, rdi
        add rbx, [r15+64]
        mov r14, [r15-432]
        xor r14, rbx
        ror r14, 32
        add r11, r14
        xor rdi, r11
        ror rdi, 24
        add rbx, rdi
        add rbx, [r15+32]
        xor r14, rbx
        ror r14, 16
        mov [r15-432], r14
        add r11, r14
        xor rdi, r11
        ror rdi, 63
        add rcx, r8
        add rcx, [r15+56]
        mov r14, [r15-424]
        xor r14, rcx
        ror r14, 32
        add r12, r14
        xor r8, r12
        ror r8, 24
        add rcx, r8
        add rcx, [r15+48]
        xor r14, rcx
        ror r14, 16
        mov [r15-424], r14
        add r12, r14
        xor r8, r12
        ror r8, 63
        add rdx, r9
        add rdx, [r15+8]
        mov r14, [r15-416]
        xor r14, rdx
        ror r14, 32
        add r13, r14
        xor r9, r13
        ror r9, 24
        add rdx, r9
        add rdx, [r15+40]
        xor r14, rdx
        ror r14, 16
        mov [r15-416], r14
        add r13, r14
        xor r9, r13
        ror r9, 63
        add rax, rdi
        add rax, [r15+120]
        mov r14, [r15-416]
        xor r14, rax
        ror r14, 32
        add r12, r14
        xor rdi, r12
        ror rdi, 24
        add rax, rdi
        add rax, [r15+88]
        xor r14, rax
        ror r14, 16
        mov [r15-416], r14
        add r12, r14
        xor rdi, r12
        ror rdi, 63
        add rbx, r8
        add rbx, [r15+72]
        mov r14, [r15-440]
        xor r14, rbx
        ror r14, 32
        add r13, r14
        xor r8, r13
        ror r8, 24
        add rbx, r8
        add rbx, [r15+112]
        xor r14, rbx
        ror r14, 16
        mov [r15-440], r14
        add r13, r14
        xor r8, r13
        ror r8, 63
        add rcx, r9
        add rcx, [r15+24]
        mov r14, [r15-432]
        xor r14, rcx
        ror r14, 32
        add r10, r14
        xor r9, r10
        ror r9, 24
        add rcx, r9
        add rcx, [r15+96]
        xor r14, rcx
        ror r14, 16
        mov [r15-432], r14
        add r10, r14
        xor r9, r10
        ror r9, 63
        add rdx, rsi
        add rdx, [r15+104]
        mov r14, [r15-424]
        xor r14, rdx
        ror r14, 32
        add r11, r14
        xor rsi, r11
        ror rsi, 24
        add rdx, rsi
        add rdx, [r15+0]
        xor r14, rdx
        ror r14, 16
        mov [r15-424], r14
        add r11, r14
        xor rsi, r11
        ror rsi, 63
        add rax, rsi
        add rax, [r15+0]
        mov r14, [r15-440]
        xor r14, rax
        ror r14, 32
        add r10, r14
        xor rsi, r10
        ror rsi, 24
        add rax, rsi
        add rax, [r15+8]
        xor r14, rax
        ror r14, 16
        mov [r15-440], r14
        add r10, r14
        xor rsi, r10
        ror rsi, 63
        add rbx, rdi
        add rbx, [r15+16]
        mov r14, [r15-432]
        xor r14, rbx
        ror r14, 32
        add r11, r14
        xor rdi, r11
        ror rdi, 24
        add rbx, rdi
        add rbx, [r15+24]
        xor r14, rbx
        ror r14, 16
        mov [r15-432], r14
        add r11, r14
        xor rdi, r11
        ror rdi, 63
        add rcx, r8
        add rcx, [r15+32]
        mov r14, [r15-424]
        xor r14, rcx
        ror r14, 32
        add r12, r14
        xor r8, r12
        ror r8, 24
        add rcx, r8
        add rcx, [r15+40]
        xor r14, rcx
        ror r14, 16
        mov [r15-424], r14
        add r12, r14
        xor r8, r12
        ror r8, 63
        add rdx, r9
        add rdx, [r15+48]
        mov r14, [r15-416]
        xor r14, rdx
        ror r14, 32
        add r13, r14
        xor r9, r13
        ror r9, 24
        add rdx, r9
        add rdx, [r15+56]
        xor r14, rdx
        ror r14, 16
        mov [r15-416], r14
        add r13, r14
        xor r9, r13
        ror r9, 63
        add rax, rdi
        add rax, [r15+64]
        mov r14, [r15-416]
        xor r14, rax
        ror r14, 32
        add r12, r14
        xor rdi, r12
        ror rdi, 24
        add rax, rdi
        add rax, [r15+72]
        xor r14, rax
        ror r14, 16
        mov [r15-416], r14
        add r12, r14
        xor rdi, r12
        ror rdi, 63
        add rbx, r8
        add rbx, [r15+80]
        mov r14, [r15-440]
        xor r14, rbx
        ror r14, 32
        add r13, r14
        xor r8, r13
        ror r8, 24
        add rbx, r8
        add rbx, [r15+88]
        xor r14, rbx
        ror r14, 16
        mov [r15-440], r14
        add r13, r14
        xor r8, r13
        ror r8, 63
        add rcx, r9
        add rcx, [r15+96]
        mov r14, [r15-432]
        xor r14, rcx
        ror r14, 32
        add r10, r14
        xor r9, r10
        ror r9, 24
        add rcx, r9
        add rcx, [r15+104]
        xor r14, rcx
        ror r14, 16
        mov [r15-432], r14
        add r10, r14
        xor r9, r10
        ror r9, 63
        add rdx, rsi
        add rdx, [r15+112]
        mov r14, [r15-424]
        xor r14, rdx
        ror r14, 32
        add r11, r14
        xor rsi, r11
        ror rsi, 24
        add rdx, rsi
        add rdx, [r15+120]
        xor r14, rdx
        ror r14, 16
        mov [r15-424], r14
        add r11, r14
        xor rsi, r11
        ror rsi, 63
        add rax, rsi
        add rax, [r15+112]
        mov r14, [r15-440]
        xor r14, rax
        ror r14, 32
        add r10, r14
        xor rsi, r10
        ror rsi, 24
        add rax, rsi
        add rax, [r15+80]
        xor r14, rax
        ror r14, 16
        mov [r15-440], r14
        add r10, r14
        xor rsi, r10
        ror rsi, 63
        add rbx, rdi
        add rbx, [r15+32]
        mov r14, [r15-432]
        xor r14, rbx
        ror r14, 32
        add r11, r14
        xor rdi, r11
        ror rdi, 24
        add rbx, rdi
        add rbx, [r15+64]
        xor r14, rbx
        ror r14, 16
        mov [r15-432], r14
        add r11, r14
        xor rdi, r11
        ror rdi, 63
        add rcx, r8
        add rcx, [r15+72]
        mov r14, [r15-424]
        xor r14, rcx
        ror r14, 32
        add r12, r14
        xor r8, r12
        ror r8, 24
        add rcx, r8
        add rcx, [r15+120]
        xor r14, rcx
        ror r14, 16
        mov [r15-424], r14
        add r12, r14
        xor r8, r12
        ror r8, 63
        add rdx, r9
        add rdx, [r15+104]
        mov r14, [r15-416]
        xor r14, rdx
        ror r14, 32
        add r13, r14
        xor r9, r13
        ror r9, 24
        add rdx, r9
        add rdx, [r15+48]
        xor r14, rdx
        ror r14, 16
        mov [r15-416], r14
        add r13, r14
        xor r9, r13
        ror r9, 63
        add rax, rdi
        add rax, [r15+8]
        mov r14, [r15-416]
        xor r14, rax
        ror r14, 32
        add r12, r14
        xor rdi, r12
        ror rdi, 24
        add rax, rdi
        add rax, [r15+96]
        xor r14, rax
        ror r14, 16
        mov [r15-416], r14
        add r12, r14
        xor rdi, r12
        ror rdi, 63
        add rbx, r8
        add rbx, [r15+0]
        mov r14, [r15-440]
        xor r14, rbx
        ror r14, 32
        add r13, r14
        xor r8, r13
        ror r8, 24
        add rbx, r8
        add rbx, [r15+16]
        xor r14, rbx
        ror r14, 16
        mov [r15-440], r14
        add r13, r14
        xor r8, r13
        ror r8, 63
        add rcx, r9
        add rcx, [r15+88]
        mov r14, [r15-432]
        xor r14, rcx
        ror r14, 32
        add r10, r14
        xor r9, r10
        ror r9, 24
        add rcx, r9
        add rcx, [r15+56]
        xor r14, rcx
        ror r14, 16
        mov [r15-432], r14
        add r10, r14
        xor r9, r10
        ror r9, 63
        add rdx, rsi
        add rdx, [r15+40]
        mov r14, [r15-424]
        xor r14, rdx
        ror r14, 32
        add r11, r14
        xor rsi, r11
        ror rsi, 24
        add rdx, rsi
        add rdx, [r15+24]
        xor r14, rdx
        ror r14, 16
        mov [r15-424], r14
        add r11, r14
        xor rsi, r11
        ror rsi, 63
        mov r14, [pv2]
        mov [r14+0], rax
        mov [r14+8], rbx
        mov [r14+16], rcx
        mov [r14+24], rdx
        mov [r14+32], rsi
        mov [r14+40], rdi
        mov [r14+48], r8
        mov [r14+56], r9
        mov [r14+64], r10
        mov [r14+72], r11
        mov [r14+80], r12
        mov [r14+88], r13
    }
    v0 = ewil_b2:v[0];
    v1 = ewil_b2:v[1];
    v2 = ewil_b2:v[2];
    v3 = ewil_b2:v[3];
    v4 = ewil_b2:v[4];
    v5 = ewil_b2:v[5];
    v6 = ewil_b2:v[6];
    v7 = ewil_b2:v[7];
    v8 = ewil_b2:v[8];
    v9 = ewil_b2:v[9];
    v10 = ewil_b2:v[10];
    v11 = ewil_b2:v[11];
    v12 = ewil_b2:v[12];
    v13 = ewil_b2:v[13];
    v14 = ewil_b2:v[14];
    v15 = ewil_b2:v[15];
    ewil_b2:h[0] = ewil_b2:h[0] ^ v0 ^ v8;
    ewil_b2:h[1] = ewil_b2:h[1] ^ v1 ^ v9;
    ewil_b2:h[2] = ewil_b2:h[2] ^ v2 ^ v10;
    ewil_b2:h[3] = ewil_b2:h[3] ^ v3 ^ v11;
    ewil_b2:h[4] = ewil_b2:h[4] ^ v4 ^ v12;
    ewil_b2:h[5] = ewil_b2:h[5] ^ v5 ^ v13;
    ewil_b2:h[6] = ewil_b2:h[6] ^ v6 ^ v14;
    ewil_b2:h[7] = ewil_b2:h[7] ^ v7 ^ v15;
}

fn b2_update(u8* data, u64 n) {
    u64 i = 0;
    while (i < n) {
        if (ewil_b2:blen == 0 && n - i > 128) {
            memcpy(ewil_b2:block*adr, data + i, 128);
            b2_block(0, ewil_b2:count + 128);
            ewil_b2:count = ewil_b2:count + 128;
            i = i + 128;
        } else {
            if (ewil_b2:blen == 128) {
                b2_block(0, ewil_b2:count + 128);
                ewil_b2:count = ewil_b2:count + 128;
                ewil_b2:blen = 0;
            }
            ewil_b2:block[ewil_b2:blen] = data[i];
            ewil_b2:blen = ewil_b2:blen + 1;
            i = i + 1;
        }
    }
}

fn b2_final() {
    u64 last = ewil_b2:blen;
    while (ewil_b2:blen < 128) { ewil_b2:block[ewil_b2:blen] = 0; ewil_b2:blen = ewil_b2:blen + 1; }
    b2_block(1, ewil_b2:count + last);
}

fn print_hex64(u64 v) {
    u8 d[16];
    u64 i = 0;
    u64 n = 0;
    while (i < 16) {
        u64 sh = 60 - i * 4;
        u64 nib = (v >> sh) & 15;
        if (nib < 10) { d[i] = (u8)(48 + nib); } else { d[i] = (u8)(97 + nib - 10); }
        i = i + 1;
    }
    while (n < 16) { print_char(d[n]); n = n + 1; }
}

fn print_hex8(u8 b) {
    u8 hi = b >> 4;
    u8 lo = b & 15;
    if (hi < 10) { print_char((u8)(48 + hi)); } else { print_char((u8)(97 + hi - 10)); }
    if (lo < 10) { print_char((u8)(48 + lo)); } else { print_char((u8)(97 + lo - 10)); }
}

fn b2_print() {
    // BLAKE2b words are printed as little-endian bytes.
    u64 i = 0;
    u64 j = 0;
    while (i < 8) {
        j = 0;
        while (j < 8) { print_hex8((u8)(ewil_b2:h[i] >> (j * 8))); j = j + 1; }
        i = i + 1;
    }
}

fn hash_fd(u64 fd, u8* name) -> u64 {
    u8 buf[32768];
    i64 n = 0;
    b2_reset();
    while (1) {
        n = sys_read(fd, buf*adr, 32768);
        if (n < 0) { return(1); }
        if (n == 0) { break; }
        b2_update(buf*adr, (u64)n);
    }
    b2_final();
    b2_print();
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
        if (a[0] == 45 && a[1] != 0) { eprint("b2sum: unsupported option\n"); return(1); }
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
                eprint("b2sum: ");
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
