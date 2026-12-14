sc.true

#import <io>
#import <string>
#import <args>

fn main(u64 argc, u64 argv, u64 envp) -> u64 {
    if (argc < 2) { eprint("seq: missing operand\n"); return(1); }
    i64 first = 1;
    i64 inc = 1;
    i64 last = 0;
    if (argc == 2) {
        strtoi64(get_arg(argv, 1), last*adr);
    } else if (argc == 3) {
        strtoi64(get_arg(argv, 1), first*adr);
        strtoi64(get_arg(argv, 2), last*adr);
    } else {
        strtoi64(get_arg(argv, 1), first*adr);
        strtoi64(get_arg(argv, 2), inc*adr);
        strtoi64(get_arg(argv, 3), last*adr);
    }
    if (inc == 0) { eprint("seq: zero increment\n"); return(1); }
    i64 v = first;
    if (inc > 0) {
        while (v <= last) { out_i64(v); out_char(10); v = v + inc; }
    } else {
        while (v >= last) { out_i64(v); out_char(10); v = v + inc; }
    }
    out_flush();
    return(0);
}
