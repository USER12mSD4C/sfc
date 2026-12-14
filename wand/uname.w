sc.true

#import <syscall>
#import <io>
#import <args>
#import <string>

fn print_field(u8* buf, u64 off) {
    print_string(buf + off);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u8 buf[390]; // struct utsname: 6 * 65
    memset(buf*adr, 0, 390);
    u64 r = sys_uname(buf*adr);
    if (syscall_error(r) == 1) {
        eprint("uname: uname failed\n");
        return(1);
    }

    u64 s = 0; u64 n = 0; u64 rel = 0; u64 v = 0; u64 m = 0; u64 all = 0;
    if (argc == 1) { s = 1; }
    u64 i = 1;
    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "--all") == 0) { all = 1; }
        else if (strcmp(a, "--kernel-name") == 0) { s = 1; }
        else if (strcmp(a, "--nodename") == 0) { n = 1; }
        else if (strcmp(a, "--kernel-release") == 0) { rel = 1; }
        else if (strcmp(a, "--kernel-version") == 0) { v = 1; }
        else if (strcmp(a, "--machine") == 0) { m = 1; }
        else if (strcmp(a, "--operating-system") == 0) {}
        else if (a[0] == 45 && a[1] != 45 && a[1] != 0) {
            u64 j = 1;
            while (a[j] != 0) {
                u8 c = a[j];
                if (c == 97) { all = 1; }
                else if (c == 115) { s = 1; }
                else if (c == 110) { n = 1; }
                else if (c == 114) { rel = 1; }
                else if (c == 118) { v = 1; }
                else if (c == 109) { m = 1; }
                else if (c == 111) {}
                else {
                    eprint("uname: invalid option -- '");
                    u8 cc[2]; cc[0] = c; cc[1] = 0;
                    eprint(cc*adr);
                    eprint("'\n");
                    return(1);
                }
                j = j + 1;
            }
        } else {
            eprint("uname: invalid option: ");
            eprint(a);
            eprint("\n");
            return(1);
        }
        i = i + 1;
    }
    if (all == 1) { s = 1; n = 1; rel = 1; v = 1; m = 1; }

    u64 first = 1;
    if (s == 1) { if (first == 0) { print_char(32); } print_field(buf*adr, 0); first = 0; }
    if (n == 1) { if (first == 0) { print_char(32); } print_field(buf*adr, 65); first = 0; }
    if (rel == 1) { if (first == 0) { print_char(32); } print_field(buf*adr, 130); first = 0; }
    if (v == 1) { if (first == 0) { print_char(32); } print_field(buf*adr, 195); first = 0; }
    if (m == 1) { if (first == 0) { print_char(32); } print_field(buf*adr, 260); first = 0; }
    if (all == 1) { if (first == 0) { print_char(32); } print_string("GNU/Linux"); first = 0; }
    // -o alone
    if (s == 0 && n == 0 && rel == 0 && v == 0 && m == 0 && all == 0) {
        // check if -o was passed
        u64 j = 1;
        while (j < argc) {
            u8* a = get_arg(argv, j);
            if (strcmp(a, "-o") == 0 || strcmp(a, "--operating-system") == 0) {
                print_string("GNU/Linux");
            }
            j = j + 1;
        }
    }
    print_char(10);
    return(0);
}