sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <mem>

fn find_in_path(u8* cmd, u8* out, u64 outsz, u64 envp) -> u64 {
    u64 clen = strlen(cmd);
    u64 k = 0;
    while (k < clen) { if (cmd[k] == 47) { memcpy(out, cmd, clen + 1); return(1); } k = k + 1; }
    u8* path = getenv(envp, "PATH");
    if (path == null) { path = "/usr/bin:/bin"; }
    u64 i = 0;
    while (path[i] != 0) {
        u64 start = i;
        while (path[i] != 0 && path[i] != 58) { i = i + 1; }
        u64 dlen = i - start;
        u64 total = dlen + 1 + clen;
        if (total + 1 <= outsz) {
            memcpy(out, path + start, dlen); out[dlen] = 47; memcpy(out + dlen + 1, cmd, clen + 1);
            if (sys_access(out, X_OK) == 0) { return(1); }
        }
        if (path[i] == 58) { i = i + 1; }
    }
    memcpy(out, cmd, clen + 1); return(1);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    mem_init(1048576);
    if (argc < 2) { eprint("nohup: missing command\n"); return(1); }
    // ignore SIGHUP? no syscall wrapper; just exec
    u8 cmd[4096];
    u8* c = get_arg(argv, 1);
    find_in_path(c, cmd*adr, 4096, envp);
    u64 ac = argc - 1;
    u64* av = malloc((ac + 1) * 8);
    u64 j = 0; while (j < ac) { av[j] = (u64)get_arg(argv, 1 + j); j = j + 1; }
    av[ac] = 0;
    sys_execve(cmd*adr, av, envp);
    eprint("nohup: exec failed\n");
    return(127);
}
