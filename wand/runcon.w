sc.true
// runcon - run a command in the given SELinux context (accepted and
// ignored when SELinux is unavailable, like the former Rust version).

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <mem>

sect.runcon
    u8 cand[4096];
    u8 pfd[8];
EOS

fn print_help() {
    print_string("Usage: runcon [CONTEXT] COMMAND [ARG]...\nRun COMMAND in the given SELinux context.\n\nThe context is accepted and ignored when SELinux is unavailable.\n\n-c, --compute      compute the process transition (no-op here)\n--help     display this help and exit\n--version  output version information and exit\n");
}

fn looks_like_context(u8* s) -> u64 {
    u64 colons = 0;
    u64 seglen = 0;
    u64 i = 0;
    while (s[i] != 0) {
        if (s[i] == 58) {
            if (seglen == 0) {
                return(0);
            }
            colons = colons + 1;
            seglen = 0;
        } else {
            seglen = seglen + 1;
        }
        i = i + 1;
    }
    if (seglen == 0) {
        return(0);
    }
    if (colons >= 2) {
        return(1);
    }
    return(0);
}

fn rd32(u8* p, u64 off) -> u64 {
    return((u64)p[off] | (((u64)p[off + 1]) << 8) | (((u64)p[off + 2]) << 16) | (((u64)p[off + 3]) << 24));
}

fn exec_errno2(u64 r) -> u64 {
    if (syscall_error(r) == 0) {
        return(0);
    }
    return(0 - r);
}

// Child-side execvp: tries PATH candidates; on total failure writes the
// errno to epipe (u64) and exits 127. Never returns on success.
fn child_exec(u8* cmd, u64 argc, u64 argv, u64 cmdidx, u64 envp, u64 epipe_w) {
    u8* path_env = null;
    u64 i = 0;
    u64 j = 0;
    u64 k = 0;
    u64 e = 0;
    u64 saw_eacces = 0;
    u64 last_err = 2;
    u64 has_slash = 0;
    u8* fb[1056];
    u8 ebuf2[8];
    u64 i2 = 0;
    u64 ev = 0;
    u64 tt = 0;
    while (cmd[i] != 0) {
        if (cmd[i] == 47) { has_slash = 1; }
        i = i + 1;
    }
    if (has_slash == 1) {
        e = exec_errno2(sys_execve(cmd, (u8*)((u64)argv + cmdidx * 8), envp));
        if (e == 8) {
            fb[0] = "/bin/sh";
            fb[1] = cmd;
            k = 2;
            i = cmdidx + 1;
            while (i < argc && k < 1055) {
                fb[k] = get_arg(argv, i);
                k = k + 1;
                i = i + 1;
            }
            fb[k] = null;
            e = exec_errno2(sys_execve("/bin/sh", fb*adr, envp));
        }
        if (e == 0) {
            sys_exit_group(0);
        }
        ev = e;
        tt = 0;
        while (tt < 8) {
            ebuf2[tt] = (u8)(ev & 255);
            ev = ev >> 8;
            tt = tt + 1;
        }
        sys_write(epipe_w, ebuf2*adr, 8);
        sys_exit_group(127);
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
                runcon:cand[k] = cmd[k];
                k = k + 1;
            }
        } else {
            while (i + k < j && k < 4095) {
                runcon:cand[k] = path_env[i + k];
                k = k + 1;
            }
            if (k < 4095) {
                runcon:cand[k] = 47;
                k = k + 1;
            }
            while (cmd[k - (j - i) - 1] != 0 && k < 4095) {
                runcon:cand[k] = cmd[k - (j - i) - 1];
                k = k + 1;
            }
        }
        runcon:cand[k] = 0;
        e = exec_errno2(sys_execve(runcon:cand*adr, (u8*)((u64)argv + cmdidx * 8), envp));
        if (e == 0) {
            sys_exit_group(0);
        }
        if (e == 8) {
            fb[0] = "/bin/sh";
            fb[1] = runcon:cand*adr;
            k = 2;
            i2 = cmdidx + 1;
            while (i2 < argc && k < 1055) {
                fb[k] = get_arg(argv, i2);
                k = k + 1;
                i2 = i2 + 1;
            }
            fb[k] = null;
            e = exec_errno2(sys_execve("/bin/sh", fb*adr, envp));
            if (e == 0) {
                sys_exit_group(0);
            }
        }
        if (e == 13) {
            saw_eacces = 1;
        }
        last_err = e;
        if (path_env[j] == 0) {
            break;
        }
        i = j + 1;
    }
    if (saw_eacces == 1) {
        last_err = 13;
    }
    ev = last_err;
    tt = 0;
    while (tt < 8) {
        ebuf2[tt] = (u8)(ev & 255);
        ev = ev >> 8;
        tt = tt + 1;
    }
    sys_write(epipe_w, ebuf2*adr, 8);
    sys_exit_group(127);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 i = 1;
    u8* cmd = null;
    u64 pid = 0;
    u8 ebuf[8];
    u64 got = 0;
    u64 st = 0;
    u32 status = 0;
    u8 nb[32];
    u64 rfd = 0;
    u64 wfd = 0;
    if (argc > 1) {
        u8* a0 = get_arg(argv, 1);
        if (strcmp(a0, "--help") == 0) {
            print_help();
            return(0);
        }
        if (strcmp(a0, "--version") == 0) {
            print_string("runcon (sfc coreutils) 1.6.0\n");
            return(0);
        }
    }
    if (argc > 1) {
        u8* a0 = get_arg(argv, 1);
        if (strcmp(a0, "-c") == 0 || strcmp(a0, "--compute") == 0) {
            i = 2;
        }
    }
    if (i < argc) {
        u8* a0 = get_arg(argv, i);
        if (looks_like_context(a0) == 1) {
            i = i + 1;
        }
    }
    if (i >= argc) {
        eprint("runcon: missing command\n");
        return(1);
    }
    cmd = get_arg(argv, i);
    if (syscall_error(sys_pipe2(runcon:pfd*adr, 524288)) == 1) {
        eprint("runcon: ");
        eprint(cmd);
        eprint(": ");
        eprint(strerror(12));
        eprint(" (os error 12)\n");
        return(127);
    }
    rfd = rd32(runcon:pfd*adr, 0);
    wfd = rd32(runcon:pfd*adr, 4);
    pid = sys_fork();
    if (pid == 0) {
        sys_close(rfd);
        child_exec(cmd, argc, argv, i, envp, wfd);
        sys_exit_group(127);
    }
    sys_close(wfd);
    got = sys_read(rfd, ebuf*adr, 8);
    sys_close(rfd);
    st = sys_wait4(pid, status*adr, 0, 0);
    st = st;
    if (got == 8) {
        u64 ev = 0;
        u64 t = 0;
        while (t < 8) {
            ev = ev | (((u64)ebuf[t]) << (t * 8));
            t = t + 1;
        }
        eprint("runcon: ");
        eprint(cmd);
        eprint(": ");
        eprint(strerror(ev));
        eprint(" (os error ");
        utoa(ev, nb*adr);
        eprint(nb*adr);
        eprint(")\n");
        return(127);
    }
    if ((status & 127) == 0) {
        return((status >> 8) & 255);
    }
    return(1);
}
