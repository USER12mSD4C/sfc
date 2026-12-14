sc.true
// passwd - change a user's password (Wand port, mirrors the former
// Rust sfc passwd: /etc/shadow rewrite with lock file, $6$ hashing).

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <mem>
#import "sha512crypt"

sect.passwd
    u8 caller[256];
    u8 pw1[16384];
    u8 pw2[16384];
    u8 hashbuf[512];
    u8 settingbuf[512];
    u8 storedbuf[1024];
    u8 daysbuf[32];
    u8 shadowbuf[1048576];
EOS

fn store_u64(u8* base, u64 idx, u64 v) {
    u64* p*o = base + idx * 8;
    p = v;
}

fn load_u64(u8* base, u64 idx) -> u64 {
    u64* p*i = base + idx * 8;
    return(p);
}

fn write_all_fd(u64 fd, u8* buf, u64 len) -> u64 {
    u64 off = 0;
    u64 w = 0;
    while (off < len) {
        w = sys_write(fd, buf + off, len - off);
        if (syscall_error(w) == 1) {
            return(0);
        }
        off = off + w;
    }
    return(1);
}

fn print_os_error(u64 e) {
    u8 nb[32];
    eprint("passwd: ");
    eprint(strerror(e));
    eprint(" (os error ");
    utoa(e, nb*adr);
    eprint(nb*adr);
    eprint(")\n");
}

fn is_cont(u8 c) -> u64 {
    if (c >= 128 && c <= 191) {
        return(1);
    }
    return(0);
}

fn utf8_valid(u8* s, u64 len) -> u64 {
    u64 i = 0;
    u8 c = 0;
    u8 c2 = 0;
    while (i < len) {
        c = s[i];
        if (c < 128) {
            i = i + 1;
        } else if (c >= 194 && c <= 223) {
            if (i + 1 >= len || is_cont(s[i + 1]) == 0) {
                return(0);
            }
            i = i + 2;
        } else if (c == 224) {
            if (i + 2 >= len) {
                return(0);
            }
            c2 = s[i + 1];
            if (c2 < 160 || c2 > 191 || is_cont(s[i + 2]) == 0) {
                return(0);
            }
            i = i + 3;
        } else if ((c >= 225 && c <= 236) || c == 238 || c == 239) {
            if (i + 2 >= len || is_cont(s[i + 1]) == 0 || is_cont(s[i + 2]) == 0) {
                return(0);
            }
            i = i + 3;
        } else if (c == 237) {
            if (i + 2 >= len) {
                return(0);
            }
            c2 = s[i + 1];
            if (c2 < 128 || c2 > 159 || is_cont(s[i + 2]) == 0) {
                return(0);
            }
            i = i + 3;
        } else if (c == 240) {
            if (i + 3 >= len) {
                return(0);
            }
            c2 = s[i + 1];
            if (c2 < 144 || c2 > 191 || is_cont(s[i + 2]) == 0 || is_cont(s[i + 3]) == 0) {
                return(0);
            }
            i = i + 4;
        } else if (c >= 241 && c <= 243) {
            if (i + 3 >= len || is_cont(s[i + 1]) == 0 || is_cont(s[i + 2]) == 0 || is_cont(s[i + 3]) == 0) {
                return(0);
            }
            i = i + 4;
        } else if (c == 244) {
            if (i + 3 >= len) {
                return(0);
            }
            c2 = s[i + 1];
            if (c2 < 128 || c2 > 143 || is_cont(s[i + 2]) == 0 || is_cont(s[i + 3]) == 0) {
                return(0);
            }
            i = i + 4;
        } else {
            return(0);
        }
    }
    return(1);
}

fn read_secret(u64 in_fd, u64 out_fd, u8* prompt, u8* dst, u64* len_out*o) -> u64 {
    u8 tbuf[64];
    u8 save[64];
    u8 ch[1];
    u64 has_term = 0;
    u64 i = 0;
    u64 len = 0;
    u64 fail = 0;
    u64 r = 0;
    u64 w = 0;
    if (write_all_fd(out_fd, prompt, strlen(prompt)) == 0) {
        return(0);
    }
    while (i < 64) {
        tbuf[i] = 0;
        save[i] = 0;
        i = i + 1;
    }
    if (syscall_error(sys_ioctl(in_fd, 0x5401, (u64)tbuf*adr)) == 0) {
        has_term = 1;
        i = 0;
        while (i < 64) {
            save[i] = tbuf[i];
            i = i + 1;
        }
        w = (u64)tbuf[12] | (((u64)tbuf[13]) << 8) | (((u64)tbuf[14]) << 16) | (((u64)tbuf[15]) << 24);
        w = w & 18446744073709551607;
        tbuf[12] = (u8)(w & 255);
        tbuf[13] = (u8)((w >> 8) & 255);
        tbuf[14] = (u8)((w >> 16) & 255);
        tbuf[15] = (u8)((w >> 24) & 255);
        sys_ioctl(in_fd, 0x540B, (u64)tbuf*adr);
    }
    while (1) {
        r = sys_read(in_fd, ch*adr, 1);
        if (syscall_error(r) == 1) {
            fail = 1;
            break;
        }
        if (r == 0) {
            break;
        }
        if (ch[0] == 10) {
            break;
        }
        if (ch[0] == 13) {
            continue;
        }
        if (len < 16383) {
            dst[len] = ch[0];
            len = len + 1;
        }
    }
    if (has_term == 1) {
        sys_ioctl(in_fd, 0x5402, (u64)save*adr);
    }
    if (write_all_fd(out_fd, "\n", 1) == 0) {
        fail = 1;
    }
    if (fail == 1) {
        return(0);
    }
    if (utf8_valid(dst, len) == 0) {
        return(0);
    }
    dst[len] = 0;
    len_out = len;
    return(1);
}

fn read_file_cap(u8* path, u8* buf, u64 cap) -> u64 {
    u64 fd = sys_open(path, 0, 0);
    u64 n = 0;
    u64 got = 0;
    if (syscall_error(fd) == 1) {
        buf[0] = 0;
        return(0);
    }
    while (n < cap) {
        got = sys_read(fd, buf + n, cap - n);
        if (got == 0 || syscall_error(got) == 1) {
            break;
        }
        n = n + got;
    }
    sys_close(fd);
    buf[n] = 0;
    return(n);
}

fn copy_str_range(u8* dst, u64 cap, u8* src, u64 start, u64 len) {
    u64 i = 0;
    while (i < len && i + 1 < cap) {
        dst[i] = src[start + i];
        i = i + 1;
    }
    dst[i] = 0;
}

fn field_range(u8* buf, u64 len, u64 want_field, u64* start_out*o, u64* len_out*o) -> u64 {
    u64 f = 0;
    u64 start = 0;
    u64 i = 0;
    while (i <= len) {
        if (i == len || buf[i] == 58) {
            if (f == want_field) {
                start_out = start;
                len_out = i - start;
                return(1);
            }
            f = f + 1;
            start = i + 1;
        }
        i = i + 1;
    }
    return(0);
}

fn lookup_uid_name(u64 uid, u8* out, u64 cap) -> u64 {
    u8* buf = malloc(262144);
    u64 len = 0;
    u64 pos = 0;
    u64 fs = 0;
    u64 fl = 0;
    u64 found = 0;
    u64 ls = 0;
    u64 v = 0;
    u64 k = 0;
    u64 ok = 0;
    if (buf == null) {
        return(0);
    }
    len = read_file_cap("/etc/passwd", buf, 262143);
    while (pos < len && found == 0) {
        ls = pos;
        while (pos < len && buf[pos] != 10) {
            pos = pos + 1;
        }
        if (field_range(buf + ls, pos - ls, 2, fs*adr, fl*adr) == 1) {
            v = 0;
            k = 0;
            ok = fl > 0;
            while (k < fl) {
                if (buf[ls + fs + k] < 48 || buf[ls + fs + k] > 57) {
                    ok = 0;
                }
                v = v * 10 + (u64)(buf[ls + fs + k] - 48);
                k = k + 1;
            }
            if (ok == 1 && v == uid) {
                if (field_range(buf + ls, pos - ls, 0, fs*adr, fl*adr) == 1) {
                    copy_str_range(out, cap, buf, ls + fs, fl);
                    found = 1;
                }
            }
        }
        pos = pos + 1;
    }
    return(found);
}

fn user_exists2(u8* name) -> u64 {
    u8* buf = malloc(262144);
    u64 len = 0;
    u64 pos = 0;
    u64 fs = 0;
    u64 fl = 0;
    u64 found = 0;
    u64 nlen = strlen(name);
    u64 ls = 0;
    u64 v = 0;
    u64 k = 0;
    u64 ok = 0;
    if (buf == null) {
        return(0);
    }
    len = read_file_cap("/etc/passwd", buf, 262143);
    while (pos < len && found == 0) {
        ls = pos;
        while (pos < len && buf[pos] != 10) {
            pos = pos + 1;
        }
        if (field_range(buf + ls, pos - ls, 0, fs*adr, fl*adr) == 1 && fl == nlen) {
            u64 k = 0;
            u64 eq = 1;
            while (k < fl) {
                if (buf[ls + fs + k] != name[k]) {
                    eq = 0;
                }
                k = k + 1;
            }
            if (eq == 1) {
                found = 1;
            }
        }
        pos = pos + 1;
    }
    return(found);
}

fn row_name_eq(u8* line, u64 llen, u8* name) -> u64 {
    u64 nl = strlen(name);
    u64 i = 0;
    if (llen < nl) {
        return(0);
    }
    while (i < nl) {
        if (line[i] != name[i]) {
            return(0);
        }
        i = i + 1;
    }
    if (llen == nl) {
        return(1);
    }
    if (line[nl] == 58) {
        return(1);
    }
    return(0);
}

fn row_field1(u8* line, u64 llen, u8* out, u64 cap) -> u64 {
    u64 fs = 0;
    u64 fl = 0;
    if (field_range(line, llen, 1, fs*adr, fl*adr) == 0) {
        out[0] = 0;
        return(0);
    }
    copy_str_range(out, cap, line, fs, fl);
    return(1);
}

fn rebuild_row(u8* line, u64 llen, u8* hash, u8* days, u8* out, u64 cap) -> u64 {
    u64 o = 0;
    u64 f = 0;
    u64 fs = 0;
    u64 fl = 0;
    u64 k = 0;
    u8* src = line;
    u64 srclen = fl;
    while (f < 9) {
        if (f > 0) {
            if (o < cap - 1) {
                out[o] = 58;
                o = o + 1;
            }
        }
        if (f == 1) {
            src = hash;
            srclen = strlen(hash);
        } else if (f == 2) {
            src = days;
            srclen = strlen(days);
        } else if (field_range(line, llen, f, fs*adr, fl*adr) == 1) {
            src = line + fs;
            srclen = fl;
        } else {
            src = line;
            srclen = 0;
        }
        k = 0;
        while (k < srclen && o < cap - 1) {
            out[o] = src[k];
            o = o + 1;
            k = k + 1;
        }
        f = f + 1;
    }
    out[o] = 0;
    return(o);
}

fn sleep_ms(u64 ms) {
    u64 ts[2];
    u64 rem[2];
    ts[0] = ms / 1000;
    ts[1] = (ms % 1000) * 1000000;
    rem[0] = 0;
    rem[1] = 0;
    sys_nanosleep(ts*adr, rem*adr);
}

fn acquire_lock2() -> u64 {
    u64 tries = 0;
    u64 fd = 0;
    while (tries < 50) {
        fd = sys_open("/etc/shadow.lock", 193, 420);
        if (syscall_error(fd) != 1) {
            sys_close(fd);
            return(1);
        }
        sleep_ms(100);
        tries = tries + 1;
    }
    return(0);
}

fn blank_line(u8* s, u64 len) -> u64 {
    u64 i = 0;
    while (i < len) {
        if (s[i] != 32 && s[i] != 9) {
            return(0);
        }
        i = i + 1;
    }
    return(1);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u8* target = null;
    u8* user_env = null;
    u64 euid = sys_geteuid();
    u64 uid = sys_getuid();
    u64 tty_fd = 0;
    u64 in_fd = 0;
    u64 out_fd = 1;
    u64 pwlen = 0;
    u64 pwlen2 = 0;
    u8* rows = null;
    u64 rows_cap = 128;
    u64 rows_len = 0;
    u64 shadow_len = 0;
    u64 pos = 0;
    u64 seg_start = 0;
    u64 seg_end = 0;
    u8* line_copy = null;
    u64 i = 0;
    u64 found_row = 18446744073709551615;
    u64 stored_len = 0;
    u64 computed_len = 0;
    u64 tloc = 0;
    u64 days = 0;
    u8 raw[16];
    u8* b64tab = "./0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
    u64 so = 0;
    u64 result = 1;
    u64 locked = 0;
    u8* new_content = null;
    u64 content_len = 0;
    u64 tfd = 0;
    u64 werr = 0;
    u64 k = 0;
    u8* row = null;
    u8* newline = null;
    u8* nrows = null;
    u64 o = 0;
    u64 tl = 0;
    u64 hl = 0;
    u64 dl = 0;
    u64 wr = 0;
    u64 woff = 0;
    u64 rl = 0;
    mem_init(16777216);
    if (lookup_uid_name(uid, passwd:caller*adr, 256) == 0) {
        user_env = getenv(envp, "USER");
        if (user_env != null) {
            copy_str_range(passwd:caller*adr, 256, user_env, 0, strlen(user_env));
        } else {
            copy_str_range(passwd:caller*adr, 256, "root", 0, 4);
        }
    }
    if (argc > 1) {
        target = get_arg(argv, 1);
    } else {
        target = passwd:caller*adr;
    }
    if (euid != 0 && strcmp(target, passwd:caller*adr) != 0) {
        eprint("passwd: only root can change other users' passwords\n");
        return(1);
    }
    if (user_exists2(target) == 0) {
        eprint("passwd: unknown user ");
        eprint(target);
        eprint("\n");
        return(1);
    }
    tty_fd = sys_open("/dev/tty", 2, 0);
    if (syscall_error(tty_fd) != 1) {
        in_fd = tty_fd;
        out_fd = tty_fd;
    } else {
        in_fd = 0;
        out_fd = 1;
    }
    out_str("Changing password for ");
    out_str(target);
    out_str(".\n");
    out_flush();
    shadow_len = read_file_cap("/etc/shadow", passwd:shadowbuf*adr, 1048575);
    rows = malloc(rows_cap * 8);
    if (rows == null) {
        return(1);
    }
    pos = 0;
    while (pos < shadow_len) {
        seg_start = pos;
        while (pos < shadow_len && passwd:shadowbuf[pos] != 10) {
            pos = pos + 1;
        }
        seg_end = pos;
        if (pos < shadow_len) {
            pos = pos + 1;
        }
        if (seg_end > seg_start && passwd:shadowbuf[seg_end - 1] == 13) {
            seg_end = seg_end - 1;
        }
        if (blank_line(passwd:shadowbuf*adr + seg_start, seg_end - seg_start) == 0) {
            line_copy = malloc(seg_end - seg_start + 1);
            if (line_copy != null) {
                copy_str_range(line_copy, seg_end - seg_start + 1, passwd:shadowbuf*adr, seg_start, seg_end - seg_start);
                if (rows_len >= rows_cap) {
                    nrows = malloc(rows_cap * 2 * 8);
                    if (nrows != null) {
                        memcpy(nrows, rows, rows_len * 8);
                        rows = nrows;
                        rows_cap = rows_cap * 2;
                    }
                }
                store_u64(rows, rows_len, (u64)line_copy);
                rows_len = rows_len + 1;
            }
        }
    }
    if (euid != 0) {
        stored_len = 0;
        passwd:storedbuf[0] = 0;
        i = 0;
        while (i < rows_len) {
            row = (u8*)load_u64(rows, i);
            if (row_name_eq(row, strlen(row), target) == 1) {
                row_field1(row, strlen(row), passwd:storedbuf*adr, 1024);
                found_row = i;
            }
            i = i + 1;
        }
        stored_len = strlen(passwd:storedbuf*adr);
        if (stored_len == 0 || passwd:storedbuf[0] == 33 || passwd:storedbuf[0] == 42) {
            eprint("passwd: account is locked\n");
            return(1);
        }
        if (read_secret(in_fd, out_fd, "Current password: ", passwd:pw1*adr, pwlen*adr) == 0) {
            eprint("passwd: cannot read password\n");
            return(1);
        }
        computed_len = crypt6_hash(passwd:pw1*adr, pwlen, passwd:storedbuf*adr, passwd:hashbuf*adr);
        if (computed_len == 0 || strcmp(passwd:hashbuf*adr, passwd:storedbuf*adr) != 0) {
            eprint("passwd: incorrect password\n");
            return(1);
        }
    }
    while (1) {
        if (read_secret(in_fd, out_fd, "New password: ", passwd:pw1*adr, pwlen*adr) == 0) {
            eprint("passwd: cannot read password\n");
            return(1);
        }
        if (pwlen == 0) {
            eprint("passwd: empty password rejected\n");
            continue;
        }
        break;
    }
    if (read_secret(in_fd, out_fd, "Retype new password: ", passwd:pw2*adr, pwlen2*adr) == 0) {
        eprint("passwd: cannot read password\n");
        return(1);
    }
    if (strcmp(passwd:pw1*adr, passwd:pw2*adr) != 0) {
        eprint("passwd: passwords do not match\n");
        return(1);
    }
    if (sys_getrandom(raw*adr, 16, 0) != 16) {
        eprint("passwd: failed to hash password\n");
        return(1);
    }
    passwd:settingbuf[0] = 36;
    passwd:settingbuf[1] = 54;
    passwd:settingbuf[2] = 36;
    so = 3;
    i = 0;
    while (i < 16) {
        passwd:settingbuf[so] = b64tab[(u64)raw[i] & 63];
        so = so + 1;
        i = i + 1;
    }
    passwd:settingbuf[so] = 0;
    if (crypt6_hash(passwd:pw1*adr, pwlen, passwd:settingbuf*adr, passwd:hashbuf*adr) == 0) {
        eprint("passwd: failed to hash password\n");
        return(1);
    }
    sys_time(tloc*adr);
    days = tloc / 86400;
    utoa(days, passwd:daysbuf*adr);
    if (acquire_lock2() == 0) {
        eprint("passwd: cannot lock /etc/shadow\n");
        return(1);
    }
    locked = 1;
    found_row = 18446744073709551615;
    i = 0;
    while (i < rows_len) {
        row = (u8*)load_u64(rows, i);
        if (row_name_eq(row, strlen(row), target) == 1 && found_row == 18446744073709551615) {
            found_row = i;
        }
        i = i + 1;
    }
    if (found_row != 18446744073709551615) {
        row = (u8*)load_u64(rows, found_row);
        newline = malloc(4096);
        if (newline != null) {
            rebuild_row(row, strlen(row), passwd:hashbuf*adr, passwd:daysbuf*adr, newline, 4096);
            store_u64(rows, found_row, (u64)newline);
        }
    } else {
        newline = malloc(4096);
        if (newline != null) {
            o = 0;
            tl = strlen(target);
            hl = strlen(passwd:hashbuf*adr);
            dl = strlen(passwd:daysbuf*adr);
            k = 0;
            while (k < tl) {
                newline[o] = target[k];
                o = o + 1;
                k = k + 1;
            }
            newline[o] = 58;
            o = o + 1;
            k = 0;
            while (k < hl) {
                newline[o] = passwd:hashbuf[k];
                o = o + 1;
                k = k + 1;
            }
            newline[o] = 58;
            o = o + 1;
            k = 0;
            while (k < dl) {
                newline[o] = passwd:daysbuf[k];
                o = o + 1;
                k = k + 1;
            }
            copy_str_range(newline + o, 4096 - o, ":0:99999:7:::", 0, 14);
            o = o + 14;
            newline[o] = 0;
            if (rows_len >= rows_cap) {
                nrows = malloc(rows_cap * 2 * 8);
                if (nrows != null) {
                    memcpy(nrows, rows, rows_len * 8);
                    rows = nrows;
                    rows_cap = rows_cap * 2;
                }
            }
            store_u64(rows, rows_len, (u64)newline);
            rows_len = rows_len + 1;
        }
    }
    content_len = 1;
    i = 0;
    while (i < rows_len) {
        content_len = content_len + strlen((u8*)load_u64(rows, i)) + 1;
        i = i + 1;
    }
    new_content = malloc(content_len + 1);
    if (new_content != null) {
        o = 0;
        i = 0;
        while (i < rows_len) {
            row = (u8*)load_u64(rows, i);
            rl = strlen(row);
            k = 0;
            while (k < rl) {
                new_content[o] = row[k];
                o = o + 1;
                k = k + 1;
            }
            new_content[o] = 10;
            o = o + 1;
            i = i + 1;
        }
        tfd = sys_open("/etc/shadow.tmp", 577, 384);
        if (syscall_error(tfd) == 1) {
            print_os_error(0 - tfd);
        } else {
            werr = 18446744073709551615;
            wr = sys_fchmod(tfd, 384);
            if (syscall_error(wr) == 1) {
                werr = 0 - wr;
            }
            if (werr == 18446744073709551615) {
                woff = 0;
                while (woff < o) {
                    wr = sys_write(tfd, new_content + woff, o - woff);
                    if (syscall_error(wr) == 1) {
                        werr = 0 - wr;
                        break;
                    }
                    woff = woff + wr;
                }
            }
            if (werr == 18446744073709551615) {
                wr = sys_fsync(tfd);
                if (syscall_error(wr) == 1) {
                    werr = 0 - wr;
                }
            }
            sys_close(tfd);
            if (werr != 18446744073709551615) {
                print_os_error(werr);
            } else {
                wr = sys_rename("/etc/shadow.tmp", "/etc/shadow");
                if (syscall_error(wr) == 1) {
                    print_os_error(0 - wr);
                } else {
                    result = 0;
                }
            }
        }
    }
    sys_unlink("/etc/shadow.lock");
    locked = locked;
    if (result == 0) {
        out_str("passwd: password changed successfully\n");
        out_flush();
        return(0);
    }
    return(1);
}
