sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>
#import <fileio>

sect.groups
    u64 found_gid = 0;
    u64 have_user = 0;
EOS

fn prefix_eq(u8* s, u8* p) -> u64 {
    u64 i = 0;
    while (p[i] != 0) {
        if (s[i] != p[i]) { return(0); }
        i = i + 1;
    }
    return(1);
}

fn print_name_for_gid(u64 gid) {
    u64 fd = sys_open("/etc/group", O_RDONLY, 0);
    FileReader r;
    u8 line[1024];
    u64 i = 0;
    u64 v = 0;
    u8* name = null;
    if (syscall_error(fd) == 1) { print_number(gid); return; }
    file_reader_init(r*adr, fd);
    while (file_reader_next_line(r*adr, line*adr, 1024) >= 0) {
        i = 0;
        while (line[i] != 0 && line[i] != 58) { i = i + 1; }
        if (line[i] == 0) { continue; }
        line[i] = 0; name = line*adr; i = i + 1;
        while (line[i] != 0 && line[i] != 58) { i = i + 1; }
        if (line[i] == 0) { continue; }
        i = i + 1;
        v = 0;
        while (line[i] >= 48 && line[i] <= 57) { v = v * 10 + (u64)(line[i] - 48); i = i + 1; }
        if (v == gid) { print_string(name); sys_close(fd); return; }
    }
    sys_close(fd);
    print_number(gid);
}

// Resolve USER in /etc/passwd; sets groups:found_gid and groups:have_user.
fn lookup_passwd(u8* user) {
    u64 fd = sys_open("/etc/passwd", O_RDONLY, 0);
    FileReader r;
    u8 line[1024];
    u64 i = 0;
    u64 f = 0;
    u64 v = 0;
    u8* name = null;
    groups:have_user = 0;
    groups:found_gid = 0;
    if (syscall_error(fd) == 1) { return; }
    file_reader_init(r*adr, fd);
    while (file_reader_next_line(r*adr, line*adr, 1024) >= 0) {
        i = 0;
        while (line[i] != 0 && line[i] != 58) { i = i + 1; }
        if (line[i] == 0) { continue; }
        line[i] = 0; name = line*adr;
        if (strcmp(name, user) != 0) { continue; }
        // skip password field, then uid, then read gid
        i = i + 1;
        while (line[i] != 0 && line[i] != 58) { i = i + 1; }
        if (line[i] == 0) { break; }
        i = i + 1;
        while (line[i] != 0 && line[i] != 58) { i = i + 1; }
        if (line[i] == 0) { break; }
        i = i + 1;
        v = 0; f = 0;
        while (line[i] >= 48 && line[i] <= 57) { v = v * 10 + (u64)(line[i] - 48); i = i + 1; f = 1; }
        if (f == 1) { groups:found_gid = v; groups:have_user = 1; }
        break;
    }
    sys_close(fd);
}

fn member_list_has(u8* members, u8* user) -> u64 {
    u64 i = 0;
    u64 j = 0;
    while (members[i] != 0) {
        // token [i, j)
        j = i;
        while (members[j] != 0 && members[j] != 44) { j = j + 1; }
        // compare token with user
        u64 k = 0;
        u64 ok = 1;
        while (i + k < j) {
            if (user[k] == 0 || user[k] != members[i + k]) { ok = 0; break; }
            k = k + 1;
        }
        if (ok == 1 && user[k] == 0) { return(1); }
        if (members[j] == 0) { break; }
        i = j + 1;
    }
    return(0);
}

fn print_groups_for_user(u8* user) -> u64 {
    u64 fd = 0;
    FileReader r;
    u8 line[1024];
    u64 i = 0;
    u64 v = 0;
    u8* name = null;
    u8* members = null;
    lookup_passwd(user);
    if (groups:have_user == 0) {
        eprint("groups: '");
        eprint(user);
        eprint("': no such user\n");
        return(1);
    }
    fd = sys_open("/etc/group", O_RDONLY, 0);
    print_string(user);
    print_string(" : ");
    print_name_for_gid(groups:found_gid);
    if (syscall_error(fd) == 1) { print_char(10); return(0); }
    file_reader_init(r*adr, fd);
    while (file_reader_next_line(r*adr, line*adr, 1024) >= 0) {
        i = 0;
        while (line[i] != 0 && line[i] != 58) { i = i + 1; }
        if (line[i] == 0) { continue; }
        line[i] = 0; name = line*adr; i = i + 1;
        while (line[i] != 0 && line[i] != 58) { i = i + 1; }
        if (line[i] == 0) { continue; }
        i = i + 1;
        v = 0;
        while (line[i] >= 48 && line[i] <= 57) { v = v * 10 + (u64)(line[i] - 48); i = i + 1; }
        if (line[i] != 58) { continue; }
        i = i + 1;
        members = line + i;
        if (v == groups:found_gid) { continue; }
        if (member_list_has(members, user) == 1) {
            print_char(32);
            print_string(name);
        }
    }
    sys_close(fd);
    print_char(10);
    return(0);
}

fn print_own_groups() {
    u64 gid = sys_getgid();
    u64 fd = sys_open("/proc/self/status", O_RDONLY, 0);
    FileReader r;
    u8 line[1024];
    u64 i = 0;
    u64 v = 0;
    u64 first = 1;
    print_name_for_gid(gid);
    if (syscall_error(fd) == 1) { print_char(10); return; }
    file_reader_init(r*adr, fd);
    while (file_reader_next_line(r*adr, line*adr, 1024) >= 0) {
        if (prefix_eq(line*adr, "Groups:") == 0) { continue; }
        i = 7;
        while (line[i] != 0) {
            while (line[i] == 32 || line[i] == 9) { i = i + 1; }
            if (line[i] < 48 || line[i] > 57) { break; }
            v = 0;
            while (line[i] >= 48 && line[i] <= 57) { v = v * 10 + (u64)(line[i] - 48); i = i + 1; }
            if (v != gid) {
                print_char(32);
                print_name_for_gid(v);
            }
        }
        break;
    }
    sys_close(fd);
    print_char(10);
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 i = 1;
    u64 rc = 0;
    if (argc <= 1) { print_own_groups(); return(0); }
    while (i < argc) {
        if (print_groups_for_user(get_arg(argv, i)) != 0) { rc = 1; }
        i = i + 1;
    }
    return(rc);
}
