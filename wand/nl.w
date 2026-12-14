sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <fileio>

fn nl_fd(u64 fd, u64* counter) {
    FileReader r;
    file_reader_init(r*adr, fd);
    u8 line[65536];
    while (1) {
        i64 got = file_reader_next_line(r*adr, line*adr, 65536);
        if (got < 0) { break; }
        u64 len = (u64)got;
        if (len == 0) {
            out_char(10);
        } else {
            u64 v = counter[0];
            u8 nb[32];
            utoa(v, nb*adr);
            u64 l = strlen(nb*adr);
            u64 pad = 0;
            if (l < 6) { pad = 6 - l; }
            while (pad > 0) { out_char(32); pad = pad - 1; }
            out_str(nb*adr);
            out_char(9);
            out_write(line*adr, len);
            out_char(10);
            counter[0] = v + 1;
        }
    }
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 n = 1;
    u64 i = 1;
    u64 first = argc;
    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "--") == 0) { i = i + 1; first = i; break; }
        if (a[0] != 45) { first = i; break; }
        i = i + 1;
    }
    if (first > argc) { first = argc; }
    if (first >= argc) { nl_fd(0, n*adr); out_flush(); return(0); }
    while (first < argc) {
        u8* path = get_arg(argv, first);
        u64 fd = sys_open(path, O_RDONLY, 0);
        if (syscall_error(fd) == 1) { eprint("nl: "); eprint(path); eprint(": open failed\n"); out_flush(); return(1); }
        nl_fd(fd, n*adr);
        sys_close(fd);
        first = first + 1;
    }
    out_flush();
    return(0);
}
