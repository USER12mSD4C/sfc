sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <fileio>

fn fold_fd(u64 fd, u64 width) {
    FileReader r; file_reader_init(r*adr, fd);
    u8 line[65536];
    while (1) {
        i64 got = file_reader_next_line(r*adr, line*adr, 65536);
        if (got < 0) { break; }
        u64 len = (u64)got;
        if (width == 0) { out_write(line*adr, len); out_char(10); continue; }
        u64 i = 0;
        u64 col = 0;
        while (i < len) {
            out_char(line[i]);
            col = col + 1;
            if (col >= width) { out_char(10); col = 0; }
            i = i + 1;
        }
        out_char(10);
    }
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 width = 80;
    u64 i = 1;
    u64 first = argc;
    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "-w") == 0 && i + 1 < argc) { width = atoi(get_arg(argv, i + 1)); i = i + 2; continue; }
        if (a[0] == 45 && a[1] >= 48 && a[1] <= 57) { width = atoi(a + 1); i = i + 1; continue; }
        if (strcmp(a, "--") == 0) { i = i + 1; first = i; break; }
        first = i; break;
    }
    if (first >= argc) { fold_fd(0, width); out_flush(); return(0); }
    while (first < argc) {
        u8* path = get_arg(argv, first);
        u64 fd = sys_open(path, O_RDONLY, 0);
        if (syscall_error(fd) == 1) { eprint("fold: cannot open\n"); return(1); }
        fold_fd(fd, width); sys_close(fd);
        first = first + 1;
    }
    out_flush();
    return(0);
}
