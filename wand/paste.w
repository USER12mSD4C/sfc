sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <fileio>
#import <mem>

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    mem_init(1048576);
    u8 delim = 9;
    u64 i = 1;
    u64 first = argc;
    u64 nfiles = 0;
    u64 f = 0;
    u64 f2 = 0;
    u64 any = 0;
    u64 got_any = 0;
    u64 stdin_stream = 0;
    u64 have_stdin = 0;
    i64 got = 0;
    u8* readers = null;
    u64* fds = null;
    u64* active = null;
    u64* stream = null;
    u64* lens = null;
    u64* rowptrs = null;
    u8 line[65536];

    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "-d") == 0 && i + 1 < argc) {
            u8* d = get_arg(argv, i + 1);
            delim = d[0];
            i = i + 2;
            continue;
        }
        if (strcmp(a, "--") == 0) { i = i + 1; first = i; break; }
        first = i;
        break;
    }
    if (first >= argc) { return(0); }
    nfiles = argc - first;
    readers = malloc(nfiles * 8208);
    fds = malloc(nfiles * 8);
    active = malloc(nfiles * 8);
    stream = malloc(nfiles * 8);
    lens = malloc(nfiles * 8);
    rowptrs = malloc(nfiles * 8);
    if (readers == null || fds == null || active == null || stream == null
        || lens == null || rowptrs == null) {
        eprint("paste: out of memory\n");
        return(1);
    }

    while (f < nfiles) {
        u8* path = get_arg(argv, first + f);
        if (strcmp(path, "-") == 0) {
            // Every "-" operand shares one stdin stream, so `paste - -`
            // consumes stdin line by line like GNU paste.
            fds[f] = 0;
            active[f] = 1;
            if (have_stdin == 0) {
                have_stdin = 1;
                stdin_stream = f;
                file_reader_init((FileReader*)(readers + f * 8208), 0);
            }
            stream[f] = stdin_stream;
        } else {
            u64 fd = sys_open(path, O_RDONLY, 0);
            if (syscall_error(fd) == 1) { eprint("paste: cannot open\n"); return(1); }
            fds[f] = fd;
            file_reader_init((FileReader*)(readers + f * 8208), fd);
            active[f] = 1;
            stream[f] = f;
        }
        f = f + 1;
    }

    while (1) {
        any = 0;
        f = 0;
        while (f < nfiles) { if (active[f] == 1) { any = 1; } f = f + 1; }
        if (any == 0) { break; }
        got_any = 0;
        f = 0;
        while (f < nfiles) {
            rowptrs[f] = 0;
            lens[f] = 0;
            if (active[f] == 1) {
                FileReader* rr = (FileReader*)(readers + stream[f] * 8208);
                got = file_reader_next_line(rr, line*adr, 65536);
                if (got < 0) {
                    // The shared stream is exhausted for every column on it.
                    f2 = 0;
                    while (f2 < nfiles) {
                        if (stream[f2] == stream[f]) { active[f2] = 0; }
                        f2 = f2 + 1;
                    }
                } else {
                    got_any = 1;
                    u8* cp = malloc((u64)got + 1);
                    if (cp == null) { eprint("paste: out of memory\n"); return(1); }
                    memcpy(cp, line*adr, (u64)got);
                    cp[got] = 0;
                    rowptrs[f] = (u64)cp;
                    lens[f] = (u64)got;
                }
            }
            f = f + 1;
        }
        any = 0;
        f = 0;
        while (f < nfiles) { if (active[f] == 1) { any = 1; } f = f + 1; }
        if (got_any == 0 && any == 0) { break; }
        f = 0;
        while (f < nfiles) {
            if (f > 0) { out_char(delim); }
            if (rowptrs[f] != 0) { out_write((u8*)rowptrs[f], lens[f]); }
            f = f + 1;
        }
        out_char(10);
    }

    f = 0;
    while (f < nfiles) { if (fds[f] != 0) { sys_close(fds[f]); } f = f + 1; }
    out_flush();
    return(0);
}
