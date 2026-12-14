sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <path>

sect.shred
    u8 rbuf[65536];
    u8 zbuf[65536];
    u8 nbuf[4096];
    u8 cbuf[4096];
    u64 rfd = 0;
    u64 rsrc_open = 0;
    u8* rsrc = null;
    u64 npass = 3;
    u64 zero = 0;
    u64 verbose = 0;
    u64 exact = 0;
    u64 force = 0;
    u64 size_set = 0;
    u64 size_val = 0;
    u64 size_ok = 0;
    // 0 = keep, 1 = unlink, 2 = wipe, 3 = wipesync
    u64 remove_mode = 0;
EOS

fn is_digit(u8 c) -> u64 {
    if (c >= 48 && c <= 57) { return(1); }
    return(0);
}

fn parse_size(u8* s) -> u64 {
    u64 v = 0;
    u64 i = 0;
    u64 mul = 1;
    u64 shift = 0;
    shred:size_ok = 0;
    while (is_digit(s[i]) == 1) { v = v * 10 + (s[i] - 48); i = i + 1; }
    if (i == 0) { return(0); }
    if (s[i] != 0) {
        if (s[i] == 75 || s[i] == 107) { shift = 1; }
        else if (s[i] == 77 || s[i] == 109) { shift = 2; }
        else if (s[i] == 71 || s[i] == 103) { shift = 3; }
        else if (s[i] == 84 || s[i] == 116) { shift = 4; }
        else { return(0); }
        i = i + 1;
        if (s[i] == 66 || s[i] == 98) { i = i + 1; }
        if (s[i] == 105) { i = i + 1; }
        if (s[i] == 66) { i = i + 1; }
        if (s[i] != 0) { return(0); }
        while (shift > 0) { mul = mul * 1024; shift = shift - 1; }
    }
    shred:size_ok = 1;
    return(v * mul);
}

fn vpass(u8* name, u64 p, u64 total, u64 zero_pass) {
    eprint("shred: ");
    eprint(name);
    eprint(": pass ");
    eprint_number(p);
    eprint("/");
    eprint_number(total);
    if (zero_pass == 1) { eprint(" (000000)...\n"); } else { eprint(" (random)...\n"); }
}

fn open_rsrc() -> u64 {
    if (shred:rsrc_open == 1) { return(0); }
    shred:rfd = sys_open(shred:rsrc, O_RDONLY, 0);
    if (syscall_error(shred:rfd) == 1) {
        eprint("shred: ");
        eprint(shred:rsrc);
        eprint(": ");
        eprint(strerror(0 - shred:rfd));
        eprint("\n");
        return(1);
    }
    shred:rsrc_open = 1;
    return(0);
}

// 0 = ok, 1 = read error, 2 = end of file
fn fill_rand(u8* buf, u64 len) -> u64 {
    u64 off = 0;
    i64 n = 0;
    while (off < len) {
        n = (i64)sys_read(shred:rfd, buf + off, len - off);
        if (syscall_error((u64)n) == 1) { return(1); }
        if (n == 0) { return(2); }
        off = off + (u64)n;
    }
    return(0);
}

fn wipe_name(u8* name) {
    u64 len = strlen(name);
    u64 dirlen = 0;
    u64 i = 0;
    u64 l = 0;
    u8* cur = shred:cbuf*adr;
    while (i < len) {
        if (name[i] == 47) { dirlen = i + 1; }
        i = i + 1;
    }
    i = 0;
    while (i < len) { cur[i] = name[i]; i = i + 1; }
    cur[len] = 0;
    l = len - dirlen;
    while (l > 0) {
        i = 0;
        while (i < dirlen) { shred:nbuf[i] = cur[i]; i = i + 1; }
        while (i < dirlen + l) { shred:nbuf[i] = 48; i = i + 1; }
        shred:nbuf[i] = 0;
        if (sys_rename(cur, shred:nbuf*adr) != 0) { break; }
        if (shred:verbose == 1) {
            eprint("shred: ");
            eprint(cur);
            eprint(": renamed to ");
            eprint(shred:nbuf*adr);
            eprint("\n");
        }
        i = 0;
        while (shred:nbuf[i] != 0) { cur[i] = shred:nbuf[i]; i = i + 1; }
        cur[i] = 0;
        l = l - 1;
    }
}

fn shred_file(u8* name) -> u64 {
    Stat st;
    u64 fd = 0;
    u64 size = 0;
    u64 rounded = 0;
    u64 total = 0;
    u64 pass = 0;
    u64 off = 0;
    u64 want = 0;
    u64 r = 0;
    u64 rres = 0;
    u64 bsize = 4096;

    fd = sys_open(name, O_WRONLY | O_NOCTTY, 0);
    if (syscall_error(fd) == 1) {
        eprint("shred: ");
        eprint(name);
        eprint(": failed to open for writing: ");
        eprint(strerror(0 - fd));
        eprint("\n");
        return(1);
    }
    if (sys_fstat(fd, st*adr) == 0) {
        if (shred:size_set == 0) { size = st.size; }
        if (st.blksize > 0) { bsize = st.blksize; }
    }
    if (shred:size_set == 1) { size = shred:size_val; }
    rounded = size;
    if (shred:exact == 0 && shred:size_set == 0 && size > 0) {
        rounded = (size + bsize - 1) / bsize * bsize;
    }
    total = shred:npass + shred:zero;
    pass = 1;
    while (pass <= total) {
        if (shred:verbose == 1) { vpass(name, pass, total, pass > shred:npass); }
        sys_lseek(fd, 0, SEEK_SET);
        off = 0;
        while (off < rounded) {
            want = rounded - off;
            if (want > 65536) { want = 65536; }
            if (pass > shred:npass) {
                r = write_all(fd, shred:zbuf*adr, want);
                if (r != 0) {
                    eprint("shred: ");
                    eprint(name);
                    eprint(": write error\n");
                    sys_close(fd);
                    return(1);
                }
            } else {
                rres = fill_rand(shred:rbuf*adr, want);
                if (rres == 2) {
                    eprint("shred: '");
                    eprint(shred:rsrc);
                    eprint("': end of file\n");
                    sys_close(fd);
                    return(1);
                }
                if (rres == 1) {
                    eprint("shred: ");
                    eprint(name);
                    eprint(": read error\n");
                    sys_close(fd);
                    return(1);
                }
                r = write_all(fd, shred:rbuf*adr, want);
                if (r != 0) {
                    eprint("shred: ");
                    eprint(name);
                    eprint(": write error\n");
                    sys_close(fd);
                    return(1);
                }
            }
            off = off + want;
        }
        pass = pass + 1;
    }
    sys_fsync(fd);
    if (shred:remove_mode == 0) {
        sys_close(fd);
        return(0);
    }
    if (shred:verbose == 1) {
        eprint("shred: ");
        eprint(name);
        eprint(": removing\n");
    }
    sys_close(fd);
    fd = sys_open(name, O_WRONLY | O_TRUNC, 0);
    if (syscall_error(fd) == 0) { sys_close(fd); }
    if (shred:remove_mode == 1) {
        sys_unlink(name);
    } else {
        wipe_name(name);
        sys_unlink(shred:cbuf*adr);
    }
    if (shred:verbose == 1) {
        eprint("shred: ");
        eprint(name);
        eprint(": removed\n");
    }
    return(0);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 i = 1;
    u64 nfiles = 0;
    u64 rc = 0;
    u8* a = null;
    u8* files[4096];
    u64 j = 0;

    shred:rsrc = "/dev/urandom";
    while (i < argc) {
        a = get_arg(argv, i);
        if (strcmp(a, "--") == 0) { i = i + 1; while (i < argc) { if (nfiles < 4096) { files[nfiles] = get_arg(argv, i); nfiles = nfiles + 1; } i = i + 1; } break; }
        if (strcmp(a, "--help") == 0) { print_string("Usage: shred [OPTION]... FILE...\nOverwrite the specified FILE(s) repeatedly, in order to make it harder\nfor even very expensive hardware probing to recover the data.\n"); return(0); }
        if (strcmp(a, "--version") == 0) { print_string("shred (sfc wand coreutils) 1.0\n"); return(0); }
        if (strcmp(a, "-f") == 0 || strcmp(a, "--force") == 0) { shred:force = 1; i = i + 1; continue; }
        if (strcmp(a, "-v") == 0 || strcmp(a, "--verbose") == 0) { shred:verbose = 1; i = i + 1; continue; }
        if (strcmp(a, "-x") == 0 || strcmp(a, "--exact") == 0) { shred:exact = 1; i = i + 1; continue; }
        if (strcmp(a, "-z") == 0 || strcmp(a, "--zero") == 0) { shred:zero = 1; i = i + 1; continue; }
        if (strcmp(a, "-u") == 0) { shred:remove_mode = 3; i = i + 1; continue; }
        if (strcmp(a, "--remove") == 0) { shred:remove_mode = 3; i = i + 1; continue; }
        if (strncmp(a, "--remove=", 9) == 0) {
            a = a + 9;
            if (strcmp(a, "unlink") == 0) { shred:remove_mode = 1; }
            else if (strcmp(a, "wipe") == 0) { shred:remove_mode = 2; }
            else if (strcmp(a, "wipesync") == 0) { shred:remove_mode = 3; }
            else { eprint("shred: invalid argument for '--remove'\n"); return(1); }
            i = i + 1; continue;
        }
        if (strcmp(a, "-n") == 0 || strcmp(a, "--iterations") == 0) {
            i = i + 1;
            if (i >= argc) { eprint("shred: option requires an argument\n"); return(1); }
            a = get_arg(argv, i);
            shred:size_val = parse_size(a);
            if (shred:size_ok == 0) { eprint("shred: invalid number of passes\n"); return(1); }
            shred:npass = shred:size_val;
            shred:size_val = 0;
            i = i + 1; continue;
        }
        if (strncmp(a, "--iterations=", 13) == 0) {
            shred:npass = parse_size(a + 13);
            if (shred:size_ok == 0) { eprint("shred: invalid number of passes\n"); return(1); }
            i = i + 1; continue;
        }
        if (strcmp(a, "-s") == 0 || strcmp(a, "--size") == 0) {
            i = i + 1;
            if (i >= argc) { eprint("shred: option requires an argument\n"); return(1); }
            shred:size_val = parse_size(get_arg(argv, i));
            if (shred:size_ok == 0) { eprint("shred: invalid file size\n"); return(1); }
            shred:size_set = 1;
            i = i + 1; continue;
        }
        if (strncmp(a, "--size=", 7) == 0) {
            shred:size_val = parse_size(a + 7);
            if (shred:size_ok == 0) { eprint("shred: invalid file size\n"); return(1); }
            shred:size_set = 1;
            i = i + 1; continue;
        }
        if (strncmp(a, "--random-source=", 16) == 0) { shred:rsrc = a + 16; i = i + 1; continue; }
        if (a[0] == 45 && a[1] != 0) { eprint("shred: invalid option\n"); return(1); }
        if (nfiles < 4096) { files[nfiles] = a; nfiles = nfiles + 1; }
        i = i + 1;
    }
    if (nfiles == 0) {
        eprint("shred: missing file operand\n");
        eprint("Try 'shred --help' for more information.\n");
        return(1);
    }
    if (open_rsrc() != 0) { return(1); }
    j = 0;
    while (j < nfiles) {
        if (shred_file(files[j]) != 0) { rc = 1; }
        j = j + 1;
    }
    return(rc);
}
