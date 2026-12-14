sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <path>

fn copy_file(u8* src, u8* dst, u64 force) -> u64 {
    u64 in_fd = sys_open(src, O_RDONLY, 0);
    if (syscall_error(in_fd) == 1) {
        u64 err = 0 - in_fd;
        eprint("cp: cannot open '"); eprint(src); eprint("': "); eprint(strerror(err)); eprint("\n");
        return(1);
    }
    Stat st;
    sys_fstat(in_fd, st*adr);
    u64 mode = st.mode & 4095;

    u64 out_fd = sys_open(dst, O_WRONLY | O_CREAT | O_TRUNC, mode);
    if (syscall_error(out_fd) == 1) {
        if (force == 1) {
            sys_unlink(dst);
            out_fd = sys_open(dst, O_WRONLY | O_CREAT | O_TRUNC, mode);
        }
        if (syscall_error(out_fd) == 1) {
            u64 err = 0 - out_fd;
            eprint("cp: cannot create '"); eprint(dst); eprint("': "); eprint(strerror(err)); eprint("\n");
            sys_close(in_fd);
            return(1);
        }
    }

    u64 rc = 0;
    while (1) {
        i64 n = sys_sendfile(out_fd, in_fd, null, 1048576);
        if (syscall_error(n) == 1) {
            u64 err = 0 - n;
            if (err == EINVAL || err == ENOSYS) { break; } // fallback
            eprint("cp: error copying '"); eprint(src); eprint("': "); eprint(strerror(err)); eprint("\n");
            rc = 1;
            break;
        }
        if (n == 0) { sys_close(in_fd); sys_close(out_fd); return(rc); }
    }

    // fallback read/write
    u8 buf[32768];
    while (1) {
        i64 n = sys_read(in_fd, buf*adr, 32768);
        if (n == 0) { break; }
        if (n < 0) {
            u64 err = 0 - n;
            if (err == EINTR) { continue; }
            eprint("cp: error reading '"); eprint(src); eprint("': "); eprint(strerror(err)); eprint("\n");
            rc = 1; break;
        }
        u64 we = write_all(out_fd, buf*adr, (u64)n);
        if (we != 0) {
            eprint("cp: error writing '"); eprint(dst); eprint("': "); eprint(strerror(we)); eprint("\n");
            rc = 1; break;
        }
    }

    sys_close(in_fd);
    sys_close(out_fd);
    return(rc);
}

fn cp_recursive(u8* src, u8* dst, u64 force) -> u64 {
    Stat st;
    u64 sr = sys_lstat(src, st*adr);
    if (syscall_error(sr) == 1) {
        eprint("cp: cannot stat '"); eprint(src); eprint("'\n"); return(1);
    }
    u32 fmt = st.mode & S_IFMT;
    if (fmt == S_IFDIR) {
        u64 mr = sys_mkdir(dst, st.mode & 4095);
        if (syscall_error(mr) == 1) {
            u64 err = 0 - mr;
            if (err != EEXIST) {
                eprint("cp: cannot create directory '"); eprint(dst); eprint("': "); eprint(strerror(err)); eprint("\n");
                return(1);
            }
        }
        u64 fd = sys_open(src, O_RDONLY | O_DIRECTORY, 0);
        if (syscall_error(fd) == 1) {
            eprint("cp: cannot open directory '"); eprint(src); eprint("'\n"); return(1);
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
                u64 reclen = (u64)ent[16] + (u64)ent[17] * 256;
                u8* name = ent + 19;
                u64 is_dot = 0;
                if (name[0] == 46) {
                    if (name[1] == 0) { is_dot = 1; }
                    else if (name[1] == 46 && name[2] == 0) { is_dot = 1; }
                }
                if (is_dot == 0) {
                    u8 child_src[4096];
                    u8 child_dst[4096];
                    path_join(child_src*adr, src, name);
                    path_join(child_dst*adr, dst, name);
                    if (cp_recursive(child_src*adr, child_dst*adr, force) != 0) { rc = 1; }
                }
                pos = pos + reclen;
            }
        }
        sys_close(fd);
        return(rc);
    }
    if (fmt == S_IFLNK) {
        u8 lbuf[4096];
        u64 lr = sys_readlink(src, lbuf*adr, 4095);
        if (syscall_error(lr) == 1) { return(1); }
        lbuf[lr] = 0;
        sys_unlink(dst);
        u64 r = sys_symlink(lbuf*adr, dst);
        if (syscall_error(r) == 1) {
            u64 err = 0 - r;
            eprint("cp: cannot create symlink '"); eprint(dst); eprint("': "); eprint(strerror(err)); eprint("\n");
            return(1);
        }
        return(0);
    }
    return(copy_file(src, dst, force));
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 recursive = 0;
    u64 force = 0;
    u64 i = 1;
    u64 first = argc;

    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "-r") == 0 || strcmp(a, "-R") == 0 || strcmp(a, "--recursive") == 0) { recursive = 1; i = i + 1; }
        else if (strcmp(a, "-f") == 0 || strcmp(a, "--force") == 0) { force = 1; i = i + 1; }
        else if (strcmp(a, "-a") == 0 || strcmp(a, "--archive") == 0) { recursive = 1; i = i + 1; }
        else if (strcmp(a, "-rf") == 0 || strcmp(a, "-fr") == 0) { recursive = 1; force = 1; i = i + 1; }
        else if (strcmp(a, "--") == 0) { i = i + 1; first = i; break; }
        else if (a[0] == 45 && a[1] != 0 && a[1] != 45) {
            u64 j = 1;
            while (a[j] != 0) {
                if (a[j] == 114 || a[j] == 82) { recursive = 1; }
                else if (a[j] == 102) { force = 1; }
                else if (a[j] == 97) { recursive = 1; }
                else { eprint("cp: invalid option\n"); return(1); }
                j = j + 1;
            }
            i = i + 1;
        } else { first = i; break; }
    }
    if (first > argc) { first = argc; }
    u64 n = 0;
    if (argc > first) { n = argc - first; }
    if (n < 2) { eprint("cp: missing file operand\n"); return(1); }

    u8* dest = get_arg(argv, argc - 1);
    u64 dest_is_dir = path_is_dir(dest);

    if (n > 2 && dest_is_dir == 0) {
        eprint("cp: target '"); eprint(dest); eprint("' is not a directory\n");
        return(1);
    }

    u64 rc = 0;
    u64 f = first;
    while (f < argc - 1) {
        u8* src = get_arg(argv, f);
        u8 target[4096];
        u8* dst = dest;
        if (dest_is_dir == 1 || n > 2) {
            path_join(target*adr, dest, path_basename(src));
            dst = target*adr;
        }

        u64 ok = 0;
        if (recursive == 1) {
            if (cp_recursive(src, dst, force) == 0) { ok = 1; }
        } else {
            if (path_is_dir(src) == 1) {
                eprint("cp: -r not specified; omitting directory '"); eprint(src); eprint("'\n");
            } else {
                if (copy_file(src, dst, force) == 0) { ok = 1; }
            }
        }
        if (ok == 0) { rc = 1; }
        f = f + 1;
    }
    return(rc);
}