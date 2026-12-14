sc.true

#import <syscall>
#import <io>
#import <args>

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    if (argc != 2) { eprint("unlink: usage: unlink FILE\n"); return(1); }
    u64 r = sys_unlink(get_arg(argv, 1));
    if (syscall_error(r) == 1) { eprint("unlink: failed\n"); return(1); }
    return(0);
}
