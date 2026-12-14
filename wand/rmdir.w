sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    if (argc < 2) { eprint("rmdir: missing operand\n"); return(1); }
    u64 i = 1;
    u64 rc = 0;
    u64 parents = 0;
    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "-p") == 0 || strcmp(a, "--parents") == 0) { parents = 1; i = i + 1; continue; }
        if (strcmp(a, "--ignore-fail-on-non-empty") == 0) { i = i + 1; continue; }
        if (strcmp(a, "--") == 0) { i = i + 1; continue; }

        u64 r = sys_rmdir(a);
        if (syscall_error(r) == 1) {
            u64 err = 0 - r;
            eprint("rmdir: failed to remove '"); eprint(a); eprint("': "); eprint(strerror(err)); eprint("\n");
            rc = 1;
        } else if (parents == 1) {
            // remove parent components
            u8 tmp[4096];
            u64 len = strlen(a);
            if (len < 4096) {
                memcpy(tmp*adr, a, len + 1);
                while (1) {
                    // trim trailing slashes
                    while (len > 1 && tmp[len - 1] == 47) { len = len - 1; tmp[len] = 0; }
                    // find last slash
                    u64 j = len;
                    while (j > 0 && tmp[j - 1] != 47) { j = j - 1; }
                    if (j == 0) { break; }
                    while (j > 1 && tmp[j - 1] == 47) { j = j - 1; }
                    tmp[j] = 0;
                    len = j;
                    if (len == 0) { break; }
                    u64 r2 = sys_rmdir(tmp*adr);
                    if (syscall_error(r2) == 1) { break; }
                }
            }
        }
        i = i + 1;
    }
    return(rc);
}