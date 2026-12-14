sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>

fn pad_num(u64 v, u64 width, u64 zero) {
    u8 d[24];
    u64 n = 0;
    u64 t = v;
    u64 pad = 0;
    if (t == 0) { d[0] = 48; n = 1; }
    while (t > 0) { d[n] = (u8)(48 + t % 10); n = n + 1; t = t / 10; }
    if (n < width) { pad = width - n; }
    while (pad > 0) {
        if (zero == 1) { print_char(48); } else { print_char(32); }
        pad = pad - 1;
    }
    while (n > 0) { n = n - 1; print_char(d[n]); }
}

fn sum_fd(u64 fd, u64 sysv, u8* name) -> u64 {
    u8 buf[32768];
    u64 cks = 0;
    u64 s = 0;
    u64 bytes = 0;
    u64 i = 0;
    u64 r = 0;
    u64 blocks = 0;
    i64 n = 0;
    while (1) {
        n = sys_read(fd, buf*adr, 32768);
        if (n <= 0) { break; }
        i = 0;
        while (i < (u64)n) {
            u8 b = buf[i];
            if (sysv == 1) { s = s + (u64)b; }
            else {
                cks = (cks >> 1) + ((cks & 1) << 15);
                cks = (cks + (u64)b) & 65535;
            }
            i = i + 1;
        }
        bytes = bytes + (u64)n;
    }
    if (sysv == 1) {
        r = (s & 65535) + ((s >> 16) & 65535);
        cks = ((r & 65535) + (r >> 16)) & 65535;
        blocks = (bytes + 511) / 512;
        pad_num(cks, 1, 0);
        print_char(32);
        pad_num(blocks, 1, 0);
        if (name != null) { print_char(32); print_string(name); }
        print_char(10);
    } else {
        blocks = (bytes + 1023) / 1024;
        pad_num(cks, 5, 1);
        print_char(32);
        pad_num(blocks, 5, 0);
        if (name != null) { print_char(32); print_string(name); }
        print_char(10);
    }
    return(0);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 sysv = 0;
    u64 i = 1;
    u64 first = argc;
    u64 rc = 0;
    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "-s") == 0 || strcmp(a, "--sysv") == 0) { sysv = 1; i = i + 1; continue; }
        if (strcmp(a, "-r") == 0 || strcmp(a, "--bsd") == 0) { sysv = 0; i = i + 1; continue; }
        if (strcmp(a, "--") == 0) { i = i + 1; first = i; break; }
        if (a[0] == 45 && a[1] != 0) { eprint("sum: unsupported option\n"); return(1); }
        first = i;
        break;
    }
    if (first >= argc) {
        rc = sum_fd(0, sysv, null);
        out_flush();
        return(rc);
    }
    while (first < argc) {
        u8* path = get_arg(argv, first);
        if (strcmp(path, "-") == 0) { rc = rc | sum_fd(0, sysv, null); }
        else {
            u64 fd = sys_open(path, O_RDONLY, 0);
            if (syscall_error(fd) == 1) {
                eprint("sum: ");
                eprint(path);
                eprint(": cannot open\n");
                rc = 1;
            } else {
                rc = rc | sum_fd(fd, sysv, path);
                sys_close(fd);
            }
        }
        first = first + 1;
    }
    out_flush();
    return(rc);
}
