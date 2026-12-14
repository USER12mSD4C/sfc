sc.true
// hex - colored hex dump (Wand port, mirrors the former Rust sfc hex).

#import <syscall>
#import <io>
#import <string>
#import <args>

fn print_offset(u64 off) {
    u8 buf[24];
    u8 rev[24];
    u64 n = 0;
    u64 i = 0;
    if (off == 0) {
        out_str("\033[38;2;203;166;247m00000000\033[0m  ");
        return;
    }
    while (off > 0 && n < 16) {
        u64 d = off & 15;
        if (d < 10) {
            rev[n] = (u8)(48 + d);
        } else {
            rev[n] = (u8)(97 + d - 10);
        }
        n = n + 1;
        off = off >> 4;
    }
    while (n < 8) {
        rev[n] = 48;
        n = n + 1;
    }
    i = 0;
    while (i < 8) {
        buf[i] = rev[7 - i];
        i = i + 1;
    }
    buf[8] = 0;
    out_str("\033[38;2;203;166;247m");
    out_str(buf*adr);
    out_str("\033[0m  ");
}

fn print_hex_byte(u8 b) {
    u8 buf[4];
    buf[0] = 0;
    if (b == 0) {
        out_str("\033[38;2;80;80;80m00 \033[0m");
        return;
    }
    buf[2] = 32;
    buf[3] = 0;
    if (b >= 16) {
        u64 hi = (u64)(b >> 4);
        u64 lo = (u64)(b & 15);
        if (hi < 10) { buf[0] = (u8)(48 + hi); } else { buf[0] = (u8)(97 + hi - 10); }
        if (lo < 10) { buf[1] = (u8)(48 + lo); } else { buf[1] = (u8)(97 + lo - 10); }
    } else {
        buf[0] = 48;
        if (b < 10) { buf[1] = (u8)(48 + b); } else { buf[1] = (u8)(97 + b - 10); }
    }
    if ((b >= 48 && b <= 57) || (b >= 65 && b <= 90) || (b >= 97 && b <= 122) || (b > 32 && b < 127)) {
        out_str("\033[38;2;166;227;161m");
    } else {
        out_str("\033[38;2;243;139;168m");
    }
    out_str(buf*adr);
    out_str("\033[0m");
}

fn kind_name(u64 e) -> u8* {
    if (e == 2) { return("NotFound"); }
    if (e == 13) { return("PermissionDenied"); }
    if (e == 21) { return("IsADirectory"); }
    if (e == 20) { return("NotADirectory"); }
    if (e == 22) { return("InvalidInput"); }
    if (e == 24) { return("Uncategorized"); }
    return("Uncategorized");
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u8* path = null;
    u64 fd = 0;
    u8 buf[16];
    u64 offset = 0;
    u8* a = null;
    if (argc < 2) {
        eprint("Usage: hex <file>\n");
        return(1);
    }
    path = get_arg(argv, 1);
    fd = sys_open(path, 0, 0);
    if (syscall_error(fd) == 1) {
        u64 e = 0 - fd;
        u8 nb[32];
        eprint("Error: Os { code: ");
        utoa(e, nb*adr);
        eprint(nb*adr);
        eprint(", kind: ");
        eprint(kind_name(e));
        eprint(", message: \042");
        eprint(strerror(e));
        eprint("\042 }\n");
        return(1);
    }
    while (1) {
        u64 got = sys_read(fd, buf*adr, 16);
        u64 i = 0;
        if (syscall_error(got) == 1) {
            u64 e = 0 - got;
            u8 nb[32];
            eprint("Error: Os { code: ");
            utoa(e, nb*adr);
            eprint(nb*adr);
            eprint(", kind: ");
            eprint(kind_name(e));
            eprint(", message: \042");
            eprint(strerror(e));
            eprint("\042 }\n");
            sys_close(fd);
            return(1);
        }
        if (got == 0) {
            break;
        }
        print_offset(offset);
        i = 0;
        while (i < 16) {
            if (i < got) {
                print_hex_byte(buf[i]);
            } else {
                out_str("   ");
            }
            if (i == 7) {
                out_char(32);
            }
            i = i + 1;
        }
        out_str(" |");
        i = 0;
        while (i < got) {
            u8 b = buf[i];
            if ((b > 32 && b < 127) || b == 32) {
                out_str("\033[38;2;166;227;161m");
                out_char(b);
                out_str("\033[0m");
            } else if (b == 0) {
                out_str("\033[38;2;80;80;80m.\033[0m");
            } else {
                out_str("\033[38;2;243;139;168m.\033[0m");
            }
            i = i + 1;
        }
        out_str("|\n");
        offset = offset + got;
        a = a;
    }
    sys_close(fd);
    out_flush();
    return(0);
}
