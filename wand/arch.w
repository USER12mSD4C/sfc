sc.true

#import <syscall>
#import <io>

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u8 buf[390];
    memset(buf*adr, 0, 390);
    u64 r = sys_uname(buf*adr);
    if (syscall_error(r) == 1) { eprint("arch: uname failed\n"); return(1); }
    print_string(buf*adr + 260);
    print_char(10);
    return(0);
}
