sc.true

#import <syscall>
#import <io>
#import <args>

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    if (argc > 1) {
        u64 i = 1;
        u64 rc = 0;
        while (i < argc) {
            u8* path = get_arg(argv, i);
            u64 fd = sys_open(path, O_RDONLY, 0);
            if (syscall_error(fd) == 1) { eprint("sync: open failed\n"); rc = 1; i = i + 1; continue; }
            u64 r = sys_fsync(fd);
            sys_close(fd);
            if (syscall_error(r) == 1) { eprint("sync: fsync failed\n"); rc = 1; }
            i = i + 1;
        }
        return(rc);
    }
    sys_sync();
    return(0);
}
