sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <fileio>

fn make_name(u8* prefix, u64 idx, u8* out) {
    u64 plen = strlen(prefix);
    memcpy(out, prefix, plen);
    // suffix aa,ab...
    u64 a = idx / 26;
    u64 b = idx % 26;
    out[plen] = (u8)(97 + a);
    out[plen + 1] = (u8)(97 + b);
    out[plen + 2] = 0;
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 lines_per = 1000;
    u8* prefix = "x";
    u64 i = 1;
    u64 first = argc;
    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "-l") == 0 && i + 1 < argc) { lines_per = atoi(get_arg(argv, i + 1)); i = i + 2; continue; }
        if (a[0] == 45 && a[1] != 0 && a[1] != 45) { i = i + 1; continue; }
        first = i; break;
    }
    u8* infile = "-";
    if (first < argc) { infile = get_arg(argv, first); first = first + 1; }
    if (first < argc) { prefix = get_arg(argv, first); }

    u64 fd = 0;
    if (strcmp(infile, "-") != 0) {
        fd = sys_open(infile, O_RDONLY, 0);
        if (syscall_error(fd) == 1) { eprint("split: cannot open\n"); return(1); }
    }
    FileReader r; file_reader_init(r*adr, fd);
    u8 line[65536];
    u64 idx = 0;
    u64 lcount = 0;
    i64 outfd = -1;
    u8 name[4096];
    while (1) {
        i64 got = file_reader_next_line(r*adr, line*adr, 65536);
        if (got < 0) { break; }
        if (outfd < 0 || lcount >= lines_per) {
            if (outfd >= 0) { sys_close((u64)outfd); }
            make_name(prefix, idx, name*adr);
            idx = idx + 1;
            outfd = (i64)sys_open(name*adr, O_WRONLY | O_CREAT | O_TRUNC, 438);
            if (outfd < 0) { eprint("split: cannot create output\n"); return(1); }
            lcount = 0;
        }
        write_all((u64)outfd, line*adr, (u64)got);
        write_all((u64)outfd, "\n", 1);
        lcount = lcount + 1;
    }
    if (outfd >= 0) { sys_close((u64)outfd); }
    if (fd != 0) { sys_close(fd); }
    return(0);
}
