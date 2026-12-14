sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <path>

fn mv_one(u8* src, u8* dst, u64 force) -> u64 {
    u64 r = sys_rename(src, dst);
    if (syscall_error(r) == 0) { return(0); }
    u64 err = 0 - r;
    if (err != EXDEV) {
        eprint("mv: cannot move '"); eprint(src); eprint("' to '"); eprint(dst); eprint("': "); eprint(strerror(err)); eprint("\n");
        return(1);
    }

    // cross-device: copy then unlink
    Stat st;
    u64 sr = sys_lstat(src, st*adr);
    if (syscall_error(sr) == 1) {
        eprint("mv: cannot stat '"); eprint(src); eprint("'\n");
        return(1);
    }
    u32 fmt = st.mode & S_IFMT;
    if (fmt == S_IFDIR) {
        eprint("mv: cannot move directory across devices: '"); eprint(src); eprint("'\n");
        return(1);
    }

    if (fmt == S_IFLNK) {
        u8 lbuf[4096];
        u64 lr = sys_readlink(src, lbuf*adr, 4095);
        if (syscall_error(lr) == 1) { return(1); }
        lbuf[lr] = 0;
        if (force == 1) { sys_unlink(dst); }
        u64 lr2 = sys_symlink(lbuf*adr, dst);
        if (syscall_error(lr2) == 1) { return(1); }
        sys_unlink(src);
        return(0);
    }

    u64 in_fd = sys_open(src, O_RDONLY, 0);
    if (syscall_error(in_fd) == 1) { return(1); }
    u64 mode = st.mode & 4095;
    if (force == 1) { sys_unlink(dst); }
    u64 out_fd = sys_open(dst, O_WRONLY | O_CREAT | O_TRUNC, mode);
    if (syscall_error(out_fd) == 1) {
        sys_close(in_fd);
        eprint("mv: cannot create '"); eprint(dst); eprint("': "); eprint(strerror(0 - out_fd)); eprint("\n");
        return(1);
    }

    u8 buf[32768];
    u64 rc = 0;
    while (1) {
        i64 n = sys_read(in_fd, buf*adr, 32768);
        if (n == 0) { break; }
        if (n < 0) {
            u64 e = 0 - n;
            if (e == EINTR) { continue; }
            rc = 1; break;
        }
        u64 we = write_all(out_fd, buf*adr, (u64)n);
        if (we != 0) { rc = 1; break; }
    }
    sys_close(in_fd);
    sys_close(out_fd);
    if (rc == 0) { sys_unlink(src); }
    return(rc);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 force = 0;
    u64 i = 1;
    u64 first = argc;

    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "-f") == 0 || strcmp(a, "--force") == 0) { force = 1; i = i + 1; }
        else if (strcmp(a, "--") == 0) { i = i + 1; first = i; break; }
        else if (a[0] == 45 && a[1] != 0 && a[1] != 45) {
            u64 j = 1;
            while (a[j] != 0) {
                if (a[j] == 102) { force = 1; }
                else { eprint("mv: invalid option\n"); return(1); }
                j = j + 1;
            }
            i = i + 1;
        } else { first = i; break; }
    }
    if (first > argc) { first = argc; }
    u64 n = 0;
    if (argc > first) { n = argc - first; }
    if (n < 2) { eprint("mv: missing file operand\n"); return(1); }

    u8* dest = get_arg(argv, argc - 1);
    u64 dest_is_dir = path_is_dir(dest);
    if (n > 2 && dest_is_dir == 0) {
        eprint("mv: target '"); eprint(dest); eprint("' is not a directory\n");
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
        if (mv_one(src, dst, force) != 0) { rc = 1; }
        f = f + 1;
    }
    return(rc);
}
