sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <mem>
#import <path>

fn rm_file(u8* path, u64 force, u64 verbose) -> u64 {
    u64 r = sys_unlink(path);
    if (syscall_error(r) == 1) {
        u64 err = 0 - r;
        if (err == EISDIR) { return(2); } // signal: is dir
        if (force == 1 && err == ENOENT) { return(0); }
        eprint("rm: cannot remove '"); eprint(path); eprint("': "); eprint(strerror(err)); eprint("\n");
        return(1);
    }
    if (verbose == 1) { print_string("removed '"); print_string(path); print_string("'\n"); }
    return(0);
}

fn rm_recursive(u8* path, u64 force, u64 verbose) -> u64 {
    u64 fd = sys_open(path, O_RDONLY | O_DIRECTORY, 0);
    if (syscall_error(fd) == 1) {
        u64 err = 0 - fd;
        if (err == ENOTDIR) {
            u64 rr = rm_file(path, force, verbose);
            if (rr == 0) { return(0); }
            return(1);
        }
        if (force == 1 && err == ENOENT) { return(0); }
        eprint("rm: cannot remove '"); eprint(path); eprint("': "); eprint(strerror(err)); eprint("\n");
        return(1);
    }

    u8 buf[4096];
    u64 rc = 0;
    while (1) {
        i64 n = sys_getdents64(fd, buf*adr, 4096);
        if (n == 0) { break; }
        if (n < 0) { rc = 1; break; }
        u64 pos = 0;
        while (pos < (u64)n) {
            u8* ent = buf*adr + pos;
            // d_reclen at offset 16 (u16)
            u64 reclen = (u64)ent[16] + (u64)ent[17] * 256;
            u8* name = ent + 19;
            // skip . and ..
            u64 is_dot = 0;
            if (name[0] == 46) {
                if (name[1] == 0) { is_dot = 1; }
                else if (name[1] == 46 && name[2] == 0) { is_dot = 1; }
            }
            if (is_dot == 0) {
                u8 child[4096];
                u64 plen = strlen(path);
                u64 nlen = strlen(name);
                if (plen + 1 + nlen + 1 < 4096) {
                    memcpy(child*adr, path, plen);
                    child[plen] = 47;
                    memcpy(child*adr + plen + 1, name, nlen + 1);
                    if (rm_recursive(child*adr, force, verbose) != 0) { rc = 1; }
                }
            }
            pos = pos + reclen;
        }
    }
    sys_close(fd);

    u64 r = sys_rmdir(path);
    if (syscall_error(r) == 1) {
        u64 err = 0 - r;
        u64 ignore = 0;
        if (force == 1 && err == ENOENT) { ignore = 1; }
        if (ignore == 0) {
            eprint("rm: cannot remove '"); eprint(path); eprint("': "); eprint(strerror(err)); eprint("\n");
            rc = 1;
        }
    } else if (verbose == 1) {
        print_string("removed directory '"); print_string(path); print_string("'\n");
    }
    return(rc);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 force = 0;
    u64 recursive = 0;
    u64 verbose = 0;
    u64 i = 1;
    u64 first = argc;

    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "-f") == 0 || strcmp(a, "--force") == 0) { force = 1; i = i + 1; }
        else if (strcmp(a, "-r") == 0 || strcmp(a, "-R") == 0 || strcmp(a, "--recursive") == 0) { recursive = 1; i = i + 1; }
        else if (strcmp(a, "-v") == 0 || strcmp(a, "--verbose") == 0) { verbose = 1; i = i + 1; }
        else if (strcmp(a, "-rf") == 0 || strcmp(a, "-fr") == 0) { recursive = 1; force = 1; i = i + 1; }
        else if (strcmp(a, "--") == 0) { i = i + 1; first = i; break; }
        else if (a[0] == 45 && a[1] != 0 && a[1] != 45) {
            u64 j = 1;
            while (a[j] != 0) {
                if (a[j] == 102) { force = 1; }
                else if (a[j] == 114 || a[j] == 82) { recursive = 1; }
                else if (a[j] == 118) { verbose = 1; }
                else { eprint("rm: invalid option\n"); return(1); }
                j = j + 1;
            }
            i = i + 1;
        } else { first = i; break; }
    }
    if (first > argc) { first = argc; }
    if (first >= argc) {
        if (force == 1) { return(0); }
        eprint("rm: missing operand\n");
        return(1);
    }

    u64 rc = 0;
    while (first < argc) {
        u8* path = get_arg(argv, first);
        if (recursive == 1) {
            if (rm_recursive(path, force, verbose) != 0) { rc = 1; }
        } else {
            u64 r = rm_file(path, force, verbose);
            if (r == 2) {
                eprint("rm: cannot remove '"); eprint(path); eprint("': Is a directory\n");
                rc = 1;
            } else if (r != 0) { rc = 1; }
        }
        first = first + 1;
    }
    return(rc);
}