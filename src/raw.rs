use crate::error::Errno;
use core::mem::size_of;
use std::os::fd::RawFd;
use libc::{c_int, c_ulong};

// ioctl direction & encoding macros matching <asm-generic/ioctl.h>
const _IOC_NRBITS: u32 = 8;
const _IOC_TYPEBITS: u32 = 8;
const _IOC_SIZEBITS: u32 = 14;
const _IOC_DIRBITS: u32 = 2;

const _IOC_NRSHIFT: u32 = 0;
const _IOC_TYPESHIFT: u32 = _IOC_NRSHIFT + _IOC_NRBITS;
const _IOC_SIZESHIFT: u32 = _IOC_TYPESHIFT + _IOC_TYPEBITS;
const _IOC_DIRSHIFT: u32 = _IOC_SIZESHIFT + _IOC_SIZEBITS;

const _IOC_NONE: u32 = 0;
const _IOC_WRITE: u32 = 1;
const _IOC_READ: u32 = 2;

const fn _ioc(dir: u32, ty: u32, nr: u32, size: usize) -> c_ulong {
    (((dir) << _IOC_DIRSHIFT)
        | ((ty) << _IOC_TYPESHIFT)
        | ((nr) << _IOC_NRSHIFT)
        | ((size as u32) << _IOC_SIZESHIFT)) as c_ulong
}

const fn _io(ty: u32, nr: u32) -> c_ulong {
    _ioc(_IOC_NONE, ty, nr, 0)
}

const fn _ior<T>(ty: u32, nr: u32) -> c_ulong {
    _ioc(_IOC_READ, ty, nr, size_of::<T>())
}

const fn _iow<T>(ty: u32, nr: u32) -> c_ulong {
    _ioc(_IOC_WRITE, ty, nr, size_of::<T>())
}

const fn _iowr<T>(ty: u32, nr: u32) -> c_ulong {
    _ioc(_IOC_READ | _IOC_WRITE, ty, nr, size_of::<T>())
}

// constants & structs matching <linux/userfaultfd.h>
pub const UFFDIO: u32 = 0xAA;

// ioctl request codes
pub const UFFDIO_API: c_ulong = _iowr::<uffdio_api>(UFFDIO, _UFFDIO_API as u32);
pub const UFFDIO_REGISTER: c_ulong = _iowr::<uffdio_register>(UFFDIO, _UFFDIO_REGISTER as u32);
pub const UFFDIO_UNREGISTER: c_ulong = _ior::<uffdio_range>(UFFDIO, _UFFDIO_UNREGISTER as u32);
pub const UFFDIO_WAKE: c_ulong = _ior::<uffdio_range>(UFFDIO, _UFFDIO_WAKE as u32);
pub const UFFDIO_COPY: c_ulong = _iowr::<uffdio_copy>(UFFDIO, _UFFDIO_COPY as u32);
pub const UFFDIO_ZEROPAGE: c_ulong = _iowr::<uffdio_zeropage>(UFFDIO, _UFFDIO_ZEROPAGE as u32);
pub const UFFDIO_MOVE: c_ulong = _iowr::<uffdio_move>(UFFDIO, _UFFDIO_MOVE as u32);
pub const UFFDIO_WRITEPROTECT: c_ulong = _iowr::<uffdio_writeprotect>(UFFDIO, _UFFDIO_WRITEPROTECT as u32);
pub const UFFDIO_CONTINUE: c_ulong = _iowr::<uffdio_continue>(UFFDIO, _UFFDIO_CONTINUE as u32);
pub const UFFDIO_POISON: c_ulong = _iowr::<uffdio_poison>(UFFDIO, _UFFDIO_POISON as u32);
pub const UFFDIO_RWPROTECT: c_ulong = _iowr::<uffdio_rwprotect>(UFFDIO, _UFFDIO_RWPROTECT as u32);
pub const UFFDIO_SET_MODE: c_ulong = _iow::<uffdio_set_mode>(UFFDIO, _UFFDIO_SET_MODE as u32);

// ioctl request code for `/dev/userfaultfd`
pub const USERFAULTFD_IOC: u64 = 0xAA;
pub const USERFAULTFD_IOC_NEW: u64 = _io(USERFAULTFD_IOC as u32, 0x00);

// uffdio_api.features flags
pub const UFFD_FEATURE_PAGEFAULT_FLAG_WP: u64 = 1 << 0;
pub const UFFD_FEATURE_EVENT_FORK: u64 = 1 << 1;
pub const UFFD_FEATURE_EVENT_REMAP: u64 = 1 << 2;
pub const UFFD_FEATURE_EVENT_REMOVE: u64 = 1 << 3;
pub const UFFD_FEATURE_MISSING_HUGETLBFS: u64 = 1 << 4;
pub const UFFD_FEATURE_MISSING_SHMEM: u64 = 1 << 5;
pub const UFFD_FEATURE_EVENT_UNMAP: u64 = 1 << 6;
pub const UFFD_FEATURE_SIGBUS: u64 = 1 << 7;
pub const UFFD_FEATURE_THREAD_ID: u64 = 1 << 8;
pub const UFFD_FEATURE_MINOR_HUGETLBFS: u64 = 1 << 9;
pub const UFFD_FEATURE_MINOR_SHMEM: u64 = 1 << 10;
pub const UFFD_FEATURE_EXACT_ADDRESS: u64 = 1 << 11;
pub const UFFD_FEATURE_WP_HUGETLBFS_SHMEM: u64 = 1 << 12;
pub const UFFD_FEATURE_WP_UNPOPULATED: u64 = 1 << 13;
pub const UFFD_FEATURE_POISON: u64 = 1 << 14;
pub const UFFD_FEATURE_WP_ASYNC: u64 = 1 << 15;
pub const UFFD_FEATURE_MOVE: u64 = 1 << 16;
pub const UFFD_FEATURE_RWP: u64 = 1 << 17;
pub const UFFD_FEATURE_RWP_ASYNC: u64 = 1 << 18;

// uffdio_api.ioctls bitmask bits
pub const _UFFDIO_API: u64 = 0x3F;
pub const _UFFDIO_REGISTER: u64 = 0x00;
pub const _UFFDIO_UNREGISTER: u64 = 0x01;
pub const _UFFDIO_WAKE: u64 = 0x02;
pub const _UFFDIO_COPY: u64 = 0x03;
pub const _UFFDIO_ZEROPAGE: u64 = 0x04;
pub const _UFFDIO_MOVE: u64 = 0x05;
pub const _UFFDIO_WRITEPROTECT: u64 = 0x06;
pub const _UFFDIO_CONTINUE: u64 = 0x07;
pub const _UFFDIO_POISON: u64 = 0x08;
pub const _UFFDIO_RWPROTECT: u64 = 0x09;
pub const _UFFDIO_SET_MODE: u64 = 0x0A;

pub const UFFD_API: u64 = 0xAA;

#[allow(dead_code)]
pub const UFFD_API_REGISTER_MODES: u64 = UFFDIO_REGISTER_MODE_MISSING
    | UFFDIO_REGISTER_MODE_WP
    | UFFDIO_REGISTER_MODE_MINOR
    | UFFDIO_REGISTER_MODE_RWP;
#[allow(dead_code)]
pub const UFFD_API_FEATURES: u64 = UFFD_FEATURE_PAGEFAULT_FLAG_WP
    | UFFD_FEATURE_EVENT_FORK
    | UFFD_FEATURE_EVENT_REMAP
    | UFFD_FEATURE_EVENT_REMOVE
    | UFFD_FEATURE_EVENT_UNMAP
    | UFFD_FEATURE_MISSING_HUGETLBFS
    | UFFD_FEATURE_MISSING_SHMEM
    | UFFD_FEATURE_SIGBUS
    | UFFD_FEATURE_THREAD_ID
    | UFFD_FEATURE_MINOR_HUGETLBFS
    | UFFD_FEATURE_MINOR_SHMEM
    | UFFD_FEATURE_EXACT_ADDRESS
    | UFFD_FEATURE_WP_HUGETLBFS_SHMEM
    | UFFD_FEATURE_WP_UNPOPULATED
    | UFFD_FEATURE_POISON
    | UFFD_FEATURE_WP_ASYNC
    | UFFD_FEATURE_MOVE
    | UFFD_FEATURE_RWP
    | UFFD_FEATURE_RWP_ASYNC;
#[allow(dead_code)]
pub const UFFD_API_IOCTLS: u64 = 1 << _UFFDIO_REGISTER
    | 1 << _UFFDIO_UNREGISTER
    | 1 << _UFFDIO_SET_MODE
    | 1 << _UFFDIO_API;
#[allow(dead_code)]
pub const UFFD_API_RANGE_IOCTLS: u64 = 1 << _UFFDIO_WAKE
    | 1 << _UFFDIO_COPY
    | 1 << _UFFDIO_ZEROPAGE
    | 1 << _UFFDIO_MOVE
    | 1 << _UFFDIO_WRITEPROTECT
    | 1 << _UFFDIO_CONTINUE
    | 1 << _UFFDIO_POISON
    | 1 << _UFFDIO_RWPROTECT;
#[allow(dead_code)]
pub const UFFD_API_RANGE_IOCTLS_BASIC: u64 = 1 << _UFFDIO_WAKE
    | 1 << _UFFDIO_COPY
    | 1 << _UFFDIO_WRITEPROTECT
    | 1 << _UFFDIO_CONTINUE
    | 1 << _UFFDIO_POISON
    | 1 << _UFFDIO_RWPROTECT;

// uffdio_register.mode flags
pub const UFFDIO_REGISTER_MODE_MISSING: u64 = 1 << 0;
pub const UFFDIO_REGISTER_MODE_WP: u64 = 1 << 1;
pub const UFFDIO_REGISTER_MODE_MINOR: u64 = 1 << 2;
pub const UFFDIO_REGISTER_MODE_RWP: u64 = 1 << 3;

// Operation mode flags for ioctls
pub const UFFDIO_COPY_MODE_DONTWAKE: u64 = 1 << 0;
pub const UFFDIO_COPY_MODE_WP: u64 = 1 << 1;

pub const UFFDIO_ZEROPAGE_MODE_DONTWAKE: u64 = 1 << 0;

pub const UFFDIO_WRITEPROTECT_MODE_WP: u64 = 1 << 0;
pub const UFFDIO_WRITEPROTECT_MODE_DONTWAKE: u64 = 1 << 1;

pub const UFFDIO_CONTINUE_MODE_DONTWAKE: u64 = 1 << 0;
pub const UFFDIO_CONTINUE_MODE_WP: u64 = 1 << 1;

pub const UFFDIO_POISON_MODE_DONTWAKE: u64 = 1 << 0;

pub const UFFDIO_RWPROTECT_MODE_RWP: u64 = 1 << 0;
pub const UFFDIO_RWPROTECT_MODE_DONTWAKE: u64 = 1 << 1;

pub const UFFDIO_MOVE_MODE_DONTWAKE: u64 = 1 << 0;
pub const UFFDIO_MOVE_MODE_ALLOW_SRC_HOLES: u64 = 1 << 1;

// uffd_msg.event values
pub const UFFD_EVENT_PAGEFAULT: u8 = 0x12;
pub const UFFD_EVENT_FORK: u8 = 0x13;
pub const UFFD_EVENT_REMAP: u8 = 0x14;
pub const UFFD_EVENT_REMOVE: u8 = 0x15;
pub const UFFD_EVENT_UNMAP: u8 = 0x16;

// uffd_msg.arg.pagefault.flags
pub const UFFD_PAGEFAULT_FLAG_WRITE: u64 = 1 << 0;
pub const UFFD_PAGEFAULT_FLAG_WP: u64 = 1 << 1;
pub const UFFD_PAGEFAULT_FLAG_MINOR: u64 = 1 << 2;
pub const UFFD_PAGEFAULT_FLAG_RWP: u64 = 1 << 3;

/// Marker trait for all the UFFDIO structs that would be used in ioctl operations.
/// 
/// # Safety
/// Implementors must be `#[repr(C)]` structs matching a Linux `UFFDIO_*` UAPI layout
/// where any initialized byte pattern is valid.
pub(crate) unsafe trait UffdioStruct {}

// UFFDIO structs
// `uffdio_api`
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct uffdio_api {
    pub api: u64,
    pub features: u64,
    pub ioctls: u64,
}
// SAFETY: Implentor is a `#[repr(C)]` struct matching the Linux `UFFDIO_` UAPI layout.
unsafe impl UffdioStruct for uffdio_api {}

// `uffdio_range`
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct uffdio_range {
    pub start: u64,
    pub len: u64,
}
// SAFETY: Implentor is a `#[repr(C)]` struct matching the Linux `UFFDIO_` UAPI layout.
unsafe impl UffdioStruct for uffdio_range {}

// `uffdio_register`
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct uffdio_register {
    pub range: uffdio_range,
    pub mode: u64,
    pub ioctls: u64,
}
// SAFETY: Implentor is a `#[repr(C)]` struct matching the Linux `UFFDIO_` UAPI layout.
unsafe impl UffdioStruct for uffdio_register {}

// `uffdio_copy`
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct uffdio_copy {
    pub dst: u64,
    pub src: u64,
    pub len: u64,
    pub mode: u64,
    pub copy: i64, // ssize_t on 64-bit Linux
}
// SAFETY: Implentor is a `#[repr(C)]` struct matching the Linux `UFFDIO_` UAPI layout.
unsafe impl UffdioStruct for uffdio_copy {}

// `uffdio_zeropage`
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct uffdio_zeropage {
    pub range: uffdio_range,
    pub mode: u64,
    pub zeropage: i64, // ssize_t on 64-bit Linux
}
// SAFETY: Implentor is a `#[repr(C)]` struct matching the Linux `UFFDIO_` UAPI layout.
unsafe impl UffdioStruct for uffdio_zeropage {}

// `uffdio_writeprotect`
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct uffdio_writeprotect {
    pub range: uffdio_range,
    pub mode: u64,
}
// SAFETY: Implentor is a `#[repr(C)]` struct matching the Linux `UFFDIO_` UAPI layout.
unsafe impl UffdioStruct for uffdio_writeprotect {}

// `uffdio_continue`
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct uffdio_continue {
    pub range: uffdio_range,
    pub mode: u64,
    pub mapped: i64, // ssize_t on 64-bit Linux
}
// SAFETY: Implentor is a `#[repr(C)]` struct matching the Linux `UFFDIO_` UAPI layout.
unsafe impl UffdioStruct for uffdio_continue {}

// `uffdio_poison`
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct uffdio_poison {
    pub range: uffdio_range,
    pub mode: u64,
    pub updated: i64, // ssize_t on 64-bit Linux
}
// SAFETY: Implentor is a `#[repr(C)]` struct matching the Linux `UFFDIO_` UAPI layout.
unsafe impl UffdioStruct for uffdio_poison {}

// `uffdio_rwprotect`
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct uffdio_rwprotect {
    pub range: uffdio_range,
    pub mode: u64,
}
// SAFETY: Implentor is a `#[repr(C)]` struct matching the Linux `UFFDIO_` UAPI layout.
unsafe impl UffdioStruct for uffdio_rwprotect {}

// `uffdio_move`
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct uffdio_move {
    pub dst: u64,
    pub src: u64,
    pub len: u64,
    pub mode: u64,
    pub move_len: i64, // maps to `move` keyword in C UAPI; ssize_t on 64-bit Linux
}
// SAFETY: Implentor is a `#[repr(C)]` struct matching the Linux `UFFDIO_` UAPI layout.
unsafe impl UffdioStruct for uffdio_move {}

// `uffdio_set_mode`
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct uffdio_set_mode {
    pub enable: u64,
    pub disable: u64,
}
// SAFETY: Implentor is a `#[repr(C)]` struct matching the Linux `UFFDIO_` UAPI layout.
unsafe impl UffdioStruct for uffdio_set_mode {}

// Event payloads inside `uffd_msg`
#[repr(C)]
#[derive(Clone, Copy)]
pub struct uffd_pagefault_msg {
    pub flags: u64,
    pub address: u64,
    pub ptid: u32, // Available when `UFFD_FEATURE_THREAD_ID` is used
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct uffd_fork_msg {
    pub ufd: u32,
    pub _pad: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct uffd_remap_msg {
    pub from: u64,
    pub to: u64,
    pub len: u64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct uffd_remove_msg {
    pub start: u64,
    pub end: u64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub union uffd_msg_arg {
    pub pagefault: uffd_pagefault_msg,
    pub fork: uffd_fork_msg,
    pub remap: uffd_remap_msg,
    pub remove: uffd_remove_msg, // This field is also used by `UFFD_EVENT_UNMAP`
    pub reserved: [u8; 24],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct uffd_msg {
    pub event: u8,
    pub reserved1: u8,
    pub reserved2: u16,
    pub reserved3: u32,
    pub arg: uffd_msg_arg,
}

impl Default for uffd_msg {
    fn default() -> Self {
        Self {
            event: 0,
            reserved1: 0,
            reserved2: 0,
            reserved3: 0,
            arg: uffd_msg_arg { reserved: [0; 24] },
        }
    }
}

pub const UFFD_MESSAGE_SIZE: usize = size_of::<uffd_msg>();

/// Wrapper for raw `uffd_msg` struct that owns any kernel resources (like fork FDs).
#[repr(transparent)]
#[derive(Clone, Copy, Default)]
pub struct UffdMessage(pub(crate) uffd_msg);

// Open flags for userfaultfd(2)
pub const UFFD_CLOEXEC: c_int = libc::O_CLOEXEC;
pub const UFFD_NONBLOCK: c_int = libc::O_NONBLOCK;
pub const UFFD_USER_MODE_ONLY: c_int = 1;

/// Creates a new userfaultfd object and returns a file descriptor for it.
///
/// # Safety
///
/// * `flags` must only contain valid bitflags recognized by the `userfaultfd(2)` syscall 
///   (e.g., `O_CLOEXEC`, `O_NONBLOCK`, `UFFD_USER_MODE_ONLY`).
/// * The caller takes ownership of the returned file descriptor (if non-negative) and is 
///   responsible for closing it, ensuring it does not alias or interfere with existing 
///   descriptors in the process.
pub(crate) unsafe fn sys_userfaultfd(flags: c_int) -> c_int {
    // SAFETY: The caller upholds the safety invariants documented above.
    unsafe { libc::syscall(libc::SYS_userfaultfd, flags) as c_int }
}

/// Wrapper for `libc::ioctl` calls for `userfaultfd` operations.
/// 
/// # Safety
///
/// - `fd` must be a valid, open file descriptor referring to a `userfaultfd` instance.
/// - `request` must be a valid `UFFDIO_*` ioctl command constant.
/// - `argp` must be the exact `UffdioStruct` type expected by the given `request`
///   (for example, passing `&mut uffdio_api` for `UFFDIO_API`), and any pointer fields
///   inside `argp` (such as `src` or `dst` in `uffdio_copy`) must point to valid,
///   properly aligned memory regions of at least `len` bytes.
pub(crate) unsafe fn uffd_ioctl<S>(fd: RawFd, request: c_ulong, argp: &mut S) -> Result<c_int, Errno>
    where S: UffdioStruct
{
    let res = unsafe {
        // SAFETY:
        // - `fd.as_raw_fd()` is a valid `userfaultfd` descriptor per the caller's contract.
        // - `argp` is a valid, non-null, properly aligned mutable reference to a `#[repr(C)]`
        //   struct `S` matching `request`, ensuring the kernel will neither read out-of-bounds
        //   nor write invalid bit patterns into `S`.
        libc::ioctl(fd, request as libc::Ioctl, argp as *mut S)
    };

    // Return errno if ioctl fails
    if res < 0 {
        return Err(Errno::last());
    }

    Ok(res)
}