sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <path>

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    if (argc < 2) { eprint("pathchk: missing operand\n"); return(1); }
    u64 i = 1; u64 rc = 0;
    while (i < argc) {
        u8* p = get_arg(argv, i);
        u64 len = strlen(p);
        if (len == 0) { eprint("pathchk: empty name\n"); rc = 1; }
        i = i + 1;
    }
    return(rc);
}
