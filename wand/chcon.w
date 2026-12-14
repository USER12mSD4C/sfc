sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 i = 1;
    u8* a = null;
    while (i < argc) {
        a = get_arg(argv, i);
        if (strcmp(a, "--help") == 0) {
            print_string("Usage: chcon [OPTION]... CONTEXT FILE...\n       chcon [OPTION]... [-u USER] [-r ROLE] [-t TYPE] FILE...\n       chcon [OPTION]... --reference=RFILE FILE...\n\nChange the SELinux security context of each FILE to CONTEXT.\n\nNOTE: sfc does not implement SELinux context changes. This stub exists so\nthat chcon remains present when coreutils is masked, but it always fails\nwith a clear diagnostic rather than silently leaving contexts unchanged.\n\n      --help        display this help and exit\n      --version     output version information and exit\n");
            return(0);
        }
        i = i + 1;
    }
    i = 1;
    while (i < argc) {
        a = get_arg(argv, i);
        if (strcmp(a, "--version") == 0) {
            print_string("chcon (sfc) 1.6.0\n");
            return(0);
        }
        i = i + 1;
    }
    eprint("chcon: SELinux context changes are not supported by sfc\n");
    return(1);
}
