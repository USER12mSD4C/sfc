sc.true

#import <syscall>
#import <io>
#import <args>
#import <string>

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    if (argc < 3) { eprint("mknod: usage: mknod NAME TYPE [MAJOR MINOR]\n"); return(1); }
    u8* path = get_arg(argv, 1);
    u8* typ = get_arg(argv, 2);
    u64 mode = 438;
    u64 dev = 0;
    if (strcmp(typ, "p") == 0) { mode = mode | S_IFIFO; }
    else if (strcmp(typ, "b") == 0) { mode = mode | S_IFBLK; }
    else if (strcmp(typ, "c") == 0 || strcmp(typ, "u") == 0) { mode = mode | S_IFCHR; }
    else { eprint("mknod: bad type\n"); return(1); }
    if (argc >= 5) {
        u64 maj = 0; u64 min = 0;
        strtou64(get_arg(argv, 3), maj*adr);
        strtou64(get_arg(argv, 4), min*adr);
        dev = (maj << 8) | min;
    }
    u64 r = sys_mknod(path, mode, dev);
    if (syscall_error(r) == 1) { eprint("mknod: failed\n"); return(1); }
    return(0);
}
