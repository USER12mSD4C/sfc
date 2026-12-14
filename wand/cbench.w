sc.true
// cbench - benchmark a command (Wand port, mirrors the former Rust sfc
// cbench; stats computed in integer ns/us because Wand has no f64).

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <mem>

sect.cbench
    u8 cand[4096];
    u8 epipe[8];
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

fn store_u64(u8* base, u64 idx, u64 v) {
    u64* p*o = base + idx * 8;
    p = v;
}

fn load_u64(u8* base, u64 idx) -> u64 {
    u64* p*i = base + idx * 8;
    return(p);
}

fn child_exec_search(u8* cmd, u8* avp, u64 argv, u64 envp, u64 errfd, u64 argc, u64 cmdidx) {
    u8* path_env = null;
    u64 i = 0;
    u64 j = 0;
    u64 k = 0;
    u64 e = 0;
    u64 last_err = 2;
    u64 saw_eacces = 0;
    u64 has_slash = 0;
    u64 i2 = 0;
    u8* fb[1056];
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
                cbench:cand[k] = cmd[k];
                k = k + 1;
            }
        } else {
            while (i + k < j && k < 4095) {
                cbench:cand[k] = path_env[i + k];
                k = k + 1;
            }
            if (k < 4095) {
                cbench:cand[k] = 47;
                k = k + 1;
            }
            while (cmd[k - (j - i) - 1] != 0 && k < 4095) {
                cbench:cand[k] = cmd[k - (j - i) - 1];
                k = k + 1;
            }
        }
        cbench:cand[k] = 0;
        e = exec_errno2(sys_execve(cbench:cand*adr, avp, envp));
        if (e == 8) {
            fb[0] = "/bin/sh";
            fb[1] = cbench:cand*adr;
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
    send_errno(errfd, last_err);
    sys_exit_group(127);
}

// Parse Rust usize (optional '+', digits, overflow -> default).
fn parse_usize_or(u8* s, u64 def) -> u64 {
    u64 i = 0;
    u64 v = 0;
    u64 any = 0;
    if (s[i] == 43) {
        i = i + 1;
    }
    if (s[i] == 0) {
        return(def);
    }
    while (s[i] != 0) {
        if (s[i] < 48 || s[i] > 57) {
            return(def);
        }
        any = 1;
        if (v > (18446744073709551615 - (u64)(s[i] - 48)) / 10) {
            return(def);
        }
        v = v * 10 + (u64)(s[i] - 48);
        i = i + 1;
    }
    if (any == 0) {
        return(def);
    }
    return(v);
}

fn isqrt_u64(u64 n) -> u64 {
    u64 x = 0;
    u64 y = 0;
    u64 t = 0;
    if (n == 0) {
        return(0);
    }
    x = n;
    y = (x + 1) / 2;
    while (y < x) {
        x = y;
        t = n / x;
        y = (x + t) / 2;
    }
    return(x);
}

// Rust Duration {:.3?} formatting into out (NUL-terminated).
fn fmt_dur(u64 ns, u8* out) {
    u64 scaled = 0;
    u64 ip = 0;
    u64 fp = 0;
    u8* unit = "ns";
    u64 o = 0;
    u64 k = 0;
    u8 nb[32];
    if (ns >= 1000000000) {
        scaled = (ns + 500000) / 1000000;
        ip = scaled / 1000;
        fp = scaled % 1000;
        unit = "s";
    } else if (ns >= 1000000) {
        scaled = (ns + 500) / 1000;
        ip = scaled / 1000;
        fp = scaled % 1000;
        unit = "ms";
    } else if (ns >= 1000) {
        ip = ns / 1000;
        fp = ns % 1000;
        unit = "µs";
    } else {
        ip = ns;
        fp = 0;
        unit = "ns";
    }
    utoa(ip, nb*adr);
    k = 0;
    while (nb[k] != 0) {
        out[o] = nb[k];
        o = o + 1;
        k = k + 1;
    }
    out[o] = 46;
    o = o + 1;
    out[o] = (u8)(48 + (fp / 100) % 10);
    o = o + 1;
    out[o] = (u8)(48 + (fp / 10) % 10);
    o = o + 1;
    out[o] = (u8)(48 + fp % 10);
    o = o + 1;
    k = 0;
    while (unit[k] != 0) {
        out[o] = unit[k];
        o = o + 1;
        k = k + 1;
    }
    out[o] = 0;
}

fn print_dec(u64 v) {
    u8 nb[32];
    utoa(v, nb*adr);
    out_str(nb*adr);
}

// Runs the command once with stdout/stderr to /dev/null. Returns elapsed
// ns via out param; returns 1 on exec failure (errno in *err_out), else 0.
fn run_once(u8* cmd, u8* avp, u64 argv, u64 envp, u64 argc, u64 cmdidx, u64 nullfd, u64* elapsed_out*o, u64* err_out*o) -> u64 {
    u64 ts[2];
    u64 pid = 0;
    u64 erfd = 0;
    u64 ewfd = 0;
    u8 eb[8];
    u64 got = 0;
    u32 status = 0;
    u64 t0s = 0;
    u64 t0n = 0;
    u64 t1s = 0;
    u64 t1n = 0;
    if (syscall_error(sys_pipe2(cbench:epipe*adr, 524288)) == 1) {
        err_out = 12;
        return(1);
    }
    erfd = rd32(cbench:epipe*adr, 0);
    ewfd = rd32(cbench:epipe*adr, 4);
    sys_clock_gettime(1, ts*adr);
    t0s = load_u64(ts*adr, 0);
    t0n = load_u64(ts*adr, 1);
    pid = sys_fork();
    if (syscall_error(pid) == 1) {
        err_out = 11;
        return(1);
    }
    if (pid == 0) {
        sys_close(erfd);
        sys_dup2(nullfd, 1);
        sys_dup2(nullfd, 2);
        child_exec_search(cmd, avp, argv, envp, ewfd, argc, cmdidx);
        sys_exit_group(127);
    }
    sys_close(ewfd);
    got = sys_read(erfd, eb*adr, 8);
    sys_close(erfd);
    sys_wait4(pid, status*adr, 0, 0);
    sys_clock_gettime(1, ts*adr);
    t1s = load_u64(ts*adr, 0);
    t1n = load_u64(ts*adr, 1);
    if (t1n >= t0n) {
        elapsed_out = (t1s - t0s) * 1000000000 + (t1n - t0n);
    } else {
        elapsed_out = (t1s - t0s - 1) * 1000000000 + (1000000000 - (t0n - t1n));
    }
    if (got == 8) {
        err_out = (u64)eb[0] | (((u64)eb[1]) << 8) | (((u64)eb[2]) << 16) | (((u64)eb[3]) << 24);
        return(1);
    }
    return(0);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 runs = 100;
    u64 warmup = 3;
    u64 cmdidx = 1;
    u64 i = 1;
    u8* a = null;
    u8* cmd = null;
    u64 nullfd = 0;
    u8* times = null;
    u64 elapsed = 0;
    u64 errv = 0;
    u64 done = 0;
    u64 sorted_i = 0;
    u64 sorted_j = 0;
    u64 cur = 0;
    u64 prev = 0;
    u64 total_ns = 0;
    u64 mean_ns = 0;
    u64 total_us = 0;
    u64 mean_us = 0;
    u64 var_sum = 0;
    u64 var_us = 0;
    u64 stddev_us = 0;
    u64 median_ns = 0;
    u64 min_ns = 0;
    u64 max_ns = 0;
    u64 d = 0;
    u8 durbuf[64];
    u8 nb[32];
    if (argc < 2) {
        eprint("Usage: cbench [-r runs] [-w warmup] <command> [args]\n");
        return(1);
    }
    while (i < argc) {
        a = get_arg(argv, i);
        if (strcmp(a, "-r") == 0 || strcmp(a, "--runs") == 0) {
            if (i + 1 < argc) {
                runs = parse_usize_or(get_arg(argv, i + 1), 100);
                i = i + 2;
            } else {
                break;
            }
        } else if (strcmp(a, "-w") == 0 || strcmp(a, "--warmup") == 0) {
            if (i + 1 < argc) {
                warmup = parse_usize_or(get_arg(argv, i + 1), 3);
                i = i + 2;
            } else {
                break;
            }
        } else if (a[0] == 45) {
            eprint("cbench: unknown option: ");
            eprint(a);
            eprint("\n");
            return(1);
        } else {
            cmdidx = i;
            break;
        }
    }
    if (cmdidx >= argc) {
        eprint("cbench: command missing\n");
        return(1);
    }
    cmd = get_arg(argv, cmdidx);
    out_str("[38;2;137;180;250mBenchmarking:[0m ");
    i = cmdidx;
    while (i < argc) {
        if (i > cmdidx) {
            out_char(32);
        }
        out_str(get_arg(argv, i));
        i = i + 1;
    }
    out_char(10);
    nullfd = sys_open("/dev/null", 1, 0);
    if (warmup > 0) {
        out_str("Performing ");
        print_dec(warmup);
        out_str(" warmup runs...\n");
        out_flush();
        done = 0;
        while (done < warmup) {
            if (run_once(cmd, (u8*)((u64)argv + cmdidx * 8), argv, envp, argc, cmdidx, nullfd, elapsed*adr, errv*adr) == 1) {
                eprint("cbench: failed to execute: ");
                eprint(strerror(errv));
                eprint(" (os error ");
                utoa(errv, nb*adr);
                eprint(nb*adr);
                eprint(")\n");
                return(127);
            }
            done = done + 1;
        }
    }
    out_str("Measuring ");
    print_dec(runs);
    out_str(" runs...\n");
    out_flush();
    if (runs == 0) {
        return(101);
    }
    mem_init(8388608);
    times = malloc(runs * 8 + 16);
    if (times == null) {
        return(1);
    }
    done = 0;
    while (done < runs) {
        if (run_once(cmd, (u8*)((u64)argv + cmdidx * 8), argv, envp, argc, cmdidx, nullfd, elapsed*adr, errv*adr) == 1) {
            eprint("cbench: failed to execute: ");
            eprint(strerror(errv));
            eprint(" (os error ");
            utoa(errv, nb*adr);
            eprint(nb*adr);
            eprint(")\n");
            return(127);
        }
        store_u64(times, done, elapsed);
        done = done + 1;
    }
    sorted_i = 1;
    while (sorted_i < runs) {
        cur = load_u64(times, sorted_i);
        sorted_j = sorted_i;
        while (sorted_j > 0 && load_u64(times, sorted_j - 1) > cur) {
            prev = load_u64(times, sorted_j - 1);
            store_u64(times, sorted_j, prev);
            sorted_j = sorted_j - 1;
        }
        store_u64(times, sorted_j, cur);
        sorted_i = sorted_i + 1;
    }
    total_ns = 0;
    total_us = 0;
    i = 0;
    while (i < runs) {
        cur = load_u64(times, i);
        total_ns = total_ns + cur;
        total_us = total_us + cur / 1000;
        i = i + 1;
    }
    mean_ns = total_ns / runs;
    mean_us = total_us / runs;
    var_sum = 0;
    i = 0;
    while (i < runs) {
        cur = load_u64(times, i) / 1000;
        if (cur >= mean_us) {
            d = cur - mean_us;
        } else {
            d = mean_us - cur;
        }
        var_sum = var_sum + d * d;
        i = i + 1;
    }
    var_us = var_sum / runs;
    stddev_us = isqrt_u64(var_us);
    median_ns = load_u64(times, runs / 2);
    min_ns = load_u64(times, 0);
    max_ns = load_u64(times, runs - 1);
    out_str("\n[38;2;166;227;161m[1mBenchmark results:[0m\n");
    out_str("  Runs:        ");
    print_dec(runs);
    out_char(10);
    out_str("  Average:     ");
    fmt_dur(mean_ns, durbuf*adr);
    out_str(durbuf*adr);
    out_char(10);
    out_str("  Median:      ");
    fmt_dur(median_ns, durbuf*adr);
    out_str(durbuf*adr);
    out_char(10);
    out_str("  StdDev (σ):  ");
    fmt_dur(stddev_us * 1000, durbuf*adr);
    out_str(durbuf*adr);
    out_char(10);
    out_str("  Min..Max:    ");
    fmt_dur(min_ns, durbuf*adr);
    out_str(durbuf*adr);
    out_str(" .. ");
    fmt_dur(max_ns, durbuf*adr);
    out_str(durbuf*adr);
    out_char(10);
    out_flush();
    sys_close(nullfd);
    return(0);
}
