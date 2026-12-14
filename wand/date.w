sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>

fn pad2(u64 v) {
    if (v < 10) { print_char(48); }
    print_number(v);
}

fn print_utc(i64 ts) {
    // simple UTC breakdown
    u64 t = (u64)ts;
    u64 secs = t % 86400;
    u64 days = t / 86400; // days since 1970-01-01
    u64 h = secs / 3600;
    u64 m = (secs % 3600) / 60;
    u64 s = secs % 60;

    // civil date from days (Howard Hinnant algorithm)
    u64 z = days + 719468;
    u64 era = z / 146097;
    u64 doe = z - era * 146097;
    u64 yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    u64 y = yoe + era * 400;
    u64 doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    u64 mp = (5 * doy + 2) / 153;
    u64 d = doy - (153 * mp + 2) / 5 + 1;
    u64 mo = mp + 3;
    if (mp >= 10) { mo = mp - 9; y = y + 1; }

    print_number(y); print_char(45); pad2(mo); print_char(45); pad2(d);
    print_char(32);
    pad2(h); print_char(58); pad2(m); print_char(58); pad2(s);
    print_string(" UTC\n");
}

fn print_tz(i64 ts, i64 off_sec, u8* label) {
    i64 t = ts + off_sec;
    u64 ut = (u64)t;
    u64 secs = ut % 86400;
    u64 days = ut / 86400;
    u64 h = secs / 3600;
    u64 m = (secs % 3600) / 60;
    u64 s = secs % 60;
    u64 z = days + 719468;
    u64 era = z / 146097;
    u64 doe = z - era * 146097;
    u64 yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    u64 y = yoe + era * 400;
    u64 doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    u64 mp = (5 * doy + 2) / 153;
    u64 d = doy - (153 * mp + 2) / 5 + 1;
    u64 mo = mp + 3;
    if (mp >= 10) { mo = mp - 9; y = y + 1; }
    print_number(y); print_char(45); pad2(mo); print_char(45); pad2(d);
    print_char(32);
    pad2(h); print_char(58); pad2(m); print_char(58); pad2(s);
    print_char(32); print_string(label); print_char(10);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 i = 1;
    u64 utc = 0;
    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "-u") == 0 || strcmp(a, "--utc") == 0 || strcmp(a, "--universal") == 0) { utc = 1; i = i + 1; continue; }
        if (strcmp(a, "--help") == 0) { print_string("Usage: date [-u] [+%s]\n"); return(0); }
        if (strcmp(a, "+%s") == 0) {
            u64 ts[2]; sys_gettimeofday(ts*adr, null);
            print_number(ts[0]); print_char(10);
            return(0);
        }
        i = i + 1;
    }

    u64 ts[2];
    u8 tzbuf[8];
    u64 k = 0;
    while (k < 8) { tzbuf[k] = 0; k = k + 1; }
    sys_gettimeofday(ts*adr, tzbuf*adr);
    i64 t = (i64)ts[0];
    if (utc == 1) {
        print_tz(t, 0, "UTC");
    } else {
        u32 west_u = (u32)tzbuf[0] | ((u32)tzbuf[1] << 8) | ((u32)tzbuf[2] << 16) | ((u32)tzbuf[3] << 24);
        i64 west = (i64)west_u;
        if (west >= 2147483648) { west = west - 4294967296; }
        i64 off = 0 - west * 60;
        print_tz(t, off, "LOCAL");
    }
    return(0);
}
