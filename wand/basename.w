sc.true

#import <io>
#import <string>
#import <args>
#import <path>

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u8* suffix = null;
    u64 i = 1;
    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "--") == 0) { i = i + 1; break; }
        if (strcmp(a, "-a") == 0 || strcmp(a, "--multiple") == 0) { i = i + 1; }
        else if (strcmp(a, "-s") == 0 || strcmp(a, "--suffix") == 0) {
            if (i + 1 >= argc) { eprint("basename: option requires an argument -- 's'\n"); return(1); }
            suffix = get_arg(argv, i + 1);
            i = i + 2;
        }
        else if (a[0] == 45 && a[1] == 's' && a[2] != 0) { suffix = a + 2; i = i + 1; }
        else if (a[0] == 45 && a[1] == 0) { i = i + 1; break; }
        else if (a[0] == 45 && a[1] != 0) {
            eprint("basename: invalid option\n");
            return(1);
        }
        else { break; }
    }
    if (i >= argc) {
        eprint("basename: missing operand\n");
        return(1);
    }
    u64 names_end = argc;
    // Classic form `basename NAME SUFFIX` when -s was not used.
    if (suffix == null && argc - i == 2) {
        suffix = get_arg(argv, i + 1);
        names_end = i + 1;
    }
    while (i < names_end) {
        u8* base = path_basename(get_arg(argv, i));
        u64 blen = strlen(base);
        u64 printed = 0;
        if (suffix != null) {
            u64 slen = strlen(suffix);
            if (blen > slen) {
                u64 off = blen - slen;
                if (strcmp(base + off, suffix) == 0) {
                    u8 tmp[4096];
                    memcpy(tmp*adr, base, off);
                    tmp[off] = 0;
                    print_string(tmp*adr);
                    print_char(10);
                    printed = 1;
                }
            }
        }
        if (printed == 0) {
            print_string(base);
            print_char(10);
        }
        i = i + 1;
    }
    return(0);
}
