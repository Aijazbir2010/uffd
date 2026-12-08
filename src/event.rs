use crate::error::{Result, Error};
use crate::uffd::Uffd;
use crate::raw;
use std::os::fd::{FromRawFd, OwnedFd};
use libc::{c_void, pid_t};

// For links in doc comments
#[cfg(doc)]
use crate::bitflags::FeatureFlags;

/// The kind of fault for a pagefault event.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PagefaultKind {
    /// The fault was a read / write access on a missing (unmapped) page.
    Missing,
    /// The fault was a write access on a write-protected page.
    WriteProtected,
    /// The fault is a minor page fault which means that the required page is present
    /// in the page cache but not mapped to the PTE yet.
    Minor,
    /// The fault was a read / write access on a read-write-protected page.
    ReadWriteProtected
}

/// The access type (read or write) that generated the pagefault event.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AccessType {
    /// The access was a read
    Read,
    /// The access was a write
    Write
}

/// The payload for [`Event::Pagefault`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PagefaultPayload {
    /// The kind of fault of the pagefault event.
    pub fault_kind: PagefaultKind,
    /// The access type (read or write) that generated the pagefault event.
    pub access_type: AccessType,
    /// The address whose access triggered the pagefault event. This value is masked
    /// (rounded down) to the base page boundary if [`FeatureFlags::EXACT_ADDRESS`] wasn't
    /// negotiated.
    pub faulting_address: *mut c_void,
    /// The Thread ID of the thread that triggered the pagefault event. This value would be
    /// zero (`0`) if [`FeatureFlags::THREAD_ID`] wasn't negotiated and would not point to
    /// a real thread.
    pub thread_id: pid_t
}

/// The payload for [`Event::Remap`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RemapPayload {
    /// The original address of the memory range that was remapped.
    pub from: *mut c_void,
    /// The new address of the memory range that was remapped.
    pub to: *mut c_void,
    /// The original length of the memory range (in bytes) that was remapped.
    pub len: usize
}

/// The payload for [`Event::Remove`] and [`Event::Unmap`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RemoveUnmapPayload {
    /// The start address of the memory range that was removed / unmapped.
    pub start: *mut c_void,
    /// The end address of the memory range that was removed / unmapped.
    pub end: *mut c_void
}

/// Events that are read from the `userfaultfd` object using [`Uffd::read_event`] or
/// [`Uffd::read_events`]. It is a more readable form of the raw `uffd_msg` struct.
#[derive(Debug)]
pub enum Event {
    /// The event inside `uffd_msg` was a pagefault event (`UFFD_EVENT_PAGEFAULT`).
    Pagefault(PagefaultPayload),

    /// The event inside `uffd_msg` was a fork event (`UFFD_EVENT_FORK`). If
    /// [`FeatureFlags::EVENT_FORK`] was negotiated, it is triggered when the faulting
    /// process invokes `fork(2)`, or `clone(2)` without the `CLONE_VM` flag.
    /// 
    /// The `userfaultfd` object created for the child by `fork(2)` is available as a
    /// [`Uffd`] instance.
    Fork(Uffd),

    /// The event inside `uffd_msg` was a remap event (`UFFD_EVENT_REMAP`). If
    /// [`FeatureFlags::EVENT_REMAP`] was negotiated, it is triggered when the faulting
    /// process invokes `mremap(2)` on a range registered with the [`Uffd`] object.
    Remap(RemapPayload),

    /// The event inside `uffd_msg` was a remove event (`UFFD_EVENT_REMOVE`). If
    /// [`FeatureFlags::EVENT_REMOVE`] was negotiated, it is triggered when the faulting
    /// process invokes `madvise(2)` with `MADV_DONTNEED` or `MADV_REMOVE` on a range
    /// registered with the [`Uffd`] object.
    Remove(RemoveUnmapPayload),

    /// The event inside `uffd_msg` was a unmap event (`UFFD_EVENT_UNMAP`). If
    /// [`FeatureFlags::EVENT_UNMAP`] was negotiated, it is triggered when the faulting
    /// process invokes `munmap(2)` on a range registered with the [`Uffd`] object.
    Unmap(RemoveUnmapPayload)
}

impl Event {
    /// Create an [`Event`] from a raw `uffd_msg` struct.
    ///
    /// # Safety
    ///
    /// - `uffd_msg` must be initialized by reading from a valid `userfaultfd` file descriptor,
    ///   ensuring `uffd_msg.event` accurately reflects the active field in `uffd_msg.arg`.
    /// - This function must be called at most once per kernel message so any owned file
    ///   descriptor (such as `arg.fork.ufd` in `UFFD_EVENT_FORK`) is not duplicated.
    #[inline]
    pub(crate) unsafe fn from_raw_uffd_msg(uffd_msg: &raw::uffd_msg) -> Result<Event> {
        match uffd_msg.event {
            raw::UFFD_EVENT_PAGEFAULT => {
                // SAFETY: The kernel populates `uffd_msg.arg.pagefault` whenever `uffd_msg.event`
                // is `UFFD_EVENT_PAGEFAULT`, and `uffd_msg` was initialized by a valid `read`
                // from the userfaultfd descriptor.
                let pagefault = unsafe { uffd_msg.arg.pagefault };

                // Find out the fault kind from `pagefault.flags`.
                // These below three flags (`UFFD_PAGEFAULT_FLAG_WP`, `_FLAG_MINOR` and `_FLAG_RWP`)
                // are mutually exclusive, which means only one of them will exist in `pagefault.flags`
                // at a time and if all 3 doesn't exist, it would be a MISSING fault.
                let fault_kind = if pagefault.flags & raw::UFFD_PAGEFAULT_FLAG_WP != 0 {
                    PagefaultKind::WriteProtected
                } else if pagefault.flags & raw::UFFD_PAGEFAULT_FLAG_MINOR != 0 {
                    PagefaultKind::Minor
                } else if pagefault.flags & raw::UFFD_PAGEFAULT_FLAG_RWP != 0 {
                    PagefaultKind::ReadWriteProtected
                } else {
                    PagefaultKind::Missing
                };

                // Find out the access type from `pagefault.flags`
                let mut access_type = AccessType::Read;

                // If the flag (`UFFD_PAGEFAULT_FLAG_WRITE`) is present in `pagefault.flags`, it means
                // the access was a write attempt otherwise it was a read attempt.
                if pagefault.flags & raw::UFFD_PAGEFAULT_FLAG_WRITE != 0 {
                    access_type = AccessType::Write;
                }

                Ok(Event::Pagefault(
                    PagefaultPayload {
                        fault_kind,
                        access_type,
                        faulting_address: pagefault.address as *mut c_void,
                        thread_id: pagefault.ptid as i32
                    }
                ))
            },
            raw::UFFD_EVENT_FORK => {
                // SAFETY: The kernel populates `uffd_msg.arg.fork` whenever `uffd_msg.event`
                // is `UFFD_EVENT_FORK`, and `uffd_msg` was initialized by a valid `read`
                // from the userfaultfd descriptor.
                let fork = unsafe { uffd_msg.arg.fork };

                // SAFETY: The kernel populates `uffd_msg.arg.fork.ufd` with a valid `userfaultfd`
                // file descriptor for the child process when `UFFD_EVENT_FORK` triggers.
                let fd = unsafe { OwnedFd::from_raw_fd(fork.ufd as i32) };

                Ok(Event::Fork(Uffd::new(fd)))
            },
            raw::UFFD_EVENT_REMAP => {
                // SAFETY: The kernel populates `uffd_msg.arg.remap` whenever `uffd_msg.event`
                // is `UFFD_EVENT_REMAP`, and `uffd_msg` was initialized by a valid `read`
                // from the userfaultfd descriptor.
                let remap = unsafe { uffd_msg.arg.remap };

                Ok(Event::Remap(
                    RemapPayload {
                        from: remap.from as *mut c_void,
                        to: remap.to as *mut c_void,
                        len: remap.len as usize
                    }
                ))
            },
            raw::UFFD_EVENT_REMOVE => {
                // SAFETY: The kernel populates `uffd_msg.arg.remove` whenever `uffd_msg.event`
                // is `UFFD_EVENT_REMOVE`, and `uffd_msg` was initialized by a valid `read`
                // from the userfaultfd descriptor.
                let remove = unsafe { uffd_msg.arg.remove };

                Ok(Event::Remove(
                    RemoveUnmapPayload {
                        start: remove.start as *mut c_void,
                        end: remove.end as *mut c_void
                    }
                ))
            },
            raw::UFFD_EVENT_UNMAP => {
                // SAFETY: The kernel populates `uffd_msg.arg.remove` whenever `uffd_msg.event`
                // is `UFFD_EVENT_UNMAP`, and `uffd_msg` was initialized by a valid `read`
                // from the userfaultfd descriptor.
                let unmap = unsafe { uffd_msg.arg.remove };

                Ok(Event::Unmap(
                    RemoveUnmapPayload {
                        start: unmap.start as *mut c_void,
                        end: unmap.end as *mut c_void
                    }
                ))
            },
            other => Err(Error::UnrecognizedEvent(other))
        }
    }
}