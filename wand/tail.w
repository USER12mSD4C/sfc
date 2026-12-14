sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <mem>

fn tail_fd(u64 fd, u8* name, u64 nlines, u64 bmode, u64 nbytes) -> u64 {
    // Read all into a growing buffer (arena) and print last nlines
    mem_init(4 * 1024 * 1024);
    u64 cap = 65536;
    u64 len = 0;
    u8* buf = (u8*)malloc(cap);
    if (buf == null) { eprint("tail: out of memory\n"); return(1); }

    while (1) {
        if (len + 32768 > cap) {
            u64 ncap = cap * 2;
            u8* nb = (u8*)malloc(ncap);
            if (nb == null) { eprint("tail: out of memory\n"); return(1); }
            memcpy(nb, buf, len);
            buf = nb;
            cap = ncap;
        }
        i64 n = sys_read(fd, buf + len, 32768);
        if (n == 0) { break; }
        if (n < 0) {
            u64 err = 0 - n;
            if (err == EINTR) { continue; }
            eprint("tail: "); eprint(name); eprint(": "); eprint(strerror(err)); eprint("\n");
            return(1);
        }
        len = len + (u64)n;
    }

    if (bmode != 0) {
        u64 start = 0;
        u64 end = len;
        if (bmode == 1) { if (nbytes < len) { start = len - nbytes; } }
        else if (bmode == 2) { if (nbytes < len) { end = len - nbytes; } }
        else {
            if (nbytes > 0) { start = nbytes - 1; }
            if (start > len) { start = len; }
        }
        write_all(1, buf + start, end - start);
        return(0);
    }

    if (nlines == 0) { return(0); }
    // count lines from end
    u64 i = len;
    u64 lines = 0;
    // if ends with newline, don't count trailing empty
    if (i > 0) {
        if (buf[i - 1] == 10) { i = i - 1; }
    }
    while (i > 0) {
        i = i - 1;
        if (buf[i] == 10) {
            lines = lines + 1;
            if (lines == nlines) {
                i = i + 1;
                write_all(1, buf + i, len - i);
                return(0);
            }
        }
    }
    // fewer than nlines
    write_all(1, buf, len);
    return(0);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 nlines = 10;
    u64 bmode = 0;
    u64 nbytes = 0;
    u64 i = 1;
    u64 first_file = 0;

    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "-c") == 0) {
            if (i + 1 >= argc) { eprint("tail: option requires an argument -- 'c'\n"); return(1); }
            i = i + 1;
            u8* v = get_arg(argv, i);
            u64 n = 0;
            u64 bm = 1;
            if (v[0] == 43) { bm = 3; if (strtou64(v + 1, n*adr) == 0) { eprint("tail: invalid number of bytes\n"); return(1); } }
            else if (v[0] == 45) { bm = 2; if (strtou64(v + 1, n*adr) == 0) { eprint("tail: invalid number of bytes\n"); return(1); } }
            else if (strtou64(v, n*adr) == 0) { eprint("tail: invalid number of bytes\n"); return(1); }
            bmode = bm;
            nbytes = n;
            i = i + 1;
        } else if (strcmp(a, "-n") == 0) {
            if (i + 1 >= argc) { eprint("tail: option requires an argument -- 'n'\n"); return(1); }
            i = i + 1;
            u64 v = 0;
            if (strtou64(get_arg(argv, i), v*adr) == 0) { eprint("tail: invalid number of lines\n"); return(1); }
            nlines = v;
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
        if (tail_fd(0, "-", nlines, bmode, nbytes) != 0) { rc = 1; }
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
                eprint("tail: "); eprint(path); eprint(": "); eprint(strerror(err)); eprint("\n");
                rc = 1; f = f + 1; continue;
            }
        }
        if (tail_fd(fd, name, nlines, bmode, nbytes) != 0) { rc = 1; }
        if (fd != 0) { sys_close(fd); }
        f = f + 1;
    }
    return(rc);
}