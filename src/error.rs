use crate::bitflags::{FeatureFlags, IoctlFlags};
use crate::raw::UFFD_MESSAGE_SIZE;
use std::error::Error as StdError;
use std::{io, fmt};

pub type Result<T> = std::result::Result<T, Error>;

/// A Linux `errno` value returned by a syscall.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
#[repr(transparent)]
pub struct Errno(pub i32);

// Constants for errnos which have chance of appearing in our logic have only been defined.
// Though the implementation still handles other errnos.
impl Errno {
    /// Operation not permitted.
    pub const EPERM: Self = Self(libc::EPERM);
    /// No such file or directory.
    pub const ENOENT: Self = Self(libc::ENOENT);
    /// No such process.
    pub const ESRCH: Self = Self(libc::ESRCH);
    /// Interrupted system call.
    pub const EINTR: Self = Self(libc::EINTR);
    /// Input/output error.
    pub const EIO: Self = Self(libc::EIO);
    /// Bad file descriptor.
    pub const EBADF: Self = Self(libc::EBADF);
    /// Resource temporarily unavailable.
    pub const EAGAIN: Self = Self(libc::EAGAIN);
    /// Operation would block (same value as `EAGAIN` on Linux).
    pub const EWOULDBLOCK: Self = Self(libc::EWOULDBLOCK);
    /// Out of memory.
    pub const ENOMEM: Self = Self(libc::ENOMEM);
    /// Permission denied.
    pub const EACCES: Self = Self(libc::EACCES);
    /// Bad address.
    pub const EFAULT: Self = Self(libc::EFAULT);
    /// Device or resource busy.
    pub const EBUSY: Self = Self(libc::EBUSY);
    /// File exists.
    pub const EEXIST: Self = Self(libc::EEXIST);
    /// Inappropriate ioctl for device.
    pub const ENOTTY: Self = Self(libc::ENOTTY);
    /// Invalid argument.
    pub const EINVAL: Self = Self(libc::EINVAL);
    /// Too many open files in system.
    pub const ENFILE: Self = Self(libc::ENFILE);
    /// Too many open files.
    pub const EMFILE: Self = Self(libc::EMFILE);
    /// No space left on device.
    pub const ENOSPC: Self = Self(libc::ENOSPC);
    /// Numerical result out of range.
    pub const ERANGE: Self = Self(libc::ERANGE);
    /// Function not implemented.
    pub const ENOSYS: Self = Self(libc::ENOSYS);
    /// Operation not supported.
    pub const EOPNOTSUPP: Self = Self(libc::EOPNOTSUPP);

    /// Captures the thread-local `errno` set by the last failed libc call.
    #[inline]
    pub fn last() -> Self {
        // SAFETY: `__errno_location` returns a valid pointer to thread-local `errno`.
        Self(unsafe { *libc::__errno_location() })
    }

    /// Returns the raw `i32` error code.
    #[inline]
    pub const fn raw_os_error(self) -> i32 {
        self.0
    }
}

impl fmt::Debug for Errno {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Formats nicely as e.g. `Errno(11: Resource temporarily unavailable)`
        let io_err = io::Error::from_raw_os_error(self.0);
        write!(f, "Errno({}: {})", self.0, io_err)
    }
}

impl fmt::Display for Errno {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        io::Error::from_raw_os_error(self.0).fmt(f)
    }
}

/// Main Error type of the crate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// Syscall or ioctl failure (e.g. `Errno::EPERM`, `Errno::EINVAL` etc.).
    SystemError(Errno),
    /// User requested unsupported features. Contains the requested features
    /// that are not supported by the kernel.
    UnsupportedFeatures(FeatureFlags),
    /// User requested unsupported ioctls. Contains the requested ioctls that
    /// are not supported by the kernel.
    UnsupportedIoctls(IoctlFlags),
    /// `uffd_msg.event` contains an unrecognized event value.
    UnrecognizedEvent(u8),
    /// Incomplete message was read by the read event methods. Contains bytes read.
    IncompleteMessage(usize),
    /// Unexpected EOF (0 bytes read) from the `userfaultfd` descriptor.
    UnexpectedEof
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SystemError(errno) => {
                write!(f, "userfaultfd operation failed: {errno}")
            },
            Self::UnsupportedFeatures(unsupported) => {
                write!(f, "Requested features unsupported. Unsupported: {unsupported:?}")
            },
            Self::UnsupportedIoctls(unsupported) => {
                write!(f, "Requested ioctls unsupported. Unsupported: {unsupported:?}")
            },
            Self::UnrecognizedEvent(e) => {
                write!(f, "Encountered an unrecognized event in uffd_msg: {e}")
            },
            Self::IncompleteMessage(r) => {
                write!(f, "Read an incomplete uffd_msg: Bytes read: {r}, Expected: {UFFD_MESSAGE_SIZE}")
            }
            Self::UnexpectedEof => {
                write!(f, "Unexpected EOF from userfaultfd read")
            }
        }
    }
}

impl StdError for Error {}

impl From<Errno> for Error {
    #[inline]
    fn from(errno: Errno) -> Self {
        Self::SystemError(errno)
    }
}

impl From<Error> for io::Error {
    fn from(err: Error) -> Self {
        match err {
            Error::SystemError(errno) => io::Error::from_raw_os_error(errno.0),
            Error::UnsupportedFeatures(_) | Error::UnsupportedIoctls(_) => {
                io::Error::new(io::ErrorKind::Unsupported, err)
            }
            Error::UnrecognizedEvent(_) | Error::IncompleteMessage(_) => {
                io::Error::new(io::ErrorKind::InvalidData, err)
            }
            Error::UnexpectedEof => io::Error::new(io::ErrorKind::UnexpectedEof, err),
        }
    }
}