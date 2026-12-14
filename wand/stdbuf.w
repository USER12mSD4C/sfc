sc.true
// stdbuf - run a command with modified buffering operations for its
// standard streams (Wand port). Sets _STDBUF_I/_STDBUF_O/_STDBUF_E and
// LD_PRELOADs libstdbuf.so (found next to this binary or in the usual
// library directories), then execs the command, like GNU stdbuf.

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <mem>

sect.stdbufw
    u8 val_i[40];
    u8 val_o[40];
    u8 val_e[40];
    u64 have_i = 0;
    u64 have_o = 0;
    u64 have_e = 0;
    u8 libpath[1024];
    u8 cand[1024];
    u8* prog_full = null;
    u8* prog_base = null;
EOS

fn eprint_char(u8 c) {
    u8 b[1];
    b[0] = c;
    write_all(2, b*adr, 1);
}

fn try_help_line() {
    eprint("Try '");
    eprint(stdbufw:prog_base);
    eprint(" --help' for more information.\n");
}

fn usage_error(u8* msg) -> u64 {
    eprint(stdbufw:prog_base);
    eprint(": ");
    eprint(msg);
    eprint("\n");
    try_help_line();
    return(125);
}

fn print_help() {
    print_string("Usage: stdbuf OPTION... COMMAND\nRun COMMAND, with modified buffering operations for its standard streams.\n\n  -i, --input=MODE    adjust standard input stream buffering\n  -o, --output=MODE   adjust standard output stream buffering\n  -e, --error=MODE    adjust standard error stream buffering\n      --help          display this help and exit\n      --version       output version information and exit\n\nIf MODE is 'L' the corresponding stream will be line buffered (invalid for\ninput).  If MODE is '0' the stream will be unbuffered.  Otherwise MODE is a\nnumber, optionally followed by a unit suffix (KB, K, MB, M, ...).\n");
}

fn print_version() {
    print_string("stdbuf (sfc wand coreutils) 1.0\n");
}

fn is_blank(u8 c) -> u64 {
    if (c == 32 || c == 9 || c == 10 || c == 11 || c == 12 || c == 13) {
        return(1);
    }
    return(0);
}

fn suffix_mult(u8* s) -> u64 {
    if (strcmp(s, "KB") == 0) { return(1000); }
    if (strcmp(s, "MB") == 0) { return(1000000); }
    if (strcmp(s, "GB") == 0) { return(1000000000); }
    if (strcmp(s, "TB") == 0) { return(1000000000000); }
    if (strcmp(s, "PB") == 0) { return(1000000000000000); }
    if (strcmp(s, "EB") == 0) { return(1000000000000000000); }
    if (strcmp(s, "k") == 0 || strcmp(s, "K") == 0 || strcmp(s, "KiB") == 0) { return(1024); }
    if (strcmp(s, "M") == 0 || strcmp(s, "MiB") == 0) { return(1048576); }
    if (strcmp(s, "G") == 0 || strcmp(s, "GiB") == 0) { return(1073741824); }
    if (strcmp(s, "T") == 0 || strcmp(s, "TiB") == 0) { return(1099511627776); }
    if (strcmp(s, "P") == 0 || strcmp(s, "PiB") == 0) { return(1125899906842624); }
    if (strcmp(s, "E") == 0 || strcmp(s, "EiB") == 0) { return(1152921504606846976); }
    return(0);
}

// Returns 0 ok, 1 invalid, 2 range. Leading blanks and '+' allowed.
fn parse_mode_size(u8* s, u64* out*o) -> u64 {
    u64 i = 0;
    u64 v = 0;
    u64 any = 0;
    u64 ovf = 0;
    u64 mult = 0;
    while (is_blank(s[i]) == 1) { i = i + 1; }
    if (s[i] == 43) { i = i + 1; }
    while (s[i] >= 48 && s[i] <= 57) {
        u64 d = (u64)(s[i] - 48);
        if (v > (18446744073709551615 - d) / 10) { ovf = 1; }
        v = v * 10 + d;
        any = 1;
        i = i + 1;
    }
    if (any == 0) {
        return(1);
    }
    if (s[i] == 0) {
        if (ovf == 1) {
            return(2);
        }
        out = v;
        return(0);
    }
    mult = suffix_mult(s + i);
    if (mult == 0) {
        return(1);
    }
    if (ovf == 1 || v > 18446744073709551615 / mult) {
        return(2);
    }
    out = v * mult;
    return(0);
}

fn err_invalid_mode(u8* mode, u64 range) -> u64 {
    eprint(stdbufw:prog_base);
    eprint(": invalid mode ");
    eprint_char(226);
    eprint_char(128);
    eprint_char(152);
    eprint(mode);
    eprint_char(226);
    eprint_char(128);
    eprint_char(153);
    if (range == 1) {
        eprint(": Value too large for defined data type");
    }
    eprint("\n");
    return(125);
}

// stream: 0=input 1=output 2=error. Validates and stores normalized value.
// Returns 0 ok, 125 on error (message printed).
fn apply_mode(u64 stream, u8* mode) -> u64 {
    u8* dst = stdbufw:val_i*adr;
    u64 v = 0;
    u64 pr = 0;
    if (stream == 1) { dst = stdbufw:val_o*adr; }
    if (stream == 2) { dst = stdbufw:val_e*adr; }
    if (strcmp(mode, "L") == 0) {
        if (stream == 0) {
            return(usage_error("line buffering standard input is meaningless"));
        }
        dst[0] = 76;
        dst[1] = 0;
    } else {
        pr = parse_mode_size(mode, v*adr);
        if (pr == 1) {
            return(err_invalid_mode(mode, 0));
        }
        if (pr == 2) {
            return(err_invalid_mode(mode, 1));
        }
        utoa(v, dst);
    }
    if (stream == 0) { stdbufw:have_i = 1; }
    if (stream == 1) { stdbufw:have_o = 1; }
    if (stream == 2) { stdbufw:have_e = 1; }
    return(0);
}

fn path_exists2(u8* path) -> u64 {
    u8 st[256];
    u64 r = sys_stat(path, st*adr);
    if (syscall_error(r) == 1) {
        return(0);
    }
    return(1);
}

fn try_lib_candidate(u8* dir) -> u64 {
    u64 i = 0;
    u64 j = 0;
    while (dir[i] != 0 && i < 900) {
        stdbufw:cand[i] = dir[i];
        i = i + 1;
    }
    if (i > 0 && stdbufw:cand[i - 1] != 47) {
        stdbufw:cand[i] = 47;
        i = i + 1;
    }
    j = 0;
    while (i < 1023) {
        u8* suf = "libstdbuf.so";
        if (suf[j] == 0) {
            break;
        }
        stdbufw:cand[i] = suf[j];
        i = i + 1;
        j = j + 1;
    }
    stdbufw:cand[i] = 0;
    if (path_exists2(stdbufw:cand*adr) == 1) {
        i = 0;
        while (stdbufw:cand[i] != 0 && i < 1023) {
            stdbufw:libpath[i] = stdbufw:cand[i];
            i = i + 1;
        }
        stdbufw:libpath[i] = 0;
        return(1);
    }
    return(0);
}

fn find_libstdbuf() -> u64 {
    u8 exepath[1024];
    u64 n = 0;
    i64 r = sys_readlink("/proc/self/exe", exepath*adr, 1023);
    if (syscall_error(r) == 0 && r > 0) {
        u64 slash = 0;
        u64 i = 0;
        exepath[r] = 0;
        while (exepath[i] != 0) {
            if (exepath[i] == 47) {
                slash = i;
            }
            i = i + 1;
        }
        exepath[slash] = 0;
        if (try_lib_candidate(exepath*adr) == 1) {
            return(1);
        }
    }
    if (try_lib_candidate("/usr/libexec/coreutils") == 1) { return(1); }
    if (try_lib_candidate("/usr/libewil") == 1) { return(1); }
    if (try_lib_candidate("/usr/bin") == 1) { return(1); }
    if (try_lib_candidate("/usr/lib/x86_64-linux-gnu") == 1) { return(1); }
    if (try_lib_candidate("/lib/x86_64-linux-gnu") == 1) { return(1); }
    n = n;
    return(0);
}

fn str_starts(u8* s, u8* pre) -> u64 {
    u64 i = 0;
    while (pre[i] != 0) {
        if (s[i] != pre[i]) {
            return(0);
        }
        i = i + 1;
    }
    return(1);
}

fn alloc_str(u8* s) -> u8* {
    u64 n = strlen(s);
    u8* p = malloc(n + 1);
    if (p == null) {
        return(null);
    }
    memcpy(p, s, n + 1);
    return(p);
}

fn alloc_kv(u8* key, u8* val) -> u8* {
    u64 j = 0;
    u64 kn = strlen(key);
    u64 vn = strlen(val);
    u8* p = malloc(kn + 1 + vn + 1);
    u64 i = 0;
    if (p == null) {
        return(null);
    }
    while (i < kn) {
        p[i] = key[i];
        i = i + 1;
    }
    p[i] = 61;
    i = i + 1;
    j = 0;
    while (j < vn) {
        p[i] = val[j];
        i = i + 1;
        j = j + 1;
    }
    p[i] = 0;
    return(p);
}

fn build_env(u64 envp) -> u64 {
    u64* table = envp;
    u64 count = 0;
    u64 i = 0;
    u64* nenv = null;
    u64 n = 0;
    u8* oldlp = null;
    u8 lpbuf[1200];
    u64 lp_len = 0;
    u64 j = 0;
    while (table[count] != 0) {
        count = count + 1;
    }
    nenv = malloc((count + 4) * 8);
    if (nenv == null) {
        return(0);
    }
    while (i < count) {
        u8* e = (u8*)table[i];
        u64 skip = 0;
        if (str_starts(e, "_STDBUF_I=") == 1 && stdbufw:have_i == 1) { skip = 1; }
        if (str_starts(e, "_STDBUF_O=") == 1 && stdbufw:have_o == 1) { skip = 1; }
        if (str_starts(e, "_STDBUF_E=") == 1 && stdbufw:have_e == 1) { skip = 1; }
        if (str_starts(e, "LD_PRELOAD=") == 1) { skip = 1; }
        if (skip == 0) {
            nenv[n] = (u64)e;
            n = n + 1;
        }
        i = i + 1;
    }
    if (stdbufw:have_i == 1) {
        nenv[n] = (u64)alloc_kv("_STDBUF_I", stdbufw:val_i*adr);
        n = n + 1;
    }
    if (stdbufw:have_o == 1) {
        nenv[n] = (u64)alloc_kv("_STDBUF_O", stdbufw:val_o*adr);
        n = n + 1;
    }
    if (stdbufw:have_e == 1) {
        nenv[n] = (u64)alloc_kv("_STDBUF_E", stdbufw:val_e*adr);
        n = n + 1;
    }
    oldlp = getenv(envp, "LD_PRELOAD");
    lp_len = 0;
    if (oldlp != null && oldlp[0] != 0) {
        while (oldlp[lp_len] != 0 && lp_len < 1000) {
            lpbuf[lp_len] = oldlp[lp_len];
            lp_len = lp_len + 1;
        }
        if (lp_len < 1100) {
            lpbuf[lp_len] = 58;
            lp_len = lp_len + 1;
        }
    }
    j = 0;
    while (stdbufw:libpath[j] != 0 && lp_len < 1190) {
        lpbuf[lp_len] = stdbufw:libpath[j];
        lp_len = lp_len + 1;
        j = j + 1;
    }
    lpbuf[lp_len] = 0;
    nenv[n] = (u64)alloc_kv("LD_PRELOAD", lpbuf*adr);
    n = n + 1;
    nenv[n] = 0;
    return((u64)nenv);
}

fn exec_errno2(u64 r) -> u64 {
    if (syscall_error(r) == 0) {
        return(0);
    }
    return(0 - r);
}

fn exec_shell_fb(u8* cand, u64 argc, u64 argv, u64 cmdidx, u64 nenv) -> u64 {
    u8* fb[1056];
    u64 k = 2;
    u64 i = cmdidx + 1;
    fb[0] = "/bin/sh";
    fb[1] = cand;
    while (i < argc && k < 1055) {
        fb[k] = get_arg(argv, i);
        k = k + 1;
        i = i + 1;
    }
    fb[k] = null;
    return(exec_errno2(sys_execve("/bin/sh", fb*adr, nenv)));
}

fn run_command(u64 argc, u64 argv, u64 cmdidx, u64 envp, u64 nenv) -> u64 {
    u8* cmd = get_arg(argv, cmdidx);
    u8* path_env = null;
    u64 i = 0;
    u64 j = 0;
    u64 k = 0;
    u64 e = 0;
    u64 saw_eacces = 0;
    u64 last_err = 2;
    u64 has_slash = 0;
    u8 cand[4096];
    while (cmd[i] != 0) {
        if (cmd[i] == 47) { has_slash = 1; }
        i = i + 1;
    }
    if (has_slash == 1) {
        e = exec_errno2(sys_execve(cmd, (u8*)((u64)argv + cmdidx * 8), nenv));
        if (e == 8) {
            return(exec_shell_fb(cmd, argc, argv, cmdidx, nenv));
        }
        return(e);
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
                cand[k] = cmd[k];
                k = k + 1;
            }
        } else {
            while (i + k < j && k < 4095) {
                cand[k] = path_env[i + k];
                k = k + 1;
            }
            if (k < 4095) {
                cand[k] = 47;
                k = k + 1;
            }
            while (cmd[k - (j - i) - 1] != 0 && k < 4095) {
                cand[k] = cmd[k - (j - i) - 1];
                k = k + 1;
            }
        }
        cand[k] = 0;
        e = exec_errno2(sys_execve(cand*adr, (u8*)((u64)argv + cmdidx * 8), nenv));
        if (e == 0) {
            return(0);
        }
        if (e == 8) {
            return(exec_shell_fb(cand*adr, argc, argv, cmdidx, nenv));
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
        return(13);
    }
    return(last_err);
}

fn opt_stream(u8* name, u64 nlen) -> i64 {
    if (nlen == 0) {
        return(-2);
    }
    if (strncmp(name, "input", nlen) == 0) { return(0); }
    if (strncmp(name, "output", nlen) == 0) { return(1); }
    if (strncmp(name, "error", nlen) == 0) { return(2); }
    return(-1);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 i = 1;
    u8* a = null;
    u64 cmdidx = 0;
    u64 have_cmd = 0;
    u64 nenv = 0;
    u64 err = 0;
    u8* cmd = null;
    u8 sc = 0;
    u64 sstream = 0;
    u8* sval = null;
    u8 scb[2];
    stdbufw:prog_full = get_arg(argv, 0);
    stdbufw:prog_base = stdbufw:prog_full;
    i = 0;
    while (stdbufw:prog_full[i] != 0) {
        if (stdbufw:prog_full[i] == 47) {
            stdbufw:prog_base = stdbufw:prog_full + i + 1;
        }
        i = i + 1;
    }
    i = 1;
    while (i < argc) {
        a = get_arg(argv, i);
        if (strcmp(a, "--") == 0) {
            i = i + 1;
            break;
        }
        if (a[0] != 45 || a[1] == 0) {
            break;
        }
        if (a[1] == 45) {
            u64 namelen = strlen(a + 2);
            u64 has_eq = 0;
            u64 j = 0;
            u8* val = null;
            i64 stream = -1;
            while (j < namelen) {
                if (a[2 + j] == 61) {
                    has_eq = 1;
                    namelen = j;
                    break;
                }
                j = j + 1;
            }
            if (namelen == 0) {
                eprint(stdbufw:prog_full);
                eprint(": option '");
                eprint(a);
                eprint("' is ambiguous; possibilities: '--input' '--output' '--error' '--help' '--version'\n");
                try_help_line();
                return(125);
            }
            if (strncmp(a + 2, "help", namelen) == 0) {
                print_help();
                return(0);
            }
            if (strncmp(a + 2, "version", namelen) == 0) {
                print_version();
                return(0);
            }
            stream = opt_stream(a + 2, namelen);
            if (stream < 0) {
                eprint(stdbufw:prog_base);
                eprint(": unrecognized option '");
                eprint(a);
                eprint("'\n");
                try_help_line();
                return(125);
            }
            if (has_eq == 1) {
                val = a + 2 + namelen + 1;
            } else if (i + 1 < argc) {
                val = get_arg(argv, i + 1);
                i = i + 1;
            } else {
                eprint(stdbufw:prog_full);
                eprint(": option '--");
                if (stream == 0) { eprint("input"); }
                if (stream == 1) { eprint("output"); }
                if (stream == 2) { eprint("error"); }
                eprint("' requires an argument\n");
                try_help_line();
                return(125);
            }
            err = apply_mode((u64)stream, val);
            if (err != 0) {
                return(err);
            }
            i = i + 1;
            continue;
        }
        // short option: first char is the option, rest is its argument
        sc = a[1];
        sstream = 0;
        sval = null;
        if (sc == 105) {
            sstream = 0;
        } else if (sc == 111) {
            sstream = 1;
        } else if (sc == 101) {
            sstream = 2;
        } else {
            eprint(stdbufw:prog_base);
            eprint(": invalid option -- '");
            scb[0] = sc;
            scb[1] = 0;
            eprint(scb*adr);
            eprint("'\n");
            try_help_line();
            return(125);
        }
        if (a[2] != 0) {
            sval = a + 2;
        } else if (i + 1 < argc) {
            sval = get_arg(argv, i + 1);
            i = i + 1;
        } else {
            eprint(stdbufw:prog_full);
            eprint(": option requires an argument -- '");
            scb[0] = sc;
            scb[1] = 0;
            eprint(scb*adr);
            eprint("'\n");
            try_help_line();
            return(125);
        }
        err = apply_mode(sstream, sval);
        if (err != 0) {
            return(err);
        }
        i = i + 1;
    }
    if (i < argc) {
        cmdidx = i;
        have_cmd = 1;
    }
    if (have_cmd == 0) {
        return(usage_error("missing operand"));
    }
    if (stdbufw:have_i == 0 && stdbufw:have_o == 0 && stdbufw:have_e == 0) {
        return(usage_error("you must specify a buffering mode option"));
    }
    if (find_libstdbuf() == 0) {
        return(usage_error("failed to find 'libstdbuf.so'"));
    }
    nenv = build_env(envp);
    if (nenv == 0) {
        return(usage_error("failed to find 'libstdbuf.so'"));
    }
    err = run_command(argc, argv, cmdidx, envp, nenv);
    cmd = get_arg(argv, cmdidx);
    eprint(stdbufw:prog_base);
    eprint(": failed to run command ");
    eprint_char(226);
    eprint_char(128);
    eprint_char(152);
    eprint(cmd);
    eprint_char(226);
    eprint_char(128);
    eprint_char(153);
    eprint(": ");
    eprint(strerror(err));
    eprint("\n");
    if (err == 2) {
        return(127);
    }
    return(126);
}
