sc.true
// cksum - CRC32 (POSIX) + byte count, mirrors the former Rust sfc cksum.

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <mem>

sect.ewil_ck
    u32 table[256];
    u32 tab2[3840];
    u64 table_ready = 0;
    u32 crc = 0;
    u64 total = 0;
EOS

fn crc_table_init() {
    u64 n = 0;
    u64 k = 0;
    u64 kk = 1;
    u64 base = 0;
    u64 m = 0;
    u32 pv = 0;
    if (ewil_ck:table_ready == 1) { return; }
    ewil_ck:table_ready = 1;
    while (n < 256) {
        u32 c = (u32)(n << 24);
        k = 0;
        while (k < 8) {
            if ((c & 0x80000000) != 0) {
                c = (c << 1) ^ 0x04c11db7;
            } else {
                c = c << 1;
            }
            k = k + 1;
        }
        ewil_ck:table[n] = c;
        n = n + 1;
    }
    while (kk < 16) {
            base = (kk - 1) * 256;
            m = 0;
            while (m < 256) {
                if (kk == 1) { pv = ewil_ck:table[m]; }
                else { pv = ewil_ck:tab2[base - 256 + m]; }
                ewil_ck:tab2[base + m] = (pv << 8) ^ ewil_ck:table[(pv >> 24) & 255];
                m = m + 1;
            }
            kk = kk + 1;
    }
}

fn crc_update(u8* data, u64 len) {
    u32 crc = ewil_ck:crc;
    u64 i = 0;
    u8* ptab = null;
    u8* ptab2 = null;
    u8* pdata2 = null;
    ptab = ewil_ck:table*adr;
    ptab2 = ewil_ck:tab2*adr;
    while (i + 64 <= len) {
        pdata2 = data + i;
    ::nasm::{
        mov r10, [pdata2]
        mov r11, [ptab2]
        mov r12, [ptab]
        mov ebx, [crc]
        mov rax, [r10+0]
        mov ecx, eax
        bswap ecx
        xor ecx, ebx
        mov esi, [r10+8]
        bswap esi
        mov edi, [r10+12]
        bswap edi
        mov r9, rax
        shr r9, 32
        bswap r9d
        xor ebx, ebx
        mov edx, ecx
        shr edx, 24
        shl edx, 2
        add edx, 14336
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, ecx
        shr edx, 16
        and edx, 255
        shl edx, 2
        add edx, 13312
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, ecx
        shr edx, 8
        and edx, 255
        shl edx, 2
        add edx, 12288
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, ecx
        and edx, 255
        shl edx, 2
        add edx, 11264
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, r9d
        shr edx, 24
        shl edx, 2
        add edx, 10240
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, r9d
        shr edx, 16
        and edx, 255
        shl edx, 2
        add edx, 9216
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, r9d
        shr edx, 8
        and edx, 255
        shl edx, 2
        add edx, 8192
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, r9d
        and edx, 255
        shl edx, 2
        add edx, 7168
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, esi
        shr edx, 24
        shl edx, 2
        add edx, 6144
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, esi
        shr edx, 16
        and edx, 255
        shl edx, 2
        add edx, 5120
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, esi
        shr edx, 8
        and edx, 255
        shl edx, 2
        add edx, 4096
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, esi
        and edx, 255
        shl edx, 2
        add edx, 3072
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, edi
        shr edx, 24
        shl edx, 2
        add edx, 2048
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, edi
        shr edx, 16
        and edx, 255
        shl edx, 2
        add edx, 1024
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, edi
        shr edx, 8
        and edx, 255
        shl edx, 2
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, edi
        and edx, 255
        shl edx, 2
        mov edx, [r12+rdx]
        xor ebx, edx
        add r10, 16
        mov rax, [r10+0]
        mov ecx, eax
        bswap ecx
        xor ecx, ebx
        mov esi, [r10+8]
        bswap esi
        mov edi, [r10+12]
        bswap edi
        mov r9, rax
        shr r9, 32
        bswap r9d
        xor ebx, ebx
        mov edx, ecx
        shr edx, 24
        shl edx, 2
        add edx, 14336
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, ecx
        shr edx, 16
        and edx, 255
        shl edx, 2
        add edx, 13312
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, ecx
        shr edx, 8
        and edx, 255
        shl edx, 2
        add edx, 12288
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, ecx
        and edx, 255
        shl edx, 2
        add edx, 11264
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, r9d
        shr edx, 24
        shl edx, 2
        add edx, 10240
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, r9d
        shr edx, 16
        and edx, 255
        shl edx, 2
        add edx, 9216
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, r9d
        shr edx, 8
        and edx, 255
        shl edx, 2
        add edx, 8192
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, r9d
        and edx, 255
        shl edx, 2
        add edx, 7168
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, esi
        shr edx, 24
        shl edx, 2
        add edx, 6144
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, esi
        shr edx, 16
        and edx, 255
        shl edx, 2
        add edx, 5120
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, esi
        shr edx, 8
        and edx, 255
        shl edx, 2
        add edx, 4096
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, esi
        and edx, 255
        shl edx, 2
        add edx, 3072
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, edi
        shr edx, 24
        shl edx, 2
        add edx, 2048
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, edi
        shr edx, 16
        and edx, 255
        shl edx, 2
        add edx, 1024
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, edi
        shr edx, 8
        and edx, 255
        shl edx, 2
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, edi
        and edx, 255
        shl edx, 2
        mov edx, [r12+rdx]
        xor ebx, edx
        add r10, 16
        mov rax, [r10+0]
        mov ecx, eax
        bswap ecx
        xor ecx, ebx
        mov esi, [r10+8]
        bswap esi
        mov edi, [r10+12]
        bswap edi
        mov r9, rax
        shr r9, 32
        bswap r9d
        xor ebx, ebx
        mov edx, ecx
        shr edx, 24
        shl edx, 2
        add edx, 14336
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, ecx
        shr edx, 16
        and edx, 255
        shl edx, 2
        add edx, 13312
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, ecx
        shr edx, 8
        and edx, 255
        shl edx, 2
        add edx, 12288
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, ecx
        and edx, 255
        shl edx, 2
        add edx, 11264
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, r9d
        shr edx, 24
        shl edx, 2
        add edx, 10240
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, r9d
        shr edx, 16
        and edx, 255
        shl edx, 2
        add edx, 9216
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, r9d
        shr edx, 8
        and edx, 255
        shl edx, 2
        add edx, 8192
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, r9d
        and edx, 255
        shl edx, 2
        add edx, 7168
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, esi
        shr edx, 24
        shl edx, 2
        add edx, 6144
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, esi
        shr edx, 16
        and edx, 255
        shl edx, 2
        add edx, 5120
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, esi
        shr edx, 8
        and edx, 255
        shl edx, 2
        add edx, 4096
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, esi
        and edx, 255
        shl edx, 2
        add edx, 3072
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, edi
        shr edx, 24
        shl edx, 2
        add edx, 2048
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, edi
        shr edx, 16
        and edx, 255
        shl edx, 2
        add edx, 1024
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, edi
        shr edx, 8
        and edx, 255
        shl edx, 2
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, edi
        and edx, 255
        shl edx, 2
        mov edx, [r12+rdx]
        xor ebx, edx
        add r10, 16
        mov rax, [r10+0]
        mov ecx, eax
        bswap ecx
        xor ecx, ebx
        mov esi, [r10+8]
        bswap esi
        mov edi, [r10+12]
        bswap edi
        mov r9, rax
        shr r9, 32
        bswap r9d
        xor ebx, ebx
        mov edx, ecx
        shr edx, 24
        shl edx, 2
        add edx, 14336
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, ecx
        shr edx, 16
        and edx, 255
        shl edx, 2
        add edx, 13312
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, ecx
        shr edx, 8
        and edx, 255
        shl edx, 2
        add edx, 12288
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, ecx
        and edx, 255
        shl edx, 2
        add edx, 11264
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, r9d
        shr edx, 24
        shl edx, 2
        add edx, 10240
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, r9d
        shr edx, 16
        and edx, 255
        shl edx, 2
        add edx, 9216
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, r9d
        shr edx, 8
        and edx, 255
        shl edx, 2
        add edx, 8192
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, r9d
        and edx, 255
        shl edx, 2
        add edx, 7168
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, esi
        shr edx, 24
        shl edx, 2
        add edx, 6144
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, esi
        shr edx, 16
        and edx, 255
        shl edx, 2
        add edx, 5120
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, esi
        shr edx, 8
        and edx, 255
        shl edx, 2
        add edx, 4096
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, esi
        and edx, 255
        shl edx, 2
        add edx, 3072
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, edi
        shr edx, 24
        shl edx, 2
        add edx, 2048
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, edi
        shr edx, 16
        and edx, 255
        shl edx, 2
        add edx, 1024
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, edi
        shr edx, 8
        and edx, 255
        shl edx, 2
        mov edx, [r11+rdx]
        xor ebx, edx
        mov edx, edi
        and edx, 255
        shl edx, 2
        mov edx, [r12+rdx]
        xor ebx, edx
        add r10, 16
        mov [crc], ebx
    }
        i = i + 64;
    }
    while (i + 8 <= len) {
        u32 w = crc ^ (((u32)data[i] << 24) | ((u32)data[i + 1] << 16) | ((u32)data[i + 2] << 8) | (u32)data[i + 3]);
        crc = ewil_ck:tab2[1536 + ((w >> 24) & 255)]
            ^ ewil_ck:tab2[1280 + ((w >> 16) & 255)]
            ^ ewil_ck:tab2[1024 + ((w >> 8) & 255)]
            ^ ewil_ck:tab2[768 + (w & 255)]
            ^ ewil_ck:tab2[512 + (u32)data[i + 4]]
            ^ ewil_ck:tab2[256 + (u32)data[i + 5]]
            ^ ewil_ck:tab2[(u32)data[i + 6]]
            ^ ewil_ck:table[(u32)data[i + 7]];
        i = i + 8;
    }
    while (i < len) {
        crc = (crc << 8) ^ ewil_ck:table[((crc >> 24) ^ (u32)data[i]) & 255];
        i = i + 1;
    }
    ewil_ck:crc = crc;
    ewil_ck:total = ewil_ck:total + len;
}

fn cksum_fd(u64 fd, u8* name, u64 show_name) -> u64 {
    u8 buf[262144];
    i64 n = 0;
    u64 v = 0;
    u32 crc = 0;
    crc_table_init();
    ewil_ck:crc = 0;
    ewil_ck:total = 0;
    while (1) {
        n = sys_read(fd, buf*adr, 262144);
        if (n < 0) {
            eprint("cksum: ");
            eprint(name);
            eprint(": ");
            eprint(strerror((u64)(0 - n)));
            eprint("\n");
            return(1);
        }
        if (n == 0) { break; }
        crc_update(buf*adr, (u64)n);
    }
    if (1) {
        v = ewil_ck:total;
        crc = ewil_ck:crc;
        while (v != 0) {
            crc = (crc << 8) ^ ewil_ck:table[((crc >> 24) ^ (u32)(v & 255)) & 255];
            v = v >> 8;
        }
        crc = crc ^ 0xffffffff;
        out_num((u64)crc);
        out_char(32);
        out_num(ewil_ck:total);
        if (show_name == 1) {
            out_char(32);
            out_str(name);
        }
        out_char(10);
    }
    return(0);
}

fn print_help() {
    print_string("Usage: cksum [FILE]...\n  or:  cksum [OPTION]\nPrint CRC checksum and byte counts of each FILE.\n\n      --help     display this help and exit\n      --version  output version information and exit\n\nWith no FILE, or when FILE is -, read standard input.");
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 i = 1;
    u64 rc = 0;
    u64 end_of_opts = 0;
    u64 nfiles = 0;
    u64 files[2048];
    u64 fi = 0;
    mem_init(1073741824);
    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (end_of_opts == 0 && a[0] == 45 && a[1] != 0) {
            if (strcmp(a, "--") == 0) {
                end_of_opts = 1;
            } else if (strcmp(a, "--help") == 0) {
                print_help();
                out_flush();
                return(0);
            } else if (strcmp(a, "--version") == 0) {
                print_string("cksum (sfc coreutils) 1.6.0\n");
                out_flush();
                return(0);
            } else {
                eprint("cksum: unrecognized option '");
                eprint(a);
                eprint("'\n");
                out_flush();
                return(1);
            }
        } else {
            if (nfiles < 2048) {
                files[nfiles] = (u64)a;
                nfiles = nfiles + 1;
            }
        }
        i = i + 1;
    }
    if (nfiles == 0) {
        rc = rc | cksum_fd(0, "-", 0);
        out_flush();
        return(rc);
    }
    if (1) {
        fi = 0;
        while (fi < nfiles) {
            u8* path = (u8*)files[fi];
            if (strcmp(path, "-") == 0) {
                rc = rc | cksum_fd(0, "-", 1);
            } else {
                u64 fd = sys_open(path, O_RDONLY, 0);
                if (syscall_error(fd) == 1) {
                    eprint("cksum: ");
                    eprint(path);
                    eprint(": ");
                    eprint(strerror(0 - fd));
                    eprint("\n");
                    rc = 1;
                } else {
                    rc = rc | cksum_fd(fd, path, 1);
                    sys_close(fd);
                }
            }
            fi = fi + 1;
        }
    }
    out_flush();
    return(rc);
}
