sc.true

#import <io>
#import <string>
#import <args>

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    if (argc == 1) {
        u64* table = envp;
        u64 i = 0;
        while (table[i] != 0) {
            print_string(table[i]);
            print_char(10);
            i = i + 1;
        }
        return(0);
    }
    u64 rc = 0;
    u64 i = 1;
    while (i < argc) {
        u8* name = get_arg(argv, i);
        u8* val = getenv(envp, name);
        if (val == null) { rc = 1; }
        else { print_string(val); print_char(10); }
        i = i + 1;
    }
    return(rc);
}