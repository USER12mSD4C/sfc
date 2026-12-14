sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>

fn mkdir_one(u8* path, u64 mode, u64 parents, u64 verbose) -> u64 {
    if (parents == 0) {
        u64 r = sys_mkdir(path, mode);
        if (syscall_error(r) == 1) {
            u64 err = 0 - r;
            eprint("mkdir: cannot create directory '");
            eprint(path);
            eprint("': ");
            eprint(strerror(err));
            eprint("\n");
            return(1);
        }
        if (verbose == 1) {
            eprint("mkdir: created directory '");
            eprint(path);
            eprint("'\n");
        }
        return(0);
    }

    // -p: walk components
    u8 tmp[4096];
    u64 len = strlen(path);
    if (len >= 4096) { eprint("mkdir: path too long\n"); return(1); }
    memcpy(tmp*adr, path, len + 1);
    u64 i = 0;
    if (tmp[0] == 47) { i = 1; }
    while (tmp[i] != 0) {
        if (tmp[i] == 47) {
            u8 save = tmp[i];
            tmp[i] = 0;
            u64 r = sys_mkdir(tmp*adr, mode);
            if (syscall_error(r) == 1) {
                u64 err = 0 - r;
                if (err != EEXIST) {
                    eprint("mkdir: cannot create directory '");
                    eprint(tmp*adr);
                    eprint("': ");
                    eprint(strerror(err));
                    eprint("\n");
                    return(1);
                }
            }
            tmp[i] = save;
        }
        i = i + 1;
    }
    u64 r = sys_mkdir(tmp*adr, mode);
    if (syscall_error(r) == 1) {
        u64 err = 0 - r;
        if (err != EEXIST) {
            eprint("mkdir: cannot create directory '");
            eprint(path);
            eprint("': ");
            eprint(strerror(err));
            eprint("\n");
            return(1);
        }
    } else if (verbose == 1) {
        eprint("mkdir: created directory '");
        eprint(path);
        eprint("'\n");
    }
    return(0);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 parents = 0;
    u64 verbose = 0;
    u64 mode = 493; // 0755
    u64 i = 1;
    u64 first = argc;

    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "-p") == 0 || strcmp(a, "--parents") == 0) { parents = 1; i = i + 1; }
        else if (strcmp(a, "-v") == 0 || strcmp(a, "--verbose") == 0) { verbose = 1; i = i + 1; }
        else if (strcmp(a, "-m") == 0) {
            i = i + 1;
            if (i >= argc) { eprint("mkdir: option requires an argument -- 'm'\n"); return(1); }
            u8* ms = get_arg(argv, i);
            u64 mv = 0; u64 j = 0; u64 ok = 1;
            while (ms[j] != 0) {
                if (ms[j] < 48 || ms[j] > 55) { ok = 0; break; }
                mv = mv * 8 + (u64)(ms[j] - 48);
                j = j + 1;
            }
            if (ok == 0) { eprint("mkdir: invalid mode\n"); return(1); }
            mode = mv;
            i = i + 1;
        } else if (strcmp(a, "--") == 0) { i = i + 1; first = i; break; }
        else if (a[0] == 45 && a[1] != 0 && a[1] != 45) {
            u64 j = 1;
            while (a[j] != 0) {
                if (a[j] == 112) { parents = 1; }
                else if (a[j] == 118) { verbose = 1; }
                else { eprint("mkdir: invalid option\n"); return(1); }
                j = j + 1;
            }
            i = i + 1;
        } else { first = i; break; }
    }
    if (first > argc) { first = argc; }
    if (first >= argc) { eprint("mkdir: missing operand\n"); return(1); }

    u64 rc = 0;
    while (first < argc) {
        if (mkdir_one(get_arg(argv, first), mode, parents, verbose) != 0) { rc = 1; }
        first = first + 1;
    }
    return(rc);
}