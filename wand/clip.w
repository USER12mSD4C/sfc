sc.true
// clip - copy/paste via wl-clipboard, xclip, or OSC 52 (Wand port,
// mirrors the former Rust sfc clip).

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <mem>

sect.clip
    u8 cand[4096];
    u8 ipipe[8];
    u8 opipe[8];
    u8 epipe[8];
    u8* av[8];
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

fn send_errno(u64 fd, u64 e) {
    u8 eb[8];
    eb[0] = (u8)(e & 255);
    eb[1] = (u8)((e >> 8) & 255);
    eb[2] = (u8)((e >> 16) & 255);
    eb[3] = (u8)((e >> 24) & 255);
    eb[4] = 0;
    eb[5] = 0;
    eb[6] = 0;
    eb[7] = 0;
    sys_write(fd, eb*adr, 8);
}

fn av_elem(u8* avp, u64 idx) -> u8* {
    u64* ep*i = avp + idx * 8;
    u64 ev = ep;
    return((u8*)ev);
}

fn count_av(u8* avp) -> u64 {
    u64 n = 0;
    while (av_elem(avp, n) != null) {
        n = n + 1;
    }
    return(n);
}

// execvp-style search; on failure reports errno to errfd and exits 127.
fn child_exec_search(u8* cmd, u8* avp, u64 envp, u64 errfd) {
    u8* path_env = null;
    u64 i = 0;
    u64 j = 0;
    u64 k = 0;
    u64 e = 0;
    u64 last_err = 2;
    u64 saw_eacces = 0;
    u64 has_slash = 0;
    u64 nav = count_av(avp);
    u8* fb[16];
    while (cmd[i] != 0) {
        if (cmd[i] == 47) {
            has_slash = 1;
        }
        i = i + 1;
    }
    if (has_slash == 1) {
        e = exec_errno2(sys_execve(cmd, avp, envp));
        if (e == 8) {
            fb[0] = "/bin/sh";
            fb[1] = cmd;
            k = 2;
            while (k < nav + 1 && k < 15) {
                fb[k] = av_elem(avp, k - 1);
                k = k + 1;
            }
            fb[k] = null;
            e = exec_errno2(sys_execve("/bin/sh", fb*adr, envp));
        }
        send_errno(errfd, e);
        sys_exit_group(127);
    }
    path_env = getenv(envp, "PATH");
    if (path_env == null) {
        path_env = "/bin:/usr/bin";
    }
    i = 0;
    while (1) {
        j = i;
        while (path_env[j] != 0 && path_env[j] != 58) {
            j = j + 1;
        }
        k = 0;
        if (j == i) {
            while (cmd[k] != 0 && k < 4095) {
                clip:cand[k] = cmd[k];
                k = k + 1;
            }
        } else {
            while (i + k < j && k < 4095) {
                clip:cand[k] = path_env[i + k];
                k = k + 1;
            }
            if (k < 4095) {
                clip:cand[k] = 47;
                k = k + 1;
            }
            while (cmd[k - (j - i) - 1] != 0 && k < 4095) {
                clip:cand[k] = cmd[k - (j - i) - 1];
                k = k + 1;
            }
        }
        clip:cand[k] = 0;
        e = exec_errno2(sys_execve(clip:cand*adr, avp, envp));
        if (e == 8) {
            fb[0] = "/bin/sh";
            fb[1] = clip:cand*adr;
            k = 2;
            while (k < nav + 1 && k < 15) {
                fb[k] = av_elem(avp, k - 1);
                k = k + 1;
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
    send_errno(errfd, last_err);
    sys_exit_group(127);
}

fn write_all_fd(u64 fd, u8* buf, u64 len) {
    u64 off = 0;
    u64 w = 0;
    while (off < len) {
        w = sys_write(fd, buf + off, len - off);
        if (syscall_error(w) == 1) {
            return;
        }
        off = off + w;
    }
}

// Run cmd feeding data to its stdin. Returns 1 if exec succeeded (child
// exit status ignored, like Rust Command::status via spawn), else 0.
fn run_feed(u8* cmd, u8* avp, u8* data, u64 len, u64 envp) -> u64 {
    u64 pid = 0;
    u64 iwfd = 0;
    u64 irfd = 0;
    u64 ewfd = 0;
    u64 erfd = 0;
    u8 eb[8];
    u64 got = 0;
    u32 status = 0;
    if (syscall_error(sys_pipe2(clip:ipipe*adr, 524288)) == 1) {
        return(0);
    }
    if (syscall_error(sys_pipe2(clip:epipe*adr, 524288)) == 1) {
        return(0);
    }
    irfd = rd32(clip:ipipe*adr, 0);
    iwfd = rd32(clip:ipipe*adr, 4);
    erfd = rd32(clip:epipe*adr, 0);
    ewfd = rd32(clip:epipe*adr, 4);
    pid = sys_fork();
    if (syscall_error(pid) == 1) {
        return(0);
    }
    if (pid == 0) {
        sys_close(iwfd);
        sys_close(erfd);
        sys_dup2(irfd, 0);
        sys_close(irfd);
        child_exec_search(cmd, avp, envp, ewfd);
        sys_exit_group(127);
    }
    sys_close(irfd);
    sys_close(ewfd);
    write_all_fd(iwfd, data, len);
    sys_close(iwfd);
    got = sys_read(erfd, eb*adr, 8);
    sys_close(erfd);
    sys_wait4(pid, status*adr, 0, 0);
    if (got == 8) {
        return(0);
    }
    return(1);
}

// Run cmd capturing its stdout to our stdout. Returns 1 if exec succeeded.
fn run_capture(u8* cmd, u8* avp, u64 envp) -> u64 {
    u64 pid = 0;
    u64 owfd = 0;
    u64 orfd = 0;
    u64 ewfd = 0;
    u64 erfd = 0;
    u8 eb[8];
    u64 got = 0;
    u32 status = 0;
    u8 buf[8192];
    u64 n = 0;
    if (syscall_error(sys_pipe2(clip:opipe*adr, 524288)) == 1) {
        return(0);
    }
    if (syscall_error(sys_pipe2(clip:epipe*adr, 524288)) == 1) {
        return(0);
    }
    orfd = rd32(clip:opipe*adr, 0);
    owfd = rd32(clip:opipe*adr, 4);
    erfd = rd32(clip:epipe*adr, 0);
    ewfd = rd32(clip:epipe*adr, 4);
    pid = sys_fork();
    if (syscall_error(pid) == 1) {
        return(0);
    }
    if (pid == 0) {
        sys_close(orfd);
        sys_close(erfd);
        sys_dup2(owfd, 1);
        sys_close(owfd);
        child_exec_search(cmd, avp, envp, ewfd);
        sys_exit_group(127);
    }
    sys_close(owfd);
    sys_close(ewfd);
    got = sys_read(erfd, eb*adr, 8);
    sys_close(erfd);
    while (1) {
        n = sys_read(orfd, buf*adr, 8192);
        if (n == 0 || syscall_error(n) == 1) {
            break;
        }
        write_all_fd(1, buf*adr, n);
    }
    sys_close(orfd);
    sys_wait4(pid, status*adr, 0, 0);
    if (got == 8) {
        return(0);
    }
    return(1);
}

fn read_stdin_all(u8* buf, u64 cap) -> u64 {
    u64 n = 0;
    u64 got = 0;
    while (n < cap) {
        got = sys_read(0, buf + n, cap - n);
        if (got == 0 || syscall_error(got) == 1) {
            break;
        }
        n = n + got;
    }
    return(n);
}

fn b64_char(u64 idx) -> u8 {
    u8* table = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    return(table[idx]);
}

fn base64_into(u8* src, u64 len, u8* dst) -> u64 {
    u64 i = 0;
    u64 o = 0;
    u64 b0 = 0;
    u64 b1 = 0;
    u64 b2 = 0;
    while (i < len) {
        b0 = src[i];
        b1 = 0;
        b2 = 0;
        if (i + 1 < len) {
            b1 = src[i + 1];
        }
        if (i + 2 < len) {
            b2 = src[i + 2];
        }
        dst[o] = b64_char(b0 >> 2);
        o = o + 1;
        dst[o] = b64_char(((b0 & 3) << 4) | (b1 >> 4));
        o = o + 1;
        if (i + 1 < len) {
            dst[o] = b64_char(((b1 & 15) << 2) | (b2 >> 6));
        } else {
            dst[o] = 61;
        }
        o = o + 1;
        if (i + 2 < len) {
            dst[o] = b64_char(b2 & 63);
        } else {
            dst[o] = 61;
        }
        o = o + 1;
        i = i + 3;
    }
    dst[o] = 0;
    return(o);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u8* mode = "copy";
    u8* buf = null;
    u8* b64 = null;
    u64 len = 0;
    u64 blen = 0;
    u8 pre[16];
    u64 po = 0;
    if (argc > 1) {
        mode = get_arg(argv, 1);
    }
    mem_init(268435456);
    buf = malloc(67108864);
    b64 = buf + 67108864;
    if (buf == null || b64 == null) {
        return(1);
    }
    if (strcmp(mode, "copy") == 0) {
        len = read_stdin_all(buf, 67108863);
        if (getenv(envp, "WAYLAND_DISPLAY") != null) {
            clip:av[0] = "wl-copy";
            clip:av[1] = null;
            if (run_feed("wl-copy", clip:av*adr, buf, len, envp) == 1) {
                return(0);
            }
        }
        if (getenv(envp, "DISPLAY") != null) {
            clip:av[0] = "xclip";
            clip:av[1] = "-selection";
            clip:av[2] = "clipboard";
            clip:av[3] = null;
            if (run_feed("xclip", clip:av*adr, buf, len, envp) == 1) {
                return(0);
            }
        }
        blen = base64_into(buf, len, b64);
        sys_write(1, pre*adr, 0);
        pre[0] = 27;
        pre[1] = 93;
        pre[2] = 53;
        pre[3] = 50;
        pre[4] = 59;
        pre[5] = 99;
        pre[6] = 59;
        pre[7] = 0;
        po = 7;
        sys_write(1, pre*adr, po);
        sys_write(1, b64, blen);
        sys_write(1, pre*adr, 0);
        pre[0] = 7;
        sys_write(1, pre*adr, 1);
        return(0);
    }
    if (strcmp(mode, "paste") == 0) {
        if (getenv(envp, "WAYLAND_DISPLAY") != null) {
            clip:av[0] = "wl-paste";
            clip:av[1] = null;
            if (run_capture("wl-paste", clip:av*adr, envp) == 1) {
                return(0);
            }
        }
        if (getenv(envp, "DISPLAY") != null) {
            clip:av[0] = "xclip";
            clip:av[1] = "-selection";
            clip:av[2] = "clipboard";
            clip:av[3] = "-o";
            clip:av[4] = null;
            if (run_capture("xclip", clip:av*adr, envp) == 1) {
                return(0);
            }
        }
        eprint("clip: paste is only supported inside local desktop environments\n");
        return(0);
    }
    eprint("Usage: clip [copy|paste]\n");
    return(0);
}
