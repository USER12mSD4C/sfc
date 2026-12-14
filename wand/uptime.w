sc.true

#import <syscall>
#import <io>
#import <string>
#import <fileio>

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 fd = sys_open("/proc/uptime", O_RDONLY, 0);
    if (syscall_error(fd) == 1) { eprint("uptime: cannot read /proc/uptime\n"); return(1); }
    u8 buf[128];
    i64 n = sys_read(fd, buf*adr, 127);
    sys_close(fd);
    if (n <= 0) { return(1); }
    buf[n] = 0;
    // first field is seconds.fraction
    u64 secs = 0;
    u64 i = 0;
    while (buf[i] >= 48 && buf[i] <= 57) { secs = secs * 10 + (u64)(buf[i] - 48); i = i + 1; }
    u64 days = secs / 86400;
    u64 hrs = (secs % 86400) / 3600;
    u64 mins = (secs % 3600) / 60;
    print_string(" up ");
    if (days > 0) { print_number(days); print_string(" day(s), "); }
    print_number(hrs); print_char(58);
    if (mins < 10) { print_char(48); }
    print_number(mins);
    print_char(10);
    return(0);
}
