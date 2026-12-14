sc.true

#import <io>
#import <string>
#import <args>
#import <path>

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    if (argc < 2) {
        eprint("dirname: missing operand\n");
        return(1);
    }
    u8 buf[4096];
    path_dirname(get_arg(argv, 1), buf*adr);
    print_string(buf*adr);
    print_char(10);
    return(0);
}