use bitflags::bitflags;
use crate::raw;

// For links in doc comments
#[cfg(doc)]
use crate::uffd::Uffd;
#[cfg(doc)]
use crate::builder::UffdBuilder;
#[cfg(doc)]
use crate::event::Event;

bitflags! {
    /// Kernel feature flags negotiated during `UFFDIO_API`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
    pub struct FeatureFlags: u64 {
        /// Enables write-protect fault reporting (`UFFD_PAGEFAULT_FLAG_WP`) and [`RegisterMode::WP`].
        ///
        /// Available since Linux 5.7.
        const PAGEFAULT_FLAG_WP = raw::UFFD_FEATURE_PAGEFAULT_FLAG_WP;

        /// Delivers fork events (`UFFD_EVENT_FORK`) with a new `userfaultfd` descriptor for the child process.
        ///
        /// Available since Linux 4.11.
        const EVENT_FORK = raw::UFFD_FEATURE_EVENT_FORK;

        /// Delivers `mremap(2)` events (`UFFD_EVENT_REMAP`) for registered ranges.
        ///
        /// Available since Linux 4.11.
        const EVENT_REMAP = raw::UFFD_FEATURE_EVENT_REMAP;

        /// Delivers `madvise(MADV_DONTNEED / MADV_REMOVE)` events (`UFFD_EVENT_REMOVE`) for registered ranges.
        ///
        /// Available since Linux 4.11.
        const EVENT_REMOVE = raw::UFFD_FEATURE_EVENT_REMOVE;

        /// Allows [`RegisterMode::MISSING`] registration on `hugetlbfs` mappings.
        ///
        /// Available since Linux 4.3.
        const MISSING_HUGETLBFS = raw::UFFD_FEATURE_MISSING_HUGETLBFS;

        /// Allows [`RegisterMode::MISSING`] registration on `shmem` / `tmpfs` mappings.
        ///
        /// Available since Linux 4.11.
        const MISSING_SHMEM = raw::UFFD_FEATURE_MISSING_SHMEM;

        /// Delivers `munmap(2)` events (`UFFD_EVENT_UNMAP`) for registered ranges.
        ///
        /// Available since Linux 4.11.
        const EVENT_UNMAP = raw::UFFD_FEATURE_EVENT_UNMAP;

        /// Delivers `SIGBUS` signals to faulting threads instead of queuing page-fault events.
        ///
        /// Available since Linux 4.14.
        const SIGBUS = raw::UFFD_FEATURE_SIGBUS;

        /// Includes the faulting thread's kernel TID (`ptid`) in page-fault events.
        ///
        /// Available since Linux 4.14.
        const THREAD_ID = raw::UFFD_FEATURE_THREAD_ID;

        /// Allows [`RegisterMode::MINOR`] registration on `hugetlbfs` mappings.
        ///
        /// Available since Linux 5.13.
        const MINOR_HUGETLBFS = raw::UFFD_FEATURE_MINOR_HUGETLBFS;

        /// Allows [`RegisterMode::MINOR`] registration on `shmem` / `tmpfs` mappings.
        ///
        /// Available since Linux 5.14.
        const MINOR_SHMEM = raw::UFFD_FEATURE_MINOR_SHMEM;

        /// Reports the exact unaligned faulting address instead of masking down to the page boundary.
        ///
        /// Available since Linux 5.18.
        const EXACT_ADDRESS = raw::UFFD_FEATURE_EXACT_ADDRESS;

        /// Allows [`RegisterMode::WP`] registration on `hugetlbfs` and `shmem` / `tmpfs` mappings.
        ///
        /// Available since Linux 5.19.
        const WP_HUGETLBFS_SHMEM = raw::UFFD_FEATURE_WP_HUGETLBFS_SHMEM;

        /// Allows [`Uffd::write_protect`] to mark unmapped (unpopulated) pages as write-protected.
        ///
        /// Available since Linux 6.4.
        const WP_UNPOPULATED = raw::UFFD_FEATURE_WP_UNPOPULATED;

        /// Enables [`Uffd::poison`] (`UFFDIO_POISON`) to inject hardware-corrupted/poisoned page entries.
        ///
        /// Available since Linux 6.6.
        const POISON = raw::UFFD_FEATURE_POISON;

        /// Enables asynchronous write-protection tracking via soft-dirty / pagemap instead of synchronous fault events.
        ///
        /// Available since Linux 6.7.
        const WP_ASYNC = raw::UFFD_FEATURE_WP_ASYNC;

        /// Enables [`Uffd::move_chunk`] (`UFFDIO_MOVE`) to atomically remap anonymous pages without copying.
        ///
        /// Available since Linux 6.8.
        const MOVE = raw::UFFD_FEATURE_MOVE;

        /// Enables [`RegisterMode::RWP`] and [`Uffd::read_write_protect`] (`UFFDIO_RWPROTECT`) for read-write protection.
        ///
        /// Available since Linux 7.2.
        const RWP = raw::UFFD_FEATURE_RWP;

        /// Enables asynchronous read-write protection tracking and [`Uffd::toggle_rwp_async`] (`UFFDIO_SET_MODE`).
        ///
        /// Available since Linux 7.2 (requires [`FeatureFlags::RWP`]).
        const RWP_ASYNC = raw::UFFD_FEATURE_RWP_ASYNC;
    }
}

bitflags! {
    /// Bitmask of `UFFDIO_*` operations supported by the kernel or a registered memory range.
    /// 
    /// Returned in two places:
    /// - **At creation [`UffdBuilder::create`]**: Indicates globally available operations.
    /// - **After registration [`Uffd::register_range`]**: Indicates which fault-resolution
    ///   operations are valid for that specific registered memory range.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
    pub struct IoctlFlags: u64 {
        /// `UFFDIO_API`: handshake and feature negotiation.
        const API = 1 << raw::_UFFDIO_API;

        /// `UFFDIO_REGISTER`: register a virtual memory range (see [`Uffd::register_range`]).
        const REGISTER = 1 << raw::_UFFDIO_REGISTER;

        /// `UFFDIO_UNREGISTER`: unregister a virtual memory range (see [`Uffd::unregister_range`]).
        const UNREGISTER = 1 << raw::_UFFDIO_UNREGISTER;

        /// `UFFDIO_WAKE`: wake threads waiting on faulted pages (see [`Uffd::wake`]).
        const WAKE = 1 << raw::_UFFDIO_WAKE;

        /// `UFFDIO_COPY`: resolve missing faults by copying pages (see [`Uffd::copy`]).
        const COPY = 1 << raw::_UFFDIO_COPY;

        /// `UFFDIO_ZEROPAGE`: resolve missing faults with zero-filled pages (see [`Uffd::zeropage`]).
        const ZEROPAGE = 1 << raw::_UFFDIO_ZEROPAGE;

        /// `UFFDIO_MOVE`: resolve missing faults by moving pages (see [`Uffd::move_chunk`]).
        const MOVE = 1 << raw::_UFFDIO_MOVE;

        /// `UFFDIO_WRITEPROTECT`: toggle write protection on a range (see [`Uffd::write_protect`]).
        const WRITEPROTECT = 1 << raw::_UFFDIO_WRITEPROTECT;

        /// `UFFDIO_CONTINUE`: resolve minor faults via existing page cache pages (see
        /// [`Uffd::resolve_minor_fault`]).
        const CONTINUE = 1 << raw::_UFFDIO_CONTINUE;

        /// `UFFDIO_POISON`: mark pages as poisoned / hardware-corrupted (see [`Uffd::poison`]).
        const POISON = 1 << raw::_UFFDIO_POISON;

        /// `UFFDIO_RWPROTECT`: toggle read-write protection on a range (see [`Uffd::read_write_protect`]).
        const RWPROTECT = 1 << raw::_UFFDIO_RWPROTECT;

        /// `UFFDIO_SET_MODE`: toggle RWP async behavior (see [`Uffd::toggle_rwp_async`]).
        const SET_MODE = 1 << raw::_UFFDIO_SET_MODE;
    }
}

bitflags! {
    /// Fault modes passed to `UFFDIO_REGISTER`.
    /// 
    /// Multiple modes can be combined with bitwise OR (`|`), provided the
    /// underlying memory type supports all requested modes and the required
    /// [`FeatureFlags`] were negotiated at creation.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
    pub struct RegisterMode: u64 {
        /// Tracks page faults on unmapped (missing) pages.
        ///
        /// - **Anonymous memory:** Supported by default (no extra [`FeatureFlags`] required).
        /// - **`hugetlbfs`:** Requires [`FeatureFlags::MISSING_HUGETLBFS`].
        /// - **`shmem` / `tmpfs`:** Requires [`FeatureFlags::MISSING_SHMEM`].
        const MISSING = raw::UFFDIO_REGISTER_MODE_MISSING;

        /// Tracks write faults on write-protected pages.
        ///
        /// - **Anonymous memory:** Supported by default (negotiate [`FeatureFlags::WP_UNPOPULATED`]
        ///   to also write-protect unmapped pages).
        /// - **`hugetlbfs` & `shmem`:** Requires [`FeatureFlags::WP_HUGETLBFS_SHMEM`].
        const WP = raw::UFFDIO_REGISTER_MODE_WP;

        /// Tracks minor faults when pages exist in the page cache but lack page table entries.
        ///
        /// Not supported on anonymous memory.
        /// - **`hugetlbfs`:** Requires [`FeatureFlags::MINOR_HUGETLBFS`].
        /// - **`shmem` / `tmpfs`:** Requires [`FeatureFlags::MINOR_SHMEM`].
        const MINOR = raw::UFFDIO_REGISTER_MODE_MINOR;

        /// Tracks read and write faults on present, read-write-protected pages.
        ///
        /// - **Supported memory:** Works on **anonymous**, **`shmem` / `tmpfs`**, and **`hugetlbfs`**
        ///   mappings once [`FeatureFlags::RWP`] is negotiated at creation (also negotiate
        ///   [`FeatureFlags::RWP_ASYNC`] if toggling async mode dynamically).
        /// - **Unmapped pages:** Only affects resident pages; accesses to unpopulated addresses
        ///   fall through to normal missing-page handling unless co-registered with [`RegisterMode::MISSING`].
        const RWP = raw::UFFDIO_REGISTER_MODE_RWP;
    }
}

bitflags! {
    /// Fault flags reported inside [`Event::Pagefault`] as `fault_kind` and `access_type`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
    pub struct PagefaultFlags: u64 {
        /// The fault was caused by a write access (when unset, the fault was a read or instruction fetch).
        const WRITE = raw::UFFD_PAGEFAULT_FLAG_WRITE;

        /// The fault occurred on a write-protected page registered with [`RegisterMode::WP`].
        ///
        /// Resolve by clearing write protection via [`Uffd::write_protect`].
        const WP = raw::UFFD_PAGEFAULT_FLAG_WP;

        /// The fault is a minor fault on a range registered with [`RegisterMode::MINOR`]
        /// (the page already exists in the page cache).
        ///
        /// Resolve by installing the page table entry via [`Uffd::resolve_minor_fault`].
        const MINOR = raw::UFFD_PAGEFAULT_FLAG_MINOR;

        /// The fault occurred on a read-write-protected page registered with [`RegisterMode::RWP`].
        ///
        /// Resolve by clearing read-write protection via [`Uffd::read_write_protect`].
        const RWP = raw::UFFD_PAGEFAULT_FLAG_RWP;
    }
}

// Mode Flags for ioctl operations
bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
    /// Mode flags passed to `UFFDIO_COPY` (see [`Uffd::copy`]).
    ///
    /// Pass [`Self::empty()`] for default behavior (resolving the fault and waking
    /// any waiting threads).
    pub struct CopyMode: u64 {
        /// Do not wake up the faulting thread that is waiting for the page fault
        /// resolution.
        const DONTWAKE = raw::UFFDIO_COPY_MODE_DONTWAKE;
        /// Copy the page with read-only permission so the next write to the page
        /// generates another write-protect `userfaultfd` message. This is used only
        /// when [`RegisterMode::MISSING`] and [`RegisterMode::WP`] are enabled for the
        /// registered range.
        const WP = raw::UFFDIO_COPY_MODE_WP;
    }
}

bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
    /// Mode flags passed to `UFFDIO_ZEROPAGE` (see [`Uffd::zeropage`]).
    ///
    /// Pass [`Self::empty()`] for default behavior (resolving the fault and waking
    /// any waiting threads).
    pub struct ZeropageMode: u64 {
        /// Do not wake up the faulting thread that is waiting for the page fault
        /// resolution.
        const DONTWAKE = raw::UFFDIO_ZEROPAGE_MODE_DONTWAKE;
    }
}

bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
    /// Mode flags passed to `UFFDIO_WRITEPROTECT` (see [`Uffd::write_protect`]).
    ///
    /// Include [`Self::WP`] to write-protect the range, or omit it (e.g. [`Self::empty()`])
    /// to remove write protection and resolve write-protect faults.
    pub struct WriteprotectMode: u64 {
        /// When this mode bit is set, the ioctl operation will be a write-protect
        /// operation on the specified memory range. Otherwise, it will be a
        /// write-unprotect operation on the specified memory range, which can be
        /// used to resolve the write-protect page fault.
        const WP = raw::UFFDIO_WRITEPROTECT_MODE_WP;
        /// Do not wake up the faulting thread that is waiting for the page fault
        /// resolution. This can only be specified when [`WriteprotectMode::WP`] is
        /// not specified.
        const DONTWAKE = raw::UFFDIO_WRITEPROTECT_MODE_DONTWAKE;
    }
}

bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
    /// Mode flags passed to `UFFDIO_CONTINUE` (see [`Uffd::resolve_minor_fault`]).
    ///
    /// Pass [`Self::empty()`] for default behavior (resolving the fault and waking
    /// any waiting threads).
    pub struct ContinueMode: u64 {
        /// Do not wake up the faulting thread that is waiting for the page fault
        /// resolution.
        const DONTWAKE = raw::UFFDIO_CONTINUE_MODE_DONTWAKE;
        /// Map the page with read-only permission so the next write to the page
        /// generates another write-protect `userfaultfd` message. This is used only
        /// when [`RegisterMode::WP`] is also enabled for the registered range.
        const WP = raw::UFFDIO_CONTINUE_MODE_WP;
    }
}

bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
    /// Mode flags passed to `UFFDIO_POISON` (see [`Uffd::poison`]).
    ///
    /// Pass [`Self::empty()`] for default behavior (resolving the fault and waking
    /// any waiting threads).
    pub struct PoisonMode: u64 {
        /// Do not wake up the faulting thread that is waiting for the page fault
        /// resolution.
        const DONTWAKE = raw::UFFDIO_POISON_MODE_DONTWAKE;
    }
}

bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
    /// Mode flags passed to `UFFDIO_RWPROTECT` (see [`Uffd::read_write_protect`]).
    ///
    /// Include [`Self::RWP`] to read-write-protect the range, or omit it (e.g. [`Self::empty()`])
    /// to remove read-write protection and resolve read-write-protect faults.
    pub struct RwprotectMode: u64 {
        /// When this mode bit is set, the ioctl operation will be a read-write-protect
        /// operation on the specified memory range. Otherwise, it will be a
        /// read-write-unprotect operation on the specified memory range, which can be
        /// used to resolve the read-write-protect page fault.
        const RWP = raw::UFFDIO_RWPROTECT_MODE_RWP;
        /// Do not wake up the faulting thread that is waiting for the page fault
        /// resolution. This can only be specified when [`RwprotectMode::RWP`] is
        /// not specified.
        const DONTWAKE = raw::UFFDIO_RWPROTECT_MODE_DONTWAKE;
    }
}

bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
    /// Mode flags passed to `UFFDIO_MOVE` (see [`Uffd::move_chunk`]).
    ///
    /// Pass [`Self::empty()`] for default behavior (resolving the fault and waking
    /// any waiting threads).
    pub struct MoveMode: u64 {
        /// Do not wake up the faulting thread that is waiting for the page fault
        /// resolution.
        const DONTWAKE = raw::UFFDIO_MOVE_MODE_DONTWAKE;
        /// Allow holes in the source memory range that is being moved.
        const ALLOW_SRC_HOLES = raw::UFFDIO_MOVE_MODE_ALLOW_SRC_HOLES;
    }
}