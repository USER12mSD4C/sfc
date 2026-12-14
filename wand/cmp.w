sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    if (argc < 3) { eprint("cmp: missing operand\n"); return(2); }
    u8* p1 = get_arg(argv, 1);
    u8* p2 = get_arg(argv, 2);
    u64 fd1 = sys_open(p1, O_RDONLY, 0);
    if (syscall_error(fd1) == 1) { eprint("cmp: cannot open\n"); return(2); }
    u64 fd2 = sys_open(p2, O_RDONLY, 0);
    if (syscall_error(fd2) == 1) { sys_close(fd1); eprint("cmp: cannot open\n"); return(2); }
    u8 b1[32768]; u8 b2[32768];
    u64 bytepos = 1;
    u64 line = 1;
    while (1) {
        i64 n1 = sys_read(fd1, b1*adr, 32768);
        i64 n2 = sys_read(fd2, b2*adr, 32768);
        if (n1 < 0 || n2 < 0) { sys_close(fd1); sys_close(fd2); return(2); }
        u64 u1 = (u64)n1; u64 u2 = (u64)n2;
        u64 m = u1; if (u2 < m) { m = u2; }
        u64 i = 0;
        while (i < m) {
            if (b1[i] != b2[i]) {
                out_str(p1); out_char(32); out_str(p2); out_str(" differ: byte ");
                out_num(bytepos + i); out_str(", line "); out_num(line); out_char(10);
                out_flush(); sys_close(fd1); sys_close(fd2); return(1);
            }
            if (b1[i] == 10) { line = line + 1; }
            i = i + 1;
        }
        bytepos = bytepos + m;
        if (u1 != u2) { out_flush(); sys_close(fd1); sys_close(fd2); return(1); }
        if (u1 == 0) { break; }
    }
    sys_close(fd1); sys_close(fd2);
    return(0);
}
