sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <mem>
#import <path>

fn name_match(u8* name, u8* pat) -> u64 {
    u64 ni = 0; u64 pi = 0;
    u64 star = 0xFFFFFFFF; u64 mpos = 0;
    while (name[ni] != 0) {
        if (pat[pi] == 63 || pat[pi] == name[ni]) { ni = ni + 1; pi = pi + 1; continue; }
        if (pat[pi] == 42) { star = pi; mpos = ni; pi = pi + 1; continue; }
        if (star != 0xFFFFFFFF) { pi = star + 1; mpos = mpos + 1; ni = mpos; continue; }
        return(0);
    }
    while (pat[pi] == 42) { pi = pi + 1; }
    if (pat[pi] == 0) { return(1); }
    return(0);
}

fn base_name(u8* path) -> u8* {
    u64 len = strlen(path);
    if (len == 0) { return(path); }
    u64 i = len;
    while (i > 0 && path[i - 1] == 47) { i = i - 1; }
    if (i == 0) { return(path); }
    u64 end = i;
    while (i > 0 && path[i - 1] != 47) { i = i - 1; }
    return(path + i);
}

fn find_walk(u8* path, u8* namepat, u8* typef, u64 maxdepth, u64 depth) {
    Stat st;
    if (path_lstat(path, st*adr) != 0) { return; }
    u64 fmt = st.mode & S_IFMT;

    u64 show = 1;
    if (namepat != null) {
        u8* base = base_name(path);
        if (name_match(base, namepat) == 0) { show = 0; }
    }
    if (typef != null) {
        u8 t = typef[0];
        if (t == 102 && fmt != S_IFREG) { show = 0; }
        if (t == 100 && fmt != S_IFDIR) { show = 0; }
        if (t == 108 && fmt != S_IFLNK) { show = 0; }
    }
    if (show == 1) { out_str(path); out_char(10); }

    if (fmt == S_IFDIR) {
        if (depth >= maxdepth) { return; }
        u64 fd = sys_open(path, O_RDONLY | O_DIRECTORY, 0);
        if (syscall_error(fd) == 1) { return; }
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
                    find_walk(child, namepat, typef, maxdepth, depth + 1);
                }
                bpos = bpos + (u64)reclen;
            }
        }
        sys_close(fd);
    }
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    mem_init(33554432);
    u64 i = 1;
    u8* root = ".";
    if (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "--version") == 0) { print_string("find (sfc coreutils) 1.6.0\n"); out_flush(); return(0); }
        if (strcmp(a, "--help") == 0) { print_string("Usage: find [PATH...] [EXPRESSION]\n\n  -name PATTERN   base of file name matches shell pattern\n  -type TYPE      file matches type (f/d/l)\n  -maxdepth N     descend at most N levels\n      --help      display this help and exit\n      --version   output version information and exit\n"); out_flush(); return(0); }
        if (a[0] != 45) { root = a; i = i + 1; }
    }
    u8* namepat = null;
    u8* typef = null;
    u64 maxdepth = 0xFFFFFFFF;
    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "-name") == 0 && i + 1 < argc) { namepat = get_arg(argv, i + 1); i = i + 2; continue; }
        if (strcmp(a, "-type") == 0 && i + 1 < argc) { typef = get_arg(argv, i + 1); i = i + 2; continue; }
        if (strcmp(a, "-maxdepth") == 0 && i + 1 < argc) { maxdepth = atoi(get_arg(argv, i + 1)); i = i + 2; continue; }
        i = i + 1;
    }
    find_walk(root, namepat, typef, maxdepth, 0);
    out_flush();
    return(0);
}
