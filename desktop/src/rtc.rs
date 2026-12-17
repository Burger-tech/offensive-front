//! Browser transport for the same ordered packets and seat rules as native LAN.
use super::{io, mpsc, Client, Host};

#[link(wasm_import_module = "env")]
extern "C" {
    fn room_start(code: f64) -> f64;
    fn room_time() -> f64;
    fn room_status() -> i32;
    fn room_accept() -> i32;
    fn room_close(id: i32);
    fn room_size(id: i32) -> i32;
    fn room_read(id: i32, dst: *mut u8, size: usize);
    fn room_send(id: i32, data: *const u8, size: usize) -> bool;
}

pub(super) fn now() -> f64 {
    unsafe { room_time() }
}

// 0 owns the host listener, 1 is the guest's outbound connection.
pub(super) struct Wire(i32);
impl Wire {
    pub(super) fn accept() -> Option<Self> {
        let id = unsafe { room_accept() };
        (id > 1).then(|| Self(id))
    }
    pub(super) fn receive(&self) -> Result<Vec<u8>, mpsc::TryRecvError> {
        let size = unsafe { room_size(self.0) };
        if size == 0 {
            return Err(mpsc::TryRecvError::Empty);
        }
        let limit = if self.0 == 1 { 16_000_000 } else { 4096 };
        if size < 0 || size > limit {
            return Err(mpsc::TryRecvError::Disconnected);
        }
        let mut packet = vec![0; size as usize];
        unsafe { room_read(self.0, packet.as_mut_ptr(), packet.len()) };
        Ok(packet)
    }
    pub(super) fn send(&self, packet: Vec<u8>) -> bool {
        unsafe { room_send(self.0, packet.as_ptr(), packet.len()) }
    }
}
impl Drop for Wire {
    fn drop(&mut self) {
        unsafe { room_close(self.0) }
    }
}
impl Host {
    pub fn bind(_: u16) -> io::Result<Self> {
        Self::start(0.)
    }
    pub fn reopen(address: String) -> io::Result<Self> {
        Self::start(
            -address
                .parse::<f64>()
                .map_err(|_| io::ErrorKind::InvalidInput)?,
        )
    }
    fn start(request: f64) -> io::Result<Self> {
        let code = unsafe { room_start(request) };
        if code <= 0. {
            return Err(io::ErrorKind::NotConnected.into());
        }
        let mut host = Self::default();
        host.address = code.to_string();
        Ok(host)
    }
    pub fn status(&self) -> i32 {
        unsafe { room_status() }
    }
}
impl Drop for Host {
    fn drop(&mut self) {
        unsafe { room_close(0) }
    }
}
impl Client {
    pub fn join_room(code: &str) -> io::Result<Self> {
        if code.len() != 12 || !code.bytes().all(|b| b.is_ascii_digit()) || code.starts_with('0') {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        if unsafe { room_start(code.parse().unwrap()) } <= 0. {
            return Err(io::ErrorKind::NotConnected.into());
        }
        Ok(Self(Wire(1), Default::default()))
    }
}
