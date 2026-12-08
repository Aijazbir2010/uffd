use std::os::fd::AsRawFd;
use std::ptr;
use std::mem::MaybeUninit;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;

use uffd::{
    AccessType, CopyMode, Error, Event, FeatureFlags, PagefaultKind, RegisterMode, UffdBuilder,
    WriteprotectMode, ZeropageMode, ContinueMode
};

fn page_size() -> usize {
    // SAFETY: `_SC_PAGESIZE` is a standard POSIX sysconf query taking no pointer arguments.
    let sz = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
    assert!(sz > 0);
    sz as usize
}

unsafe fn anon_mmap(len: usize) -> *mut libc::c_void {
    // SAFETY: Allocates a fresh private anonymous mapping of `len` bytes.
    let ptr = unsafe {
        libc::mmap(
            ptr::null_mut(),
            len,
            libc::PROT_READ | libc::PROT_WRITE,
            libc::MAP_PRIVATE | libc::MAP_ANONYMOUS,
            -1,
            0,
        )
    };
    assert_ne!(ptr, libc::MAP_FAILED, "mmap failed");
    ptr
}

unsafe fn munmap_region(ptr: *mut libc::c_void, len: usize) {
    // SAFETY: `ptr` and `len` correspond to an active `mmap` allocation.
    let rc = unsafe { libc::munmap(ptr, len) };
    assert_eq!(rc, 0, "munmap failed");
}

fn wait_readable(fd: i32) {
    let mut pfd = libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    };
    loop {
        // SAFETY: `pfd` points to one valid `pollfd` struct on the stack.
        let rc = unsafe { libc::poll(&mut pfd, 1, -1) };
        if rc > 0 {
            return;
        }
        if rc < 0 {
            let err = std::io::Error::last_os_error();
            if err.kind() == std::io::ErrorKind::Interrupted {
                continue;
            }
            panic!("poll failed: {err}");
        }
    }
}

#[test]
fn missing_fault_resolved_with_copy_and_zeropage() {
    let ps = page_size();
    let total_len = ps * 2;
    let done = Arc::new(AtomicBool::new(false));
    let done_handler = Arc::clone(&done);

    let mut builder = UffdBuilder::new();
    builder.non_blocking(true).user_mode_only(true);
    let (uffd, _ioctls) = match builder.create() {
        Ok(v) => v,
        Err(Error::SystemError(e)) if e.raw_os_error() == libc::EPERM => {
            eprintln!("skipping test: userfaultfd not permitted in this environment ({e})");
            return;
        }
        Err(e) => panic!("UffdBuilder::create failed: {e}"),
    };

    // SAFETY: `region` is a valid 2-page anonymous mapping aligned to `ps`.
    let region = unsafe { anon_mmap(total_len) };
    // SAFETY: `region` and `total_len` are page-aligned and valid for the test duration.
    let range_ioctls = uffd
        .register_range(region, total_len, RegisterMode::MISSING)
        .expect("register_range MISSING failed");
    assert!(range_ioctls.contains(uffd::IoctlFlags::COPY));

    let page0_addr = region as usize;
    let page1_addr = page0_addr + ps;

    let handler = thread::spawn(move || {
        let pattern = vec![0xA5u8; ps];
        let mut resolved = 0usize;

        while resolved < 2 {
            wait_readable(uffd.as_raw_fd());
            while let Some(ev) = uffd.read_event().expect("read_event failed") {
                if let Event::Pagefault(pf) = ev {
                    let fault_page = (pf.faulting_address as usize) & !(ps - 1);
                    let target = fault_page as *mut libc::c_void;

                    if fault_page == page0_addr {
                        // SAFETY: `pattern` has `ps` initialized bytes; `target` is a registered
                        // page-aligned destination in `region` with no overlapping references.
                        let copied = unsafe {
                            uffd.copy(
                                target,
                                pattern.as_ptr() as *mut libc::c_void,
                                ps,
                                CopyMode::empty(),
                            )
                        }
                        .expect("uffd.copy failed");
                        assert_eq!(copied, ps);
                    } else if fault_page == page1_addr {
                        // SAFETY: `target` is a registered page-aligned destination in `region`.
                        let zeroed = unsafe {
                            uffd.zeropage(target, ps, ZeropageMode::empty())
                        }
                        .expect("uffd.zeropage failed");
                        assert_eq!(zeroed, ps);
                    }
                    resolved += 1;
                }
            }
            if done_handler.load(Ordering::Acquire) && resolved >= 2 {
                break;
            }
        }
    });

    // Trigger fault on page 0 and verify copied pattern.
    // SAFETY: `page0` is faulted in via `userfaultfd` before reading `ps` bytes.
    let b0 = unsafe { *(page0_addr as *const u8) };
    assert_eq!(b0, 0xA5);

    // Trigger fault on page 1 and verify zeroed page.
    // SAFETY: `page1` is faulted in via `userfaultfd` before reading `ps` bytes.
    let b1 = unsafe { *(page1_addr as *const u8) };
    assert_eq!(b1, 0x00);

    done.store(true, Ordering::Release);
    handler.join().expect("handler thread panicked");

    // SAFETY: Clean up mapping after handler thread finishes.
    unsafe { munmap_region(region, total_len) };
}

#[test]
fn write_protect_fault_and_unprotect() {
    let ps = page_size();
    let mut builder = UffdBuilder::new();
    builder
        .non_blocking(true)
        .user_mode_only(true)
        .request_features(FeatureFlags::PAGEFAULT_FLAG_WP);

    let (uffd, _ioctls) = match builder.create() {
        Ok(v) => v,
        Err(Error::UnsupportedFeatures(f)) => {
            eprintln!("skipping WP test: unsupported features {f:?}");
            return;
        }
        Err(Error::SystemError(e)) if e.raw_os_error() == libc::EPERM => {
            eprintln!("skipping WP test: EPERM ({e})");
            return;
        }
        Err(e) => panic!("UffdBuilder::create failed: {e}"),
    };

    // SAFETY: Allocates and populates one page before registering WP.
    let page = unsafe { anon_mmap(ps) };
    // SAFETY: `page` is writable and mapped for `ps` bytes.
    unsafe { ptr::write_bytes(page as *mut u8, 0x11, ps) };

    uffd.register_range(page, ps, RegisterMode::WP)
        .expect("register_range WP failed");
    uffd.write_protect(page, ps, WriteprotectMode::WP)
        .expect("write_protect arm failed");

    let handler = thread::spawn(move || {
        wait_readable(uffd.as_raw_fd());
        let ev = uffd
            .read_event()
            .expect("read_event failed")
            .expect("expected WP pagefault event");

        match ev {
            Event::Pagefault(pf) => {
                assert_eq!(pf.fault_kind, PagefaultKind::WriteProtected);
                assert_eq!(pf.access_type, AccessType::Write);
                let fault_page = ((pf.faulting_address as usize) & !(ps - 1)) as *mut libc::c_void;
                uffd.write_protect(fault_page, ps, WriteprotectMode::empty())
                    .expect("write_protect unprotect failed");
            }
            other => panic!("expected Pagefault event, got {other:?}"),
        }
    });

    // Trigger write fault; handler clears WP and wakes us.
    // SAFETY: `page` becomes writable once the fault handler clears WP.
    unsafe {
        let p = page as *mut u8;
        *p = 0x7F;
        assert_eq!(*p, 0x7F);
    }

    handler.join().expect("handler thread panicked");

    // SAFETY: Clean up mapping after handler thread finishes.
    unsafe { munmap_region(page, ps) };
}

#[test]
fn batch_read_events_and_unregister() {
    let ps = page_size();
    let (uffd, _ioctls) = match UffdBuilder::new().non_blocking(true).user_mode_only(true).create() {
        Ok(v) => v,
        Err(Error::SystemError(e)) if e.raw_os_error() == libc::EPERM => {
            eprintln!("skipping test: EPERM ({e})");
            return;
        }
        Err(e) => panic!("UffdBuilder::create failed: {e}"),
    };

    // SAFETY: Allocates one page for registration and unregistration check.
    let region = unsafe { anon_mmap(ps) };
    uffd.register_range(region, ps, RegisterMode::MISSING)
        .expect("register_range failed");

    let mut msg_buf = [MaybeUninit::uninit(); 16];
    let collected: Vec<_> = uffd
        .read_events(&mut msg_buf)
        .expect("read_events failed")
        .collect::<Result<Vec<_>, _>>()
        .expect("event item failed");
    assert!(collected.is_empty());

    uffd.wake(region, ps).expect("wake failed");
    uffd.unregister_range(region, ps)
        .expect("unregister_range failed");

    // SAFETY: Clean up mapping after unregistering.
    unsafe { munmap_region(region, ps) };
}

#[test]
fn minor_fault_resolved_with_continue() {
    let ps = page_size();
    let mut builder = UffdBuilder::new();
    builder
        .non_blocking(true)
        .user_mode_only(true)
        .request_features(FeatureFlags::MINOR_SHMEM);

    let (uffd, _ioctls) = match builder.create() {
        Ok(v) => v,
        Err(Error::UnsupportedFeatures(f)) => {
            eprintln!("skipping MINOR test: unsupported features {f:?}");
            return;
        }
        Err(Error::SystemError(e)) if e.raw_os_error() == libc::EPERM => {
            eprintln!("skipping MINOR test: EPERM ({e})");
            return;
        }
        Err(e) => panic!("UffdBuilder::create failed: {e}"),
    };

    // Create an anonymous memfd (shmem-backed) and size it to one page.
    // SAFETY: `memfd_create` with a NUL-terminated name and `MFD_CLOEXEC`.
    let fd = unsafe { libc::memfd_create(c"uffd_minor_test".as_ptr(), libc::MFD_CLOEXEC) };
    assert!(fd >= 0, "memfd_create failed");
    // SAFETY: `fd` is a valid open file descriptor.
    let rc = unsafe { libc::ftruncate(fd, ps as libc::off_t) };
    assert_eq!(rc, 0, "ftruncate failed");

    // SAFETY: Maps `ps` bytes from shared `fd`.
    let addr = unsafe {
        libc::mmap(
            ptr::null_mut(),
            ps,
            libc::PROT_READ | libc::PROT_WRITE,
            libc::MAP_SHARED,
            fd,
            0,
        )
    };
    assert_ne!(addr, libc::MAP_FAILED, "mmap shared failed");

    uffd.register_range(addr, ps, RegisterMode::MINOR)
        .expect("register_range MINOR failed");

    let handler = thread::spawn(move || {
        wait_readable(uffd.as_raw_fd());
        let ev = uffd
            .read_event()
            .expect("read_event failed")
            .expect("expected MINOR pagefault");

        match ev {
            Event::Pagefault(pf) => {
                assert_eq!(pf.fault_kind, PagefaultKind::Minor);
                let fault_page = ((pf.faulting_address as usize) & !(ps - 1)) as *mut libc::c_void;
                // SAFETY: `fault_page` is page-aligned within a MINOR-registered range.
                let mapped = uffd.resolve_minor_fault(fault_page, ps, ContinueMode::empty())
                    .expect("resolve_minor_fault failed");
                assert_eq!(mapped, ps);
            }
            other => panic!("expected Minor Pagefault, got {other:?}"),
        }
    });

    // Touching the unmapped PTE on the shmem mapping triggers a minor fault.
    // SAFETY: `addr` points to a valid `ps`-byte shared mapping.
    // Populate the page in the shmem page cache before touching `addr`.
    let zero = [0u8; 1];
    // SAFETY: `fd` is a valid open file descriptor of size `ps`.
    let written = unsafe { libc::pwrite(fd, zero.as_ptr().cast(), 1, 0) };
    assert_eq!(written, 1, "pwrite failed");

    // Now touching `addr` finds the page in the page cache with no PTE, triggering a MINOR fault.
    // SAFETY: `addr` points to a valid `ps`-byte shared mapping.
    let byte = unsafe { *(addr as *const u8) };
    assert_eq!(byte, 0);

    handler.join().expect("handler thread panicked");

    // SAFETY: Clean up mapping and `memfd` descriptor.
    unsafe {
        munmap_region(addr, ps);
        libc::close(fd);
    }
}