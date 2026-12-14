sc.true
#import <syscall>
#import <string>
#import <io>
#import <fileio>
#import <args>
#import <path>

fn check(u64 ok, u8* name) {
    if (ok == 1) {
        print_string("ok   ");
    } else {
        print_string("FAIL ");
    }
    print_string(name);
    print_string("\n");
}

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    u8 buf[64];

    // formatting
    utoa(0, buf*adr);
    check(strcmp(buf*adr, "0") == 0, "utoa zero");
    utoa(18446744073709551615, buf*adr);
    check(strcmp(buf*adr, "18446744073709551615") == 0, "utoa max");
    itoa(-9223372036854775808, buf*adr);
    check(strcmp(buf*adr, "-9223372036854775808") == 0, "itoa min");
    itoa(42, buf*adr);
    check(strcmp(buf*adr, "42") == 0, "itoa pos");
    utoa_hex(255, buf*adr, 4);
    check(strcmp(buf*adr, "00ff") == 0, "utoa_hex pad");
    utoa_hex(48879, buf*adr, 0);
    check(strcmp(buf*adr, "beef") == 0, "utoa_hex");
    utoa_oct(420, buf*adr, 0);
    check(strcmp(buf*adr, "644") == 0, "utoa_oct");

    // parsing
    u64 v = 0;
    check(strtou64("12345", v*adr) == 1, "strtou64 ok ret");
    check(v == 12345, "strtou64 value");
    check(strtou64("18446744073709551616", v*adr) == 0, "strtou64 overflow");
    check(strtou64("12x", v*adr) == 0, "strtou64 junk");
    check(strtou64("", v*adr) == 0, "strtou64 empty");
    i64 sv = 0;
    check(strtoi64("-42", sv*adr) == 1, "strtoi64 ok ret");
    check(sv == -42, "strtoi64 neg");
    check(strtoi64("-9223372036854775808", sv*adr) == 1, "strtoi64 min ret");
    check(sv == -9223372036854775808, "strtoi64 min");
    check(strtoi64("9223372036854775808", sv*adr) == 0, "strtoi64 overflow");

    check(strtosize("1K", v*adr) == 1, "strtosize K ret");
    check(v == 1024, "strtosize 1K");
    check(strtosize("1KB", v*adr) == 1, "strtosize KB ret");
    check(v == 1000, "strtosize 1KB");
    check(strtosize("1KiB", v*adr) == 1, "strtosize KiB ret");
    check(v == 1024, "strtosize 1KiB");
    check(strtosize("2M", v*adr) == 1, "strtosize M ret");
    check(v == 2097152, "strtosize 2M");
    check(strtosize("3b", v*adr) == 1, "strtosize b ret");
    check(v == 1536, "strtosize 3b");
    check(strtosize("2w", v*adr) == 1, "strtosize w ret");
    check(v == 4, "strtosize 2w");
    check(strtosize("7", v*adr) == 1, "strtosize plain ret");
    check(v == 7, "strtosize plain");
    check(strtosize("1Q", v*adr) == 0, "strtosize bad suffix");

    // buffered output -> file, read back
    sys_unlink("/tmp/opencode/wandtest/sf1");
    u64 fd = sys_open("/tmp/opencode/wandtest/sf1", O_CREAT | O_WRONLY | O_TRUNC, 420);
    FileWriter out;
    file_writer_init(out*adr, fd);
    file_writer_str(out*adr, "line one\n");
    file_writer_num(out*adr, 12345);
    file_writer_char(out*adr, 10);
    file_writer_str(out*adr, "line three\n");
    u64 ferr = file_writer_flush(out*adr);
    sys_close(fd);
    check(ferr == 0, "writer flush");
    check(out.err == 0, "writer err flag");

    fd = sys_open("/tmp/opencode/wandtest/sf1", O_RDONLY, 0);
    u8 rb[128];
    i64 n = read_full(fd, rb*adr, 128);
    sys_close(fd);
    rb[n] = 0;
    check(strcmp(rb*adr, "line one\n12345\nline three\n") == 0, "writer->file roundtrip");

    // buffered line input + block input
    fd = sys_open("/tmp/opencode/wandtest/sf1", O_RDONLY, 0);
    FileReader in;
    file_reader_init(in*adr, fd);
    u8 lb[64];
    n = file_reader_next_line(in*adr, lb*adr, 64);
    check(strcmp(lb*adr, "line one") == 0, "reader line 1");
    n = file_reader_next_line(in*adr, lb*adr, 64);
    check(strcmp(lb*adr, "12345") == 0, "reader line 2");
    n = file_reader_next_line(in*adr, lb*adr, 64);
    check(strcmp(lb*adr, "line three") == 0, "reader line 3");
    n = file_reader_next_line(in*adr, lb*adr, 64);
    check(n == -1, "reader line EOF");
    sys_close(fd);

    fd = sys_open("/tmp/opencode/wandtest/sf1", O_RDONLY, 0);
    file_reader_init(in*adr, fd);
    n = file_reader_read(in*adr, rb*adr, 9);
    rb[n] = 0;
    check(strcmp(rb*adr, "line one\n") == 0, "reader block read");
    sys_close(fd);

    // env
    u8* path = getenv(envp, "PATH");
    check(path != null, "getenv PATH");
    check(getenv(envp, "SF_NO_SUCH_VAR_XYZ") == null, "getenv miss");

    // stat + mode string
    Stat st;
    u64 r = path_stat("/tmp/opencode/wandtest/sf1", st*adr);
    check(r == 0, "path_stat");
    check(st.size == 26, "path_stat size");
    strmode(st.mode, buf*adr);
    check(strcmp(buf*adr, "-rw-r--r--") == 0, "strmode 644");
    strmode(16877, buf*adr);
    check(strcmp(buf*adr, "drwxr-xr-x") == 0, "strmode dir 755");

    // errors
    check(strcmp(strerror(2), "No such file or directory") == 0, "strerror ENOENT");
    r = path_stat("/no/such/file/xyz", st*adr);
    check(r == 2, "path_stat err=ENOENT");

    sys_unlink("/tmp/opencode/wandtest/sf1");
    return(0);
}