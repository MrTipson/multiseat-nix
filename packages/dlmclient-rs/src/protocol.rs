use libc::{
    CMSG_DATA, CMSG_FIRSTHDR, CMSG_LEN, CMSG_NXTHDR, CMSG_SPACE, SCM_RIGHTS, SOL_SOCKET, close,
    cmsghdr,
};
use socket2::{MaybeUninitSlice, MsgHdr, MsgHdrMut, SockAddr, Socket};
use std::{
    io::{self, ErrorKind, IoSlice},
    mem::MaybeUninit,
    os::fd::{FromRawFd, OwnedFd},
    path::PathBuf,
    sync::LazyLock,
};
use zerocopy::{Immutable, IntoBytes, TryFromBytes};

static RUNTIME_DIR: LazyLock<String> = LazyLock::new(|| {
    let default = option_env!("DLM_DEFAULT_RUNTIME_PATH").unwrap_or("/run/drm-lease-manager");
    std::env::var("DLM_RUNTIME_PATH").unwrap_or(default.to_owned())
});

pub(crate) fn get_address(lease_name: &str) -> io::Result<SockAddr> {
    let path: PathBuf = [RUNTIME_DIR.as_str(), lease_name].iter().collect();
    SockAddr::unix(path)
}

#[derive(IntoBytes, TryFromBytes, Immutable)]
#[repr(C)]
pub(crate) enum Opcode {
    GetLease,
    ReleaseLease,
}

#[derive(IntoBytes, TryFromBytes, Immutable)]
#[repr(C)]
pub(crate) struct Request {
    pub(crate) opcode: Opcode,
}

pub(crate) fn receive_dlm_client_request(socket: &mut Socket) -> io::Result<Request> {
    let mut buf = [MaybeUninit::new(0); size_of::<Request>()];
    let mut bufs = [MaybeUninitSlice::new(&mut buf)];

    let mut hdr = MsgHdrMut::new().with_buffers(&mut bufs);
    loop {
        match socket.recvmsg(&mut hdr, 0) {
            Ok(size) if size != size_of::<Request>() => {
                break Err(io::Error::other("DLM protocol error"));
            }
            Ok(_) => {
                break Request::try_read_from_bytes(unsafe { buf.assume_init_ref() })
                    .map_err(|_| ErrorKind::InvalidData.into());
            }
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(e) => break Err(e),
        }
    }
}

pub(crate) fn send_dlm_client_request(socket: &mut Socket, request: Request) -> io::Result<()> {
    let buf = vec![request];
    let bufs = [IoSlice::new(&buf.as_bytes())];
    let msg = MsgHdr::new().with_buffers(&bufs);
    loop {
        match socket.sendmsg(&msg, 0) {
            Ok(_) => break Ok(()),
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(e) => break Err(e),
        }
    }
}

// Force proper alignment for ctrl_buf
#[repr(align(64))]
struct Data([MaybeUninit<u8>; unsafe { CMSG_SPACE(size_of::<i32>() as u32) as usize }]);

pub(crate) fn receive_lease_fd(socket: &mut Socket) -> io::Result<OwnedFd> {
    // Safety: pointer math
    let mut ctrl_buf =
        Data([MaybeUninit::new(0); unsafe { CMSG_SPACE(size_of::<i32>() as u32) as usize }]);

    let mut buf = [MaybeUninit::new(0); size_of::<Request>()];
    let mut bufs = [MaybeUninitSlice::new(&mut buf)];

    let mut msg = MsgHdrMut::new()
        .with_buffers(&mut bufs)
        .with_control(&mut ctrl_buf.0);

    loop {
        match socket.recvmsg(&mut msg, 0) {
            Ok(len) if len == 0 => return Err(io::Error::other("DLM no access")),
            Ok(_) => break,
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            Err(e) => return Err(e.into()),
        }
    }

    let mhdr = std::ptr::addr_of!(msg) as *const _;
    unsafe {
        let mut cmsg = CMSG_FIRSTHDR(mhdr);
        while !cmsg.is_null() {
            let cmsghdr {
                cmsg_level,
                cmsg_type,
                cmsg_len,
            } = *cmsg;
            if cmsg_level == libc::SOL_SOCKET && cmsg_type == libc::SCM_RIGHTS {
                let nfds = (cmsg_len - CMSG_LEN(0) as usize) / size_of::<i32>();
                let fds = CMSG_DATA(cmsg) as *const i32;

                if nfds == 1 {
                    return Ok(OwnedFd::from_raw_fd(*fds));
                }
                // Close any unexpected fds so we don't leak them.
                for i in 0..nfds {
                    close(*fds.add(i));
                }
            }

            cmsg = CMSG_NXTHDR(mhdr, cmsg);
        }
    }
    Err(io::Error::other("DLM protocol error"))
}

pub(crate) fn send_lease_fd(socket: &mut Socket, lease: i32) -> io::Result<()> {
    let ctrl_buf = [0u8; unsafe { CMSG_SPACE(size_of::<i32>() as u32) as usize }];

    let bufs = [IoSlice::new(&[0u8; size_of::<u8>()])];
    let msg = MsgHdr::new().with_buffers(&bufs).with_control(&ctrl_buf);

    let mhdr = std::ptr::addr_of!(msg) as *mut _;
    unsafe {
        let cmsg = CMSG_FIRSTHDR(mhdr);
        (*cmsg).cmsg_level = SOL_SOCKET;
        (*cmsg).cmsg_type = SCM_RIGHTS;
        (*cmsg).cmsg_len = CMSG_LEN(size_of::<i32>() as u32) as usize;
        *(CMSG_DATA(cmsg) as *mut i32) = lease;
    }

    socket.sendmsg(&msg, 0).map(|_| ())
}
