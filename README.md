# uffd
[![crates](https://img.shields.io/crates/v/uffd.svg)](https://crates.io/crates/uffd)
[![license](https://img.shields.io/badge/License-MIT-blue.svg)](https://github.com/Aijazbir2010/uffd/blob/main/LICENSE-MIT)
[![license](https://img.shields.io/badge/License-Apache%202.0-blue.svg)](https://github.com/Aijazbir2010/uffd/blob/main/LICENSE-APACHE)
[![docs.rs](https://docs.rs/uffd/badge.svg)](https://docs.rs/uffd/)

An idiomatic, zero-`bindgen` Rust wrapper around Linux's `userfaultfd` subsystem built directly on `libc` and runtime `UFFDIO_API` feature negotiation.

## Why `uffd`?

- **Zero `bindgen` / no header drift:** Defines `#[repr(C)]` UAPI structs, unions, and `ioctl` request numbers directly in Rust using `libc`—no `libclang` required and no build failures caused by mismatched local `<linux/userfaultfd.h>` headers across distros.
- **Runtime feature & ioctl negotiation:** Queries and validates supported `FeatureFlags` and `IoctlFlags` dynamically via `UFFDIO_API` (with `/dev/userfaultfd` + `userfaultfd(2)` syscall fallback).
- **Modern kernel support:** Covers `MISSING`, write-protect (`WP`), minor faults (`MINOR` / `UFFDIO_CONTINUE`), `POISON`, `MOVE`, and read-write protect (`RWP` / `UFFDIO_SET_MODE`) alongside `Event` decoding (`Pagefault`, `Fork`, `Remap`, `Remove`, `Unmap`) and `OwnedFd` lifetime management.
- **Explicit safety contracts:** Keeps kernel-memory aliasing, alignment, and raw-pointer invariants clear with `unsafe` blocks and `// SAFETY:` documentation.

## Kernel & Permission Notes

- **Kernel version:** Basic `userfaultfd` (`MISSING`) has been in Linux since `4.3`, while newer capabilities require newer kernels (`WP` in `5.7`, `MINOR` in `5.13`/`5.14`, `POISON` in `6.6`, `WP_ASYNC` in `6.7`, `MOVE` in `6.8`, `RWP` in `7.2`). Always check negotiated `IoctlFlags` / `FeatureFlags` at runtime.
- **Unprivileged access:** Depending on your distro and kernel policy, unprivileged `userfaultfd` may require `vm.unprivileged_userfaultfd=1` (via `sysctl`) or `CAP_SYS_PTRACE` / `/dev/userfaultfd` permissions. By default, `UffdBuilder::new()` sets `user_mode_only(true)` (`UFFD_USER_MODE_ONLY`), `close_on_exec(true)` (`O_CLOEXEC`), and `non_blocking(true)` (`O_NONBLOCK`).

## Quick Start

Add `uffd` to your `Cargo.toml`:

```toml
[dependencies]
uffd = "0.2.0"
libc = "0.2"
```

### Example: Handling `MISSING` Faults with `UFFDIO_COPY`

```rust
use std::ptr;
use std::thread;
use uffd::{CopyMode, Event, RegisterMode, UffdBuilder};

fn main() -> uffd::Result<()> {
    let page_size = unsafe { libc::sysconf(libc::_SC_PAGESIZE) } as usize;

    let (uffd, _ioctls) = UffdBuilder::new()
        .non_blocking(false)
        .user_mode_only(true)
        .create()?;

    let mem = unsafe {
        libc::mmap(
            ptr::null_mut(),
            page_size,
            libc::PROT_READ | libc::PROT_WRITE,
            libc::MAP_PRIVATE | libc::MAP_ANONYMOUS,
            -1,
            0,
        )
    };
    assert_ne!(mem, libc::MAP_FAILED);

    uffd.register_range(mem, page_size, RegisterMode::MISSING)?;

    let handler = thread::spawn(move || {
        let backing = vec![0x42u8; page_size];

        if let Some(Event::Pagefault(pf)) = uffd.read_event().unwrap() {
            let page_addr = ((pf.faulting_address as usize) & !(page_size - 1)) as *mut libc::c_void;
            unsafe {
                uffd.copy(
                    page_addr,
                    backing.as_ptr() as *mut libc::c_void,
                    page_size,
                    CopyMode::empty(),
                )
                .unwrap();
            }
        }
    });

    let val = unsafe { *(mem as *const u8) };
    assert_eq!(val, 0x42);

    handler.join().unwrap();
    unsafe {
        libc::munmap(mem, page_size);
    }
    Ok(())
}
```

## Module Overview

- `builder`: `UffdBuilder` for configuring `O_CLOEXEC`, `O_NONBLOCK`, `UFFD_USER_MODE_ONLY`, feature/ioctl requests, and `UFFDIO_API` handshake.
- `uffd`: `Uffd` and `UffdMessageBuf` for range registration, fault resolution (`copy`, `zeropage`, `move_chunk`, `write_protect`, `resolve_minor_fault`, `poison`, `read_write_protect`, `toggle_rwp_async`, `wake`), and single/batch event reading (`read_event`, `read_events`).
- `event`: Typed `Event`, `PagefaultPayload`, `PagefaultKind`, `AccessType`, `RemapPayload`, and `RemoveUnmapPayload`.
- `bitflags`: Strongly typed `FeatureFlags`, `IoctlFlags`, `RegisterMode`, `PagefaultFlags`, and per-operation mode flags.
- `error`: `Error`, `Errno`, and `Result<T>` with `std::io::Error` conversions.
- `raw`: Low-level `#[repr(C)]` UAPI structs, unions, `ioctl` encodings, and syscall helpers.

## Running Tests & Clippy

```bash
cargo test
cargo clippy --all-targets
```

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT License](LICENSE-MIT), at your option.