sc.true

#import <io>
#import <string>
#import <args>
#import <syscall>

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u8 buf[4096];
    u64 len = 0;
    if (argc > 1) {
        u8* first_arg = get_arg(argv, 1);
        if (strcmp(first_arg, "--help") == 0) {
            print_string("Usage: yes [STRING]...\n  or:  yes OPTION\nRepeatedly output a line with all specified STRING(s), or 'y'.\n\n      --help     display this help and exit\n      --version  output version information and exit\n");
            out_flush();
            return(0);
        }
        if (strcmp(first_arg, "--version") == 0) {
            print_string("yes (sfc coreutils) 1.6.0\n");
            out_flush();
            return(0);
        }
    }
    if (argc < 2) {
        buf[0] = 121; // y
        buf[1] = 10;
        len = 2;
    } else {
        u64 i = 1;
        while (i < argc) {
            u8* a = get_arg(argv, i);
            u64 al = strlen(a);
            if (len + al + 1 < 4096) {
                memcpy(buf*adr + len, a, al);
                len = len + al;
                if (i + 1 < argc) {
                    buf[len] = 32;
                    len = len + 1;
                }
            }
            i = i + 1;
        }
        buf[len] = 10;
        len = len + 1;
    }

    // build a big buffer for fewer syscalls
    u8 big[65536];
    u64 blen = 0;
    while (blen + len <= 65536) {
        memcpy(big*adr + blen, buf*adr, len);
        blen = blen + len;
    }
    if (blen == 0) {
        memcpy(big*adr, buf*adr, len);
        blen = len;
    }

    while (1) {
        u64 r = sys_write(1, big*adr, blen);
        if (syscall_error(r) == 1) {
            return(1);
        }
    }
    return(0);
}