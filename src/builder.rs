use crate::uffd::Uffd;
use crate::raw;
use crate::error::{Result, Error, Errno};
use crate::bitflags::{FeatureFlags, IoctlFlags};

use std::ffi::CStr;
use std::os::fd::{OwnedFd, AsRawFd, FromRawFd};

use libc::c_int;

// `userfaultfd` device path (a NUL terminated C string)
const USERFAULTFD_DEVICE_PATH: &CStr = c"/dev/userfaultfd";

/// Used to create `userfaultfd` objects ([`Uffd`])
pub struct UffdBuilder {
    close_on_exec: bool,
    non_blocking: bool,
    user_mode_only: bool,
    requested_features: FeatureFlags,
    requested_ioctls: IoctlFlags,
}

impl UffdBuilder {
    /// Creates a default `UffdBuilder` instance, with `close_on_exec` flag set to `true`,
    /// `non_blocking` flag set to `true`, and `user_mode_only` flag set to `true`.
    pub fn new() -> Self {
        Self {
            close_on_exec: true,
            non_blocking: true,
            user_mode_only: true,
            requested_features: FeatureFlags::empty(),
            requested_ioctls: IoctlFlags::empty()
        }
    }

    /// Updates the `close_on_exec` (`O_CLOEXEC`) flag.
    /// 
    /// If set to `true`, it will close the file descriptor on a call to `execve(2)`.
    pub fn close_on_exec(&mut self, enable: bool) -> &mut Self {
        self.close_on_exec = enable;
        self
    }

    /// Updates the `non_blocking` (`O_NONBLOCK`) flag.
    /// 
    /// If set to `true`, call to `read(2)` will succeed immediately without blocking.
    pub fn non_blocking(&mut self, enable: bool) -> &mut Self {
        self.non_blocking = enable;
        self
    }

    /// Updates the `user_mode_only` (`UFFD_USER_MODE_ONLY`) flag.
    /// 
    /// If set to `true`, kernel-space page faults cannot be handled, which allows
    /// [`.create()`](Self::create) to succeed without `CAP_SYS_PTRACE` when
    /// `vm.unprivileged_userfaultfd` is disabled.
    /// 
    /// Available since Linux 5.11.
    pub fn user_mode_only(&mut self, enable: bool) -> &mut Self {
        self.user_mode_only = enable;
        self
    }

    /// Adds a request for a particular feature or set of features. If a requested
    /// feature isn't available, [`.create()`](Self::create) will return an error.
    /// 
    /// It adds the request on top of previous requests.
    pub fn request_features(&mut self, features: FeatureFlags) -> &mut Self {
        self.requested_features |= features;
        self
    }

    /// Adds a request for a particular feature or set of features. If a requested
    /// feature isn't available, [`.create()`](Self::create) will return an error.
    /// 
    /// It clears the previous requested features.
    pub fn set_requested_features(&mut self, features: FeatureFlags) -> &mut Self {
        self.requested_features = features;
        self
    }

    /// Adds a request for a particular ioctl or set of ioctls. If a requested
    /// ioctl isn't available, [`.create()`](Self::create) will return an error.
    /// 
    /// It adds the request on top of previous requests.
    pub fn request_ioctls(&mut self, ioctls: IoctlFlags) -> &mut Self {
        self.requested_ioctls |= ioctls;
        self
    }

    /// Adds a request for a particular ioctl or set of ioctls. If a requested
    /// ioctl isn't available, [`.create()`](Self::create) will return an error.
    /// 
    /// It clears the previous requested ioctls.
    pub fn set_requested_ioctls(&mut self, ioctls: IoctlFlags) -> &mut Self {
        self.requested_ioctls = ioctls;
        self
    }

    /// Creates a new `userfaultfd` object with current settings, performs API handshake
    /// and returns the [`Uffd`] instance along with the bitmask of supported ioctl operations.
    pub fn create(&self) -> Result<(Uffd, IoctlFlags)> {
        // Get an exclusive, valid `userfault` object file descriptor.
        let fd = self.get_uffd()?;

        // Create a mutable `uffdio_api` struct
        let mut uffdio_api = raw::uffdio_api {
            api: raw::UFFD_API,
            features: self.requested_features.bits(),
            ioctls: 0
        };

        // Perform API handshake
        //
        // SAFETY:
        // - `fd` is a valid, open `userfaultfd` file descriptor.
        // - `raw::UFFDIO_API` is a valid UFFDIO request constant that expects a
        //   `raw::uffdio_api` struct, matching the `&mut uffdio_api` argument.
        let res = unsafe { raw::uffd_ioctl(fd.as_raw_fd(), raw::UFFDIO_API, &mut uffdio_api) };

        // Handle error
        if let Err(err) = res {
            // If the request failed with `EINVAL`, and `requested_features` is not empty, check if
            // it failed due to unsupported features requested by user.
            if Errno::EINVAL == err && !self.requested_features.is_empty() {
                // Create a new `uffdio_api` because the original struct was zeroed out on error.
                let mut probe_uffdio_api = raw::uffdio_api {
                    api: raw::UFFD_API,
                    features: 0,
                    ioctls: 0
                };

                // Query supported features by retrying the API handshake.
                //
                // NOTE: We can't use `fd` again if the below ioctl succeeds as specified in
                // man page for `uffdio_api`. We have to close it and reopen again but it's fine
                // here because we are returning error and `fd` gets dropped.
                //
                // SAFETY:
                // - `fd` is a valid, open `userfaultfd` file descriptor.
                // - `raw::UFFDIO_API` is a valid UFFDIO request constant that expects
                //   a `raw::uffdio_api` struct, matching the `&mut probe_uffdio_api` argument.
                let res = unsafe { raw::uffd_ioctl(fd.as_raw_fd(), raw::UFFDIO_API, &mut probe_uffdio_api) };

                // Handle unsupported features case otherwise let the original error be returned.
                if res.is_ok() {
                    // Return `UnsupportedFeatures` error variant if user requested unsupported features.
                    let supported_features = FeatureFlags::from_bits_retain(probe_uffdio_api.features);

                    if !supported_features.contains(self.requested_features) {
                        let unsupported = self.requested_features.difference(supported_features);
                        return Err(Error::UnsupportedFeatures(unsupported));
                    }
                }
            }

            return Err(err.into());
        }

        // Return error if kernel doesn't support ioctls which user requests.
        let supported_ioctls = IoctlFlags::from_bits_retain(uffdio_api.ioctls);

        if !supported_ioctls.contains(self.requested_ioctls) {
            let unsupported = self.requested_ioctls.difference(supported_ioctls);
            return Err(Error::UnsupportedIoctls(unsupported));
        }

        // Construct and return the `Uffd` instance finally.
        Ok((Uffd::new(fd), supported_ioctls))
    }

    /// Creates a new `userfaultfd` object and returns an `OwnedFd` pointing to it.
    fn get_uffd(&self) -> Result<OwnedFd> {
        // Try `/dev/userfaultfd` method first
        // SAFETY: `path` is a valid, NUL-terminated C string.
        let dev_fd = unsafe {
            libc::open(
                USERFAULTFD_DEVICE_PATH.as_ptr(),
                libc::O_RDWR | libc::O_CLOEXEC
            )
        };

        // Success
        if dev_fd >= 0 {
            // Wrap `dev_fd` in `OwnedFd` so it closes automatically when we return.
            // SAFETY: `libc::open` succeeded (`dev_fd >= 0`), returning a valid,
            // open file descriptor that we exclusively own.
            let dev_fd = unsafe { OwnedFd::from_raw_fd(dev_fd) };

            // Issue `USERFAULTFD_IOC_NEW` ioctl with configured flags.
            // SAFETY: `dev_fd` is an open file descriptor to `/dev/userfaultfd`, and
            // `USERFAULTFD_IOC_NEW` expects a single integer flags argument. `self.flags()`
            // returns a valid bitmask recognized by the `userfaultfd(2)` syscall.
            let uffd_raw = unsafe {
                libc::ioctl(dev_fd.as_raw_fd(), raw::USERFAULTFD_IOC_NEW as libc::Ioctl, self.flags())
            };

            if uffd_raw >= 0 {
                // SAFETY: `USERFAULTFD_IOC_NEW` succeeded (`uffd_raw >= 0`), returning
                // a valid, exclusively owned `userfaultfd` file descriptor.
                return Ok(unsafe { OwnedFd::from_raw_fd(uffd_raw) });
            }
            return Err(Errno::last().into());
        }

        // Fallback to syscall if `/dev/userfaultfd` doesn't exist or permission denied.
        let err = Errno::last();
        match err {
            Errno::ENOENT | Errno::EACCES | Errno::EPERM => {
                // SAFETY: `self.flags()` returns a valid bitmask recognized by the `userfaultfd(2)`
                // syscall. We take ownership of the returned file descriptor (if non-negative) and
                // drop semantics ensure that it will be closed when `Uffd` is dropped.
                let uffd_raw = unsafe { raw::sys_userfaultfd(self.flags()) };

                if uffd_raw >= 0 {
                    // SAFETY: `sys_userfaultfd` succeeded (`uffd_raw >= 0`), returning
                    // a valid, exclusively owned `userfaultfd` file descriptor.
                    Ok(unsafe { OwnedFd::from_raw_fd(uffd_raw) })
                } else {
                    Err(Errno::last().into())
                }
            }
            _ => {
                Err(err.into())
            }
        }
    }

    /// Returns the `flags` bitmask value for `userfaultfd(2)` using builder settings.
    fn flags(&self) -> c_int {
        // Setup the flags for the syscall
        let mut flags: c_int = 0;
        // `O_CLOEXEC` flag
        if self.close_on_exec { flags |= raw::UFFD_CLOEXEC; }
        // `O_NONBLOCK` flag
        if self.non_blocking { flags |= raw::UFFD_NONBLOCK; }
        // `UFFD_USER_MODE_ONLY` flag
        if self.user_mode_only { flags |= raw::UFFD_USER_MODE_ONLY; }

        flags
    }
}

// Implement `Default` for `UffdBuilder`
impl Default for UffdBuilder {
    fn default() -> Self {
        Self::new()
    }
}