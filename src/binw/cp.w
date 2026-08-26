sc.true
#import <syscall>
#import <string>
#import <mem>
#import <io>

struct Options {
    u64 recursive;
    u64 force;
    u64 interactive;
    u64 no_clobber;
    u64 verbose;
    u64 dereference;
    u64 preserve_mode;
    u64 preserve_ownership;
    u64 preserve_timestamps;
    u64 preserve_links;
    u64 reflink;
    u64 sparse;
    u8* target_dir;
    u64 no_target_dir;
    u8* sources[64];
    u64 sources_count;
}

struct Stat {
    u64 st_dev;
    u64 st_ino;
    u64 st_nlink;
    u32 st_mode;
    u32 st_uid;
    u32 st_gid;
    u32 __pad0;
    u64 st_rdev;
    i64 st_size;
    i64 st_blksize;
    i64 st_blocks;
    u64 st_atime;
    u64 st_atime_nsec;
    u64 st_mtime;
    u64 st_mtime_nsec;
    u64 st_ctime;
    u64 st_ctime_nsec;
    i64 __unused[3];
}

struct LinuxDirent64 {
    u64 d_ino;
    i64 d_off;
    u16 d_reclen;
    u8 d_type;
    u8 d_name[256];
}

const SYS_READ = 0;
const SYS_WRITE = 1;
const SYS_OPEN = 2;
const SYS_CLOSE = 3;
const SYS_STAT = 4;
const SYS_FSTAT = 5;
const SYS_LSTAT = 6;
const SYS_LSEEK = 8;
const SYS_IOCTL = 16;
const SYS_FTRUNCATE = 77;
const SYS_MKDIR = 83;
const SYS_UNLINK = 87;
const SYS_SYMLINK = 88;
const SYS_READLINK = 89;
const SYS_CHMOD = 90;
const SYS_FCHMOD = 91;
const SYS_CHOWN = 92;
const SYS_FCHOWN = 93;
const SYS_GETDENTS64 = 217;
const SYS_UTIMENSAT = 280;
const SYS_COPY_FILE_RANGE = 326;
const SYS_EXIT = 60;

const O_RDONLY = 0;
const O_WRONLY = 1;
const O_CREAT = 64;
const O_TRUNC = 512;

const S_IFMT = 0xF000;
const S_IFDIR = 0x4000;
const S_IFLNK = 0xA000;

const FICLONE = 0x40049409;
const AT_FDCWD = -100;
const SEEK_CUR = 1;

const REFLINK_NEVER = 0;
const REFLINK_AUTO = 1;
const REFLINK_ALWAYS = 2;

const SPARSE_NEVER = 0;
const SPARSE_AUTO = 1;
const SPARSE_ALWAYS = 2;

const ERR_THRESHOLD = 0xFFFFFFFFFFFFF000;

fn write_stdout(u8* s) {
    u64 len = strlen(s);
    syscall3(SYS_WRITE, 1, s, len);
}

fn write_stderr(u8* s) {
    u64 len = strlen(s);
    syscall3(SYS_WRITE, 2, s, len);
}

fn is_err(u64 res) -> u64 {
    return(res >= ERR_THRESHOLD);
}

fn is_dir(u32 mode) -> u64 {
    return((mode & S_IFMT) == S_IFDIR);
}

fn is_symlink(u32 mode) -> u64 {
    return((mode & S_IFMT) == S_IFLNK);
}

fn my_strstr(u8* haystack, u8* needle) -> u8* {
    u64 nlen = strlen(needle);
    if (nlen == 0) {
        return(haystack);
    }
    u64 hlen = strlen(haystack);
    if (hlen < nlen) {
        return(null);
    }
    u64 i = 0;
    while (i <= hlen - nlen) {
        if (strncmp(haystack + i, needle, nlen) == 0) {
            return(haystack + i);
        }
        i = i + 1;
    }
    return(null);
}

fn starts_with(u8* str, u8* prefix) -> u64 {
    u64 plen = strlen(prefix);
    if (strlen(str) < plen) {
        return(0);
    }
    return(strncmp(str, prefix, plen) == 0);
}

fn path_join(u8* dir, u8* name) -> u8* {
    u64 dlen = strlen(dir);
    u64 nlen = strlen(name);
    u8* res = malloc(dlen + nlen + 2);
    memcpy(res, dir, dlen);
    if (dlen > 0 && res[dlen - 1] != 47) {
        res[dlen] = 47;
        memcpy(res + dlen + 1, name, nlen);
        res[dlen + nlen + 1] = 0;
    } else {
        memcpy(res + dlen, name, nlen);
        res[dlen + nlen] = 0;
    }
    return(res);
}

fn print_usage() {
    write_stdout("Usage: cp [OPTION]... [-T] SOURCE DEST\n");
    write_stdout("  or:  cp [OPTION]... SOURCE... DIRECTORY\n");
    write_stdout("  or:  cp [OPTION]... -t DIRECTORY SOURCE...\n");
    write_stdout("Copy SOURCE to DEST, or multiple SOURCE(s) to DIRECTORY.\n\n");
    write_stdout("  -a, --archive                same as -dR --preserve=all\n");
    write_stdout("  -d                           same as --no-dereference --preserve=links\n");
    write_stdout("  -f, --force                  remove existing destination files\n");
    write_stdout("  -i, --interactive            prompt before overwrite\n");
    write_stdout("  -n, --no-clobber             do not overwrite an existing file\n");
    write_stdout("  -p                           same as --preserve=mode,ownership,timestamps\n");
    write_stdout("      --preserve[=ATTR_LIST]   preserve mode,ownership,timestamps,links,all\n");
    write_stdout("  -R, -r, --recursive          copy directories recursively\n");
    write_stdout("      --reflink[=WHEN]         control clone/CoW copies (auto,always,never)\n");
    write_stdout("      --sparse[=WHEN]          control creation of sparse files\n");
    write_stdout("  -v, --verbose                explain what is being done\n");
    write_stdout("  -t, --target-directory=DIRECTORY  copy all SOURCE arguments into DIRECTORY\n");
    write_stdout("  -T, --no-target-directory    treat DEST as a normal file\n");
    write_stdout("      --help                   display this help and exit\n");
}

fn parse_args(u64 argc, u64* argv, Options* opts) -> u64 {
    opts.recursive = 0;
    opts.force = 0;
    opts.interactive = 0;
    opts.no_clobber = 0;
    opts.verbose = 0;
    opts.dereference = 0;
    opts.preserve_mode = 0;
    opts.preserve_ownership = 0;
    opts.preserve_timestamps = 0;
    opts.preserve_links = 0;
    opts.reflink = REFLINK_NEVER;
    opts.sparse = SPARSE_AUTO;
    opts.target_dir = null;
    opts.no_target_dir = 0;
    opts.sources_count = 0;

    u64 i = 1;
    u64 end_of_opts = 0;

    while (i < argc) {
        u8* arg = argv[i];
        if (end_of_opts == 0 && arg[0] == 45 && arg[1] != 0) {
            if (strcmp(arg, "--") == 0) {
                end_of_opts = 1;
                i = i + 1;
                continue;
            }
            if (strcmp(arg, "--help") == 0) {
                print_usage();
                syscall1(SYS_EXIT, 0);
            }
            if (arg[1] == 45) {
                if (starts_with(arg, "--preserve=")) {
                    u8* attrs = arg + 11;
                    if (my_strstr(attrs, "all") != null) {
                        opts.preserve_mode = 1;
                        opts.preserve_ownership = 1;
                        opts.preserve_timestamps = 1;
                        opts.preserve_links = 1;
                    } else {
                        if (my_strstr(attrs, "mode") != null) {
                            opts.preserve_mode = 1;
                        }
                        if (my_strstr(attrs, "ownership") != null) {
                            opts.preserve_ownership = 1;
                        }
                        if (my_strstr(attrs, "timestamps") != null) {
                            opts.preserve_timestamps = 1;
                        }
                        if (my_strstr(attrs, "links") != null) {
                            opts.preserve_links = 1;
                        }
                    }
                } else if (strcmp(arg, "--preserve") == 0) {
                    opts.preserve_mode = 1;
                    opts.preserve_ownership = 1;
                    opts.preserve_timestamps = 1;
                } else if (starts_with(arg, "--reflink=")) {
                    u8* val = arg + 10;
                    if (strcmp(val, "auto") == 0) {
                        opts.reflink = REFLINK_AUTO;
                    } else if (strcmp(val, "always") == 0) {
                        opts.reflink = REFLINK_ALWAYS;
                    } else {
                        opts.reflink = REFLINK_NEVER;
                    }
                } else if (strcmp(arg, "--reflink") == 0) {
                    opts.reflink = REFLINK_AUTO;
                } else if (starts_with(arg, "--sparse=")) {
                    u8* val = arg + 9;
                    if (strcmp(val, "auto") == 0) {
                        opts.sparse = SPARSE_AUTO;
                    } else if (strcmp(val, "always") == 0) {
                        opts.sparse = SPARSE_ALWAYS;
                    } else {
                        opts.sparse = SPARSE_NEVER;
                    }
                } else if (starts_with(arg, "--target-directory=")) {
                    opts.target_dir = arg + 19;
                } else if (strcmp(arg, "--target-directory") == 0) {
                    if (i + 1 < argc) {
                        i = i + 1;
                        opts.target_dir = argv[i];
                    }
                } else if (strcmp(arg, "--no-target-directory") == 0) {
                    opts.no_target_dir = 1;
                }
            } else {
                u64 j = 1;
                while (arg[j] != 0) {
                    u8 c = arg[j];
                    if (c == 97) {
                        opts.recursive = 1;
                        opts.preserve_links = 1;
                        opts.dereference = 0;
                        opts.preserve_mode = 1;
                        opts.preserve_ownership = 1;
                        opts.preserve_timestamps = 1;
                    } else if (c == 100) {
                        opts.preserve_links = 1;
                        opts.dereference = 0;
                    } else if (c == 102) {
                        opts.force = 1;
                    } else if (c == 105) {
                        opts.interactive = 1;
                    } else if (c == 110) {
                        opts.no_clobber = 1;
                    } else if (c == 112) {
                        opts.preserve_mode = 1;
                        opts.preserve_ownership = 1;
                        opts.preserve_timestamps = 1;
                    } else if (c == 114 || c == 82) {
                        opts.recursive = 1;
                    } else if (c == 118) {
                        opts.verbose = 1;
                    } else if (c == 76) {
                        opts.dereference = 1;
                    } else if (c == 80) {
                        opts.dereference = 0;
                    } else if (c == 84) {
                        opts.no_target_dir = 1;
                    } else if (c == 116) {
                        if (arg[j + 1] != 0) {
                            opts.target_dir = arg + j + 1;
                            break;
                        } else if (i + 1 < argc) {
                            i = i + 1;
                            opts.target_dir = argv[i];
                        }
                        break;
                    }
                    j = j + 1;
                }
            }
        } else {
            if (opts.sources_count < 64) {
                opts.sources[opts.sources_count] = arg;
                opts.sources_count = opts.sources_count + 1;
            }
        }
        i = i + 1;
    }

    if (opts.sources_count == 0) {
        write_stderr("cp: missing file operand\n");
        return(1);
    }
    return(0);
}

fn copy_symlink(u8* src, u8* dest, Options* opts) -> u64 {
    u8 target[1024];
    u64 len = syscall3(SYS_READLINK, src, target, 1023);
    if (is_err(len)) {
        return(1);
    }
    target[len] = 0;

    Stat dest_meta;
    if (syscall2(SYS_LSTAT, dest, dest_meta*adr) == 0) {
        if (opts.no_clobber) {
            return(0);
        }
        if (opts.force) {
            syscall1(SYS_UNLINK, dest);
        }
    }

    u64 res = syscall2(SYS_SYMLINK, target, dest);
    if (is_err(res)) {
        return(1);
    }

    if (opts.verbose) {
        write_stdout("'");
        write_stdout(src);
        write_stdout("' -> '");
        write_stdout(dest);
        write_stdout("'\n");
    }
    return(0);
}

fn copy_file(u8* src, u8* dest, Stat* meta, Options* opts) -> u64 {
    Stat dest_meta;
    if (syscall2(SYS_LSTAT, dest, dest_meta*adr) == 0) {
        if (is_dir(dest_meta.st_mode)) {
            write_stderr("cp: cannot overwrite directory with file\n");
            return(1);
        }
        if (opts.no_clobber) {
            return(0);
        }
        if (opts.interactive) {
            write_stderr("cp: overwrite '");
            write_stderr(dest);
            write_stderr("'? ");
            u8 ans[2];
            syscall3(SYS_READ, 0, ans, 2);
            if (ans[0] != 121 && ans[0] != 89) {
                return(0);
            }
        }
        if (opts.force) {
            syscall1(SYS_UNLINK, dest);
        }
    }

    u64 src_fd = syscall2(SYS_OPEN, src, O_RDONLY);
    if (is_err(src_fd)) {
        write_stderr("cp: cannot open '");
        write_stderr(src);
        write_stderr("'\n");
        return(1);
    }

    u64 mode = meta.st_mode | 0x100;
    u64 dest_fd = syscall3(SYS_OPEN, dest, O_WRONLY | O_CREAT | O_TRUNC, mode);
    if (is_err(dest_fd)) {
        syscall1(SYS_CLOSE, src_fd);
        write_stderr("cp: cannot create '");
        write_stderr(dest);
        write_stderr("'\n");
        return(1);
    }

    u64 copied = 0;
    if (opts.reflink != REFLINK_NEVER) {
        u64 res = syscall3(SYS_IOCTL, dest_fd, FICLONE, src_fd);
        if (res == 0) {
            copied = 1;
        } else if (opts.reflink == REFLINK_ALWAYS) {
            syscall1(SYS_CLOSE, src_fd);
            syscall1(SYS_CLOSE, dest_fd);
            return(1);
        }
    }

    if (copied == 0) {
        u8* buf = malloc(131072);
        if (buf == null) {
            syscall1(SYS_CLOSE, src_fd);
            syscall1(SYS_CLOSE, dest_fd);
            return(1);
        }

        u64 offset = 0;
        u64 fallback = 0;
        u64 written = 0;

        while (1) {
            u64 res = syscall6(SYS_COPY_FILE_RANGE, src_fd, offset*adr, dest_fd, null, 1048576, 0);
            if (is_err(res)) {
                if (offset == 0) {
                    fallback = 1;
                    break;
                }
                mfree(buf);
                syscall1(SYS_CLOSE, src_fd);
                syscall1(SYS_CLOSE, dest_fd);
                return(1);
            }
            if (res == 0) {
                break;
            }
            written = written + res;
        }

        if (fallback) {
            while (1) {
                u64 n = syscall3(SYS_READ, src_fd, buf, 131072);
                if (is_err(n) || n == 0) {
                    break;
                }

                u64 do_sparse = 0;
                if (opts.sparse == SPARSE_ALWAYS) {
                    do_sparse = 1;
                } else if (opts.sparse == SPARSE_AUTO && n == 131072) {
                    do_sparse = 1;
                }

                if (do_sparse) {
                    u64 all_zero = 1;
                    u64 k = 0;
                    while (k < n) {
                        if (buf[k] != 0) {
                            all_zero = 0;
                            break;
                        }
                        k = k + 1;
                    }
                    if (all_zero) {
                        syscall3(SYS_LSEEK, dest_fd, n, SEEK_CUR);
                        written = written + n;
                        continue;
                    }
                }

                syscall3(SYS_WRITE, dest_fd, buf, n);
                written = written + n;
            }
            if (written < meta.st_size) {
                syscall2(SYS_FTRUNCATE, dest_fd, meta.st_size);
            }
        }
        mfree(buf);
    }

    if (opts.preserve_mode) {
        syscall2(SYS_FCHMOD, dest_fd, meta.st_mode);
    }
    if (opts.preserve_ownership) {
        syscall3(SYS_FCHOWN, dest_fd, meta.st_uid, meta.st_gid);
    }
    if (opts.preserve_timestamps) {
        u64 times[4];
        times[0] = meta.st_atime;
        times[1] = meta.st_atime_nsec;
        times[2] = meta.st_mtime;
        times[3] = meta.st_mtime_nsec;
        syscall4(SYS_UTIMENSAT, dest_fd, null, times, 0);
    }

    syscall1(SYS_CLOSE, src_fd);
    syscall1(SYS_CLOSE, dest_fd);

    if (opts.verbose) {
        write_stdout("'");
        write_stdout(src);
        write_stdout("' -> '");
        write_stdout(dest);
        write_stdout("'\n");
    }
    return(0);
}

fn copy_dir(u8* src, u8* dest, Options* opts) -> u64 {
    Stat src_meta;
    if (syscall2(SYS_LSTAT, src, src_meta*adr) != 0) {
        return(1);
    }

    syscall2(SYS_MKDIR, dest, src_meta.st_mode | 0x700);

    u64 src_fd = syscall2(SYS_OPEN, src, O_RDONLY);
    if (is_err(src_fd)) {
        return(1);
    }

    u8* buf = malloc(4096);
    if (buf == null) {
        syscall1(SYS_CLOSE, src_fd);
        return(1);
    }

    while (1) {
        u64 nread = syscall3(SYS_GETDENTS64, src_fd, buf, 4096);
        if (nread == 0) {
            break;
        }
        if (is_err(nread)) {
            break;
        }

        u64 bpos = 0;
        while (bpos < nread) {
            u64 d_ptr = buf + bpos;
            LinuxDirent64* d = d_ptr;
            u8* name = d.d_name*adr;

            if (strcmp(name, ".") == 0 || strcmp(name, "..") == 0) {
                bpos = bpos + d.d_reclen;
                continue;
            }

            u8* src_path = path_join(src, name);
            u8* dest_path = path_join(dest, name);

            Stat entry_meta;
            if (syscall2(SYS_LSTAT, src_path, entry_meta*adr) == 0) {
                if (is_symlink(entry_meta.st_mode) && opts.dereference == 0 && opts.preserve_links) {
                    copy_symlink(src_path, dest_path, opts);
                } else if (is_dir(entry_meta.st_mode)) {
                    if (opts.recursive) {
                        copy_dir(src_path, dest_path, opts);
                    }
                } else {
                    copy_file(src_path, dest_path, entry_meta*adr, opts);
                }
            }

            mfree(src_path);
            mfree(dest_path);

            bpos = bpos + d.d_reclen;
        }
    }

    mfree(buf);
    syscall1(SYS_CLOSE, src_fd);

    if (opts.preserve_mode) {
        syscall2(SYS_CHMOD, dest, src_meta.st_mode);
    }
    if (opts.preserve_ownership) {
        syscall3(SYS_CHOWN, dest, src_meta.st_uid, src_meta.st_gid);
    }
    if (opts.preserve_timestamps) {
        u64 times[4];
        times[0] = src_meta.st_atime;
        times[1] = src_meta.st_atime_nsec;
        times[2] = src_meta.st_mtime;
        times[3] = src_meta.st_mtime_nsec;
        syscall4(SYS_UTIMENSAT, AT_FDCWD, dest, times, 0);
    }

    return(0);
}

fn main(u64 argc, u64* argv, u64 envp) -> u64 {
    mem_init(8M);

    if (argc < 2) {
        print_usage();
        return(1);
    }

    Options opts;
    if (parse_args(argc, argv, opts*adr) != 0) {
        return(1);
    }

    u8* dest = null;
    u8* sources[64];
    u64 sources_count = 0;

    if (opts.target_dir != null) {
        dest = opts.target_dir;
        u64 k = 0;
        while (k < opts.sources_count) {
            sources[k] = opts.sources[k];
            k = k + 1;
        }
        sources_count = opts.sources_count;
    } else if (opts.sources_count > 1 && opts.no_target_dir == 0) {
        u8* last = opts.sources[opts.sources_count - 1];
        Stat s;
        if (syscall2(SYS_STAT, last, s*adr) == 0 && is_dir(s.st_mode)) {
            dest = last;
            sources_count = opts.sources_count - 1;
            u64 k = 0;
            while (k < sources_count) {
                sources[k] = opts.sources[k];
                k = k + 1;
            }
        } else if (opts.sources_count == 2) {
            dest = last;
            sources[0] = opts.sources[0];
            sources_count = 1;
        } else {
            write_stderr("cp: target '");
            write_stderr(last);
            write_stderr("' is not a directory\n");
            return(1);
        }
    } else if (opts.sources_count == 1) {
        write_stderr("cp: missing destination file operand after '");
        write_stderr(opts.sources[0]);
        write_stderr("'\n");
        return(1);
    } else {
        dest = opts.sources[opts.sources_count - 1];
        sources_count = opts.sources_count - 1;
        u64 k = 0;
        while (k < sources_count) {
            sources[k] = opts.sources[k];
            k = k + 1;
        }
    }

    u64 had_error = 0;
    u64 i = 0;
    while (i < sources_count) {
        u8* src = sources[i];
        u8* final_dest = null;
        u64 free_final_dest = 0;

        Stat dest_s;
        if (syscall2(SYS_STAT, dest, dest_s*adr) == 0 && is_dir(dest_s.st_mode) && opts.no_target_dir == 0) {
            u8* base_name = src;
            u64 slen = strlen(src);
            u64 idx = slen;
            while (idx > 0) {
                if (src[idx - 1] == 47) {
                    base_name = src + idx;
                    break;
                }
                idx = idx - 1;
            }
            final_dest = path_join(dest, base_name);
            free_final_dest = 1;
        } else {
            final_dest = dest;
        }

        Stat meta;
        u64 stat_res = SYS_STAT;
        if (opts.dereference == 0) {
            stat_res = SYS_LSTAT;
        }

        u64 res = syscall2(stat_res, src, meta*adr);
        if (is_err(res)) {
            write_stderr("cp: cannot stat '");
            write_stderr(src);
            write_stderr("'\n");
            had_error = 1;
        } else {
            if (is_symlink(meta.st_mode) && opts.dereference == 0 && opts.preserve_links) {
    if (copy_symlink(src, final_dest, opts*adr) != 0) {
        had_error = 1;
    }
} else if (is_dir(meta.st_mode)) {
    if (opts.recursive == 0) {
        write_stderr("cp: -r not specified; omitting directory '");
        write_stderr(src);
        write_stderr("'\n");
        had_error = 1;
    } else {
        if (copy_dir(src, final_dest, opts*adr) != 0) {
            had_error = 1;
        }
    }
} else {
    if (copy_file(src, final_dest, meta*adr, opts*adr) != 0) {
        had_error = 1;
    }
}
        }

        if (free_final_dest) {
            mfree(final_dest);
        }
        i = i + 1;
    }

    if (had_error) {
        return(1);
    }
    return(0);
}
