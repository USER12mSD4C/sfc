sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <path>

fn fill_x(u8* tmpl) -> u64 {
    u64 len = strlen(tmpl);
    if (len < 6) { return(0); }
    u64 i = len - 6;
    u64 j = 0;
    while (j < 6) {
        if (tmpl[i + j] != 88) { return(0); } // 'X'
        j = j + 1;
    }

    u8 rnd[6];
    u64 gr = sys_getrandom(rnd*adr, 6, 0);
    if (syscall_error(gr) == 1) { return(0); }
    u8 chars[63];
    strcpy(chars*adr, "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789");
    j = 0;
    while (j < 6) {
        tmpl[i + j] = chars[rnd[j] % 62];
        j = j + 1;
    }
    return(1);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 dir_mode = 0;
    u64 dry = 0;
    u64 tmpdir_flag = 0;
    u8* template = null;
    u64 i = 1;
    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "-d") == 0 || strcmp(a, "--directory") == 0) { dir_mode = 1; i = i + 1; continue; }
        if (strcmp(a, "-u") == 0 || strcmp(a, "--dry-run") == 0) { dry = 1; i = i + 1; continue; }
        if (strcmp(a, "-p") == 0 || strcmp(a, "--tmpdir") == 0) {
            i = i + 1;
            if (i < argc) { template = get_arg(argv, i); tmpdir_flag = 1; }
            i = i + 1; continue;
        }
        if (strcmp(a, "--help") == 0) { print_string("Usage: mktemp [-d] [-u] [TEMPLATE]\n"); return(0); }
        if (a[0] != 45) { template = a; i = i + 1; continue; }
        i = i + 1;
    }

    u8 path[4096];
    if (template == null) {
        strcpy(path*adr, "/tmp/tmp.XXXXXX");
    } else {
        u64 has_x = 0;
        u64 k = 0;
        while (template[k] != 0) { if (template[k] == 88) { has_x = 1; } k = k + 1; }
        if (has_x == 0) {
            // treat as prefix dir? if -p was used template is dir and we append default
            strcpy(path*adr, template);
            u64 l = strlen(path*adr);
            if (l > 0 && path[l - 1] != 47) { path[l] = 47; path[l + 1] = 0; }
            u8* def = "tmp.XXXXXX";
            memcpy(path*adr + strlen(path*adr), def, 11);
        } else {
            u64 tl = strlen(template);
            if (template[0] != 47) {
                u8* td = "/tmp/";
                strcpy(path*adr, td);
                memcpy(path*adr + 5, template, tl + 1);
            } else {
                memcpy(path*adr, template, tl + 1);
            }
        }
    }

    u64 tries = 0;
    while (tries < 100) {
        u8 attempt[4096];
        memcpy(attempt*adr, path*adr, strlen(path*adr) + 1);
        if (fill_x(attempt*adr) == 0) { eprint("mktemp: invalid template\n"); return(1); }
        if (dir_mode == 1) {
            u64 r = sys_mkdir(attempt*adr, 448); // 0700
            if (syscall_error(r) == 0) {
                if (dry == 1) { sys_rmdir(attempt*adr); }
                print_string(attempt*adr); print_char(10);
                return(0);
            }
            u64 err = 0 - r;
            if (err != EEXIST) { eprint("mktemp: failed: "); eprint(strerror(err)); eprint("\n"); return(1); }
        } else {
            u64 fd = sys_open(attempt*adr, O_RDWR | O_CREAT | O_EXCL, 384); // 0600
            if (syscall_error(fd) == 0) {
                sys_close(fd);
                if (dry == 1) { sys_unlink(attempt*adr); }
                print_string(attempt*adr); print_char(10);
                return(0);
            }
            u64 err = 0 - fd;
            if (err != EEXIST) { eprint("mktemp: failed: "); eprint(strerror(err)); eprint("\n"); return(1); }
        }
        tries = tries + 1;
    }
    eprint("mktemp: too many attempts\n");
    return(1);
}
