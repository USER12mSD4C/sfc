sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <fileio>

fn unexpand_fd(u64 fd, u64 tab, u64 all) {
    u8 buf[32768];
    u64 col = 0;
    u64 spaces = 0;
    u64 at_lead = 1;
    while (1) {
        i64 n = sys_read(fd, buf*adr, 32768);
        if (n <= 0) { break; }
        u64 i = 0; u64 nn = (u64)n;
        while (i < nn) {
            u8 c = buf[i];
            if (c == 32) {
                spaces = spaces + 1; col = col + 1;
                if (tab > 0 && (col % tab) == 0 && (all == 1 || at_lead == 1)) { out_char(9); spaces = 0; }
            } else {
                while (spaces > 0) { out_char(32); spaces = spaces - 1; }
                out_char(c);
                if (c == 10) { col = 0; at_lead = 1; }
                else if (c == 9) { col = col + (tab - (col % tab)); }
                else { col = col + 1; at_lead = 0; }
            }
            i = i + 1;
        }
    }
    while (spaces > 0) { out_char(32); spaces = spaces - 1; }
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 tab = 8;
    u64 all = 0;
    u64 i = 1; u64 first = argc;
    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "-t") == 0 && i + 1 < argc) { tab = atoi(get_arg(argv, i + 1)); i = i + 2; continue; }
        if (strcmp(a, "-a") == 0 || strcmp(a, "--all") == 0) { all = 1; i = i + 1; continue; }
        if (strcmp(a, "--") == 0) { i = i + 1; first = i; break; }
        first = i; break;
    }
    if (first >= argc) { unexpand_fd(0, tab, all); out_flush(); return(0); }
    while (first < argc) {
        u8* path = get_arg(argv, first);
        u64 fd = sys_open(path, O_RDONLY, 0);
        if (syscall_error(fd) == 1) { eprint("unexpand: cannot open\n"); return(1); }
        unexpand_fd(fd, tab, all); sys_close(fd);
        first = first + 1;
    }
    out_flush();
    return(0);
}
