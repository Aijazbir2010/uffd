mod raw;
mod uffd;
mod builder;
mod event;
mod error;
mod bitflags;

// Re-exports
pub use uffd::{Uffd, UffdMessageBuf};
pub use builder::UffdBuilder;
pub use event::{
    AccessType, PagefaultKind, Event,
    PagefaultPayload, RemapPayload, RemoveUnmapPayload
};
pub use error::{Errno, Error, Result};
pub use bitflags::{
    FeatureFlags, IoctlFlags, RegisterMode,
    CopyMode, ZeropageMode, WriteprotectMode, ContinueMode,
    PoisonMode, RwprotectMode, MoveMode
};

// Unit Tests
#[cfg(test)]
mod tests {
    use super::*;
    use core::mem::{offset_of, size_of};
    use std::io;

    #[test]
    fn uapi_struct_layouts_match_linux_abi() {
        assert_eq!(size_of::<raw::uffdio_api>(), 24);
        assert_eq!(size_of::<raw::uffdio_range>(), 16);
        assert_eq!(size_of::<raw::uffdio_register>(), 32);
        assert_eq!(size_of::<raw::uffdio_copy>(), 40);
        assert_eq!(size_of::<raw::uffdio_zeropage>(), 32);
        assert_eq!(size_of::<raw::uffdio_writeprotect>(), 24);
        assert_eq!(size_of::<raw::uffdio_continue>(), 32);
        assert_eq!(size_of::<raw::uffdio_poison>(), 32);
        assert_eq!(size_of::<raw::uffdio_rwprotect>(), 24);
        assert_eq!(size_of::<raw::uffdio_move>(), 40);
        assert_eq!(size_of::<raw::uffdio_set_mode>(), 16);

        assert_eq!(size_of::<raw::uffd_pagefault_msg>(), 24);
        assert_eq!(offset_of!(raw::uffd_pagefault_msg, flags), 0);
        assert_eq!(offset_of!(raw::uffd_pagefault_msg, address), 8);
        assert_eq!(offset_of!(raw::uffd_pagefault_msg, ptid), 16);

        assert_eq!(size_of::<raw::uffd_msg>(), 32);
        assert_eq!(raw::UFFD_MESSAGE_SIZE, 32);
    }

    #[test]
    fn event_decoding_pagefault_and_unmap() {
        let addr = 0x7f00_0000_1000usize;
        let msg = raw::uffd_msg {
            event: raw::UFFD_EVENT_PAGEFAULT,
            reserved1: 0,
            reserved2: 0,
            reserved3: 0,
            arg: raw::uffd_msg_arg {
                pagefault: raw::uffd_pagefault_msg {
                    flags: raw::UFFD_PAGEFAULT_FLAG_WP | raw::UFFD_PAGEFAULT_FLAG_WRITE,
                    address: addr as u64,
                    ptid: 4242,
                },
            },
        };

        // SAFETY: `msg` is initialized with `UFFD_EVENT_PAGEFAULT` and a valid `pagefault` union arm.
        let ev = unsafe { Event::from_raw_uffd_msg(msg) }.expect("valid pagefault event");
        match ev {
            Event::Pagefault(payload) => {
                assert_eq!(payload.fault_kind, PagefaultKind::WriteProtected);
                assert_eq!(payload.access_type, AccessType::Write);
                assert_eq!(payload.faulting_address as usize, addr);
                assert_eq!(payload.thread_id, 4242);
            }
            other => panic!("expected Pagefault event, got {other:?}"),
        }

        let unmap_msg = raw::uffd_msg {
            event: raw::UFFD_EVENT_UNMAP,
            reserved1: 0,
            reserved2: 0,
            reserved3: 0,
            arg: raw::uffd_msg_arg {
                remove: raw::uffd_remove_msg {
                    start: 0x1000_0000,
                    end: 0x1000_4000,
                },
            },
        };

        // SAFETY: `UFFD_EVENT_UNMAP` uses the `remove` union arm per Linux UAPI.
        let ev = unsafe { Event::from_raw_uffd_msg(unmap_msg) }.expect("valid unmap event");
        match ev {
            Event::Unmap(payload) => {
                assert_eq!(payload.start as u64, 0x1000_0000);
                assert_eq!(payload.end as u64, 0x1000_4000);
            }
            other => panic!("expected Unmap event, got {other:?}"),
        }
    }

    #[test]
    fn unrecognized_event_and_error_conversion() {
        let bad_msg = raw::uffd_msg {
            event: 0xFF,
            ..raw::uffd_msg::default()
        };
        // SAFETY: `bad_msg` is a valid initialized `uffd_msg` with an intentional unknown event byte.
        let err = unsafe { Event::from_raw_uffd_msg(bad_msg) }.unwrap_err();
        assert_eq!(err, Error::UnrecognizedEvent(0xFF));

        let io_err: io::Error = Error::UnsupportedFeatures(FeatureFlags::MOVE).into();
        assert_eq!(io_err.kind(), io::ErrorKind::Unsupported);
    }

    #[test]
    #[should_panic(expected = "at-least 1")]
    fn message_buf_zero_size_panics() {
        let _ = UffdMessageBuf::new(0);
    }

    #[test]
    fn builder_and_message_buf_defaults() {
        let mut builder = UffdBuilder::new();
        builder
            .close_on_exec(false)
            .non_blocking(true)
            .user_mode_only(true)
            .request_features(FeatureFlags::PAGEFAULT_FLAG_WP)
            .request_features(FeatureFlags::MOVE)
            .request_ioctls(IoctlFlags::COPY);

        // Overwriting via set_requested_* should replace prior requests.
        builder.set_requested_features(FeatureFlags::POISON);
        builder.set_requested_ioctls(IoctlFlags::ZEROPAGE);

        let default_buf = UffdMessageBuf::default();
        assert_eq!(default_buf.0.len(), 128);
    }

    #[test]
    fn nonblocking_read_events_empty_and_invalid_register() {
        let (uffd, _ioctls) = match UffdBuilder::new().non_blocking(true).create() {
            Ok(v) => v,
            Err(Error::SystemError(e)) if e.raw_os_error() == libc::EPERM => return,
            Err(e) => panic!("UffdBuilder::create failed: {e}"),
        };

        let mut buf = UffdMessageBuf::new(8);
        let events: Vec<_> = uffd
            .read_events(&mut buf)
            .expect("non-blocking read_events should not fail when empty")
            .collect::<Result<Vec<_>>>()
            .expect("event decoding should succeed");
        assert!(events.is_empty());

        // Zero length with empty mode should fail with EINVAL.
        let err = uffd
            .register_range(std::ptr::null_mut(), 0, RegisterMode::empty())
            .unwrap_err();
        assert_eq!(err, Error::SystemError(Errno::EINVAL));
    }
}