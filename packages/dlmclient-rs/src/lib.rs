use std::{
    io::{self, ErrorKind},
    os::fd::OwnedFd,
    sync::Arc,
};

use socket2::{Domain, Socket};

use crate::protocol::{Opcode, Request, get_address, receive_lease_fd, send_dlm_client_request};

mod protocol;

#[derive(Debug)]
pub struct Lease {
    socket: Socket,
    fd: Option<Arc<OwnedFd>>,
}

impl Drop for Lease {
    fn drop(&mut self) {
        self.fd.take();
        let _ = self.release();
    }
}

impl Lease {
    pub fn connect(name: &str) -> io::Result<Lease> {
        let addr = get_address(name)?;
        let socket = Socket::new(Domain::UNIX, libc::SOCK_SEQPACKET.into(), None)?;
        loop {
            match socket.connect(&addr) {
                Ok(_) => break,
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                Err(e) => {
                    println!("socket connect");
                    return Err(e.into());
                }
            }
        }
        Ok(Lease { socket, fd: None })
    }

    pub fn get(&mut self) -> io::Result<Arc<OwnedFd>> {
        if let Some(fd) = self.fd.as_ref() {
            return Ok(fd.clone());
        }
        let req = Request {
            opcode: Opcode::GetLease,
        };
        send_dlm_client_request(&mut self.socket, req)?;
        let fd = Arc::new(receive_lease_fd(&mut self.socket)?);
        self.fd = Some(fd.clone());
        Ok(fd)
    }

    pub fn release(&mut self) -> io::Result<()> {
        let req = Request {
            opcode: Opcode::ReleaseLease,
        };
        send_dlm_client_request(&mut self.socket, req)?;
        self.fd.take();
        Ok(())
    }

    pub fn fd(&self) -> Option<Arc<OwnedFd>> {
        self.fd.as_ref().map(|fd| fd.clone())
    }
}

#[test]
fn basic() {
    let mut lease = Lease::connect("card1-DP-2").unwrap();
    let _ = lease.get().unwrap();
}
