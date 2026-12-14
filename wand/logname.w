sc.true

#import <syscall>
#import <io>
#import <args>
#import <fileio>
#import <string>

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u8* login = getenv(envp, "LOGNAME");
    if (login == null) { login = getenv(envp, "USER"); }
    if (login != null) { print_string(login); print_char(10); return(0); }
    // fallback to uid lookup
    u64 uid = sys_getuid();
    u64 fd = sys_open("/etc/passwd", O_RDONLY, 0);
    if (syscall_error(fd) == 1) { eprint("logname: no login name\n"); return(1); }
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
        if (v == uid) { print_string(name); print_char(10); sys_close(fd); return(0); }
    }
    sys_close(fd);
    eprint("logname: no login name\n");
    return(1);
}
