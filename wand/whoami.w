sc.true

#import <syscall>
#import <io>
#import <string>
#import <fileio>

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u64 uid = sys_getuid();
    u64 fd = sys_open("/etc/passwd", O_RDONLY, 0);
    if (syscall_error(fd) == 1) {
        print_number(uid);
        print_char(10);
        return(0);
    }
    FileReader r;
    file_reader_init(r*adr, fd);
    u8 line[1024];
    while (file_reader_next_line(r*adr, line*adr, 1024) >= 0) {
        // name:pw:uid:...
        u64 i = 0;
        // skip name
        while (line[i] != 0) {
            if (line[i] == 58) { break; }
            i = i + 1;
        }
        if (line[i] == 0) { continue; }
        line[i] = 0;
        u8* name = line*adr;
        i = i + 1;
        // skip pw
        while (line[i] != 0) {
            if (line[i] == 58) { break; }
            i = i + 1;
        }
        if (line[i] == 0) { continue; }
        i = i + 1;
        // parse uid
        u64 v = 0;
        while (line[i] >= 48) {
            if (line[i] > 57) { break; }
            v = v * 10 + (u64)(line[i] - 48);
            i = i + 1;
        }
        if (v == uid) {
            print_string(name);
            print_char(10);
            sys_close(fd);
            return(0);
        }
    }
    sys_close(fd);
    print_number(uid);
    print_char(10);
    return(0);
}