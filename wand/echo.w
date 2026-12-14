sc.true

#import <io>
#import <string>
#import <args>

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 i = 1;
    u64 newline = 1;
    u64 interp = 0;

    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "-n") == 0) {
            newline = 0;
            i = i + 1;
        } else if (strcmp(a, "-e") == 0) {
            interp = 1;
            i = i + 1;
        } else if (strcmp(a, "-E") == 0) {
            interp = 0;
            i = i + 1;
        } else if (strcmp(a, "--") == 0) {
            i = i + 1;
            break;
        } else {
            break;
        }
    }

    u64 first = 1;
    while (i < argc) {
        if (first == 0) {
            out_char(32);
        }
        u8* s = get_arg(argv, i);
        if (interp == 0) {
            out_str(s);
        } else {
            u64 j = 0;
            while (s[j] != 0) {
                u8 c = s[j];
                if (c == 92) {
                    u8 n = s[j + 1];
                    if (n == 110) { out_char(10); j = j + 2; }
                    else if (n == 116) { out_char(9); j = j + 2; }
                    else if (n == 114) { out_char(13); j = j + 2; }
                    else if (n == 92) { out_char(92); j = j + 2; }
                    else if (n == 97) { out_char(7); j = j + 2; }
                    else if (n == 98) { out_char(8); j = j + 2; }
                    else if (n == 102) { out_char(12); j = j + 2; }
                    else if (n == 118) { out_char(11); j = j + 2; }
                    else if (n == 99) { out_flush(); return(0); }
                    else if (n == 0) { out_char(92); j = j + 1; }
                    else { out_char(92); out_char(n); j = j + 2; }
                } else {
                    out_char(c);
                    j = j + 1;
                }
            }
        }
        first = 0;
        i = i + 1;
    }

    if (newline == 1) {
        out_char(10);
    }
    out_flush();
    return(0);
}