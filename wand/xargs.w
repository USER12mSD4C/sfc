sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <mem>

sect.ewil_xargs
    u64 av[4096];
EOS

fn is_ws(u8 c) -> u64 {
    if (c == 32 || c == 10 || c == 9 || c == 13 || c == 11 || c == 12) { return(1); }
    return(0);
}

fn wait_one() -> i64 {
    i32 status = 0;
    i64 r = sys_wait4(-1, status*adr, 0, 0);
    if (r < 0) { return(-1); }
    u64 st = (u64)status;
    if ((st & 127) == 0) { return((i64)((st >> 8) & 255)); }
    return(1);
}

fn find_in_path(u8* cmd, u8* out, u64 outsz, u64 envp) -> u64 {
    u64 clen = strlen(cmd);
    u64 k = 0;
    while (k < clen) { if (cmd[k] == 47) { // has slash
        if (clen + 1 > outsz) { return(0); }
        memcpy(out, cmd, clen + 1); return(1);
    } k = k + 1; }
    u8* path = getenv(envp, "PATH");
    if (path == null) { path = "/usr/bin:/bin"; }
    u64 i = 0;
    while (path[i] != 0) {
        u64 start = i;
        while (path[i] != 0 && path[i] != 58) { i = i + 1; }
        u64 dlen = i - start;
        u64 total = dlen + 1 + clen;
        if (total + 1 <= outsz) {
            memcpy(out, path + start, dlen);
            out[dlen] = 47;
            memcpy(out + dlen + 1, cmd, clen + 1);
            if (sys_access(out, X_OK) == 0) { return(1); }
        }
        if (path[i] == 58) { i = i + 1; }
    }
    if (clen + 1 <= outsz) { memcpy(out, cmd, clen + 1); return(1); }
    return(0);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    mem_init(16777216);
    u64 maxargs = 0;
    u64 i = 1;
    u8* exec0 = null;
    u64 cmd_start = argc;
    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "-n") == 0 && i + 1 < argc) { maxargs = atoi(get_arg(argv, i + 1)); i = i + 2; continue; }
        if (strcmp(a, "--") == 0) { i = i + 1; cmd_start = i; break; }
        if (a[0] == 45 && a[1] != 0) { i = i + 1; continue; }
        cmd_start = i; break;
    }

    u64 basec = 0;
    u64* basev = malloc(256 * 8);
    u8 cmdpath[4096];
    if (cmd_start >= argc) {
        find_in_path("echo", cmdpath*adr, 4096, envp);
        basev[0] = (u64)cmdpath*adr;
        basec = 1;
    } else {
        while (cmd_start < argc && basec < 255) {
            basev[basec] = (u64)get_arg(argv, cmd_start);
            basec = basec + 1;
            cmd_start = cmd_start + 1;
        }
        // resolve first
        u8* c0 = (u8*)basev[0];
        if (find_in_path(c0, cmdpath*adr, 4096, envp) == 1) { basev[0] = (u64)cmdpath*adr; }
    }

    u64 cap = 256;
    u64 n = 0;
    u64* items = malloc(cap * 8);
    u8 buf[32768];
    u8 tok[4096];
    u64 tlen = 0;
    u64 in_tok = 0;
    while (1) {
        i64 nr = sys_read(0, buf*adr, 32768);
        if (nr <= 0) { break; }
        u64 k = 0;
        u64 nn = (u64)nr;
        while (k < nn) {
            u8 c = buf[k];
            if (is_ws(c) == 1) {
                if (in_tok == 1) {
                    tok[tlen] = 0;
                    u8* cp = malloc(tlen + 1);
                    memcpy(cp, tok*adr, tlen + 1);
                    if (n >= cap) { u64 nc = cap * 2; u64* ni = malloc(nc * 8); memcpy(ni, items, cap * 8); items = ni; cap = nc; }
                    items[n] = (u64)cp; n = n + 1;
                    tlen = 0; in_tok = 0;
                }
            } else {
                if (tlen < 4095) { tok[tlen] = c; tlen = tlen + 1; }
                in_tok = 1;
            }
            k = k + 1;
        }
    }
    if (in_tok == 1) {
        tok[tlen] = 0;
        u8* cp = malloc(tlen + 1);
        memcpy(cp, tok*adr, tlen + 1);
        if (n >= cap) { u64 nc = cap * 2; u64* ni = malloc(nc * 8); memcpy(ni, items, cap * 8); items = ni; cap = nc; }
        items[n] = (u64)cp; n = n + 1;
    }

    if (n == 0) { return(0); }
    u64 batch = n;
    if (maxargs > 0 && maxargs < batch) { batch = maxargs; }
    u64 off = 0;
    u64 rc = 0;
    while (off < n) {
        u64 take = n - off;
        if (take > batch) { take = batch; }
        u64 ac = basec + take;
        if (ac > 4094) { ac = 4094; take = 4094 - basec; }
        u64 j = 0;
        while (j < basec) { ewil_xargs:av[j] = basev[j]; j = j + 1; }
        u64 k2 = 0;
        while (k2 < take) { ewil_xargs:av[basec + k2] = items[off + k2]; k2 = k2 + 1; }
        ewil_xargs:av[ac] = 0;
        i64 pid = sys_fork();
        if (pid == 0) {
            exec0 = (u8*)ewil_xargs:av[0];
            if (exec0 != null) { sys_execve(exec0, ewil_xargs:av*adr, envp); }
            eprint("xargs: exec failed\n");
            sys_exit(127);
        }
        if (pid < 0) { rc = 1; }
        else {
            i64 st = wait_one();
            if (st != 0) { rc = 1; }
        }
        off = off + take;
    }
    return(rc);
}
