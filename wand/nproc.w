sc.true

#import <syscall>
#import <io>
#import <string>
#import <fileio>

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 fd = sys_open("/sys/devices/system/cpu/online", O_RDONLY, 0);
    if (syscall_error(fd) == 0) {
        u8 buf[256];
        i64 n = sys_read(fd, buf*adr, 255);
        sys_close(fd);
        if (n > 0) {
            buf[n] = 0;
            u64 i = 0;
            u64 count = 0;
            while (buf[i] != 0 && buf[i] != 10) {
                // parse ranges like 0-3,4,7-8
                u64 a = 0;
                while (buf[i] >= 48 && buf[i] <= 57) { a = a * 10 + (u64)(buf[i] - 48); i = i + 1; }
                u64 b = a;
                if (buf[i] == 45) {
                    i = i + 1;
                    b = 0;
                    while (buf[i] >= 48 && buf[i] <= 57) { b = b * 10 + (u64)(buf[i] - 48); i = i + 1; }
                }
                if (b >= a) { count = count + (b - a + 1); }
                if (buf[i] == 44) { i = i + 1; }
                else { break; }
            }
            if (count > 0) { out_num(count); out_char(10); out_flush(); return(0); }
        }
    }
    out_str("1\n");
    out_flush();
    return(0);
}
