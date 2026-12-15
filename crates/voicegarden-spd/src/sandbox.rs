//! Process self-sandboxing for the local-only build.
//!
//! Every VoiceGarden process (the speech-dispatcher module and the
//! management CLI) calls [`deny_network`] first thing in `main`, and the
//! module additionally calls [`restrict_filesystem`] once its config is
//! parsed. Both restrictions are enforced by the kernel, are inherited by
//! every thread and child process, and cannot be lifted afterwards — so
//! even a bug or a compromised dependency cannot reach the network.
//!
//! * **seccomp-BPF** ([`deny_network`]): `socket(2)` for any address family
//!   other than `AF_UNIX` fails with `EACCES`; `io_uring_setup(2)` fails with
//!   `ENOSYS` (io_uring can open sockets without calling `socket(2)`); and
//!   system calls made through a foreign ABI (i386 `int 0x80` or x32 on
//!   x86_64) fail with `EPERM`, so `socketcall(2)` cannot be used to
//!   sidestep the filter. Local `AF_UNIX` sockets stay available because
//!   speech-dispatcher clients such as `spd-say` need them. This layer is
//!   mandatory: if it cannot be installed, the process refuses to run.
//! * **Landlock** ([`restrict_filesystem`]): the whole filesystem becomes
//!   read-only except the given directories (the model directories, where
//!   the engine writes a generated `lexicon.txt` on first use) and
//!   `/dev/null`; TCP bind/connect is denied (Landlock ABI 4+); connecting
//!   to abstract Unix sockets and signalling processes outside the sandbox
//!   are denied (ABI 6+). Best effort: on kernels without Landlock the
//!   module logs a warning and keeps running behind the seccomp filter.

use std::path::{Path, PathBuf};

/// `struct seccomp_data` field offsets (see `linux/seccomp.h`).
const OFF_NR: u32 = 0;
const OFF_ARCH: u32 = 4;
/// Low 32 bits of `args[0]` (little-endian on every supported arch).
const OFF_ARG0_LO: u32 = 16;

// Classic BPF opcodes (`linux/bpf_common.h`), pre-combined:
// BPF_LD|BPF_W|BPF_ABS, BPF_JMP|BPF_JEQ|BPF_K, BPF_JMP|BPF_JGE|BPF_K,
// BPF_RET|BPF_K.
const BPF_LD_W_ABS: u16 = 0x20;
const BPF_JMP_JEQ_K: u16 = 0x15;
const BPF_JMP_JGE_K: u16 = 0x35;
const BPF_RET_K: u16 = 0x06;

// seccomp return actions (`linux/seccomp.h`).
const SECCOMP_RET_ALLOW: u32 = 0x7fff_0000;
const SECCOMP_RET_ERRNO: u32 = 0x0005_0000;
const SECCOMP_SET_MODE_FILTER: libc::c_ulong = 1;
const SECCOMP_FILTER_FLAG_TSYNC: libc::c_ulong = 1;

/// On x86_64, x32-ABI system call numbers carry this bit.
const X32_SYSCALL_BIT: u32 = 0x4000_0000;

#[cfg(target_arch = "x86_64")]
const AUDIT_ARCH_NATIVE: u32 = 0xC000_003E; // AUDIT_ARCH_X86_64
#[cfg(target_arch = "aarch64")]
const AUDIT_ARCH_NATIVE: u32 = 0xC000_00B7; // AUDIT_ARCH_AARCH64

const fn stmt(code: u16, k: u32) -> libc::sock_filter {
    libc::sock_filter {
        code,
        jt: 0,
        jf: 0,
        k,
    }
}

const fn jump(code: u16, k: u32, jt: u8, jf: u8) -> libc::sock_filter {
    libc::sock_filter { code, jt, jf, k }
}

/// The seccomp program. Jump offsets are relative to the next instruction.
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
fn network_filter() -> Vec<libc::sock_filter> {
    #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
    let (sys_socket, sys_io_uring_setup, af_unix) = (
        libc::SYS_socket as u32,
        libc::SYS_io_uring_setup as u32,
        libc::AF_UNIX as u32,
    );
    #[allow(clippy::cast_sign_loss)]
    let errno = |e: libc::c_int| SECCOMP_RET_ERRNO | (e as u32 & 0xffff);
    vec![
        /* 0 */ stmt(BPF_LD_W_ABS, OFF_ARCH),
        /* 1 */ jump(BPF_JMP_JEQ_K, AUDIT_ARCH_NATIVE, 1, 0),
        /* 2 */ stmt(BPF_RET_K, errno(libc::EPERM)), // foreign ABI
        /* 3 */ stmt(BPF_LD_W_ABS, OFF_NR),
        /* 4 */ jump(BPF_JMP_JGE_K, X32_SYSCALL_BIT, 0, 1),
        /* 5 */ stmt(BPF_RET_K, errno(libc::EPERM)), // x32 ABI
        /* 6 */ jump(BPF_JMP_JEQ_K, sys_socket, 0, 4),
        /* 7 */ stmt(BPF_LD_W_ABS, OFF_ARG0_LO),
        /* 8 */ jump(BPF_JMP_JEQ_K, af_unix, 0, 1),
        /* 9 */ stmt(BPF_RET_K, SECCOMP_RET_ALLOW), // socket(AF_UNIX, …)
        /* 10 */ stmt(BPF_RET_K, errno(libc::EACCES)), // any other family
        /* 11 */ jump(BPF_JMP_JEQ_K, sys_io_uring_setup, 0, 1),
        /* 12 */ stmt(BPF_RET_K, errno(libc::ENOSYS)),
        /* 13 */ stmt(BPF_RET_K, SECCOMP_RET_ALLOW),
    ]
}

/// Install the network-denying seccomp filter on every thread of this
/// process, then verify it by trying to open an `AF_INET` socket.
///
/// # Errors
/// Returns a description when the filter cannot be installed or does not
/// take effect; callers must treat that as fatal.
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
pub fn deny_network() -> Result<(), String> {
    let filter = network_filter();
    let prog = libc::sock_fprog {
        len: u16::try_from(filter.len()).map_err(|e| e.to_string())?,
        filter: filter.as_ptr().cast_mut(),
    };
    // SAFETY: plain syscalls with valid arguments; `prog` and `filter`
    // outlive the call (the kernel copies the program).
    unsafe {
        if libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) != 0 {
            return Err(format!(
                "PR_SET_NO_NEW_PRIVS failed: {}",
                std::io::Error::last_os_error()
            ));
        }
        let rc = libc::syscall(
            libc::SYS_seccomp,
            SECCOMP_SET_MODE_FILTER,
            SECCOMP_FILTER_FLAG_TSYNC,
            std::ptr::addr_of!(prog),
        );
        if rc != 0 {
            return Err(format!(
                "installing the seccomp network filter failed: {}",
                std::io::Error::last_os_error()
            ));
        }
    }
    if network_reachable() {
        return Err("seccomp filter installed but AF_INET sockets still open".into());
    }
    Ok(())
}

#[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
pub fn deny_network() -> Result<(), String> {
    Err("the seccomp network filter supports only x86_64 and aarch64".into())
}

/// True when this process can still open an IPv4 or IPv6 socket.
#[must_use]
pub fn network_reachable() -> bool {
    [libc::AF_INET, libc::AF_INET6].iter().any(|&family| {
        // SAFETY: socket(2) with constant arguments; the fd is closed.
        let fd = unsafe { libc::socket(family, libc::SOCK_DGRAM | libc::SOCK_CLOEXEC, 0) };
        if fd >= 0 {
            unsafe { libc::close(fd) };
            true
        } else {
            false
        }
    })
}

/// Outcome of [`restrict_filesystem`], for logging.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FsSandbox {
    /// Every requested Landlock restriction is enforced.
    Full,
    /// The kernel supports only part of them (older Landlock ABI).
    Partial,
    /// The kernel has no usable Landlock support.
    None,
}

/// Make the filesystem read-only for this process except `writable`
/// (directories that do not exist are skipped) and `/dev/null`, deny TCP,
/// and scope abstract Unix sockets and signals to the sandbox.
///
/// Must be called on the main thread **before** any other thread is
/// spawned: Landlock restricts the calling thread and its future
/// children only.
///
/// # Errors
/// Returns a description when the kernel rejects a ruleset it claims to
/// support.
pub fn restrict_filesystem(writable: &[PathBuf]) -> Result<FsSandbox, String> {
    use landlock::{
        path_beneath_rules, Access, AccessFs, AccessNet, Ruleset, RulesetAttr, RulesetCreatedAttr,
        RulesetStatus, Scope, ABI,
    };

    let abi = ABI::V6;
    let writable: Vec<&Path> = writable
        .iter()
        .map(PathBuf::as_path)
        .filter(|p| p.is_dir())
        .collect();
    let status = Ruleset::default()
        .handle_access(AccessFs::from_all(abi))
        .and_then(|r| r.handle_access(AccessNet::BindTcp | AccessNet::ConnectTcp))
        .and_then(|r| r.scope(Scope::AbstractUnixSocket | Scope::Signal))
        .and_then(Ruleset::create)
        .and_then(|r| r.add_rules(path_beneath_rules(["/"], AccessFs::from_read(abi))))
        .and_then(|r| r.add_rules(path_beneath_rules(writable, AccessFs::from_all(abi))))
        .and_then(|r| {
            r.add_rules(path_beneath_rules(
                ["/dev/null"],
                AccessFs::ReadFile | AccessFs::WriteFile,
            ))
        })
        .and_then(|r| r.restrict_self())
        .map_err(|e| format!("Landlock: {e}"))?;
    Ok(match status.ruleset {
        RulesetStatus::FullyEnforced => FsSandbox::Full,
        RulesetStatus::PartiallyEnforced => FsSandbox::Partial,
        RulesetStatus::NotEnforced => FsSandbox::None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_jumps_stay_in_bounds() {
        let f = network_filter();
        for (i, ins) in f.iter().enumerate() {
            if ins.code & 0x07 == 0x05 {
                let next = i + 1;
                assert!(
                    next + usize::from(ins.jt) < f.len(),
                    "jt out of bounds at {i}"
                );
                assert!(
                    next + usize::from(ins.jf) < f.len(),
                    "jf out of bounds at {i}"
                );
            }
        }
        // The program must end in a return.
        assert_eq!(f.last().unwrap().code, BPF_RET_K);
    }

    /// Runs the real filter in a child process (seccomp cannot be undone,
    /// so the test harness itself must stay unfiltered).
    #[test]
    fn deny_network_blocks_inet_but_not_unix() {
        // SAFETY: fork in a test; the child only makes syscalls and exits.
        let pid = unsafe { libc::fork() };
        assert!(pid >= 0, "fork failed");
        if pid == 0 {
            let code = match deny_network() {
                Err(_) => 10,
                Ok(()) if network_reachable() => 11,
                Ok(()) => {
                    let fd = unsafe { libc::socket(libc::AF_UNIX, libc::SOCK_STREAM, 0) };
                    let errno = std::io::Error::last_os_error().raw_os_error();
                    let inet = unsafe { libc::socket(libc::AF_INET, libc::SOCK_STREAM, 0) };
                    let inet_errno = std::io::Error::last_os_error().raw_os_error();
                    let ring = unsafe {
                        libc::syscall(libc::SYS_io_uring_setup, 1, std::ptr::null_mut::<u8>())
                    };
                    let ring_errno = std::io::Error::last_os_error().raw_os_error();
                    if fd < 0 {
                        let _ = errno;
                        12
                    } else if inet >= 0 || inet_errno != Some(libc::EACCES) {
                        13
                    } else if ring >= 0 || ring_errno != Some(libc::ENOSYS) {
                        14
                    } else {
                        0
                    }
                }
            };
            unsafe { libc::_exit(code) };
        }
        let mut status = 0;
        unsafe { libc::waitpid(pid, &mut status, 0) };
        assert!(libc::WIFEXITED(status));
        assert_eq!(libc::WEXITSTATUS(status), 0, "child sandbox check failed");
    }

    /// Landlock: writes succeed only beneath the allowed directory. Runs in
    /// a forked child; skipped (passes) on kernels without Landlock.
    #[test]
    fn restrict_filesystem_allows_only_listed_dirs() {
        let allowed = tempfile::tempdir().unwrap();
        let denied = tempfile::tempdir().unwrap();
        let allowed_file = allowed.path().join("ok.txt");
        let denied_file = denied.path().join("no.txt");
        // SAFETY: fork in a test; the child only makes syscalls and exits.
        let pid = unsafe { libc::fork() };
        assert!(pid >= 0, "fork failed");
        if pid == 0 {
            let code = match restrict_filesystem(&[allowed.path().to_path_buf()]) {
                Err(_) => 20,
                Ok(FsSandbox::None) => 0, // no Landlock: nothing to check
                Ok(_) => {
                    let ok = std::fs::write(&allowed_file, b"x").is_ok();
                    let blocked = std::fs::write(&denied_file, b"x").is_err();
                    let readable = std::fs::read_dir("/").is_ok();
                    let devnull = std::fs::OpenOptions::new()
                        .write(true)
                        .open("/dev/null")
                        .is_ok();
                    if !ok {
                        21
                    } else if !blocked {
                        22
                    } else if !readable {
                        23
                    } else if !devnull {
                        24
                    } else {
                        0
                    }
                }
            };
            unsafe { libc::_exit(code) };
        }
        let mut status = 0;
        unsafe { libc::waitpid(pid, &mut status, 0) };
        assert!(libc::WIFEXITED(status));
        assert_eq!(libc::WEXITSTATUS(status), 0, "child Landlock check failed");
        assert!(!denied_file.exists(), "write outside the sandbox succeeded");
    }
}
