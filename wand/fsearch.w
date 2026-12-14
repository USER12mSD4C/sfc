sc.true
// fsearch - recursively search file contents for a pattern (Wand port,
// mirrors the former Rust sfc fsearch).

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <mem>

sect.fsearch
    u8* pat = null;
    u64 pat_len = 0;
    u8* filebuf = null;
EOS

fn out_bytes(u8* s, u64 off, u64 len) {
    u64 i = 0;
    while (i < len) {
        out_char(s[off + i]);
        i = i + 1;
    }
}

fn is_cont(u8 c) -> u64 {
    if (c >= 128 && c <= 191) {
        return(1);
    }
    return(0);
}

fn utf8_valid(u8* s, u64 start, u64 len) -> u64 {
    u64 i = start;
    u64 end = start + len;
    u8 c = 0;
    u8 c2 = 0;
    while (i < end) {
        c = s[i];
        if (c < 128) {
            i = i + 1;
        } else if (c >= 194 && c <= 223) {
            if (i + 1 >= end || is_cont(s[i + 1]) == 0) {
                return(0);
            }
            i = i + 2;
        } else if (c == 224) {
            if (i + 2 >= end) {
                return(0);
            }
            c2 = s[i + 1];
            if (c2 < 160 || c2 > 191 || is_cont(s[i + 2]) == 0) {
                return(0);
            }
            i = i + 3;
        } else if ((c >= 225 && c <= 236) || c == 238 || c == 239) {
            if (i + 2 >= end || is_cont(s[i + 1]) == 0 || is_cont(s[i + 2]) == 0) {
                return(0);
            }
            i = i + 3;
        } else if (c == 237) {
            if (i + 2 >= end) {
                return(0);
            }
            c2 = s[i + 1];
            if (c2 < 128 || c2 > 159 || is_cont(s[i + 2]) == 0) {
                return(0);
            }
            i = i + 3;
        } else if (c == 240) {
            if (i + 3 >= end) {
                return(0);
            }
            c2 = s[i + 1];
            if (c2 < 144 || c2 > 191 || is_cont(s[i + 2]) == 0 || is_cont(s[i + 3]) == 0) {
                return(0);
            }
            i = i + 4;
        } else if (c >= 241 && c <= 243) {
            if (i + 3 >= end || is_cont(s[i + 1]) == 0 || is_cont(s[i + 2]) == 0 || is_cont(s[i + 3]) == 0) {
                return(0);
            }
            i = i + 4;
        } else if (c == 244) {
            if (i + 3 >= end) {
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

fn find_sub(u8* buf, u64 start, u64 len, u8* needle, u64 nlen, u64* found_off*o) -> u64 {
    u64 i = 0;
    u64 j = 0;
    u64 ok = 0;
    if (nlen == 0) {
        found_off = start;
        return(1);
    }
    if (nlen > len) {
        return(0);
    }
    while (i + nlen <= len) {
        ok = 1;
        j = 0;
        while (j < nlen) {
            if (buf[start + i + j] != needle[j]) {
                ok = 0;
            }
            j = j + 1;
        }
        if (ok == 1) {
            found_off = start + i;
            return(1);
        }
        i = i + 1;
    }
    return(0);
}

fn search_in_file(u8* path) {
    u64 cap = 33554432;
    u64 fd = sys_open(path, 0, 0);
    u64 n = 0;
    u64 pos = 0;
    u64 seg_start = 0;
    u64 seg_end = 0;
    u64 line_idx = 0;
    u64 hit = 0;
    u8 nb[32];
    if (syscall_error(fd) == 1) {
        return;
    }
    while (n < cap) {
        u64 got = sys_read(fd, fsearch:filebuf + n, cap - n);
        if (got == 0 || syscall_error(got) == 1) {
            break;
        }
        n = n + got;
    }
    sys_close(fd);
    pos = 0;
    while (pos < n) {
        seg_start = pos;
        while (pos < n && fsearch:filebuf[pos] != 10) {
            pos = pos + 1;
        }
        seg_end = pos;
        if (pos < n) {
            pos = pos + 1;
        }
        if (seg_end > seg_start && fsearch:filebuf[seg_end - 1] == 13) {
            seg_end = seg_end - 1;
        }
        if (utf8_valid(fsearch:filebuf, seg_start, seg_end - seg_start) == 1) {
            if (find_sub(fsearch:filebuf, seg_start, seg_end - seg_start, fsearch:pat, fsearch:pat_len, hit*adr) == 1) {
                out_str("[38;2;137;180;250m");
                out_str(path);
                out_str("[0m:");
                out_str("[38;2;249;226;175m");
                utoa(line_idx + 1, nb*adr);
                out_str(nb*adr);
                out_str("[0m: ");
                out_bytes(fsearch:filebuf, seg_start, hit - seg_start);
                out_str("[1;38;2;243;139;168m");
                out_bytes(fsearch:filebuf, hit, fsearch:pat_len);
                out_str("[0m");
                out_bytes(fsearch:filebuf, hit + fsearch:pat_len, seg_end - hit - fsearch:pat_len);
                out_char(10);
            }
        }
        line_idx = line_idx + 1;
    }
}

fn join_path(u8* dst, u64 cap, u8* dir, u8* name) {
    u64 o = 0;
    u64 i = 0;
    u64 dlen = strlen(dir);
    while (dir[i] != 0 && o < cap - 1) {
        dst[o] = dir[i];
        o = o + 1;
        i = i + 1;
    }
    if (dlen > 0 && dir[dlen - 1] != 47) {
        if (o < cap - 1) {
            dst[o] = 47;
            o = o + 1;
        }
    }
    i = 0;
    while (name[i] != 0 && o < cap - 1) {
        dst[o] = name[i];
        o = o + 1;
        i = i + 1;
    }
    dst[o] = 0;
}

fn is_dot_or_dotdot(u8* s) -> u64 {
    if (s[0] == 46 && s[1] == 0) {
        return(1);
    }
    if (s[0] == 46 && s[1] == 46 && s[2] == 0) {
        return(1);
    }
    return(0);
}

fn skip_dir_name(u8* s) -> u64 {
    if (s[0] == 46) {
        return(1);
    }
    if (strcmp(s, "target") == 0) {
        return(1);
    }
    if (strcmp(s, "node_modules") == 0) {
        return(1);
    }
    return(0);
}

fn visit_dirs(u8* dir) {
    u64 fd = sys_open(dir, 0, 0);
    u8 sub[8192];
    u8 lbuf[4096];
    i64 r = 0;
    u64 pos = 0;
    u64 reclen = 0;
    u8* ent = null;
    u8* name = null;
    Stat st;
    if (syscall_error(fd) == 1) {
        return;
    }
    while (1) {
        r = sys_getdents64(fd, lbuf*adr, 4096);
        if (r <= 0) {
            break;
        }
        pos = 0;
        while (pos < (u64)r) {
            ent = lbuf*adr + pos;
            reclen = (u64)ent[16] + (u64)ent[17] * 256;
            name = ent + 19;
            if (reclen == 0) {
                break;
            }
            if (is_dot_or_dotdot(name) == 0) {
                join_path(sub*adr, 8192, dir, name);
                if (syscall_error(sys_stat(sub*adr, st*adr)) == 0 && (st.mode & S_IFMT) == S_IFDIR) {
                    if (skip_dir_name(name) == 0) {
                        visit_dirs(sub*adr);
                    }
                } else {
                    search_in_file(sub*adr);
                }
            }
            pos = pos + reclen;
        }
    }
    sys_close(fd);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u8* target = ".";
    u8* pattern = null;
    Stat st;
    if (argc > 1) {
        u8* first = get_arg(argv, 1);
        if (strcmp(first, "--help") == 0) {
            out_str("Usage: fsearch <pattern> [directory]\nRecursively search for pattern in files under directory (default: .).\n");
            out_flush();
            return(0);
        }
        if (strcmp(first, "--version") == 0) {
            out_str("fsearch (sfc) 1.6.0\n");
            out_flush();
            return(0);
        }
    }
    if (argc < 2) {
        eprint("Usage: fsearch <pattern> [directory]\n");
        return(1);
    }
    pattern = get_arg(argv, 1);
    if (argc > 2) {
        target = get_arg(argv, 2);
    }
    if (syscall_error(sys_stat(target, st*adr)) == 1) {
        eprint("fsearch: '");
        eprint(target);
        eprint("' does not exist\n");
        return(1);
    }
    mem_init(67108864);
    fsearch:filebuf = malloc(33554432);
    fsearch:pat = pattern;
    fsearch:pat_len = strlen(pattern);
    if (fsearch:filebuf == null) {
        return(1);
    }
    visit_dirs(target);
    out_flush();
    return(0);
}
