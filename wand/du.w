sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <mem>
#import <path>

fn du_path(u8* path, u64 depth, u64 max_depth, u64 summarize) -> u64 {
    Stat st;
    if (path_lstat(path, st*adr) != 0) { eprint("du: cannot stat\n"); return(0); }
    u64 total = st.blocks * 512;
    u64 fmt = st.mode & S_IFMT;
    if (fmt == S_IFDIR) {
        u64 fd = sys_open(path, O_RDONLY | O_DIRECTORY, 0);
        if (syscall_error(fd) == 1) { return(total); }
        u8 buf[4096];
        while (1) {
            i64 nread = sys_getdents64(fd, buf*adr, 4096);
            if (nread <= 0) { break; }
            u64 bpos = 0;
            while (bpos < (u64)nread) {
                u8* entry = buf*adr + bpos;
                u16* p_reclen*i = entry + 16;
                u16 reclen = p_reclen;
                u8* name = entry + 19;
                if (strcmp(name, ".") != 0 && strcmp(name, "..") != 0) {
                    u64 plen = strlen(path);
                    u64 nlen = strlen(name);
                    u8* child = malloc(plen + 1 + nlen + 1);
                    memcpy(child, path, plen);
                    if (plen > 0 && path[plen - 1] != 47) { child[plen] = 47; memcpy(child + plen + 1, name, nlen + 1); }
                    else { memcpy(child + plen, name, nlen + 1); }
                    total = total + du_path(child, depth + 1, max_depth, summarize);
                }
                bpos = bpos + (u64)reclen;
            }
        }
        sys_close(fd);
    }
    if (summarize == 0 || depth == 0) {
        if (max_depth == 0xFFFFFFFF || depth <= max_depth) {
            out_num(total / 1024); out_char(9); out_str(path); out_char(10);
        }
    }
    return(total);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    mem_init(1073741824);
    u64 summarize = 0;
    u64 max_depth = 0xFFFFFFFF;
    u64 i = 1;
    u64 first = argc;
    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "--version") == 0) { print_string("du (sfc coreutils) 1.6.0\n"); out_flush(); return(0); }
        if (strcmp(a, "--help") == 0) { print_string("Usage: du [OPTION]... [FILE]...\nSummarize disk usage.\n\n  -s, --summarize  display only a total for each argument\n      --help     display this help and exit\n      --version  output version information and exit\n"); out_flush(); return(0); }
        if (strcmp(a, "-s") == 0) { summarize = 1; i = i + 1; continue; }
        if (strcmp(a, "--") == 0) { i = i + 1; first = i; break; }
        if (a[0] != 45) { first = i; break; }
        i = i + 1;
    }
    if (first >= argc) { du_path(".", 0, max_depth, summarize); out_flush(); return(0); }
    while (first < argc) {
        du_path(get_arg(argv, first), 0, max_depth, summarize);
        first = first + 1;
    }
    out_flush();
    return(0);
}
