sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>

fn print_escaped(u8* s) -> u64 {
    u64 i = 0;
    while (s[i] != 0) {
        u8 c = s[i];
        if (c == 92) {
            u8 n = s[i + 1];
            if (n == 110) { out_char(10); i = i + 2; continue; }
            if (n == 116) { out_char(9); i = i + 2; continue; }
            if (n == 114) { out_char(13); i = i + 2; continue; }
            if (n == 92) { out_char(92); i = i + 2; continue; }
            if (n == 97) { out_char(7); i = i + 2; continue; }
            if (n == 98) { out_char(8); i = i + 2; continue; }
            if (n == 102) { out_char(12); i = i + 2; continue; }
            if (n == 118) { out_char(11); i = i + 2; continue; }
            if (n == 48) {
                // \0NNN octal
                u64 v = 0; u64 k = 0; i = i + 2;
                while (k < 3) {
                    u8 d = s[i];
                    if (d < 48 || d > 55) { break; }
                    v = v * 8 + (u64)(d - 48);
                    i = i + 1; k = k + 1;
                }
                out_char((u8)v);
                continue;
            }
            if (n == 120) {
                u64 v = 0; u64 k = 0; i = i + 2;
                while (k < 2) {
                    u8 d = s[i];
                    u64 hv = 16;
                    if (d >= 48 && d <= 57) { hv = (u64)(d - 48); }
                    else if (d >= 65 && d <= 70) { hv = (u64)(d - 55); }
                    else if (d >= 97 && d <= 102) { hv = (u64)(d - 87); }
                    if (hv == 16) { break; }
                    v = v * 16 + hv;
                    i = i + 1; k = k + 1;
                }
                out_char((u8)v);
                continue;
            }
            if (n == 0) { out_char(92); i = i + 1; continue; }
            out_char(n); i = i + 2; continue;
        }
        out_char(c);
        i = i + 1;
    }
    return(0);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    if (argc < 2) { eprint("printf: usage: printf FORMAT [ARG]...\n"); return(1); }
    u8* fmt = get_arg(argv, 1);
    u64 ai = 2;
    u64 i = 0;
    while (fmt[i] != 0) {
        u8 c = fmt[i];
        if (c != 37) {
            // handle backslash escapes in format
            if (c == 92) {
                u8 n = fmt[i + 1];
                if (n == 110) { out_char(10); i = i + 2; continue; }
                if (n == 116) { out_char(9); i = i + 2; continue; }
                if (n == 114) { out_char(13); i = i + 2; continue; }
                if (n == 92) { out_char(92); i = i + 2; continue; }
                if (n == 0) { out_char(92); i = i + 1; continue; }
                out_char(n); i = i + 2; continue;
            }
            out_char(c);
            i = i + 1;
            continue;
        }
        i = i + 1;
        u8 f = fmt[i];
        if (f == 37) { out_char(37); i = i + 1; continue; }
        if (f == 115) {
            u8* a = "";
            if (ai < argc) { a = get_arg(argv, ai); ai = ai + 1; }
            out_str(a);
            i = i + 1; continue;
        }
        if (f == 100 || f == 105) {
            u8* a = "0";
            if (ai < argc) { a = get_arg(argv, ai); ai = ai + 1; }
            i64 v = 0;
            strtoi64(a, v*adr);
            out_i64(v);
            i = i + 1; continue;
        }
        if (f == 117) {
            u8* a = "0";
            if (ai < argc) { a = get_arg(argv, ai); ai = ai + 1; }
            u64 v = 0;
            strtou64(a, v*adr);
            out_num(v);
            i = i + 1; continue;
        }
        if (f == 120) {
            u8* a = "0";
            if (ai < argc) { a = get_arg(argv, ai); ai = ai + 1; }
            u64 v = 0;
            strtou64(a, v*adr);
            u8 hb[32];
            utoa_hex(v, hb*adr, 0);
            out_str(hb*adr);
            i = i + 1; continue;
        }
        if (f == 99) {
            if (ai < argc) { u8* a = get_arg(argv, ai); ai = ai + 1; out_char(a[0]); }
            i = i + 1; continue;
        }
        if (f == 98) {
            u8* a = "";
            if (ai < argc) { a = get_arg(argv, ai); ai = ai + 1; }
            print_escaped(a);
            i = i + 1; continue;
        }
        out_char(37);
        if (f != 0) { out_char(f); i = i + 1; }
    }
    out_flush();
    return(0);
}
