// Copyright (C) 2026 Raffxzr
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
// http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

//! Bounded length-prefixed IPC framing between injected Zygisk module and root companion.

use archconfig::spoof::DeviceProfile;
use std::ffi::c_int;
use std::io;

pub const MAX_FRAME_BYTES: usize = 16 * 1024;
const STATUS_NO_SPOOF: u8 = 0;
const STATUS_SPOOF: u8 = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompanionResponse {
    NoSpoof,
    Spoof(DeviceProfile),
}

fn read_exact_fd(fd: c_int, buf: &mut [u8]) -> io::Result<()> {
    let mut offset = 0usize;
    while offset < buf.len() {
        let n = unsafe {
            libc::read(
                fd,
                buf[offset..].as_mut_ptr() as *mut libc::c_void,
                buf.len() - offset,
            )
        };
        if n < 0 {
            let err = io::Error::last_os_error();
            if err.kind() == io::ErrorKind::Interrupted {
                continue;
            }
            return Err(err);
        }
        if n == 0 {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "companion socket closed mid-frame",
            ));
        }
        offset += n as usize;
    }
    Ok(())
}

fn write_all_fd(fd: c_int, buf: &[u8]) -> io::Result<()> {
    let mut offset = 0usize;
    while offset < buf.len() {
        // Use MSG_NOSIGNAL so peer-closed Unix sockets return EPIPE instead of killing the companion via SIGPIPE.
        let n = unsafe {
            libc::send(
                fd,
                buf[offset..].as_ptr() as *const libc::c_void,
                buf.len() - offset,
                libc::MSG_NOSIGNAL,
            )
        };
        if n < 0 {
            let err = io::Error::last_os_error();
            if err.kind() == io::ErrorKind::Interrupted {
                continue;
            }
            return Err(err);
        }
        if n == 0 {
            return Err(io::Error::new(
                io::ErrorKind::WriteZero,
                "companion socket send returned 0",
            ));
        }
        offset += n as usize;
    }
    Ok(())
}

pub fn write_frame(fd: c_int, payload: &[u8]) -> io::Result<()> {
    if payload.len() > MAX_FRAME_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "IPC frame exceeds MAX_FRAME_BYTES",
        ));
    }
    let len_bytes = (payload.len() as u32).to_le_bytes();
    write_all_fd(fd, &len_bytes)?;
    if !payload.is_empty() {
        write_all_fd(fd, payload)?;
    }
    Ok(())
}

pub fn read_frame(fd: c_int) -> io::Result<Vec<u8>> {
    let mut len_buf = [0u8; 4];
    read_exact_fd(fd, &mut len_buf)?;
    let len = u32::from_le_bytes(len_buf) as usize;
    if len > MAX_FRAME_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "incoming IPC frame exceeds MAX_FRAME_BYTES",
        ));
    }
    let mut data = vec![0u8; len];
    if len > 0 {
        read_exact_fd(fd, &mut data)?;
    }
    Ok(data)
}

pub fn write_request(fd: c_int, process_name: &str) -> io::Result<()> {
    write_frame(fd, process_name.as_bytes())
}

pub fn read_request(fd: c_int) -> io::Result<String> {
    let bytes = read_frame(fd)?;
    String::from_utf8(bytes).map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))
}

pub fn write_response(fd: c_int, response: &CompanionResponse) -> io::Result<()> {
    match response {
        CompanionResponse::NoSpoof => write_all_fd(fd, &[STATUS_NO_SPOOF]),
        CompanionResponse::Spoof(profile) => {
            let json = serde_json::to_vec(profile)
                .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
            if json.len() > MAX_FRAME_BYTES {
                return write_all_fd(fd, &[STATUS_NO_SPOOF]);
            }
            write_all_fd(fd, &[STATUS_SPOOF])?;
            write_frame(fd, &json)
        }
    }
}

pub fn read_response(fd: c_int) -> io::Result<CompanionResponse> {
    let mut status = [0u8; 1];
    read_exact_fd(fd, &mut status)?;
    match status[0] {
        STATUS_NO_SPOOF => Ok(CompanionResponse::NoSpoof),
        STATUS_SPOOF => {
            let bytes = read_frame(fd)?;
            let profile = serde_json::from_slice::<DeviceProfile>(&bytes)
                .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
            Ok(CompanionResponse::Spoof(profile))
        }
        other => Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("unknown companion status byte {other}"),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use archconfig::spoof::find_preset;

    fn make_socketpair() -> (c_int, c_int) {
        let mut fds = [-1 as c_int; 2];
        let rc = unsafe { libc::socketpair(libc::AF_UNIX, libc::SOCK_STREAM, 0, fds.as_mut_ptr()) };
        assert_eq!(rc, 0);
        (fds[0], fds[1])
    }

    #[test]
    fn request_and_response_round_trip() {
        let (a, b) = make_socketpair();
        write_request(a, "com.tencent.ig:push").unwrap();
        assert_eq!(read_request(b).unwrap(), "com.tencent.ig:push");

        let profile = find_preset("redmagic_10_pro").unwrap().to_device_profile();
        write_response(b, &CompanionResponse::Spoof(profile.clone())).unwrap();
        assert_eq!(read_response(a).unwrap(), CompanionResponse::Spoof(profile));

        write_response(b, &CompanionResponse::NoSpoof).unwrap();
        assert_eq!(read_response(a).unwrap(), CompanionResponse::NoSpoof);

        unsafe {
            libc::close(a);
            libc::close(b);
        }
    }

    #[test]
    fn oversized_and_truncated_frames_fail_cleanly_without_panic() {
        let (a, b) = make_socketpair();
        let huge_len = ((MAX_FRAME_BYTES + 1024) as u32).to_le_bytes();
        write_all_fd(a, &huge_len).unwrap();
        assert!(read_frame(b).is_err());
        unsafe {
            libc::close(a);
            libc::close(b);
        }

        let (c, d) = make_socketpair();
        // Advertise 64 bytes, write only 4, then close peer.
        write_all_fd(c, &(64u32).to_le_bytes()).unwrap();
        write_all_fd(c, b"abcd").unwrap();
        unsafe { libc::close(c) };
        assert!(read_frame(d).is_err());
        unsafe { libc::close(d) };
    }
}
