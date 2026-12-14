sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <fileio>
#import <mem>

fn tac_fd(u64 fd) {
    FileReader r; file_reader_init(r*adr, fd);
    u8 line[65536];
    u64 cap = 1024;
    u64 n = 0;
    u64* lines = malloc(cap * 8);
    while (1) {
        i64 got = file_reader_next_line(r*adr, line*adr, 65536);
        if (got < 0) { break; }
        u64 len = (u64)got;
        u8* copy = malloc(len + 2);
        memcpy(copy, line*adr, len);
        copy[len] = 10; copy[len + 1] = 0;
        if (n >= cap) {
            u64 ncap = cap * 2;
            u64* nl = malloc(ncap * 8);
            memcpy(nl, lines, cap * 8);
            lines = nl; cap = ncap;
        }
        lines[n] = (u64)copy;
        n = n + 1;
    }
    i64 i = (i64)n - 1;
    while (i >= 0) {
        out_str((u8*)lines[i]);
        i = i - 1;
    }
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    mem_init(4194304);
    if (argc < 2) { tac_fd(0); out_flush(); return(0); }
    u64 i = 1;
    while (i < argc) {
        u8* path = get_arg(argv, i);
        u64 fd = sys_open(path, O_RDONLY, 0);
        if (syscall_error(fd) == 1) { eprint("tac: cannot open\n"); return(1); }
        tac_fd(fd); sys_close(fd);
        i = i + 1;
    }
    out_flush();
    return(0);
}
