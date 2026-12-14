sc.true

#import <syscall>
#import <io>
#import <string>
#import <args>

sect.ewil_env
    u8* argv2[64];
EOS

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

    u64 i = 1;
    while (i < argc) {
        u8* a = get_arg(argv, i);
        if (strcmp(a, "-i") == 0 || strcmp(a, "--ignore-environment") == 0) {
            // not fully supported in this simple version
            i = i + 1;
            continue;
        }
        // if contains '=', skip (env set) - simple impl: just print env if no command
        u64 has_eq = 0;
        u64 j = 0;
        while (a[j] != 0) { if (a[j] == 61) { has_eq = 1; } j = j + 1; }
        if (has_eq == 1) { i = i + 1; continue; }
        // exec command
        u64 k = 0;
        u8* cmd0 = null;
        while (i < argc && k < 63) {
            ewil_env:argv2[k] = get_arg(argv, i);
            k = k + 1;
            i = i + 1;
        }
        ewil_env:argv2[k] = null;
        cmd0 = ewil_env:argv2[0];
        if (cmd0 != null) {
            u64 r = sys_execve(cmd0, ewil_env:argv2*adr, envp);
            if (syscall_error(r) == 0) { return(0); }
            eprint("env: "); eprint(cmd0); eprint(": "); eprint(strerror(0 - r)); eprint("\n");
            return(127);
        }
    }

    // only env assignments given, print env
    u64* table = envp;
    u64 k = 0;
    while (table[k] != 0) {
        print_string(table[k]);
        print_char(10);
        k = k + 1;
    }
    return(0);
}