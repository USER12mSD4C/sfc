sc.true

#import <syscall>
#import <io>

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u8 buf[4096];
    u64 r = sys_getcwd(buf*adr, 4096);
    if (syscall_error(r) == 1) {
        eprint("pwd: getcwd failed\n");
        return(1);
    }
    print_string(buf*adr);
    print_char(10);
    return(0);
}