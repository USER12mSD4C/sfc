sc.true

#import <syscall>
#import <io>
#import <args>
#import <string>

fn parse_duration(u8* s, u64* sec*o, u64* nsec*o) -> u64 {
    // supports integer, decimal, and suffix s/m/h/d
    u64 i = 0;
    u64 whole = 0;
    u64 frac = 0;
    u64 frac_div = 1;
    u64 seen_dot = 0;
    u64 seen_digit = 0;
    while (s[i] != 0) {
        u8 c = s[i];
        if (c >= 48) {
            if (c <= 57) {
                seen_digit = 1;
                u64 d = (u64)(c - 48);
                if (seen_dot == 0) {
                    whole = whole * 10 + d;
                } else {
                    if (frac_div < 1000000000) {
                        frac = frac * 10 + d;
                        frac_div = frac_div * 10;
                    }
                }
                i = i + 1;
                continue;
            }
        }
        if (c == 46) {
            if (seen_dot == 1) { return(0); }
            seen_dot = 1;
            i = i + 1;
            continue;
        }
        break;
    }
    if (seen_digit == 0) { return(0); }
    u64 mult = 1;
    if (s[i] == 115 || s[i] == 0) {
        mult = 1;
        if (s[i] == 115) { i = i + 1; }
    } else if (s[i] == 109) { mult = 60; i = i + 1; }
    else if (s[i] == 104) { mult = 3600; i = i + 1; }
    else if (s[i] == 100) { mult = 86400; i = i + 1; }
    else { return(0); }
    if (s[i] != 0) { return(0); }

    // nanos = frac / frac_div * 1_000_000_000
    u64 nanos = 0;
    if (frac_div > 1) {
        nanos = frac * (1000000000 / frac_div);
    }
    // multiply whole by mult, add nanos*mult
    u64 total_sec = whole * mult;
    u64 total_nsec = nanos * mult;
    total_sec = total_sec + total_nsec / 1000000000;
    total_nsec = total_nsec % 1000000000;
    sec = total_sec;
    nsec = total_nsec;
    return(1);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    if (argc < 2) {
        eprint("sleep: missing operand\n");
        return(1);
    }
    u64 i = 1;
    while (i < argc) {
        u8* a = get_arg(argv, i);
        u64 sec = 0;
        u64 nsec = 0;
        if (parse_duration(a, sec*adr, nsec*adr) == 0) {
            eprint("sleep: invalid time interval: ");
            eprint(a);
            eprint("\n");
            return(1);
        }
        u64 ts[2];
        ts[0] = sec;
        ts[1] = nsec;
        while (1) {
            u64 rem[2];
            rem[0] = 0;
            rem[1] = 0;
            u64 r = sys_nanosleep(ts*adr, rem*adr);
            if (syscall_error(r) == 0) { break; }
            u64 err = 0 - r;
            if (err == EINTR) {
                ts[0] = rem[0];
                ts[1] = rem[1];
                continue;
            }
            return(1);
        }
        i = i + 1;
    }
    return(0);
}