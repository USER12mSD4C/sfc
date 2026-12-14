sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <fileio>

fn rev_fd(u64 fd) {
    FileReader r; file_reader_init(r*adr, fd);
    u8 line[65536];
    while (1) {
        i64 got = file_reader_next_line(r*adr, line*adr, 65536);
        if (got < 0) { break; }
        i64 i = (i64)got - 1;
        while (i >= 0) { out_char(line[i]); i = i - 1; }
        out_char(10);
    }
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    if (argc < 2) { rev_fd(0); out_flush(); return(0); }
    u64 i = 1;
    while (i < argc) {
        u8* path = get_arg(argv, i);
        u64 fd = sys_open(path, O_RDONLY, 0);
        if (syscall_error(fd) == 1) { eprint("rev: cannot open\n"); return(1); }
        rev_fd(fd); sys_close(fd);
        i = i + 1;
    }
    out_flush();
    return(0);
}
