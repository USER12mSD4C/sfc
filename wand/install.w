sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <path>

fn parse_octal(u8* s) -> u64 {
    u64 v = 0;
    u64 i = 0;
    while (s[i] >= 48 && s[i] <= 55) { v = v * 8 + (u64)(s[i] - 48); i = i + 1; }
    return(v);
}

fn join_dest(u8* dir, u8* name, u8* out, u64 cap) -> u64 {
    u64 i = 0;
    u8* base = path_basename(name);
    while (dir[i] != 0 && i + 1 < cap) { out[i] = dir[i]; i = i + 1; }
    if (i > 0 && out[i - 1] != 47 && i + 1 < cap) { out[i] = 47; i = i + 1; }
    u64 j = 0;
    while (base[j] != 0 && i + 1 < cap) { out[i] = base[j]; i = i + 1; j = j + 1; }
    out[i] = 0;
    return(i);
}

fn mkdir_p(u8* path, u64 mode) -> u64 {
    u8 tmp[4096];
    u64 i = 0;
    u64 k = 1;
    while (path[i] != 0 && i < 4095) { tmp[i] = path[i]; i = i + 1; }
    tmp[i] = 0;
    while (k < i) {
        if (tmp[k] == 47) {
            tmp[k] = 0;
            sys_mkdir(tmp*adr, mode);
            tmp[k] = 47;
        }
        k = k + 1;
    }
    sys_mkdir(tmp*adr, mode);
    return(0);
}

fn copy_file(u8* src, u8* dst, u64 mode) -> u64 {
    u8 buf[32768];
    u64 sfd = sys_open(src, O_RDONLY, 0);
    if (syscall_error(sfd) == 1) { eprint("install: cannot open "); eprint(src); eprint("\n"); return(1); }
    u64 dfd = sys_open(dst, O_WRONLY | O_CREAT | O_TRUNC, 438);
    if (syscall_error(dfd) == 1) {
        eprint("install: cannot create "); eprint(dst); eprint("\n");
        sys_close(sfd);
        return(1);
    }
    while (1) {
        i64 n = sys_read(sfd, buf*adr, 32768);
        if (n < 0) { sys_close(sfd); sys_close(dfd); return(1); }
        if (n == 0) { break; }
        u64 w = write_all(dfd, buf*adr, (u64)n);
        if (w != 0) { sys_close(sfd); sys_close(dfd); return(1); }
    }
    sys_close(sfd);
    sys_close(dfd);
    u64 r = sys_chmod(dst, mode);
    if (syscall_error(r) == 1) { return(1); }
    return(0);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 dir_mode = 0;
    u64 mode = 493;
    u64 target_dir_set = 0;
    u64 verbose = 0;
    u64 i = 1;
    u64 first = argc;
    u64 rc = 0;
    u64 r = 0;
    u8* target_dir = null;
    u8* a = null;
    u8* dest = null;
    u8 dstbuf[4096];
    while (i < argc) {
        a = get_arg(argv, i);
        if (a[0] != 45 || a[1] == 0) { first = i; break; }
        if (strcmp(a, "--") == 0) { i = i + 1; first = i; break; }
        if (strcmp(a, "-d") == 0 || strcmp(a, "--directory") == 0) { dir_mode = 1; i = i + 1; continue; }
        if (strcmp(a, "-v") == 0 || strcmp(a, "--verbose") == 0) { verbose = 1; i = i + 1; continue; }
        if ((strcmp(a, "-m") == 0 || strcmp(a, "--mode") == 0) && i + 1 < argc) {
            mode = parse_octal(get_arg(argv, i + 1));
            i = i + 2;
            continue;
        }
        if ((strcmp(a, "-o") == 0 || strcmp(a, "--owner") == 0
             || strcmp(a, "-g") == 0 || strcmp(a, "--group") == 0) && i + 1 < argc) {
            i = i + 2;
            continue;
        }
        if ((strcmp(a, "-t") == 0 || strcmp(a, "--target-directory") == 0) && i + 1 < argc) {
            target_dir = get_arg(argv, i + 1);
            target_dir_set = 1;
            i = i + 2;
            continue;
        }
        if (strcmp(a, "-s") == 0 || strcmp(a, "--strip") == 0
            || strcmp(a, "-p") == 0 || strcmp(a, "--preserve-timestamps") == 0
            || strcmp(a, "-C") == 0 || strcmp(a, "--compare") == 0) {
            i = i + 1;
            continue;
        }
        eprint("install: unsupported option\n");
        return(1);
    }
    if (first >= argc && target_dir_set == 0) { eprint("install: missing operand\n"); return(1); }
    if (dir_mode == 1) {
        while (first < argc) {
            mkdir_p(get_arg(argv, first), mode);
            first = first + 1;
        }
        return(0);
    }
    if (target_dir_set == 1) {
        while (first < argc) {
            join_dest(target_dir, get_arg(argv, first), dstbuf*adr, 4096);
            rc = rc | copy_file(get_arg(argv, first), dstbuf*adr, mode);
            first = first + 1;
        }
        return(rc);
    }
    if (argc - first < 2) { eprint("install: missing destination\n"); return(1); }
    dest = get_arg(argv, argc - 1);
    if (argc - first > 2) {
        while (first < argc - 1) {
            join_dest(dest, get_arg(argv, first), dstbuf*adr, 4096);
            rc = rc | copy_file(get_arg(argv, first), dstbuf*adr, mode);
            first = first + 1;
        }
        return(rc);
    }
    return(copy_file(get_arg(argv, first), dest, mode));
}
