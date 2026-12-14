sc.true
// pinky - list logged-in users (Wand port, mirrors the former Rust sfc
// pinky: header + USER_PROCESS utmp entries with GECOS real names).

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <fileio>
#import <mem>

fn pad_field(u8* s, u64 width) {
    u64 n = strlen(s);
    out_str(s);
    while (n < width) {
        out_char(32);
        n = n + 1;
    }
}

fn lookup_gecos(u8* user, u8* buf) {
    u64 fd = sys_open("/etc/passwd", O_RDONLY, 0);
    FileReader r;
    u8 line[1024];
    u64 i = 0;
    buf[0] = 0;
    buf[1] = 63;
    buf[2] = 63;
    buf[3] = 63;
    buf[4] = 0;
    if (syscall_error(fd) == 1) {
        return;
    }
    file_reader_init(r*adr, fd);
    while (file_reader_next_line(r*adr, line*adr, 1024) >= 0) {
        u64 field = 0;
        u64 fstart = 0;
        u64 name_ok = 0;
        i = 0;
        while (1) {
            u8 c = line[i];
            if (c == 58 || c == 0) {
                if (field == 0) {
                    u64 ln = i - fstart;
                    if (ln == strlen(user)) {
                        u64 k = 0;
                        name_ok = 1;
                        while (k < ln) {
                            if (line[fstart + k] != user[k]) {
                                name_ok = 0;
                            }
                            k = k + 1;
                        }
                    }
                }
                if (field == 4 && name_ok == 1) {
                    u64 k = fstart;
                    u64 o = 0;
                    while (line[k] != 0 && line[k] != 44 && line[k] != 58 && o < 250) {
                        buf[o] = line[k];
                        o = o + 1;
                        k = k + 1;
                    }
                    buf[o] = 0;
                    sys_close(fd);
                    return;
                }
                if (c == 0) {
                    break;
                }
                field = field + 1;
                fstart = i + 1;
            }
            i = i + 1;
        }
    }
    sys_close(fd);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u8* buf = malloc(700000);
    u64 n = 0;
    u64 fd = 0;
    u64 rec = 0;
    if (buf == null) {
        return(1);
    }
    pad_field("Login", 12);
    out_char(32);
    pad_field("Name", 20);
    out_char(32);
    pad_field("TTY", 10);
    out_char(32);
    pad_field("Idle", 10);
    out_char(10);
    fd = sys_open("/var/run/utmp", O_RDONLY, 0);
    if (syscall_error(fd) == 1) {
        fd = sys_open("/run/utmp", O_RDONLY, 0);
    }
    if (syscall_error(fd) == 1) {
        out_flush();
        return(0);
    }
    while (n < 700000) {
        u64 got = sys_read(fd, buf + n, 700000 - n);
        if (got == 0 || syscall_error(got) == 1) {
            break;
        }
        n = n + got;
    }
    sys_close(fd);
    while (rec + 384 <= n) {
        u64 type = (u64)buf[rec] | (((u64)buf[rec + 1]) << 8);
        if (type == 7) {
            u8 user[64];
            u8 line[64];
            u8 real[256];
            u64 k = 0;
            while (k < 32 && buf[rec + 44 + k] != 0) {
                user[k] = buf[rec + 44 + k];
                k = k + 1;
            }
            user[k] = 0;
            k = 0;
            while (k < 32 && buf[rec + 8 + k] != 0) {
                line[k] = buf[rec + 8 + k];
                k = k + 1;
            }
            line[k] = 0;
            if (user[0] != 0) {
                lookup_gecos(user*adr, real*adr);
                pad_field(user*adr, 12);
                out_char(32);
                pad_field(real*adr, 20);
                out_char(32);
                pad_field(line*adr, 10);
                out_char(32);
                pad_field("no", 10);
                out_char(10);
            }
        }
        rec = rec + 384;
    }
    out_flush();
    return(0);
}
