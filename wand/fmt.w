sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <fileio>

fn flush_para(u8* para, u64 plen, u64 indent, u64 width) {
    u64 i = 0;
    u64 j = 0;
    u64 line_len = indent;
    u64 wl = 0;
    u64 k = 0;
    if (plen == 0) { return; }
    while (k < indent) { print_char(32); k = k + 1; }
    while (i < plen) {
        j = i;
        while (j < plen && para[j] != 32) { j = j + 1; }
        wl = j - i;
        if (line_len > indent && line_len + 1 + wl > width) {
            print_char(10);
            k = 0;
            while (k < indent) { print_char(32); k = k + 1; }
            line_len = indent;
        } else if (line_len > indent) {
            print_char(32);
            line_len = line_len + 1;
        }
        k = i;
        while (k < j) { print_char(para[k]); k = k + 1; }
        line_len = line_len + wl;
        i = j + 1;
    }
    print_char(10);
}

fn fmt_fd(u64 fd, u64 width, u64 split_only, u64 uniform) -> u64 {
    FileReader r;
    u8 line[65536];
    u8 para[65536];
    u64 plen = 0;
    u64 pindent = 0;
    u64 phave = 0;
    i64 got = 0;
    u64 len = 0;
    u64 indent = 0;
    u64 i = 0;
    u64 wstart = 0;
    u64 wl = 0;
    file_reader_init(r*adr, fd);
    while (1) {
        got = file_reader_next_line(r*adr, line*adr, 65536);
        if (got < 0) { break; }
        len = (u64)got;
        indent = 0;
        while (indent < len && (line[indent] == 32 || line[indent] == 9)) { indent = indent + 1; }
        if (indent == len) {
            flush_para(para*adr, plen, pindent, width);
            plen = 0;
            phave = 0;
            print_char(10);
            continue;
        }
        if (phave == 1 && (indent != pindent || split_only == 1)) {
            flush_para(para*adr, plen, pindent, width);
            plen = 0;
            phave = 0;
        }
        if (phave == 0) { pindent = indent; phave = 1; }
        i = indent;
        while (i < len) {
            while (i < len && (line[i] == 32 || line[i] == 9)) { i = i + 1; }
            if (i >= len) { break; }
            wstart = i;
            while (i < len && line[i] != 32 && line[i] != 9) { i = i + 1; }
            wl = i - wstart;
            if (plen + 1 + wl < 65536) {
                if (plen > 0) { para[plen] = 32; plen = plen + 1; }
                u64 k = wstart;
                while (k < i) { para[plen] = line[k]; plen = plen + 1; k = k + 1; }
            }
        }
    }
    flush_para(para*adr, plen, pindent, width);
    return(0);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 width = 75;
    u64 split_only = 0;
    u64 uniform = 0;
    u64 i = 1;
    u64 first = argc;
    u64 rc = 0;
    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "-w") == 0 && i + 1 < argc) { width = atoi(get_arg(argv, i + 1)); i = i + 2; continue; }
        if (strcmp(a, "-s") == 0 || strcmp(a, "--split-only") == 0) { split_only = 1; i = i + 1; continue; }
        if (strcmp(a, "-u") == 0 || strcmp(a, "--uniform-spacing") == 0) { uniform = 1; i = i + 1; continue; }
        if (strcmp(a, "-g") == 0 && i + 1 < argc) { i = i + 2; continue; }
        if (strcmp(a, "-p") == 0 && i + 1 < argc) { i = i + 2; continue; }
        if (strcmp(a, "--") == 0) { i = i + 1; first = i; break; }
        if (a[0] == 45 && a[1] != 0) { eprint("fmt: unsupported option\n"); return(1); }
        first = i;
        break;
    }
    if (width == 0) { width = 1; }
    if (first >= argc) {
        rc = fmt_fd(0, width, split_only, uniform);
        out_flush();
        return(rc);
    }
    while (first < argc) {
        u8* path = get_arg(argv, first);
        if (strcmp(path, "-") == 0) { rc = rc | fmt_fd(0, width, split_only, uniform); }
        else {
            u64 fd = sys_open(path, O_RDONLY, 0);
            if (syscall_error(fd) == 1) {
                eprint("fmt: ");
                eprint(path);
                eprint(": cannot open\n");
                rc = 1;
            } else {
                rc = rc | fmt_fd(fd, width, split_only, uniform);
                sys_close(fd);
            }
        }
        first = first + 1;
    }
    out_flush();
    return(rc);
}
