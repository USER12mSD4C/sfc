sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <fileio>

fn expand_fd(u64 fd, u64 tab) {
    u8 buf[32768];
    u64 col = 0;
    while (1) {
        i64 n = sys_read(fd, buf*adr, 32768);
        if (n <= 0) { break; }
        u64 i = 0; u64 nn = (u64)n;
        while (i < nn) {
            u8 c = buf[i];
            if (c == 9) {
                u64 spaces = tab - (col % tab);
                if (spaces == 0) { spaces = tab; }
                u64 s = 0; while (s < spaces) { out_char(32); s = s + 1; }
                col = col + spaces;
            } else {
                out_char(c);
                if (c == 10) { col = 0; } else { col = col + 1; }
            }
            i = i + 1;
        }
    }
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 tab = 8;
    u64 i = 1; u64 first = argc;
    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "-t") == 0 && i + 1 < argc) { tab = atoi(get_arg(argv, i + 1)); i = i + 2; continue; }
        if (strcmp(a, "--") == 0) { i = i + 1; first = i; break; }
        first = i; break;
    }
    if (first >= argc) { expand_fd(0, tab); out_flush(); return(0); }
    while (first < argc) {
        u8* path = get_arg(argv, first);
        u64 fd = sys_open(path, O_RDONLY, 0);
        if (syscall_error(fd) == 1) { eprint("expand: cannot open\n"); return(1); }
        expand_fd(fd, tab); sys_close(fd);
        first = first + 1;
    }
    out_flush();
    return(0);
}
