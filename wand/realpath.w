sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <path>

fn resolve_path(u8* in, u8* out, u64 logical) -> u64 {
    u8 tmp[4096];
    u64 tlen = 0;
    if (in[0] == 47) {
        tmp[0] = 47; tmp[1] = 0; tlen = 1;
    } else {
        u64 r = sys_getcwd(tmp*adr, 4096);
        if (syscall_error(r) == 1) { return(1); }
        tlen = strlen(tmp*adr);
    }

    u8 rest[4096];
    u64 rlen = strlen(in);
    if (rlen >= 4096) { return(1); }
    memcpy(rest*adr, in, rlen + 1);

    u64 links = 0;
    u64 i = 0;
    while (rest[i] != 0) {
        while (rest[i] == 47) { i = i + 1; }
        if (rest[i] == 0) { break; }
        u8 comp[256];
        u64 clen = 0;
        while (rest[i] != 0 && rest[i] != 47) {
            if (clen < 255) { comp[clen] = rest[i]; clen = clen + 1; }
            i = i + 1;
        }
        comp[clen] = 0;
        if (clen == 1 && comp[0] == 46) { continue; }
        if (clen == 2 && comp[0] == 46 && comp[1] == 46) {
            while (tlen > 1 && tmp[tlen - 1] != 47) { tlen = tlen - 1; }
            if (tlen > 1) { tlen = tlen - 1; tmp[tlen] = 0; }
            continue;
        }

        if (tlen + 1 + clen >= 4096) { return(1); }
        u64 save_tlen = tlen;
        if (tlen > 1) { tmp[tlen] = 47; tlen = tlen + 1; }
        memcpy(tmp*adr + tlen, comp*adr, clen); tlen = tlen + clen;
        tmp[tlen] = 0;

        if (logical == 1) { continue; }
        u8 lbuf[4096];
        u64 lr = sys_readlink(tmp*adr, lbuf*adr, 4095);
        if (syscall_error(lr) == 0) {
            lbuf[lr] = 0;
            links = links + 1;
            if (links > 40) { return(1); }
            // rebuild rest = lbuf + "/" + rest[i..]
            u8 newrest[4096];
            u64 nr = 0;
            if (lbuf[0] == 47) {
                // absolute symlink: reset tmp
                tmp[0] = 47; tmp[1] = 0; tlen = 1;
            } else {
                // relative: pop the component we just appended
                tlen = save_tlen;
                tmp[tlen] = 0;
            }
            u64 ll = strlen(lbuf*adr);
            if (ll >= 4096) { return(1); }
            memcpy(newrest*adr, lbuf*adr, ll); nr = ll;
            if (rest[i] != 0) {
                if (nr < 4095) { newrest[nr] = 47; nr = nr + 1; }
                u64 rl = strlen(rest*adr + i);
                if (nr + rl >= 4096) { return(1); }
                memcpy(newrest*adr + nr, rest*adr + i, rl + 1);
                nr = nr + rl;
            } else {
                newrest[nr] = 0;
            }
            memcpy(rest*adr, newrest*adr, strlen(newrest*adr) + 1);
            i = 0;
            continue;
        }
    }
    if (tlen == 0) { tmp[0] = 47; tmp[1] = 0; tlen = 1; }
    memcpy(out, tmp*adr, tlen + 1);
    return(0);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 logical = 0;
    u64 i = 1;
    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "-s") == 0 || strcmp(a, "--strip") == 0 || strcmp(a, "--no-symlinks") == 0) { logical = 1; i = i + 1; }
        else if (strcmp(a, "-m") == 0 || strcmp(a, "-e") == 0 || strcmp(a, "-q") == 0
                 || strcmp(a, "--canonicalize-missing") == 0 || strcmp(a, "--canonicalize-existing") == 0
                 || strcmp(a, "--quiet") == 0) { i = i + 1; }
        else if (strcmp(a, "--") == 0) { i = i + 1; break; }
        else { break; }
    }
    if (i >= argc) { eprint("realpath: missing operand\n"); return(1); }
    u64 rc = 0;
    while (i < argc) {
        u8* path = get_arg(argv, i);
        u8 out[4096];
        if (resolve_path(path, out*adr, logical) != 0) {
            eprint("realpath: "); eprint(path); eprint(": failed\n");
            rc = 1;
        } else {
            print_string(out*adr);
            print_char(10);
        }
        i = i + 1;
    }
    return(rc);
}