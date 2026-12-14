sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <fileio>
#import <mem>

fn head_fd(u64 fd, u8* name, u64 nlines, u64* err*o) -> u64 {
    FileReader r;
    file_reader_init(r*adr, fd);
    u8 line[65536];
    u64 count = 0;
    while (count < nlines) {
        i64 n = file_reader_next_line(r*adr, line*adr, 65536);
        if (n < 0) { return(0); }
        // print line and newline
        u64 w = write_all(1, line*adr, (u64)n);
        if (w != 0) { err = w; return(1); }
        w = write_all(1, "\n", 1);
        if (w != 0) { err = w; return(1); }
        count = count + 1;
    }
    return(0);
}

fn head_bytes(u64 fd, u64 nbytes) -> u64 {
    u8 buf[65536];
    u64 left = nbytes;
    while (left > 0) {
        u64 want = 65536;
        if (want > left) { want = left; }
        i64 got = sys_read(fd, buf*adr, want);
        if (got < 0) { return(1); }
        if (got == 0) { return(0); }
        u64 w = write_all(1, buf*adr, (u64)got);
        if (w != 0) { return(w); }
        left = left - (u64)got;
    }
    return(0);
}

fn head_bytes_tail(u64 fd, u64 nbytes) -> u64 {
    u64 cap = 65536;
    u64 len = 0;
    u8* buf = null;
    mem_init(1048576);
    buf = malloc(cap);
    if (buf == null) { return(1); }
    while (1) {
        if (len + 32768 > cap) {
            u64 ncap = cap * 2;
            u8* nb = malloc(ncap);
            if (nb == null) { return(1); }
            u64 k = 0;
            while (k < len) { nb[k] = buf[k]; k = k + 1; }
            buf = nb;
            cap = ncap;
        }
        i64 n = sys_read(fd, buf + len, 32768);
        if (n < 0) { return(1); }
        if (n == 0) { break; }
        len = len + (u64)n;
    }
    u64 keep = len;
    if (nbytes < keep) { keep = keep - nbytes; } else { keep = 0; }
    u64 w = write_all(1, buf, keep);
    mfree(buf);
    return(w);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 nlines = 10;
    u64 byte_mode = 0;
    u64 nbytes = 0;
    u64 i = 1;
    u64 first_file = 0;

    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "-n") == 0) {
            if (i + 1 >= argc) { eprint("head: option requires an argument -- 'n'\n"); return(1); }
            i = i + 1;
            u64 v = 0;
            if (strtou64(get_arg(argv, i), v*adr) == 0) { eprint("head: invalid number of lines\n"); return(1); }
            nlines = v;
            i = i + 1;
        } else if (strcmp(a, "-c") == 0) {
            if (i + 1 >= argc) { eprint("head: option requires an argument -- 'c'\n"); return(1); }
            i = i + 1;
            u8* v = get_arg(argv, i);
            u64 n = 0;
            if (v[0] == 43) { if (strtou64(v + 1, n*adr) == 0) { eprint("head: invalid number of bytes\n"); return(1); } byte_mode = 1; }
            else if (v[0] == 45) { if (strtou64(v + 1, n*adr) == 0) { eprint("head: invalid number of bytes\n"); return(1); } byte_mode = 2; }
            else if (strtou64(v, n*adr) == 0) { eprint("head: invalid number of bytes\n"); return(1); }
            if (byte_mode == 0) { byte_mode = 1; }
            nbytes = n;
            i = i + 1;
        } else if (a[0] == 45 && a[1] == 99 && a[2] != 0) {
            u64 n = 0;
            if (strtou64(a + 2, n*adr) == 0) { eprint("head: invalid number of bytes\n"); return(1); }
            byte_mode = 1;
            nbytes = n;
            i = i + 1;
        } else if (a[0] == 45 && a[1] == 110 && a[2] == 0) {
            i = i + 1;
        } else if (a[0] == 45 && a[1] >= 48 && a[1] <= 57) {
            u64 v = 0;
            if (strtou64(a + 1, v*adr) == 1) { nlines = v; }
            i = i + 1;
        } else if (strcmp(a, "--") == 0) { i = i + 1; first_file = i; break; }
        else { first_file = i; break; }
    }
    if (first_file == 0) { first_file = i; }

    u64 rc = 0;
    if (first_file >= argc) {
        if (byte_mode == 1) {
            if (head_bytes(0, nbytes) != 0) { rc = 1; }
            return(rc);
        }
        if (byte_mode == 2) {
            if (head_bytes_tail(0, nbytes) != 0) { rc = 1; }
            return(rc);
        }
        u64 e = 0;
        head_fd(0, "-", nlines, e*adr);
        if (e != 0) { rc = 1; }
        return(rc);
    }

    u64 multi = 0;
    if (first_file + 1 < argc) { multi = 1; }
    u64 f = first_file;
    while (f < argc) {
        u8* path = get_arg(argv, f);
        if (multi == 1) {
            if (f > first_file) { print_char(10); }
            print_string("==> ");
            print_string(path);
            print_string(" <==\n");
        }
        u64 fd = 0;
        u8* name = path;
        if (strcmp(path, "-") == 0) { fd = 0; name = "standard input"; }
        else {
            fd = sys_open(path, O_RDONLY, 0);
            if (syscall_error(fd) == 1) {
                u64 err = 0 - fd;
                eprint("head: ");
                eprint(path);
                eprint(": ");
                eprint(strerror(err));
                eprint("\n");
                rc = 1;
                f = f + 1;
                continue;
            }
        }
        if (byte_mode == 1) {
            if (head_bytes(fd, nbytes) != 0) { rc = 1; }
        } else if (byte_mode == 2) {
            if (head_bytes_tail(fd, nbytes) != 0) { rc = 1; }
        } else {
            u64 e = 0;
            head_fd(fd, name, nlines, e*adr);
            if (e != 0) { rc = 1; }
        }
        if (fd != 0) { sys_close(fd); }
        f = f + 1;
    }
    return(rc);
}