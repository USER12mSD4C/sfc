sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <fileio>

fn print_name_for_uid(u64 uid) {
    u64 fd = sys_open("/etc/passwd", O_RDONLY, 0);
    if (syscall_error(fd) == 1) { print_number(uid); return; }
    FileReader r; file_reader_init(r*adr, fd);
    u8 line[1024];
    while (file_reader_next_line(r*adr, line*adr, 1024) >= 0) {
        u64 i = 0;
        while (line[i] != 0 && line[i] != 58) { i = i + 1; }
        if (line[i] == 0) { continue; }
        line[i] = 0; u8* name = line*adr; i = i + 1;
        while (line[i] != 0 && line[i] != 58) { i = i + 1; }
        if (line[i] == 0) { continue; }
        i = i + 1;
        u64 v = 0;
        while (line[i] >= 48 && line[i] <= 57) { v = v * 10 + (u64)(line[i] - 48); i = i + 1; }
        if (v == uid) { print_string(name); sys_close(fd); return; }
    }
    sys_close(fd);
    print_number(uid);
}

fn print_name_for_gid(u64 gid) {
    u64 fd = sys_open("/etc/group", O_RDONLY, 0);
    if (syscall_error(fd) == 1) { print_number(gid); return; }
    FileReader r; file_reader_init(r*adr, fd);
    u8 line[1024];
    while (file_reader_next_line(r*adr, line*adr, 1024) >= 0) {
        u64 i = 0;
        while (line[i] != 0 && line[i] != 58) { i = i + 1; }
        if (line[i] == 0) { continue; }
        line[i] = 0; u8* name = line*adr; i = i + 1;
        while (line[i] != 0 && line[i] != 58) { i = i + 1; } // pass
        if (line[i] == 0) { continue; }
        i = i + 1;
        u64 v = 0;
        while (line[i] >= 48 && line[i] <= 57) { v = v * 10 + (u64)(line[i] - 48); i = i + 1; }
        if (v == gid) { print_string(name); sys_close(fd); return; }
    }
    sys_close(fd);
    print_number(gid);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 uid = sys_getuid();
    u64 gid = sys_getgid();
    // -u / -g / -n simple handling
    u64 show_u = 0; u64 show_g = 0; u64 show_name = 0;
    u64 i = 1;
    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "-u") == 0) { show_u = 1; }
        else if (strcmp(a, "-g") == 0) { show_g = 1; }
        else if (strcmp(a, "-n") == 0) { show_name = 1; }
        else if (strcmp(a, "-un") == 0 || strcmp(a, "-nu") == 0) { show_u = 1; show_name = 1; }
        else if (strcmp(a, "-gn") == 0 || strcmp(a, "-ng") == 0) { show_g = 1; show_name = 1; }
        i = i + 1;
    }

    if (show_u == 1) {
        if (show_name == 1) { print_name_for_uid(uid); }
        else { print_number(uid); }
        print_char(10);
        return(0);
    }
    if (show_g == 1) {
        if (show_name == 1) { print_name_for_gid(gid); }
        else { print_number(gid); }
        print_char(10);
        return(0);
    }

    print_string("uid="); print_number(uid); print_char(40);
    print_name_for_uid(uid); print_char(41);
    print_string(" gid="); print_number(gid); print_char(40);
    print_name_for_gid(gid); print_char(41);
    print_char(10);
    return(0);
}