sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>

sect.timeout
    u8* av[64];
EOS

fn sleep_ms(u64 ms) {
    u64 ts[2];
    u64 rem[2];
    ts[0] = ms / 1000;
    ts[1] = (ms % 1000) * 1000000;
    while (1) {
        rem[0] = 0;
        rem[1] = 0;
        u64 r = sys_nanosleep(ts*adr, rem*adr);
        if (syscall_error(r) == 0) { return; }
        u64 err = 0 - r;
        if (err != EINTR) { return; }
        ts[0] = rem[0];
        ts[1] = rem[1];
    }
}

fn now_ms() -> u64 {
    u64 ts[2];
    ts[0] = 0;
    ts[1] = 0;
    sys_clock_gettime(1, ts*adr);
    return(mem_load_u64(ts*adr) * 1000 + mem_load_u64(ts*adr + 8) / 1000000);
}

fn parse_duration(u8* s) -> u64 {
    u64 v = 0;
    u64 frac = 0;
    u64 fdig = 0;
    u64 unit = 1000;
    u64 scale = 1;
    u64 i = 0;
    u64 k = 0;
    while (s[i] >= 48 && s[i] <= 57) { v = v * 10 + (u64)(s[i] - 48); i = i + 1; }
    if (s[i] == 46) {
        i = i + 1;
        while (s[i] >= 48 && s[i] <= 57) {
            frac = frac * 10 + (u64)(s[i] - 48);
            fdig = fdig + 1;
            i = i + 1;
        }
    }
    if (s[i] == 109) { unit = 60000; }
    else if (s[i] == 104) { unit = 3600000; }
    else if (s[i] == 100) { unit = 86400000; }
    k = 0;
    while (k < fdig) { scale = scale * 10; k = k + 1; }
    return(v * unit + frac * unit / scale);
}

fn sig_num(u8* s) -> u64 {
    if (strcmp(s, "TERM") == 0 || strcmp(s, "15") == 0) { return(15); }
    if (strcmp(s, "KILL") == 0 || strcmp(s, "9") == 0) { return(9); }
    if (strcmp(s, "INT") == 0 || strcmp(s, "2") == 0) { return(2); }
    if (strcmp(s, "HUP") == 0 || strcmp(s, "1") == 0) { return(1); }
    if (strcmp(s, "QUIT") == 0 || strcmp(s, "3") == 0) { return(3); }
    if (strcmp(s, "USR1") == 0 || strcmp(s, "10") == 0) { return(10); }
    if (strcmp(s, "USR2") == 0 || strcmp(s, "12") == 0) { return(12); }
    if (strcmp(s, "ALRM") == 0 || strcmp(s, "14") == 0) { return(14); }
    return(15);
}

fn has_slash(u8* s) -> u64 {
    u64 i = 0;
    while (s[i] != 0) {
        if (s[i] == 47) { return(1); }
        i = i + 1;
    }
    return(0);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 sig = 15;
    u64 kill_ms = 0;
    u64 have_kill = 0;
    u64 preserve = 0;
    u64 i = 1;
    u64 dur = 0;
    u64 cmd = 0;
    u64 pid = 0;
    i64 w = 0;
    u64 status = 0;
    u64 start = 0;
    u64 timed_out = 0;
    u64 rc = 0;
    u64 n = 0;
    u64 dl = 0;
    u64 executed = 0;
    u8* p = null;
    u8* cmd0 = null;
    u8 full[4096];

    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "--") == 0) { i = i + 1; break; }
        if ((strcmp(a, "-s") == 0 || strcmp(a, "--signal") == 0) && i + 1 < argc) {
            sig = sig_num(get_arg(argv, i + 1));
            i = i + 2;
            continue;
        }
        if ((strcmp(a, "-k") == 0 || strcmp(a, "--kill-after") == 0) && i + 1 < argc) {
            kill_ms = parse_duration(get_arg(argv, i + 1));
            have_kill = 1;
            i = i + 2;
            continue;
        }
        if (strcmp(a, "--preserve-status") == 0) { preserve = 1; i = i + 1; continue; }
        if (strcmp(a, "--foreground") == 0) { i = i + 1; continue; }
        if (strcmp(a, "-v") == 0 || strcmp(a, "--verbose") == 0) { i = i + 1; continue; }
        if (a[0] == 45 && a[1] != 0) { eprint("timeout: unsupported option\n"); return(125); }
        break;
    }
    if (i + 1 >= argc) { eprint("timeout: missing operand\n"); return(125); }
    dur = parse_duration(get_arg(argv, i));
    cmd = i + 1;

    pid = sys_fork();
    if (syscall_error(pid) == 1) { eprint("timeout: fork failed\n"); return(125); }
    if (pid == 0) {
        n = 0;
        while (n < 63 && cmd + n < argc) { timeout:av[n] = get_arg(argv, cmd + n); n = n + 1; }
        timeout:av[n] = null;
        cmd0 = timeout:av[0];
        if (cmd0 != null) {
            if (has_slash(cmd0) == 1) {
                sys_execve(cmd0, timeout:av*adr, (u8*)envp);
            } else {
                p = getenv(envp, "PATH");
                executed = 0;
                while (p != null && p[0] != 0 && executed == 0) {
                    dl = 0;
                    while (p[dl] != 0 && p[dl] != 58) { dl = dl + 1; }
                    u64 fl = 0;
                    while (fl < dl && fl < 4000) { full[fl] = p[fl]; fl = fl + 1; }
                    full[fl] = 47;
                    fl = fl + 1;
                    u64 cl = 0;
                    while (cmd0[cl] != 0 && fl < 4094) { full[fl] = cmd0[cl]; fl = fl + 1; cl = cl + 1; }
                    full[fl] = 0;
                    sys_execve(full*adr, timeout:av*adr, (u8*)envp);
                    p = p + dl;
                    if (p[0] == 58) { p = p + 1; }
                }
                sys_execve(cmd0, timeout:av*adr, (u8*)envp);
            }
        }
        sys_exit(127);
    }

    start = now_ms();
    while (1) {
        w = (i64)sys_wait4(pid, status*adr, 1, null);
        if (w == pid) { break; }
        if (now_ms() - start >= dur) { timed_out = 1; break; }
        sleep_ms(2);
    }
    if (timed_out == 1) {
        sys_kill(pid, sig);
        if (have_kill == 1) {
            u64 kstart = now_ms();
            while (1) {
                w = (i64)sys_wait4(pid, status*adr, 1, null);
                if (w == pid) { break; }
                if (now_ms() - kstart >= kill_ms) {
                    sys_kill(pid, 9);
                    sys_wait4(pid, status*adr, 0, null);
                    break;
                }
                sleep_ms(2);
            }
        } else {
            sys_wait4(pid, status*adr, 0, null);
        }
        if (preserve == 1) {
            if ((status & 127) == 0) { rc = (status >> 8) & 255; }
            else { rc = 128 + (status & 127); }
        } else if (sig == 9) {
            // GNU reports 128+SIGKILL when the command was SIGKILLed.
            rc = 137;
        } else {
            rc = 124;
        }
    } else {
        if ((status & 127) == 0) { rc = (status >> 8) & 255; }
        else { rc = 128 + (status & 127); }
    }
    out_flush();
    return(rc);
}
