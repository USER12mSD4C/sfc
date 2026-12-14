sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>

sect.users
    u8 ubuf[1048576];
    u8 names[65536];
    u64 count = 0;
EOS

// Copy the ut_user field at p into the next slot of the names table.
fn add_name(u8* p) {
    u64 slot = users:count;
    u64 j = 0;
    if (slot >= 2048) { return; }
    while (j < 31 && p[j] != 0) {
        users:names[slot * 32 + j] = p[j];
        j = j + 1;
    }
    users:names[slot * 32 + j] = 0;
    users:count = users:count + 1;
}

fn sort_names() {
    u64 i = 1;
    u64 j = 0;
    u8 tmp[32];
    u64 k = 0;
    while (i < users:count) {
        j = i;
        while (j > 0) {
            u8* cur = users:names*adr + j * 32;
            u8* prev = users:names*adr + (j - 1) * 32;
            if (strcmp(cur, prev) >= 0) { break; }
            k = 0;
            while (k < 32) { tmp[k] = cur[k]; cur[k] = prev[k]; prev[k] = tmp[k]; k = k + 1; }
            j = j - 1;
        }
        i = i + 1;
    }
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 fd = sys_open("/var/run/utmp", O_RDONLY, 0);
    u64 n = 0;
    i64 r = 0;
    u64 rec = 0;
    u64 type = 0;
    u64 i = 0;
    if (syscall_error(fd) == 1) { fd = sys_open("/run/utmp", O_RDONLY, 0); }
    if (syscall_error(fd) == 0) {
        while (n < 1048576) {
            r = (i64)sys_read(fd, users:ubuf*adr + n, 1048576 - n);
            if (r <= 0) { break; }
            n = n + (u64)r;
        }
        sys_close(fd);
    }
    users:count = 0;
    while (rec + 384 <= n) {
        type = (u64)users:ubuf[rec] + ((u64)users:ubuf[rec + 1] << 8);
        if (type == 7) { add_name(users:ubuf*adr + rec + 44); }
        rec = rec + 384;
    }
    sort_names();
    while (i < users:count) {
        if (i > 0) { print_char(32); }
        print_string(users:names*adr + i * 32);
        i = i + 1;
    }
    print_char(10);
    return(0);
}
