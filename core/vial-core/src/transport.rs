use crate::error::VialError;
use crate::protocol::MSG_LEN;

/// Abstraction over a 32-byte raw HID packet channel.
///
/// Using a trait lets tests and the built-in virtual keyboard exercise the exact
/// same protocol code as a real USB keyboard.
pub trait HidTransport {
    /// Sends one 32-byte packet to the keyboard and returns its 32-byte reply.
    fn send_recv(&mut self, packet: &[u8; MSG_LEN]) -> Result<[u8; MSG_LEN], VialError>;
}
