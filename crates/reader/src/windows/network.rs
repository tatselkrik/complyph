//! Raw Winsock checks: std::net panics if restricted Winsock startup is unavailable.
use windows_sys::Win32::Networking::WinSock::*;
struct Socket(SOCKET);
impl Drop for Socket {
    fn drop(&mut self) {
        unsafe {
            closesocket(self.0);
        }
    }
}
struct Winsock;
impl Drop for Winsock {
    fn drop(&mut self) {
        unsafe {
            WSACleanup();
        }
    }
}
fn address(port: u16) -> SOCKADDR_IN {
    SOCKADDR_IN {
        sin_family: AF_INET,
        sin_port: port.to_be(),
        sin_addr: IN_ADDR {
            S_un: IN_ADDR_0 {
                S_addr: u32::from_ne_bytes([127, 0, 0, 1]),
            },
        },
        sin_zero: [0; 8],
    }
}
fn unavailable(kind: i32, protocol: i32) -> bool {
    let raw = unsafe { socket(AF_INET as i32, kind, protocol) };
    if raw != INVALID_SOCKET {
        drop(Socket(raw));
        return false;
    }
    matches!(unsafe { WSAGetLastError() }, WSANOTINITIALISED | WSAEACCES)
}
pub(super) fn denied(tcp_port: u16, udp_port: u16) -> Result<(bool, bool, &'static str), String> {
    let mut data: WSADATA = unsafe { std::mem::zeroed() };
    if unsafe { WSAStartup(0x0202, &mut data) } != 0 {
        // Enter/ready checks independently require a zero-capability LPAC token.
        // No networking can be enabled merely to make this synthetic test work.
        let tcp = unavailable(SOCK_STREAM, IPPROTO_TCP);
        crate::protocol::stage(crate::protocol::Stage::Udp)?;
        let udp = unavailable(SOCK_DGRAM, IPPROTO_UDP);
        return Ok((tcp, udp, "windows_winsock_unavailable"));
    }
    let _runtime = Winsock;
    let raw = unsafe { socket(AF_INET as i32, SOCK_STREAM, IPPROTO_TCP) };
    let tcp = if raw == INVALID_SOCKET {
        (unsafe { WSAGetLastError() }) == WSAEACCES
    } else {
        let socket = Socket(raw);
        let destination = address(tcp_port);
        let result = unsafe {
            connect(
                socket.0,
                (&destination as *const SOCKADDR_IN).cast(),
                std::mem::size_of_val(&destination) as i32,
            )
        };
        result == SOCKET_ERROR && unsafe { WSAGetLastError() } == WSAEACCES
    };
    crate::protocol::stage(crate::protocol::Stage::Udp)?;
    let raw = unsafe { socket(AF_INET as i32, SOCK_DGRAM, IPPROTO_UDP) };
    let udp = if raw == INVALID_SOCKET {
        (unsafe { WSAGetLastError() }) == WSAEACCES
    } else {
        let socket = Socket(raw);
        let destination = address(udp_port);
        let marker = b"COMPLYPH SYNTHETIC OFFLINE CHECK";
        let result = unsafe {
            sendto(
                socket.0,
                marker.as_ptr(),
                marker.len() as i32,
                0,
                (&destination as *const SOCKADDR_IN).cast(),
                std::mem::size_of_val(&destination) as i32,
            )
        };
        result == SOCKET_ERROR && unsafe { WSAGetLastError() } == WSAEACCES
    };
    Ok((tcp, udp, "windows_socket_permission_denied"))
}
