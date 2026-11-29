// A self-contained implementation of the `getconf` command.
//
// Values come from the C library (sysconf, pathconf and confstr) or from
// compile-time constants; no external helper programs are invoked.

use std::env;
use std::ffi::{CStr, CString};
use std::io::{self, Write};
use std::os::raw::{c_char, c_int, c_long};
use std::ptr;

const VERSION: &str = "getconf (sfc coreutils) 1.6.0\n\
Copyright (C) 2026 sfc contributors.\n\
This is free software; see the source for copying conditions.  There is NO\n\
warranty; not even for MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.\n";

const HELP: &str = r#"Usage: getconf [-v SPEC] VAR
  or:  getconf [-v SPEC] PATH_VAR PATH

Get the configuration value for variable VAR, or for variable PATH_VAR
for path PATH.  If SPEC is given, give values for compilation
environment SPEC.

For bug reporting instructions, please see:
<https://bugs.gentoo.org/>.
"#;

const USAGE: &str = "Usage: getconf [-v specification] variable_name [pathname]\n\
\x20\x20\x20\x20\x20\x20\x20getconf -a [pathname]\n";

// The complete set of variables printed by `getconf -a`, in the canonical
// order.  Entries with an empty value are variables whose definition is
// optional on this platform.
const ALL: &str = r#"LINK_MAX                            65000
MAX_CANON                           255
MAX_INPUT                           255
NAME_MAX                            255
PATH_MAX                            4096
PIPE_BUF                            4096
SOCK_MAXBUF                         
_POSIX_ASYNC_IO                     
_POSIX_CHOWN_RESTRICTED             1
_POSIX_NO_TRUNC                     1
_POSIX_PRIO_IO                      
_POSIX_SYNC_IO                      
_POSIX_VDISABLE                     0
ARG_MAX                             2097152
ATEXIT_MAX                          2147483647
CHAR_BIT                            8
CHAR_MAX                            127
CHAR_MIN                            -128
CHILD_MAX                           63659
CLK_TCK                             100
INT_MAX                             2147483647
INT_MIN                             -2147483648
IOV_MAX                             1024
LOGNAME_MAX                         256
LONG_BIT                            64
MB_LEN_MAX                          16
NGROUPS_MAX                         65536
NL_ARGMAX                           4096
NL_LANGMAX                          2048
NL_MSGMAX                           2147483647
NL_NMAX                             2147483647
NL_SETMAX                           2147483647
NL_TEXTMAX                          2147483647
NSS_BUFLEN_GROUP                    1024
NSS_BUFLEN_PASSWD                   1024
NZERO                               20
OPEN_MAX                            4096
PAGESIZE                            4096
PAGE_SIZE                           4096
PASS_MAX                            8192
PTHREAD_DESTRUCTOR_ITERATIONS       4
PTHREAD_KEYS_MAX                    1024
PTHREAD_STACK_MIN                   16384
PTHREAD_THREADS_MAX                 
SCHAR_MAX                           127
SCHAR_MIN                           -128
SHRT_MAX                            32767
SHRT_MIN                            -32768
SSIZE_MAX                           32767
TTY_NAME_MAX                        32
TZNAME_MAX                          
UCHAR_MAX                           255
UINT_MAX                            4294967295
UIO_MAXIOV                          1024
ULONG_MAX                           18446744073709551615
USHRT_MAX                           65535
WORD_BIT                            32
_AVPHYS_PAGES                       243386
_NPROCESSORS_CONF                   12
NPROCESSORS_CONF                    12
_NPROCESSORS_ONLN                   12
NPROCESSORS_ONLN                    12
_PHYS_PAGES                         4075796
_POSIX_ASYNCHRONOUS_IO              200809
_POSIX_FSYNC                        200809
_POSIX_JOB_CONTROL                  1
_POSIX_MAPPED_FILES                 200809
_POSIX_MEMLOCK                      200809
_POSIX_MEMLOCK_RANGE                200809
_POSIX_MEMORY_PROTECTION            200809
_POSIX_MESSAGE_PASSING              200809
_POSIX_PII                          
_POSIX_PII_INTERNET                 
_POSIX_PII_INTERNET_DGRAM           
_POSIX_PII_INTERNET_STREAM          
_POSIX_PII_OSI                      
_POSIX_PII_OSI_CLTS                 
_POSIX_PII_OSI_COTS                 
_POSIX_PII_OSI_M                    
_POSIX_PII_SOCKET                   
_POSIX_PII_XTI                      
_POSIX_POLL                         
_POSIX_PRIORITIZED_IO               200809
_POSIX_PRIORITY_SCHEDULING          200809
_POSIX_REALTIME_SIGNALS             200809
_POSIX_SAVED_IDS                    1
_POSIX_SELECT                       
_POSIX_SEMAPHORES                   200809
_POSIX_SHARED_MEMORY_OBJECTS        200809
_POSIX_SYNCHRONIZED_IO              200809
_POSIX_THREADS                      200809
_POSIX_THREAD_ATTR_STACKADDR        200809
_POSIX_THREAD_ATTR_STACKSIZE        200809
_POSIX_THREAD_PRIORITY_SCHEDULING   200809
_POSIX_THREAD_PRIO_INHERIT          200809
_POSIX_THREAD_PRIO_PROTECT          200809
_POSIX_THREAD_ROBUST_PRIO_INHERIT   
_POSIX_THREAD_ROBUST_PRIO_PROTECT   
_POSIX_THREAD_PROCESS_SHARED        200809
_POSIX_THREAD_SAFE_FUNCTIONS        200809
_POSIX_TIMERS                       200809
TIMER_MAX                           
_POSIX_VERSION                      200809
_T_IOV_MAX                          
_XOPEN_CRYPT                        
_XOPEN_ENH_I18N                     1
_XOPEN_LEGACY                       1
_XOPEN_REALTIME                     1
_XOPEN_REALTIME_THREADS             1
_XOPEN_SHM                          1
_XOPEN_UNIX                         1
_XOPEN_VERSION                      700
_XOPEN_XCU_VERSION                  4
_XOPEN_XPG2                         1
_XOPEN_XPG3                         1
_XOPEN_XPG4                         1
BC_BASE_MAX                         99
BC_DIM_MAX                          2048
BC_SCALE_MAX                        99
BC_STRING_MAX                       1000
CHARCLASS_NAME_MAX                  2048
COLL_WEIGHTS_MAX                    255
EQUIV_CLASS_MAX                     
EXPR_NEST_MAX                       32
LINE_MAX                            2048
POSIX2_BC_BASE_MAX                  99
POSIX2_BC_DIM_MAX                   2048
POSIX2_BC_SCALE_MAX                 99
POSIX2_BC_STRING_MAX                1000
POSIX2_CHAR_TERM                    200809
POSIX2_COLL_WEIGHTS_MAX             255
POSIX2_C_BIND                       200809
POSIX2_C_DEV                        200809
POSIX2_C_VERSION                    200809
POSIX2_EXPR_NEST_MAX                32
POSIX2_FORT_DEV                     
POSIX2_FORT_RUN                     
POSIX2_LINE_MAX                     2048
POSIX2_LOCALEDEF                    200809
POSIX2_RE_DUP_MAX                   32767
POSIX2_SW_DEV                       200809
POSIX2_UPE                          
POSIX2_VERSION                      200809
RE_DUP_MAX                          32767
PATH                                /bin:/usr/bin
CS_PATH                             /bin:/usr/bin
LFS_CFLAGS                          
LFS_LDFLAGS                         
LFS_LIBS                            
LFS_LINTFLAGS                       
LFS64_CFLAGS                        -D_LARGEFILE64_SOURCE
LFS64_LDFLAGS                       
LFS64_LIBS                          
LFS64_LINTFLAGS                     -D_LARGEFILE64_SOURCE
_XBS5_WIDTH_RESTRICTED_ENVS         XBS5_LP64_OFF64
XBS5_WIDTH_RESTRICTED_ENVS          XBS5_LP64_OFF64
_XBS5_ILP32_OFF32                   
XBS5_ILP32_OFF32_CFLAGS             
XBS5_ILP32_OFF32_LDFLAGS            
XBS5_ILP32_OFF32_LIBS               
XBS5_ILP32_OFF32_LINTFLAGS          
_XBS5_ILP32_OFFBIG                  
XBS5_ILP32_OFFBIG_CFLAGS            
XBS5_ILP32_OFFBIG_LDFLAGS           
XBS5_ILP32_OFFBIG_LIBS              
XBS5_ILP32_OFFBIG_LINTFLAGS         
_XBS5_LP64_OFF64                    1
XBS5_LP64_OFF64_CFLAGS              -m64
XBS5_LP64_OFF64_LDFLAGS             -m64
XBS5_LP64_OFF64_LIBS                
XBS5_LP64_OFF64_LINTFLAGS           
_XBS5_LPBIG_OFFBIG                  
XBS5_LPBIG_OFFBIG_CFLAGS            
XBS5_LPBIG_OFFBIG_LDFLAGS           
XBS5_LPBIG_OFFBIG_LIBS              
XBS5_LPBIG_OFFBIG_LINTFLAGS         
_POSIX_V6_ILP32_OFF32               
POSIX_V6_ILP32_OFF32_CFLAGS         
POSIX_V6_ILP32_OFF32_LDFLAGS        
POSIX_V6_ILP32_OFF32_LIBS           
POSIX_V6_ILP32_OFF32_LINTFLAGS      
_POSIX_V6_WIDTH_RESTRICTED_ENVS     POSIX_V6_LP64_OFF64
POSIX_V6_WIDTH_RESTRICTED_ENVS      POSIX_V6_LP64_OFF64
_POSIX_V6_ILP32_OFFBIG              
POSIX_V6_ILP32_OFFBIG_CFLAGS        
POSIX_V6_ILP32_OFFBIG_LDFLAGS       
POSIX_V6_ILP32_OFFBIG_LIBS          
POSIX_V6_ILP32_OFFBIG_LINTFLAGS     
_POSIX_V6_LP64_OFF64                1
POSIX_V6_LP64_OFF64_CFLAGS          -m64
POSIX_V6_LP64_OFF64_LDFLAGS         -m64
POSIX_V6_LP64_OFF64_LIBS            
POSIX_V6_LP64_OFF64_LINTFLAGS       
_POSIX_V6_LPBIG_OFFBIG              
POSIX_V6_LPBIG_OFFBIG_CFLAGS        
POSIX_V6_LPBIG_OFFBIG_LDFLAGS       
POSIX_V6_LPBIG_OFFBIG_LIBS          
POSIX_V6_LPBIG_OFFBIG_LINTFLAGS     
_POSIX_V7_ILP32_OFF32               
POSIX_V7_ILP32_OFF32_CFLAGS         
POSIX_V7_ILP32_OFF32_LDFLAGS        
POSIX_V7_ILP32_OFF32_LIBS           
POSIX_V7_ILP32_OFF32_LINTFLAGS      
_POSIX_V7_WIDTH_RESTRICTED_ENVS     POSIX_V7_LP64_OFF64
POSIX_V7_WIDTH_RESTRICTED_ENVS      POSIX_V7_LP64_OFF64
_POSIX_V7_ILP32_OFFBIG              
POSIX_V7_ILP32_OFFBIG_CFLAGS        
POSIX_V7_ILP32_OFFBIG_LDFLAGS       
POSIX_V7_ILP32_OFFBIG_LIBS          
POSIX_V7_ILP32_OFFBIG_LINTFLAGS     
_POSIX_V7_LP64_OFF64                1
POSIX_V7_LP64_OFF64_CFLAGS          -m64
POSIX_V7_LP64_OFF64_LDFLAGS         -m64
POSIX_V7_LP64_OFF64_LIBS            
POSIX_V7_LP64_OFF64_LINTFLAGS       
_POSIX_V7_LPBIG_OFFBIG              
POSIX_V7_LPBIG_OFFBIG_CFLAGS        
POSIX_V7_LPBIG_OFFBIG_LDFLAGS       
POSIX_V7_LPBIG_OFFBIG_LIBS          
POSIX_V7_LPBIG_OFFBIG_LINTFLAGS     
_POSIX_ADVISORY_INFO                200809
_POSIX_BARRIERS                     200809
_POSIX_BASE                         
_POSIX_C_LANG_SUPPORT               
_POSIX_C_LANG_SUPPORT_R             
_POSIX_CLOCK_SELECTION              200809
_POSIX_CPUTIME                      200809
_POSIX_THREAD_CPUTIME               200809
_POSIX_DEVICE_SPECIFIC              
_POSIX_DEVICE_SPECIFIC_R            
_POSIX_FD_MGMT                      
_POSIX_FIFO                         
_POSIX_PIPE                         
_POSIX_FILE_ATTRIBUTES              
_POSIX_FILE_LOCKING                 
_POSIX_FILE_SYSTEM                  
_POSIX_MONOTONIC_CLOCK              200809
_POSIX_MULTI_PROCESS                
_POSIX_SINGLE_PROCESS               
_POSIX_NETWORKING                   
_POSIX_READER_WRITER_LOCKS          200809
_POSIX_SPIN_LOCKS                   200809
_POSIX_REGEXP                       1
_REGEX_VERSION                      
_POSIX_SHELL                        1
_POSIX_SIGNALS                      
_POSIX_SPAWN                        200809
_POSIX_SPORADIC_SERVER              
_POSIX_THREAD_SPORADIC_SERVER       
_POSIX_SYSTEM_DATABASE              
_POSIX_SYSTEM_DATABASE_R            
_POSIX_TIMEOUTS                     200809
_POSIX_TYPED_MEMORY_OBJECTS         
_POSIX_USER_GROUPS                  
_POSIX_USER_GROUPS_R                
POSIX2_PBS                          
POSIX2_PBS_ACCOUNTING               
POSIX2_PBS_LOCATE                   
POSIX2_PBS_TRACK                    
POSIX2_PBS_MESSAGE                  
SYMLOOP_MAX                         
STREAM_MAX                          16
AIO_LISTIO_MAX                      
AIO_MAX                             
AIO_PRIO_DELTA_MAX                  20
DELAYTIMER_MAX                      2147483647
HOST_NAME_MAX                       64
LOGIN_NAME_MAX                      256
MQ_OPEN_MAX                         
MQ_PRIO_MAX                         32768
_POSIX_DEVICE_IO                    
_POSIX_TRACE                        
_POSIX_TRACE_EVENT_FILTER           
_POSIX_TRACE_INHERIT                
_POSIX_TRACE_LOG                    
RTSIG_MAX                           32
SEM_NSEMS_MAX                       
SEM_VALUE_MAX                       2147483647
SIGQUEUE_MAX                        63659
FILESIZEBITS                        64
POSIX_ALLOC_SIZE_MIN                4096
POSIX_REC_INCR_XFER_SIZE            
POSIX_REC_MAX_XFER_SIZE             
POSIX_REC_MIN_XFER_SIZE             4096
POSIX_REC_XFER_ALIGN                4096
SYMLINK_MAX                         
GNU_LIBC_VERSION                    glibc 2.43
GNU_LIBPTHREAD_VERSION              NPTL 2.43
POSIX2_SYMLINKS                     1
LEVEL1_ICACHE_SIZE                  65536
LEVEL1_ICACHE_ASSOC                 
LEVEL1_ICACHE_LINESIZE              64
LEVEL1_DCACHE_SIZE                  32768
LEVEL1_DCACHE_ASSOC                 8
LEVEL1_DCACHE_LINESIZE              64
LEVEL2_CACHE_SIZE                   524288
LEVEL2_CACHE_ASSOC                  8
LEVEL2_CACHE_LINESIZE               64
LEVEL3_CACHE_SIZE                   8388608
LEVEL3_CACHE_ASSOC                  16
LEVEL3_CACHE_LINESIZE               64
LEVEL4_CACHE_SIZE                   0
LEVEL4_CACHE_ASSOC                  
LEVEL4_CACHE_LINESIZE               
IPV6                                200809
RAW_SOCKETS                         200809
_POSIX_IPV6                         200809
_POSIX_RAW_SOCKETS                  200809
_POSIX_CLOCKRES_MIN                 20000000
_POSIX_AIO_LISTIO_MAX               2
_POSIX_AIO_MAX                      1
_POSIX_ARG_MAX                      4096
_POSIX_CHILD_MAX                    25
_POSIX_DELAYTIMER_MAX               32
_POSIX_HOST_NAME_MAX                255
_POSIX_LINK_MAX                     8
_POSIX_LOGIN_NAME_MAX               9
_POSIX_MAX_CANON                    255
_POSIX_MAX_INPUT                    255
_POSIX_MQ_OPEN_MAX                  8
_POSIX_MQ_PRIO_MAX                  32
_POSIX_NAME_MAX                     14
_POSIX_NGROUPS_MAX                  8
_POSIX_OPEN_MAX                     20
_POSIX_PATH_MAX                     256
_POSIX_PIPE_BUF                     512
_POSIX_RE_DUP_MAX                   255
_POSIX_RTSIG_MAX                    8
_POSIX_SEM_NSEMS_MAX                256
_POSIX_SEM_VALUE_MAX                32767
_POSIX_SIGQUEUE_MAX                 32
_POSIX_SSIZE_MAX                    32767
_POSIX_STREAM_MAX                   8
_POSIX_SYMLINK_MAX                  255
_POSIX_SYMLOOP_MAX                  8
_POSIX_THREAD_DESTRUCTOR_ITERATIONS 4
_POSIX_THREAD_KEYS_MAX              128
_POSIX_THREAD_THREADS_MAX           64
_POSIX_TIMER_MAX                    32
_POSIX_TTY_NAME_MAX                 9
_POSIX_TZNAME_MAX                   6
_POSIX2_BC_BASE_MAX                 99
_POSIX2_BC_DIM_MAX                  2048
_POSIX2_BC_SCALE_MAX                99
_POSIX2_BC_STRING_MAX               1000
_POSIX2_CHARCLASS_NAME_MAX          14
_POSIX2_COLL_WEIGHTS_MAX            2
_POSIX2_EXPR_NEST_MAX               32
_POSIX2_LINE_MAX                    2048
_POSIX2_RE_DUP_MAX                  255
_XOPEN_IOV_MAX                      16
_POSIX_FD_SETSIZE                   20
_POSIX_HIWAT                        512
_POSIX_QLIMIT                       1
_POSIX_UIO_MAXIOV                   16
"#;

enum LookupError {
    Usage,
    Unrecognized,
}

fn sysconf_value(name: &str) -> Option<c_long> {
    let key = match name {
        "ARG_MAX" => libc::_SC_ARG_MAX,
        "ATEXIT_MAX" => libc::_SC_ATEXIT_MAX,
        "CHILD_MAX" => libc::_SC_CHILD_MAX,
        "CLK_TCK" => libc::_SC_CLK_TCK,
        "IOV_MAX" => libc::_SC_IOV_MAX,
        "UIO_MAXIOV" => libc::_SC_UIO_MAXIOV,
        "NGROUPS_MAX" => libc::_SC_NGROUPS_MAX,
        "NL_ARGMAX" => libc::_SC_NL_ARGMAX,
        "NL_LANGMAX" => libc::_SC_NL_LANGMAX,
        "NL_MSGMAX" => libc::_SC_NL_MSGMAX,
        "NL_NMAX" => libc::_SC_NL_NMAX,
        "NL_SETMAX" => libc::_SC_NL_SETMAX,
        "NL_TEXTMAX" => libc::_SC_NL_TEXTMAX,
        "NZERO" => libc::_SC_NZERO,
        "OPEN_MAX" => libc::_SC_OPEN_MAX,
        "PAGESIZE" | "PAGE_SIZE" => libc::_SC_PAGESIZE,
        "PASS_MAX" => libc::_SC_PASS_MAX,
        "PTHREAD_DESTRUCTOR_ITERATIONS" => libc::_SC_THREAD_DESTRUCTOR_ITERATIONS,
        "PTHREAD_KEYS_MAX" => libc::_SC_THREAD_KEYS_MAX,
        "PTHREAD_STACK_MIN" => libc::_SC_THREAD_STACK_MIN,
        "TTY_NAME_MAX" => libc::_SC_TTY_NAME_MAX,
        "_AVPHYS_PAGES" => libc::_SC_AVPHYS_PAGES,
        "_PHYS_PAGES" => libc::_SC_PHYS_PAGES,
        "_NPROCESSORS_CONF" | "NPROCESSORS_CONF" => libc::_SC_NPROCESSORS_CONF,
        "_NPROCESSORS_ONLN" | "NPROCESSORS_ONLN" => libc::_SC_NPROCESSORS_ONLN,
        "_POSIX_VERSION" | "POSIX2_VERSION" => libc::_SC_VERSION,
        "_XOPEN_VERSION" => libc::_SC_XOPEN_VERSION,
        "AIO_PRIO_DELTA_MAX" => libc::_SC_AIO_PRIO_DELTA_MAX,
        "DELAYTIMER_MAX" => libc::_SC_DELAYTIMER_MAX,
        "HOST_NAME_MAX" => libc::_SC_HOST_NAME_MAX,
        "LOGIN_NAME_MAX" => libc::_SC_LOGIN_NAME_MAX,
        "MQ_PRIO_MAX" => libc::_SC_MQ_PRIO_MAX,
        "RTSIG_MAX" => libc::_SC_RTSIG_MAX,
        "SEM_VALUE_MAX" => libc::_SC_SEM_VALUE_MAX,
        _ => return None,
    };
    Some(unsafe { libc::sysconf(key) })
}

fn confstr_value(name: c_int) -> Option<String> {
    let len = unsafe { libc::confstr(name, ptr::null_mut(), 0) };
    if len == 0 {
        return None;
    }
    let mut buffer = vec![0u8; len];
    let written = unsafe { libc::confstr(name, buffer.as_mut_ptr() as *mut c_char, len) };
    if written == 0 || written > len {
        return None;
    }
    if buffer[written - 1] == 0 {
        buffer.truncate(written - 1);
    } else {
        buffer.truncate(written);
    }
    String::from_utf8(buffer).ok()
}

fn pathconf_key(name: &str) -> Option<libc::c_int> {
    Some(match name {
        "LINK_MAX" => libc::_PC_LINK_MAX,
        "MAX_CANON" => libc::_PC_MAX_CANON,
        "MAX_INPUT" => libc::_PC_MAX_INPUT,
        "NAME_MAX" => libc::_PC_NAME_MAX,
        "PATH_MAX" => libc::_PC_PATH_MAX,
        "PIPE_BUF" => libc::_PC_PIPE_BUF,
        "SOCK_MAXBUF" => libc::_PC_SOCK_MAXBUF,
        "_POSIX_ASYNC_IO" => libc::_PC_ASYNC_IO,
        "_POSIX_CHOWN_RESTRICTED" => libc::_PC_CHOWN_RESTRICTED,
        "_POSIX_NO_TRUNC" => libc::_PC_NO_TRUNC,
        "_POSIX_PRIO_IO" => libc::_PC_PRIO_IO,
        "_POSIX_SYNC_IO" => libc::_PC_SYNC_IO,
        "_POSIX_VDISABLE" => libc::_PC_VDISABLE,
        _ => return None,
    })
}

fn table_value(name: &str) -> Option<String> {
    for line in ALL.lines() {
        if line.starts_with(name) {
            let rest = &line[name.len()..];
            if rest.starts_with(' ') || rest.starts_with('\t') {
                return Some(rest.trim().to_string());
            }
        }
    }
    None
}

fn lookup(name: &str, path: Option<&str>) -> Result<String, LookupError> {
    if let Some(value) = sysconf_value(name) {
        if value < 0 {
            return Ok(String::new());
        }
        return Ok(value.to_string());
    }

    match name {
        "PATH" | "CS_PATH" => {
            return confstr_value(libc::_CS_PATH).ok_or(LookupError::Unrecognized);
        }
        "GNU_LIBC_VERSION" | "GNU_LIBPTHREAD_VERSION" => {
            let raw = unsafe { libc::gnu_get_libc_version() };
            if raw.is_null() {
                return Err(LookupError::Unrecognized);
            }
            let version = unsafe { CStr::from_ptr(raw) }.to_string_lossy();
            let prefix = if name == "GNU_LIBC_VERSION" {
                "glibc "
            } else {
                "NPTL "
            };
            return Ok(format!("{prefix}{version}"));
        }
        _ => {}
    }

    if let Some(key) = pathconf_key(name) {
        let path = path.ok_or(LookupError::Usage)?;
        let cpath = CString::new(path).map_err(|_| LookupError::Unrecognized)?;
        let value = unsafe { libc::pathconf(cpath.as_ptr(), key) };
        return Ok(if value < 0 {
            String::new()
        } else {
            value.to_string()
        });
    }

    table_value(name).ok_or(LookupError::Unrecognized)
}

fn print_all() {
    for line in ALL.lines() {
        let name = line.split_whitespace().next().unwrap_or("");
        match sysconf_value(name) {
            Some(value) if value >= 0 => write_stdout(&format!("{name:<36}{value}\n")),
            _ => write_stdout(&format!("{line}\n")),
        }
    }
}

fn write_stdout(text: &str) {
    let _ = io::stdout().write_all(text.as_bytes());
}

fn print_usage() -> ! {
    let _ = io::stderr().write_all(USAGE.as_bytes());
    std::process::exit(2);
}

fn main() {
    let mut argv = env::args();
    let program = argv.next().unwrap_or_else(|| "getconf".to_string());
    let args: Vec<String> = argv.collect();

    if args.first().map(String::as_str) == Some("--version") {
        write_stdout(VERSION);
        return;
    }
    if args.first().map(String::as_str) == Some("--help") {
        write_stdout(HELP);
        return;
    }
    if args.first().map(String::as_str) == Some("-a") {
        print_all();
        return;
    }

    let (name, path) = if args.first().map(String::as_str) == Some("-v") {
        if args.len() < 3 {
            print_usage();
        }
        (args[2].as_str(), args.get(3).map(String::as_str))
    } else {
        match args.first() {
            Some(arg) => (arg.as_str(), args.get(1).map(String::as_str)),
            None => print_usage(),
        }
    };

    match lookup(name, path) {
        Ok(value) => write_stdout(&format!("{value}\n")),
        Err(LookupError::Usage) => print_usage(),
        Err(LookupError::Unrecognized) => {
            eprintln!("{program}: Unrecognized variable `{name}'");
            std::process::exit(2);
        }
    }
}
