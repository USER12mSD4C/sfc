sc.true
// chroot - run a command with root directory set to NEWROOT (Wand port)
// GNU-compatible behavior as observed:
//   chroot [OPTION]... NEWROOT [COMMAND [ARG]...]
//   --groups=G_LIST  --userspec=USER[:GROUP]  --skip-chdir  --help  --version
// Exit: 125 chroot itself fails, 126 command found but not invocable,
//       127 command not found, otherwise the command's status.

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <fileio>
#import <mem>

sect.chroot
    u8 spec[1024];
    u8 gspec[1024];
    u8 uname[256];
    u8 tokbuf[512];
    u64 pw_uid = 0;
    u64 pw_gid = 0;
    u64 pw_found = 0;
    u64 uid = 0;
    u64 have_uid = 0;
    u64 gid = 0;
    u64 have_gid = 0;
    u8 listbuf[1024];
    u64 list_count = 0;
    u64 list_present = 0;
    u8 glistbuf[1024];
    u64 glist_count = 0;
    u64 glist_present = 0;
    u8 cand[4096];
    u8* bad_tok = null;
    u64 grp_errno = 0;
    u8* f0 = null;
    u8* f1 = null;
    u8* f2 = null;
    u8* f3 = null;
    u64 nfields = 0;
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
    eprint(chroot:prog_full);
    eprint(" --help' for more information.\n");
}

fn print_help() {
    print_string("Usage: chroot [OPTION]... NEWROOT [COMMAND [ARG]...]\nRun COMMAND with root directory set to NEWROOT.\n\n      --groups=G_LIST     specify supplementary groups as g1,g2,..,gN\n      --userspec=USER:GROUP\n                            specify user and group (ID or name) to use\n      --skip-chdir        do not change working directory to '/'\n      --help              display this help and exit\n      --version           output version information and exit\n\nIf no command is given, run \042$SHELL\042 -i (default: '/bin/sh -i').\n");
}

fn print_version() {
    print_string("chroot (sfc wand coreutils) 1.0\n");
}

fn is_blank(u8 c) -> u64 {
    if (c == 32 || c == 9 || c == 10 || c == 11 || c == 12 || c == 13) {
        return(1);
    }
    return(0);
}

// Strict strtoumax-style parse: leading blanks, optional '+', digits,
// optional trailing blanks, end of string. Overflow -> fail.
fn parse_num_token(u8* s, u64* out*o) -> u64 {
    u64 i = 0;
    u64 v = 0;
    u64 any = 0;
    u64 ovf = 0;
    while (is_blank(s[i]) == 1) { i = i + 1; }
    if (s[i] == 43) { i = i + 1; }
    while (s[i] >= 48 && s[i] <= 57) {
        u64 d = (u64)(s[i] - 48);
        if (v > (18446744073709551615 - d) / 10) { ovf = 1; }
        v = v * 10 + d;
        any = 1;
        i = i + 1;
    }
    while (is_blank(s[i]) == 1) { i = i + 1; }
    if (any == 0 || s[i] != 0 || ovf == 1) {
        return(0);
    }
    out = v;
    return(1);
}

fn numeric_attempt(u8* s) -> u64 {
    u64 i = 0;
    while (is_blank(s[i]) == 1) { i = i + 1; }
    if (s[i] >= 48 && s[i] <= 57) {
        return(1);
    }
    if (s[i] == 43 && s[i + 1] >= 48 && s[i + 1] <= 57) {
        return(1);
    }
    return(0);
}

fn list_append(u8* buf, u64* count, u64 gid) {
    u64 n = count[0];
    u64 k = 0;
    u64 off = 0;
    while (k < n) {
        u64 have = (u64)buf[k * 4] | ((u64)buf[k * 4 + 1] << 8) | ((u64)buf[k * 4 + 2] << 16) | ((u64)buf[k * 4 + 3] << 24);
        if (have == gid) {
            return;
        }
        k = k + 1;
    }
    if (n >= 256) {
        return;
    }
    off = n * 4;
    buf[off] = (u8)(gid & 255);
    buf[off + 1] = (u8)((gid >> 8) & 255);
    buf[off + 2] = (u8)((gid >> 16) & 255);
    buf[off + 3] = (u8)((gid >> 24) & 255);
    count[0] = n + 1;
}

// Split a passwd/group line at colons (in place, max 4 fields kept)
// into chroot:f0..f3; chroot:nfields counts fields present.
fn split_fields(u8* line) {
    u64 i = 0;
    u64 fs = 0;
    u64 f = 0;
    chroot:f0 = null;
    chroot:f1 = null;
    chroot:f2 = null;
    chroot:f3 = null;
    while (f < 4) {
        if (f == 0) { chroot:f0 = line + fs; }
        if (f == 1) { chroot:f1 = line + fs; }
        if (f == 2) { chroot:f2 = line + fs; }
        if (f == 3) { chroot:f3 = line + fs; }
        f = f + 1;
        while (line[i] != 0 && line[i] != 58) { i = i + 1; }
        if (line[i] == 58) {
            line[i] = 0;
            i = i + 1;
            fs = i;
        } else {
            break;
        }
    }
    chroot:nfields = f;
}

fn lookup_passwd_by_name(u8* name) {
    u64 fd = sys_open("/etc/passwd", O_RDONLY, 0);
    FileReader r;
    u8 line[1024];
    u64 uid = 0;
    u64 gid = 0;
    chroot:pw_found = 0;
    if (syscall_error(fd) == 1) { return; }
    file_reader_init(r*adr, fd);
    while (file_reader_next_line(r*adr, line*adr, 1024) >= 0) {
        split_fields(line*adr);
        if (chroot:nfields >= 4 && strcmp(chroot:f0, name) == 0) {
            if (parse_num_token(chroot:f2, uid*adr) == 1 && parse_num_token(chroot:f3, gid*adr) == 1) {
                chroot:pw_uid = uid;
                chroot:pw_gid = gid;
                chroot:pw_found = 1;
            }
            break;
        }
    }
    sys_close(fd);
}

fn lookup_passwd_by_uid(u64 want_uid) {
    u64 fd = sys_open("/etc/passwd", O_RDONLY, 0);
    FileReader r;
    u8 line[1024];
    u64 uid = 0;
    u64 gid = 0;
    u64 k = 0;
    chroot:pw_found = 0;
    chroot:uname[0] = 0;
    if (syscall_error(fd) == 1) { return; }
    file_reader_init(r*adr, fd);
    while (file_reader_next_line(r*adr, line*adr, 1024) >= 0) {
        split_fields(line*adr);
        if (chroot:nfields >= 4 && parse_num_token(chroot:f2, uid*adr) == 1 && uid == want_uid && parse_num_token(chroot:f3, gid*adr) == 1) {
            chroot:pw_uid = uid;
            chroot:pw_gid = gid;
            chroot:pw_found = 1;
            k = 0;
            while (chroot:f0[k] != 0 && k < 255) {
                chroot:uname[k] = chroot:f0[k];
                k = k + 1;
            }
            chroot:uname[k] = 0;
            break;
        }
    }
    sys_close(fd);
}

fn lookup_group_by_name(u8* name, u64* gid*o) -> u64 {
    u64 fd = sys_open("/etc/group", O_RDONLY, 0);
    FileReader r;
    u8 line[1024];
    u64 g = 0;
    chroot:grp_errno = 0;
    if (syscall_error(fd) == 1) {
        chroot:grp_errno = 0 - fd;
        return(0);
    }
    file_reader_init(r*adr, fd);
    while (file_reader_next_line(r*adr, line*adr, 1024) >= 0) {
        split_fields(line*adr);
        if (chroot:nfields >= 3 && strcmp(chroot:f0, name) == 0 && parse_num_token(chroot:f2, g*adr) == 1) {
            gid = g;
            sys_close(fd);
            return(1);
        }
    }
    sys_close(fd);
    return(0);
}

// Resolve a group token (numeric or /etc/group name); 1 = ok.
fn resolve_group(u8* tok, u64* gid*o) -> u64 {
    u64 v = 0;
    if (parse_num_token(tok, v*adr) == 1) {
        if (v > 4294967295) {
            return(0);
        }
        gid = v;
        return(1);
    }
    return(lookup_group_by_name(tok, gid*adr));
}

// Supplementary groups for pw_name: primary gid first (getgrouplist
// style), then every /etc/group listing the user as a member.
fn build_user_groups() {
    u64 fd = sys_open("/etc/group", O_RDONLY, 0);
    FileReader r;
    u8 line[1024];
    u64 g = 0;
    u64 ms = 0;
    u64 me = 0;
    u64 mt = 0;
    u64 ml = 0;
    chroot:list_count = 0;
    chroot:list_present = 1;
    if (chroot:pw_found == 1 && chroot:uname[0] != 0) {
        list_append(chroot:listbuf*adr, chroot:list_count*adr, chroot:pw_gid);
    }
    if (syscall_error(fd) == 1 || chroot:uname[0] == 0) {
        if (syscall_error(fd) == 0) { sys_close(fd); }
        return;
    }
    file_reader_init(r*adr, fd);
    while (file_reader_next_line(r*adr, line*adr, 1024) >= 0) {
        split_fields(line*adr);
        if (chroot:nfields < 4 || parse_num_token(chroot:f2, g*adr) != 1) {
            continue;
        }
        ms = 0;
        while (chroot:f3[ms] != 0) {
            me = ms;
            while (chroot:f3[me] != 0 && chroot:f3[me] != 44) { me = me + 1; }
            ml = me - ms;
            if (ml == strlen(chroot:uname*adr) && strncmp(chroot:f3 + ms, chroot:uname*adr, ml) == 0) {
                list_append(chroot:listbuf*adr, chroot:list_count*adr, g);
            }
            mt = me;
            if (chroot:f3[mt] == 44) { mt = mt + 1; }
            ms = mt;
        }
    }
    sys_close(fd);
}

// Returns 0 ok, 1 invalid user, 2 invalid group.
fn parse_userspec(u8* spec_in) -> u64 {
    u64 i = 0;
    u64 colon = 0;
    u64 has_colon = 0;
    u64 v = 0;
    u8* grouppart = null;
    chroot:have_uid = 0;
    chroot:have_gid = 0;
    chroot:list_present = 0;
    chroot:list_count = 0;
    chroot:pw_found = 0;
    chroot:uname[0] = 0;
    while (spec_in[i] != 0 && i < 1023) {
        chroot:spec[i] = spec_in[i];
        i = i + 1;
    }
    chroot:spec[i] = 0;
    i = 0;
    while (chroot:spec[i] != 0) {
        if (chroot:spec[i] == 58) {
            colon = i;
            has_colon = 1;
            break;
        }
        i = i + 1;
    }
    if (has_colon == 1) {
        chroot:spec[colon] = 0;
        grouppart = chroot:spec*adr + colon + 1;
        // ":" as the whole group part counts as empty (observed "::")
        if (strcmp(grouppart, ":") == 0) {
            grouppart[0] = 0;
        }
    }
    if (chroot:spec[0] != 0) {
        if (parse_num_token(chroot:spec*adr, v*adr) == 1) {
            if (v > 4294967295) {
                return(1);
            }
            chroot:uid = v;
            chroot:have_uid = 1;
            lookup_passwd_by_uid(v);
        } else {
            lookup_passwd_by_name(chroot:spec*adr);
            if (chroot:pw_found == 0) {
                return(1);
            }
            chroot:uid = chroot:pw_uid;
            chroot:have_uid = 1;
            i = 0;
            while (chroot:spec[i] != 0 && i < 255) {
                chroot:uname[i] = chroot:spec[i];
                i = i + 1;
            }
            chroot:uname[i] = 0;
        }
    }
    if (has_colon == 1 && grouppart[0] != 0) {
        if (resolve_group(grouppart, v*adr) == 0) {
            return(2);
        }
        chroot:gid = v;
        chroot:have_gid = 1;
        if (chroot:have_uid == 1) {
            list_append(chroot:listbuf*adr, chroot:list_count*adr, v);
            chroot:list_present = 1;
        }
    } else if (chroot:have_uid == 1) {
        build_user_groups();
        if (chroot:pw_found == 1) {
            chroot:gid = chroot:pw_gid;
            chroot:have_gid = 1;
        }
    }
    return(0);
}

// --groups list. On error: 1 = numeric-style failure (no suffix),
// 2 = name lookup failure (ENOENT suffix), badtok set to the token.
fn parse_groups_opt(u8* spec_in) -> u64 {
    u64 i = 0;
    u64 start = 0;
    u64 tlen = 0;
    u64 v = 0;
    chroot:glist_count = 0;
    chroot:glist_present = 1;
    while (spec_in[i] != 0 && i < 1023) {
        chroot:gspec[i] = spec_in[i];
        i = i + 1;
    }
    chroot:gspec[i] = 0;
    i = 0;
    while (1) {
        start = i;
        while (chroot:gspec[i] != 0 && chroot:gspec[i] != 44) { i = i + 1; }
        tlen = i - start;
        if (chroot:gspec[i] == 44) {
            chroot:gspec[i] = 0;
            i = i + 1;
        }
        if (tlen > 0) {
            u8* tok = chroot:gspec*adr + start;
            if (parse_num_token(tok, v*adr) == 1 && v <= 4294967295) {
                list_append(chroot:glistbuf*adr, chroot:glist_count*adr, v);
            } else if (numeric_attempt(tok) == 1) {
                chroot:bad_tok = tok;
                return(1);
            } else if (lookup_group_by_name(tok, v*adr) == 1) {
                list_append(chroot:glistbuf*adr, chroot:glist_count*adr, v);
            } else {
                chroot:bad_tok = tok;
                return(2);
            }
        }
        if (chroot:gspec[start + tlen] == 0 && start + tlen >= strlen(chroot:gspec*adr)) {
            // string was truncated at commas in place; loop ends when
            // the original end is reached via the saved length check below
        }
        if (i > 1023) {
            break;
        }
        // End condition: we consumed the terminating NUL of the copy.
        // The copy's commas became NULs, so track position against the
        // original length instead.
        if (start + tlen >= strlen(spec_in)) {
            break;
        }
        if (chroot:gspec[i - 1] != 0) {
            // last advance hit separator at end
            if (i > strlen(spec_in)) {
                break;
            }
        }
    }
    return(0);
}

fn stat_u64(u8* buf, u64 off) -> u64 {
    return(((u64)buf[off]) | ((u64)buf[off + 1] << 8) | ((u64)buf[off + 2] << 16) | ((u64)buf[off + 3] << 24) | ((u64)buf[off + 4] << 32) | ((u64)buf[off + 5] << 40) | ((u64)buf[off + 6] << 48) | ((u64)buf[off + 7] << 56));
}

fn is_old_root(u8* path) -> u64 {
    u8 b1[256];
    u8 b2[256];
    u64 r1 = sys_stat(path, b1*adr);
    u64 r2 = sys_stat("/", b2*adr);
    if (syscall_error(r1) == 1 || syscall_error(r2) == 1) {
        return(0);
    }
    if (stat_u64(b1*adr, 0) != stat_u64(b2*adr, 0)) {
        return(0);
    }
    if (stat_u64(b1*adr, 8) != stat_u64(b2*adr, 8)) {
        return(0);
    }
    return(1);
}

fn exec_errno(u64 r) -> u64 {
    if (syscall_error(r) == 0) {
        return(0);
    }
    return(0 - r);
}

// ENOEXEC fallback: run /bin/sh with {"/bin/sh", candidate, argv[1..]}.
fn exec_shell_fallback(u8* cand, u64 argc, u64 argv, u64 cmdidx, u64 envp) -> u64 {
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
    return(exec_errno(sys_execve("/bin/sh", fb*adr, envp)));
}

// Returns errno on failure; never returns on success.
fn exec_command(u8* cmd, u64 argc, u64 argv, u64 cmdidx, u64 envp) -> u64 {
    u8* path_env = null;
    u64 i = 0;
    u64 j = 0;
    u64 k = 0;
    u64 e = 0;
    u64 saw_eacces = 0;
    u64 last_err = 2;
    u64 has_slash = 0;
    while (cmd[i] != 0) {
        if (cmd[i] == 47) { has_slash = 1; }
        i = i + 1;
    }
    if (has_slash == 1) {
        e = exec_errno(sys_execve(cmd, (u8*)((u64)argv + cmdidx * 8), envp));
        if (e == 8) {
            return(exec_shell_fallback(cmd, argc, argv, cmdidx, envp));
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
            // empty element: current directory
            while (cmd[k] != 0 && k < 4095) {
                chroot:cand[k] = cmd[k];
                k = k + 1;
            }
        } else {
            while (i + k < j && k < 4095) {
                chroot:cand[k] = path_env[i + k];
                k = k + 1;
            }
            if (k < 4095) {
                chroot:cand[k] = 47;
                k = k + 1;
            }
            while (cmd[k - (j - i) - 1] != 0 && k < 4095) {
                chroot:cand[k] = cmd[k - (j - i) - 1];
                k = k + 1;
            }
        }
        chroot:cand[k] = 0;
        e = exec_errno(sys_execve(chroot:cand*adr, (u8*)((u64)argv + cmdidx * 8), envp));
        if (e == 0) {
            return(0);
        }
        if (e == 8) {
            return(exec_shell_fallback(chroot:cand*adr, argc, argv, cmdidx, envp));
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

fn getopt_fail125() -> u64 {
    try_help_line();
    return(125);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 i = 1;
    u8* a = null;
    u8* newroot = null;
    u64 cmdidx = 0;
    u64 end_opts = 0;
    u64 skip_chdir = 0;
    u8* userspec = null;
    u8* groupsopt = null;
    u64 have_userspec = 0;
    u64 have_groups = 0;
    u64 namelen = 0;
    u64 has_eq = 0;
    u64 j = 0;
    u64 optkind = 0;
    u64 r = 0;
    u64 err = 0;
    u8* badtok = null;
    u8* shell = null;
    u64 perr = 0;
    u8* val = null;
    u8 bbuf[2];
    u8* shargv[3];
    chroot:prog_full = get_arg(argv, 0);
    chroot:prog_base = chroot:prog_full;
    i = 0;
    while (chroot:prog_full[i] != 0) {
        if (chroot:prog_full[i] == 47) {
            chroot:prog_base = chroot:prog_full + i + 1;
        }
        i = i + 1;
    }
    i = 1;
    while (i < argc) {
        a = get_arg(argv, i);
        if (end_opts == 0 && strcmp(a, "--") == 0) {
            end_opts = 1;
            i = i + 1;
            continue;
        }
        if (end_opts == 0 && a[0] == 45 && a[1] == 45 && a[2] != 0) {
            namelen = strlen(a + 2);
            has_eq = 0;
            j = 0;
            while (j < namelen) {
                if (a[2 + j] == 61) {
                    has_eq = 1;
                    namelen = j;
                    break;
                }
                j = j + 1;
            }
            optkind = 0;
            if (namelen == 0) {
                eprint(chroot:prog_full);
                eprint(": option '");
                eprint(a);
                eprint("' is ambiguous; possibilities: '--groups' '--userspec' '--skip-chdir' '--help' '--version'\n");
                return(getopt_fail125());
            }
            // prefix match in declaration order; all first letters differ
            if (strncmp(a + 2, "groups", namelen) == 0) {
                optkind = 1;
            } else if (strncmp(a + 2, "userspec", namelen) == 0) {
                optkind = 2;
            } else if (strncmp(a + 2, "skip-chdir", namelen) == 0) {
                optkind = 3;
            } else if (strncmp(a + 2, "help", namelen) == 0) {
                optkind = 4;
            } else if (strncmp(a + 2, "version", namelen) == 0) {
                optkind = 5;
            }
            if (optkind == 0) {
                eprint(chroot:prog_full);
                eprint(": unrecognized option '");
                eprint(a);
                eprint("'\n");
                return(getopt_fail125());
            }
            if (optkind >= 3 && has_eq == 1) {
                eprint(chroot:prog_full);
                eprint(": option '--");
                if (optkind == 3) { eprint("skip-chdir"); }
                if (optkind == 4) { eprint("help"); }
                if (optkind == 5) { eprint("version"); }
                eprint("' doesn't allow an argument\n");
                return(getopt_fail125());
            }
            if (optkind == 4) {
                print_help();
                return(0);
            }
            if (optkind == 5) {
                print_version();
                return(0);
            }
            if (optkind == 3) {
                skip_chdir = 1;
                i = i + 1;
                continue;
            }
            // required-argument options
            val = null;
            if (has_eq == 1) {
                val = a + 2 + namelen + 1;
            } else if (i + 1 < argc) {
                val = get_arg(argv, i + 1);
                i = i + 1;
            } else {
                eprint(chroot:prog_full);
                eprint(": option '--");
                if (optkind == 1) { eprint("groups"); }
                if (optkind == 2) { eprint("userspec"); }
                eprint("' requires an argument\n");
                return(getopt_fail125());
            }
            if (optkind == 1) {
                groupsopt = val;
                have_groups = 1;
            } else {
                userspec = val;
                have_userspec = 1;
            }
            i = i + 1;
            continue;
        }
        if (end_opts == 0 && a[0] == 45 && a[1] != 0 && a[1] != 45) {
            eprint(chroot:prog_full);
            eprint(": invalid option -- '");
            bbuf[0] = a[1];
            bbuf[1] = 0;
            eprint(bbuf*adr);
            eprint("'\n");
            return(getopt_fail125());
        }
        newroot = a;
        cmdidx = i + 1;
        break;
    }
    if (newroot == null) {
        eprint(chroot:prog_base);
        eprint(": missing operand\n");
        try_help_line();
        return(125);
    }
    if (skip_chdir == 1 && is_old_root(newroot) == 0) {
        eprint(chroot:prog_base);
        eprint(": option --skip-chdir only permitted if NEWROOT is old '/'\n");
        try_help_line();
        return(125);
    }
    r = syscall1(161, newroot);
    if (syscall_error(r) == 1) {
        eprint(chroot:prog_base);
        eprint(": cannot change root directory to '");
        eprint(newroot);
        eprint("': ");
        eprint(strerror(0 - r));
        eprint("\n");
        return(125);
    }
    if (skip_chdir == 0) {
        r = sys_chdir("/");
        if (syscall_error(r) == 1) {
            eprint(chroot:prog_base);
            eprint(": cannot change working directory to '/': ");
            eprint(strerror(0 - r));
            eprint("\n");
            return(125);
        }
    }
    if (have_userspec == 1) {
        perr = parse_userspec(userspec);
        if (perr == 1) {
            eprint(chroot:prog_base);
            eprint(": invalid user\n");
            return(125);
        }
        if (perr == 2) {
            eprint(chroot:prog_base);
            eprint(": invalid group\n");
            return(125);
        }
    }
    if (have_groups == 1) {
        perr = parse_groups_opt(groupsopt);
        if (perr != 0) {
            eprint(chroot:prog_base);
            eprint(": invalid group ");
            eprint_char(226);
            eprint_char(128);
            eprint_char(152);
            eprint(chroot:bad_tok);
            eprint_char(226);
            eprint_char(128);
            eprint_char(153);
            if (perr == 2 && chroot:grp_errno != 0) {
                eprint(": ");
                eprint(strerror(chroot:grp_errno));
            }
            eprint("\n");
            return(125);
        }
    }
    if (have_groups == 1) {
        r = syscall2(116, chroot:glist_count, chroot:glistbuf*adr);
        err = exec_errno(r);
        if (err != 0) {
            eprint(chroot:prog_base);
            eprint(": failed to set supplemental groups: ");
            eprint(strerror(err));
            eprint("\n");
            return(125);
        }
    } else if (chroot:list_present == 1) {
        r = syscall2(116, chroot:list_count, chroot:listbuf*adr);
        err = exec_errno(r);
        if (err != 0) {
            eprint(chroot:prog_base);
            eprint(": failed to set supplemental groups: ");
            eprint(strerror(err));
            eprint("\n");
            return(125);
        }
    }
    if (chroot:have_gid == 1) {
        r = syscall1(106, chroot:gid);
        err = exec_errno(r);
        if (err != 0) {
            eprint(chroot:prog_base);
            eprint(": failed to set group-ID: ");
            eprint(strerror(err));
            eprint("\n");
            return(125);
        }
    }
    if (chroot:have_uid == 1) {
        r = syscall1(105, chroot:uid);
        err = exec_errno(r);
        if (err != 0) {
            eprint(chroot:prog_base);
            eprint(": failed to set user-ID: ");
            eprint(strerror(err));
            eprint("\n");
            return(125);
        }
    }
    if (cmdidx >= argc) {
        shell = getenv(envp, "SHELL");
        if (shell == null) {
            shell = "/bin/sh";
        }
        shargv[0] = shell;
        shargv[1] = "-i";
        shargv[2] = null;
        err = exec_errno(sys_execve(shell, shargv*adr, envp));
        if (err == 8) {
            err = exec_errno(sys_execve("/bin/sh", shargv*adr, envp));
        }
        eprint(chroot:prog_base);
        eprint(": failed to run command ");
        eprint_char(226);
        eprint_char(128);
        eprint_char(152);
        eprint(shell);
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
    err = exec_command(get_arg(argv, cmdidx), argc, argv, cmdidx, envp);
    eprint(chroot:prog_base);
    eprint(": failed to run command ");
    eprint_char(226);
    eprint_char(128);
    eprint_char(152);
    eprint(get_arg(argv, cmdidx));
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
