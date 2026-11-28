use crate::bitflags::{
    RegisterMode, IoctlFlags,
    CopyMode, ZeropageMode, MoveMode, WriteprotectMode, ContinueMode,
    PoisonMode, RwprotectMode
};
use crate::error::{Errno, Error, Result};
use crate::event::Event;
use crate::raw;

use std::os::fd::{AsFd, AsRawFd, BorrowedFd, OwnedFd, RawFd};

use libc::c_void;

// For links in doc comments
#[cfg(doc)]
use crate::bitflags::FeatureFlags;

/// A `userfaultfd` object used to handle page faults in user-space.
#[derive(Debug)]
pub struct Uffd {
    fd: OwnedFd
}

impl Uffd {
    /// Creates a new [`Uffd`] instance from an Owned `userfault` object file descriptor.
    pub(crate) fn new(fd: OwnedFd) -> Self {
        Self { fd }
    }

    /// Registers a memory range with the given mode starting at `start` and continuing for
    /// `len` bytes with the [`Uffd`] object so page faults in that range can be handled.
    /// 
    /// Returns the bitmask of the available ioctl operations on the specified range. It can be used to
    /// know which methods can be called for operations on this range.
    /// 
    /// # Errors
    /// 
    /// - Both `start` and `len` must be aligned to the mapping's page size (the system page size, or the
    ///   huge page size for `hugetlbfs` ranges), `len` should not be zero, and `mode` must contain at
    ///   least one [`RegisterMode`] flag; otherwise the kernel returns `EINVAL`.
    /// - Returns an error if the requested [`RegisterMode`] for the range requires a [`FeatureFlags`]
    ///   capability that wasn't negotiated at the time of object creation. _(See [`RegisterMode`] for more
    ///   info.)_
    pub fn register_range(
        &self, start: *mut c_void, len: usize, mode: RegisterMode
    ) -> Result<IoctlFlags> {
        // Create a mutable `uffdio_register` struct
        let mut uffdio_register = raw::uffdio_register {
            range: raw::uffdio_range {
                start: start as u64,
                len: len as u64
            },
            mode: mode.bits(),
            ioctls: 0
        };

        // Register the range with our `userfaultfd` object.
        //
        // SAFETY:
        // - `fd` is a valid, open `userfaultfd` file descriptor.
        // - `raw::UFFDIO_REGISTER` is a valid UFFDIO request constant that expects a
        //   `raw::uffdio_register` struct, matching the `&mut uffdio_register` argument.
        unsafe {
            raw::uffd_ioctl(self.fd.as_raw_fd(), raw::UFFDIO_REGISTER, &mut uffdio_register)?;
        }

        // Return the bitmask created from now populated `ioctls` field.
        Ok(IoctlFlags::from_bits_retain(uffdio_register.ioctls))
    }

    /// Unregisters a memory range starting at `start` and continuing for `len` bytes from
    /// the [`Uffd`] object so that page faults in that range can no longer be handled.
    /// 
    /// # Errors
    /// 
    /// - Both `start` and `len` must be aligned to the mapping's page size (the system page size, or the
    ///   huge page size for `hugetlbfs` ranges), and `len` should not be zero; otherwise the kernel
    ///   returns `EINVAL`.
    pub fn unregister_range(&self, start: *mut c_void, len: usize) -> Result<()> {
        // Create a mutable `uffdio_range` struct
        let mut uffdio_range = raw::uffdio_range {
            start: start as u64,
            len: len as u64
        };

        // Unregister the range from our `userfaultfd` object.
        //
        // SAFETY:
        // - `fd` is a valid, open `userfaultfd` file descriptor.
        // - `raw::UFFDIO_UNREGISTER` is a valid UFFDIO request constant that expects a
        //   `raw::uffdio_range` struct, matching the `&mut uffdio_range` argument.
        unsafe {
            raw::uffd_ioctl(self.fd.as_raw_fd(), raw::UFFDIO_UNREGISTER, &mut uffdio_range)?;
        }

        Ok(())
    }

    /// Wakes up the thread(s) waiting for a page fault resolution on the memory range starting at
    /// `start` and continuing for `len` bytes.
    /// 
    /// # Errors
    /// 
    /// - Both `start` and `len` must be aligned to the mapping's page size (the system page size, or the
    ///   huge page size for `hugetlbfs` ranges), and `len` should not be zero; otherwise the kernel
    ///   returns `EINVAL`.
    pub fn wake(&self, start: *mut c_void, len: usize) -> Result<()> {
        // Create a mutable `uffdio_range` struct
        let mut uffdio_range = raw::uffdio_range {
            start: start as u64,
            len: len as u64
        };

        // Wake up the thread(s)
        //
        // SAFETY:
        // - `fd` is a valid, open `userfaultfd` file descriptor.
        // - `raw::UFFDIO_WAKE` is a valid UFFDIO request constant that expects a
        //   `raw::uffdio_range` struct, matching the `&mut uffdio_range` argument.
        unsafe {
            raw::uffd_ioctl(self.fd.as_raw_fd(), raw::UFFDIO_WAKE, &mut uffdio_range)?;
        }

        Ok(())
    }

    /// Copies a continuous memory chunk starting at `src` and continuing for `len` bytes to `dst`.
    /// Returns the number of bytes copied if the call succeeds (equal to `len`).
    /// 
    /// # Errors
    /// 
    /// - Both `dst` and `len` must be aligned to the mapping's page size (the system page size, or the
    ///   huge page size for `hugetlbfs` ranges), and the range specified by `src` and `len`, and `dst`
    ///   and `len` must be valid; otherwise the kernel returns `EINVAL`.
    /// - The memory range `[dst, dst + len)` must be registered with [`RegisterMode::MISSING`] with this
    ///   [`Uffd`] object; otherwise the kernel returns error.
    /// 
    /// # Safety
    /// 
    /// - `src` must be valid for reads of `len` bytes and remain valid for the duration of the call.
    /// - `dst` must be valid for writes of `len` bytes, fall within a memory region registered with
    ///   this [`Uffd`] object, must not have live references or be accessed concurrently by other threads
    ///   in a way that causes data races.
    /// - The memory regions `[src, src + len)` and `[dst, dst + len)` must not overlap.
    pub unsafe fn copy(
        &self, dst: *mut c_void, src: *mut c_void, len: usize, mode: CopyMode
    ) -> Result<usize> {
        // Create a mutable `uffdio_copy` struct
        let mut uffdio_copy = raw::uffdio_copy {
            dst: dst as u64,
            src: src as u64,
            len: len as u64,
            mode: mode.bits(),
            copy: 0
        };

        // Copy the memory chunk to `dst`.
        //
        // SAFETY:
        // - `fd` is a valid, open `userfaultfd` file descriptor.
        // - `raw::UFFDIO_COPY` is a valid UFFDIO request constant that expects a
        //   `raw::uffdio_copy` struct, matching the `&mut uffdio_copy` argument.
        // - The caller guarantees that `src` is valid for reads of `len` bytes, `dst` is valid
        //   for writes of `len` bytes within a registered region, and the ranges do not overlap.
        unsafe {
            raw::uffd_ioctl(self.fd.as_raw_fd(), raw::UFFDIO_COPY, &mut uffdio_copy)?;
        }

        // If we reach here, it means the ioctl operation succeeded and `.copy` contains bytes copied.
        Ok(uffdio_copy.copy as usize)
    }

    /// Zeroes out a memory range starting at `start` and continuing for `len` bytes.
    /// Returns the number of bytes zeroed if the call succeeds (equal to `len`).
    /// 
    /// # Errors
    /// 
    /// - Both `start` and `len` must be aligned to the mapping's page size (the system page size, or the
    ///   huge page size for `hugetlbfs` ranges), and `len` should not be zero; otherwise the kernel
    ///   returns `EINVAL`.
    /// - The memory range must be registered with [`RegisterMode::MISSING`] with this [`Uffd`] object;
    ///   otherwise the kernel returns error.
    /// - The memory range must not be a `hugetlbfs` range; otherwise the kernel returns `EINVAL`;
    /// - Returns an error if the returned [`IoctlFlags`] from [`Self::register_range()`] does not contain
    ///   [`IoctlFlags::ZEROPAGE`].
    /// 
    /// # Safety
    /// 
    /// - `start` must be valid for writes of `len` bytes and fall within a memory region registered
    ///   with this [`Uffd`] object.
    /// - The memory range `[start, start + len)` must not have live references or be accessed
    ///   concurrently by other threads in a way that causes data races.
    pub unsafe fn zeropage(
        &self, start: *mut c_void, len: usize, mode: ZeropageMode
    ) -> Result<usize> {
        // Create a mutable `uffdio_zeropage` struct
        let mut uffdio_zeropage = raw::uffdio_zeropage {
            range: raw::uffdio_range {
                start: start as u64,
                len: len as u64
            },
            mode: mode.bits(),
            zeropage: 0
        };

        // Zero out the memory chunk.
        //
        // SAFETY:
        // - `fd` is a valid, open `userfaultfd` file descriptor.
        // - `raw::UFFDIO_ZEROPAGE` is a valid UFFDIO request constant that expects a
        //   `raw::uffdio_zeropage` struct, matching the `&mut uffdio_zeropage` argument.
        // - The caller guarantees that `start` is valid for writes of `len` bytes within a
        //   registered region and free from data races or conflicting references.
        unsafe {
            raw::uffd_ioctl(self.fd.as_raw_fd(), raw::UFFDIO_ZEROPAGE, &mut uffdio_zeropage)?;
        }

        // If we reach here, it means the ioctl operation succeeded and `.zeropage` contains
        // bytes zeroed.
        Ok(uffdio_zeropage.zeropage as usize)
    }

    /// Moves a continuous memory chunk starting at `src` and continuing for `len` bytes to `dst`.
    /// Returns the number of bytes moved if the call succeeds (equal to `len`).
    /// 
    /// # Errors
    /// 
    /// - Both `dst` and `len` must be aligned to the mapping's page size (the system page size, or the
    ///   huge page size for `hugetlbfs` ranges), and the range specified by `src` and `len`, and `dst`
    ///   and `len` must be valid; otherwise the kernel returns `EINVAL`.
    /// - Pages in `[src, src + len)` must not be shared (e.g., via `fork` CoW) or pinned.
    /// - The memory range `[dst, dst + len)` must be registered with [`RegisterMode::MISSING`] with this
    ///   [`Uffd`] object; otherwise the kernel returns error.
    /// - Both source and destination ranges must be private anonymous mappings (`MAP_PRIVATE | MAP_ANONYMOUS`).
    /// - Returns an error if [`FeatureFlags::MOVE`] wasn't negotiated at creation.
    /// 
    /// # Safety
    /// 
    /// - `src` must be valid for reads and writes of `len` bytes, remain valid for the duration of
    ///   the call, and must not have live references or be accessed concurrently by other threads.
    /// - `dst` must be valid for writes of `len` bytes, fall within a memory region registered with this
    ///   [`Uffd`] object, and must not have live references or be accessed concurrently by other threads.
    /// - The memory regions `[src, src + len)` and `[dst, dst + len)` must not overlap.
    pub unsafe fn move_chunk(
        &self, dst: *mut c_void, src: *mut c_void, len: usize, mode: MoveMode
    ) -> Result<usize> {
        // Create a mutable `uffdio_move` struct
        let mut uffdio_move = raw::uffdio_move {
            dst: dst as u64,
            src: src as u64,
            len: len as u64,
            mode: mode.bits(),
            move_len: 0
        };

        // Move the memory chunk to `dst`.
        //
        // SAFETY:
        // - `fd` is a valid, open `userfaultfd` file descriptor.
        // - `raw::UFFDIO_MOVE` is a valid UFFDIO request constant that expects a `raw::uffdio_move`
        //   struct, matching the `&mut uffdio_move` argument.
        // - The caller guarantees that `src` is valid for reads and writes of `len` bytes, `dst` is
        //   valid for writes of `len` bytes within a registered region, neither range has active
        //   references or data races, and the ranges do not overlap.
        unsafe {
            raw::uffd_ioctl(self.fd.as_raw_fd(), raw::UFFDIO_MOVE, &mut uffdio_move)?;
        }

        // If we reach here, it means the ioctl operation succeeded and `.move_len` contains bytes moved.
        Ok(uffdio_move.move_len as usize)
    }

    /// Changes write permission for a registered memory range, starting at `start` and continuing for `len`
    /// bytes, either write-protecting it or write-unprotecting it.
    /// 
    /// # Note
    /// 
    /// If [`FeatureFlags::WP_UNPOPULATED`] wasn't negotiated, it doesn't affect the pages which are unmapped.
    /// 
    /// # Errors
    /// 
    /// - Both `start` and `len` must be aligned to the mapping's page size (the system page size, or the
    ///   huge page size for `hugetlbfs` ranges), and `len` should not be zero; otherwise the kernel
    ///   returns `EINVAL`.
    /// - The memory range must be registered with [`RegisterMode::WP`] with this [`Uffd`] object;
    ///   otherwise the kernel returns `ENOENT`.
    /// - [`WriteprotectMode::WP`] and [`WriteprotectMode::DONTWAKE`] should not be specified together
    ///   otherwise the kernel returns `EINVAL`.
    pub fn write_protect(&self, start: *mut c_void, len: usize, mode: WriteprotectMode) -> Result<()> {
        // Create a mutable `uffdio_writeprotect` struct
        let mut uffdio_writeprotect = raw::uffdio_writeprotect {
            range: raw::uffdio_range {
                start: start as u64,
                len: len as u64
            },
            mode: mode.bits()
        };

        // Write protect / unprotect the range.
        //
        // SAFETY:
        // - `fd` is a valid, open `userfaultfd` file descriptor.
        // - `raw::UFFDIO_WRITEPROTECT` is a valid UFFDIO request constant that expects a
        //   `raw::uffdio_writeprotect` struct, matching the `&mut uffdio_writeprotect` argument.
        unsafe {
            raw::uffd_ioctl(self.fd.as_raw_fd(), raw::UFFDIO_WRITEPROTECT, &mut uffdio_writeprotect)?;
        }

        Ok(())
    }

    /// Resolves a minor page fault by installing page table entries for the memory range starting at
    /// `start` and continuing for `len` bytes when the required pages are already present in the page cache.
    /// Returns the number of bytes mapped if the call succeeds (equal to `len`).
    ///
    /// # Errors
    /// 
    /// - Both `start` and `len` must be aligned to the mapping's page size (the system page size, or the
    ///   huge page size for `hugetlbfs` ranges), and `len` should not be zero; otherwise the kernel
    ///   returns `EINVAL`.
    /// - No pages in the range should be mapped otherwise the kernel returns `EEXIST`.
    /// - The memory range must be registered with [`RegisterMode::MINOR`] with this [`Uffd`] object;
    ///   otherwise the kernel returns error.
    /// - Returns an error if called on an anonymous memory range (only valid on `hugetlbfs` or `shmem` mappings).
    /// - Returns an error if required pages are not present in page cache.
    pub fn resolve_minor_fault(
        &self, start: *mut c_void, len: usize, mode: ContinueMode
    ) -> Result<usize> {
        // Create a mutable `uffdio_continue` struct
        let mut uffdio_continue = raw::uffdio_continue {
            range: raw::uffdio_range {
                start: start as u64,
                len: len as u64
            },
            mode: mode.bits(),
            mapped: 0
        };

        // Install PTE entries.
        //
        // SAFETY:
        // - `fd` is a valid, open `userfaultfd` file descriptor.
        // - `raw::UFFDIO_CONTINUE` is a valid UFFDIO request constant that expects a
        //   `raw::uffdio_continue` struct, matching the `&mut uffdio_continue` argument.
        unsafe {
            raw::uffd_ioctl(self.fd.as_raw_fd(), raw::UFFDIO_CONTINUE, &mut uffdio_continue)?;
        }

        // If we reach here, it means the ioctl operation succeeded and `.mapped` contains
        // bytes mapped.
        Ok(uffdio_continue.mapped as usize)
    }

    /// Marks a memory range starting at `start` and continuing for `len` bytes as poisoned so that
    /// future accesses raise `SIGBUS`.
    /// Returns the number of bytes poisoned if the call succeeds (equal to `len`).
    /// 
    /// # Errors
    /// 
    /// - Both `start` and `len` must be aligned to the mapping's page size (the system page size, or the
    ///   huge page size for `hugetlbfs` ranges), and `len` should not be zero; otherwise the kernel
    ///   returns `EINVAL`.
    /// - The memory range `[start, start + len)` must be registered with this [`Uffd`] object otherwise
    ///   the kernel returns error.
    /// - No pages in the range should be mapped otherwise the kernel returns `EEXIST`.
    /// - Returns an error if [`FeatureFlags::POISON`] wasn't negotiated at creation.
    pub fn poison(&self, start: *mut c_void, len: usize, mode: PoisonMode) -> Result<usize> {
        // Create a mutable `uffdio_poison` struct
        let mut uffdio_poison = raw::uffdio_poison {
            range: raw::uffdio_range {
                start: start as u64,
                len: len as u64
            },
            mode: mode.bits(),
            updated: 0
        };

        // Poison the range.
        //
        // SAFETY:
        // - `fd` is a valid, open `userfaultfd` file descriptor.
        // - `raw::UFFDIO_POISON` is a valid UFFDIO request constant that expects a
        //   `raw::uffdio_poison` struct, matching the `&mut uffdio_poison` argument.
        unsafe {
            raw::uffd_ioctl(self.fd.as_raw_fd(), raw::UFFDIO_POISON, &mut uffdio_poison)?;
        }

        // If we reach here, it means the ioctl operation succeeded and `.updated` contains
        // bytes poisoned.
        Ok(uffdio_poison.updated as usize)
    }

    /// Changes read-write permission for a registered memory range, starting at `start` and continuing
    /// for `len` bytes, either read-write-protecting it or read-write-unprotecting it.
    /// 
    /// # Note
    /// 
    /// It doesn't affect the pages which are unmapped.
    /// 
    /// # Errors
    /// 
    /// - Both `start` and `len` must be aligned to the mapping's page size (the system page size, or the
    ///   huge page size for `hugetlbfs` ranges), and `len` should not be zero; otherwise the kernel
    ///   returns `EINVAL`.
    /// - The memory range must be registered with [`RegisterMode::RWP`] with this [`Uffd`] object;
    ///   otherwise the kernel returns `ENOENT`.
    /// - [`RwprotectMode::RWP`] and [`RwprotectMode::DONTWAKE`] should not be specified together
    ///   otherwise the kernel returns `EINVAL`.
    pub fn read_write_protect(&self, start: *mut c_void, len: usize, mode: RwprotectMode) -> Result<()> {
        // Create a mutable `uffdio_rwprotect` struct
        let mut uffdio_rwprotect = raw::uffdio_rwprotect {
            range: raw::uffdio_range {
                start: start as u64,
                len: len as u64
            },
            mode: mode.bits()
        };

        // Read-Write protect / unprotect the range.
        //
        // SAFETY:
        // - `fd` is a valid, open `userfaultfd` file descriptor.
        // - `raw::UFFDIO_RWPROTECT` is a valid UFFDIO request constant that expects a
        //   `raw::uffdio_rwprotect` struct, matching the `&mut uffdio_rwprotect` argument.
        unsafe {
            raw::uffd_ioctl(self.fd.as_raw_fd(), raw::UFFDIO_RWPROTECT, &mut uffdio_rwprotect)?;
        }

        Ok(())
    }

    /// Toggle `UFFDIO_FEATURE_RWP_ASYNC` on and off at runtime.
    /// 
    /// # Errors
    /// 
    /// - This method should not be called on this `Uffd` object if [`FeatureFlags::RWP`] wasn't
    ///   negotiated along with [`FeatureFlags::RWP_ASYNC`] at the time of object creation;
    ///   otherwise the kernel returns `EINVAL`.
    pub fn toggle_rwp_async(&self, enable: bool) -> Result<()> {
        // Create a mutable `uffdio_set_mode` struct
        let mut uffdio_set_mode = raw::uffdio_set_mode {
            enable: if enable { raw::UFFD_FEATURE_RWP_ASYNC } else { 0 },
            disable: if !enable { raw::UFFD_FEATURE_RWP_ASYNC } else { 0 }
        };

        // Toggle the mode.
        //
        // SAFETY:
        // - `fd` is a valid, open `userfaultfd` file descriptor.
        // - `raw::UFFDIO_SET_MODE` is a valid UFFDIO request constant that expects a
        //   `raw::uffdio_set_mode` struct, matching the `&mut uffdio_set_mode` argument.
        unsafe {
            raw::uffd_ioctl(self.fd.as_raw_fd(), raw::UFFDIO_SET_MODE, &mut uffdio_set_mode)?;
        }

        Ok(())
    }

    /// Helper function for [`Self::read_event`] and [`Self::read_events`]. It reads from the
    /// `userfaultfd` file descriptor, converts the messages into [`Events`](Event) and returns
    /// an iterator which yields [`Events`](Event). 
    fn read_events_helper<'b>(
        &self, buf: &'b mut [raw::uffd_msg]
    ) -> Result<impl Iterator<Item = Result<Event>> + 'b> {
        // Convert `&mut [uffd_msg]` to `&mut [u8]`.
        //
        // SAFETY:
        // - `buf` is a valid, exclusively borrowed mutable slice of initialized `uffd_msg` values,
        //   so `buf.as_mut_ptr()` is non-null, properly aligned for `u8` (alignment 1), and valid
        //   for reads and writes across the entire allocation.
        // - `raw::uffd_msg` is a plain-old-data C struct (`#[repr(C)]`) with no Drop glue or
        //   invalid bit patterns, so writing arbitrary bytes from `libc::read` into it cannot
        //   violate type invariants.
        // - `buf.len() * raw::UFFD_MESSAGE_SIZE` equals `std::mem::size_of_val(buf)`, which cannot
        //   overflow `isize::MAX` because `buf` is already a valid Rust slice.
        // - The returned `&mut [u8]` borrows `buf` mutably, preventing any aliasing access while
        //   `raw_buf` is in use.
        let raw_buf = unsafe {
            std::slice::from_raw_parts_mut(
                buf.as_mut_ptr() as *mut u8,
                buf.len() * raw::UFFD_MESSAGE_SIZE
            )
        };

        let nread = loop {
            // Read from the `userfaultfd` descriptor (retry on `EINTR`).
            //
            // SAFETY:
            // - `self.fd` is an open, valid `userfaultfd` file descriptor owned by `self`.
            // - `raw_buf` provides a valid, writable, non-null pointer for `raw_buf.len()` bytes.
            // - `libc::read` will write at most `raw_buf.len()` bytes into the buffer.
            let res = unsafe {
                libc::read(
                    self.fd.as_raw_fd(),
                    raw_buf.as_mut_ptr().cast::<c_void>(),
                    raw_buf.len()
                )
            };

            // Return error if read failed.
            if res < 0 {
                // Extract errno
                let err = Errno::last();
                // Continue loop if error is `EINTR`
                if Errno::EINTR == err {
                    continue;
                }

                // Return any other error
                break Err(err);
            }

            break Ok(res as usize);
        };

        let count = match nread {
            // Set count 0 if failed with `EAGAIN` (no events waiting in queue).
            Err(err) if Errno::EAGAIN == err => 0,
            // Return error
            Err(err) => return Err(err.into()),
            // Return EOF error if read 0 bytes.
            Ok(0) => {
                return Err(Error::UnexpectedEof);
            }
            // Set count or return error if partial read happened.
            Ok(bytes_read) => {
                // Check for partial read
                let remainder = bytes_read % raw::UFFD_MESSAGE_SIZE;
                if remainder != 0 {
                    return Err(Error::IncompleteMessage(remainder));
                }

                // Return count of messages read.
                bytes_read / raw::UFFD_MESSAGE_SIZE
            }
        };

        Ok(buf.iter().take(count).map(|msg| {
            // SAFETY:
            // - `msg` is one of the first `count` elements populated by a successful `libc::read`
            //   from `self.fd`, which is a valid `userfaultfd` descriptor.
            // - The Linux kernel guarantees each returned `uffd_msg` is fully initialized and that
            //   `msg.event` matches the active union variant in `msg.arg`.
            // - Each message in `0..count` is yielded once, so any owned resources (such as a child
            //   fd in `UFFD_EVENT_FORK`) are not duplicated.
            unsafe { Event::from_raw_uffd_msg(*msg) }
        }))
    }

    /// Read a single event from the `userfaultfd` object.
    pub fn read_event(&self) -> Result<Option<Event>> {
        // Create a buffer to hold one `uffd_msg`.
        let mut msg_buf = [raw::uffd_msg::default(); 1];
        // Read events into the buffer and get an iterator to it.
        let mut iter = self.read_events_helper(&mut msg_buf)?;

        // Yield the event from iterator and apply transpose.
        // `transpose` changes `Option<Result<T, E>>` into `Result<Option<T>, E>`.
        iter.next().transpose()
    }

    /// Read multiple events from the `userfaultfd` objects.
    pub fn read_events<'b>(
        &self, buf: &'b mut UffdMessageBuf
    ) -> Result<impl Iterator<Item = Result<Event>> + 'b> {
        self.read_events_helper(&mut buf.0)
    }
}

// Implement `AsFd` and `AsRawFd` for `Uffd`
impl AsFd for Uffd {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.fd.as_fd()
    }
}

impl AsRawFd for Uffd {
    fn as_raw_fd(&self) -> RawFd {
        self.fd.as_raw_fd()
    }
}

/// Wrapper for a raw buffer containing `uffd_msg` structs.
pub struct UffdMessageBuf(pub(crate) Vec<raw::uffd_msg>);

impl UffdMessageBuf {
    /// Creates a new [`UffdMessageBuf`] holding `size` elements.
    /// 
    /// # Panics
    /// 
    /// - Panics if `size` is `0` (zero).
    /// - Panics if `size * UFFD_MESSAGE_SIZE` exceeds `isize::MAX`.
    pub fn new(size: usize) -> Self {
        assert!(size > 0, "UffdMessageBuf size must be at-least 1");
        Self(vec![raw::uffd_msg::default(); size])
    }
}

impl Default for UffdMessageBuf {
    fn default() -> Self {
        // 128 Events = 4KB
        Self::new(128)
    }
}