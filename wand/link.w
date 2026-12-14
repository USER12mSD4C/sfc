sc.true

#import <syscall>
#import <io>
#import <args>

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    if (argc != 3) { eprint("link: usage: link FILE1 FILE2\n"); return(1); }
    u64 r = sys_link(get_arg(argv, 1), get_arg(argv, 2));
    if (syscall_error(r) == 1) { eprint("link: failed\n"); return(1); }
    return(0);
}
