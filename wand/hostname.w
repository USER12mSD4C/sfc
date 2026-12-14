sc.true
// hostname - show or set the system's host name

#import <syscall>
#import <io>
#import <string>
#import <args>

fn print_help() {
    print_string("Usage: hostname [OPTION]... [NAME]\nPrint or set the system's host name.\n\n  -s, --short        display the short host name\n  -f, --fqdn, --long display the fully qualified domain name\n      --help         display this help and exit\n      --version      output version information and exit\n");
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u8 buf[512];
    u64 short_mode = 0;
    u64 i = 1;
    u8* set_name = null;
    memset(buf*adr, 0, 512);
    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "--help") == 0) {
            print_help();
            out_flush();
            return(0);
        }
        if (strcmp(a, "--version") == 0) {
            print_string("hostname (sfc coreutils) 1.6.0\n");
            out_flush();
            return(0);
        }
        if (strcmp(a, "--short") == 0 || strcmp(a, "-s") == 0) {
            short_mode = 1;
            i = i + 1;
            continue;
        }
        if (strcmp(a, "--fqdn") == 0 || strcmp(a, "--long") == 0 || strcmp(a, "-f") == 0 || strcmp(a, "-a") == 0) {
            i = i + 1;
            continue;
        }
        if (a[0] == 45 && a[1] != 0) {
            if (a[1] == 45) {
                eprint("hostname: unrecognized option '");
                eprint(a);
                eprint("'\n");
            } else {
                eprint("hostname: invalid option -- '");
                print_char(a[1]);
                eprint("'\n");
            }
            eprint("Try 'hostname --help' for more information.\n");
            out_flush();
            return(1);
        }
        set_name = a;
        i = i + 1;
    }
    if (set_name != null) {
        u64 r = syscall2(170, set_name*adr, strlen(set_name));
        if (syscall_error(r) == 1) {
            eprint("hostname: ");
            eprint(set_name);
            eprint(": ");
            eprint(strerror(0 - r));
            eprint("\n");
            out_flush();
            return(1);
        }
        return(0);
    }
    if (1) {
        u64 r = sys_uname(buf*adr);
        u8* node = buf*adr + 65;
        if (syscall_error(r) == 1) {
            eprint("hostname: uname failed\n");
            out_flush();
            return(1);
        }
        if (short_mode == 1) {
            u64 j = 0;
            while (node[j] != 0 && node[j] != 46) {
                print_char(node[j]);
                j = j + 1;
            }
        } else {
            print_string(node);
        }
        print_char(10);
    }
    out_flush();
    return(0);
}
