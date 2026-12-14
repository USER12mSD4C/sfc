sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <path>

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 size = 0;
    u64 has_ref = 0;
    u8* ref = null;
    u64 i = 1;
    u8* path = null;
    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "-s") == 0 && i + 1 < argc) {
            u8* s = get_arg(argv, i + 1);
            strtou64(s, size*adr);
            i = i + 2; continue;
        }
        if (strcmp(a, "-r") == 0 && i + 1 < argc) {
            ref = get_arg(argv, i + 1); has_ref = 1;
            i = i + 2; continue;
        }
        if (strcmp(a, "--") == 0) { i = i + 1; if (i < argc) { path = get_arg(argv, i); } break; }
        if (a[0] == 45 && a[1] != 0) { i = i + 1; continue; }
        path = a; i = i + 1;
    }
    if (path == null) { eprint("truncate: missing file operand\n"); return(1); }
    if (has_ref == 1) {
        Stat st;
        if (path_stat(ref, st*adr) != 0) { eprint("truncate: cannot stat ref\n"); return(1); }
        size = st.size;
    }
    u64 fd = sys_open(path, O_WRONLY | O_CREAT, 438);
    if (syscall_error(fd) == 1) { eprint("truncate: cannot open\n"); return(1); }
    u64 r = sys_ftruncate(fd, size);
    sys_close(fd);
    if (syscall_error(r) == 1) { eprint("truncate: failed\n"); return(1); }
    return(0);
}
