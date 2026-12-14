sc.true
// watchup - periodically run a command (Wand port, mirrors the former
// Rust sfc watchup behavior).

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <mem>

sect.watchup
    u8 cand[4096];
    u8 pfd[8];
EOS

fn rd32(u8* p, u64 off) -> u64 {
    return((u64)p[off] | (((u64)p[off + 1]) << 8) | (((u64)p[off + 2]) << 16) | (((u64)p[off + 3]) << 24));
}

fn exec_errno2(u64 r) -> u64 {
    if (syscall_error(r) == 0) {
        return(0);
    }
    return(0 - r);
}

fn child_exec_search(u8* cmd, u64 argc, u64 argv, u64 cmdidx, u64 envp, u64 epipe_w) {
    u8* path_env = null;
    u64 i = 0;
    u64 j = 0;
    u64 k = 0;
    u64 e = 0;
    u64 last_err = 2;
    u8 ebuf2[8];
    while (cmd[i] != 0) {
        if (cmd[i] == 47) {
            e = exec_errno2(sys_execve(cmd, (u8*)((u64)argv + cmdidx * 8), envp));
            if (e == 0) {
                sys_exit_group(0);
            }
            ebuf2[0] = (u8)(e & 255);
            ebuf2[1] = (u8)((e >> 8) & 255);
            ebuf2[2] = (u8)((e >> 16) & 255);
            ebuf2[3] = (u8)((e >> 24) & 255);
            ebuf2[4] = 0;
            ebuf2[5] = 0;
            ebuf2[6] = 0;
            ebuf2[7] = 0;
            sys_write(epipe_w, ebuf2*adr, 8);
            sys_exit_group(127);
        }
        i = i + 1;
    }
    path_env = getenv(envp, "PATH");
    if (path_env == null) {
        path_env = "/bin:/usr/bin";
    }
    i = 0;
    while (1) {
        j = i;
        while (path_env[j] != 0 && path_env[j] != 58) { j = j + 1; }
        k = 0;
        if (j == i) {
            while (cmd[k] != 0 && k < 4095) {
                watchup:cand[k] = cmd[k];
                k = k + 1;
            }
        } else {
            while (i + k < j && k < 4095) {
                watchup:cand[k] = path_env[i + k];
                k = k + 1;
            }
            if (k < 4095) {
                watchup:cand[k] = 47;
                k = k + 1;
            }
            while (cmd[k - (j - i) - 1] != 0 && k < 4095) {
                watchup:cand[k] = cmd[k - (j - i) - 1];
                k = k + 1;
            }
        }
        watchup:cand[k] = 0;
        e = exec_errno2(sys_execve(watchup:cand*adr, (u8*)((u64)argv + cmdidx * 8), envp));
        if (e == 0) {
            sys_exit_group(0);
        }
        last_err = e;
        if (path_env[j] == 0) {
            break;
        }
        i = j + 1;
    }
    ebuf2[0] = (u8)(last_err & 255);
    ebuf2[1] = (u8)((last_err >> 8) & 255);
    ebuf2[2] = (u8)((last_err >> 16) & 255);
    ebuf2[3] = (u8)((last_err >> 24) & 255);
    ebuf2[4] = 0;
    ebuf2[5] = 0;
    ebuf2[6] = 0;
    ebuf2[7] = 0;
    sys_write(epipe_w, ebuf2*adr, 8);
    sys_exit_group(127);
}

fn parse_u64_strict(u8* s, u64* out*o) -> u64 {
    u64 i = 0;
    u64 v = 0;
    if (s[i] == 43) {
        i = i + 1;
    }
    if (s[i] == 0) {
        return(0);
    }
    while (s[i] != 0) {
        if (s[i] < 48 || s[i] > 57) {
            return(0);
        }
        v = v * 10 + (u64)(s[i] - 48);
        i = i + 1;
    }
    out = v;
    return(1);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 interval = 2;
    u64 cmdidx = 1;
    u64 v = 0;
    u8* cmd = null;
    u64 i = 0;
    u8 nb[32];
    if (argc > 3) {
        u8* a0 = get_arg(argv, 1);
        if (strcmp(a0, "-n") == 0 || strcmp(a0, "--interval") == 0) {
            if (parse_u64_strict(get_arg(argv, 2), v*adr) == 1) {
                interval = v;
                cmdidx = 3;
            }
        }
    }
    if (cmdidx >= argc) {
        eprint("Usage: watch [-n <seconds>] <command> [args...]\n");
        return(1);
    }
    cmd = get_arg(argv, cmdidx);
    while (1) {
        u8 ebuf[8];
        u64 rfd = 0;
        u64 wfd = 0;
        u64 got = 0;
        u64 pid = 0;
        u32 status = 0;
        u64 ts[2];
        u64 rem[2];
        out_str("\033[2J\033[H");
        out_str("\033[1;38;2;203;166;247mEvery ");
        utoa(interval, nb*adr);
        out_str(nb*adr);
        out_str("s:\033[0m ");
        out_str(cmd);
        out_char(32);
        i = cmdidx + 1;
        while (i < argc) {
            if (i > cmdidx + 1) {
                out_char(32);
            }
            out_str(get_arg(argv, i));
            i = i + 1;
        }
        out_char(10);
        out_char(10);
        out_flush();
        if (syscall_error(sys_pipe2(watchup:pfd*adr, 524288)) == 1) {
            eprint("watch: failed to execute '");
            eprint(cmd);
            eprint("': ");
            eprint(strerror(12));
            eprint(" (os error 12)\n");
            return(1);
        }
        rfd = rd32(watchup:pfd*adr, 0);
        wfd = rd32(watchup:pfd*adr, 4);
        pid = sys_fork();
        if (pid == 0) {
            sys_close(rfd);
            child_exec_search(cmd, argc, argv, cmdidx, envp, wfd);
            sys_exit_group(127);
        }
        sys_close(wfd);
        got = sys_read(rfd, ebuf*adr, 8);
        sys_close(rfd);
        if (got == 8) {
            u64 ev = (u64)ebuf[0] | (((u64)ebuf[1]) << 8) | (((u64)ebuf[2]) << 16) | (((u64)ebuf[3]) << 24);
            eprint("watch: failed to execute '");
            eprint(cmd);
            eprint("': ");
            eprint(strerror(ev));
            eprint(" (os error ");
            utoa(ev, nb*adr);
            eprint(nb*adr);
            eprint(")\n");
            return(0);
        }
        ts[0] = interval;
        ts[1] = 0;
        rem[0] = 0;
        rem[1] = 0;
        sys_nanosleep(ts*adr, rem*adr);
    }
    return(0);
}
