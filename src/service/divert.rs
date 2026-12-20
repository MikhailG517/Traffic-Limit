// Layout and flags from the bundled WinDivert 2.2 SDK (x64).
use std::{
    ffi::CStr,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use traffic_limit::{Direction, DivertFailure, LimitError, Pacer};
use windows_sys::Win32::Foundation::GetLastError;
use windows_sys::Win32::Media::{timeBeginPeriod, timeEndPeriod};
#[repr(C)]
#[derive(Default)]
pub struct Address {
    pub timestamp: i64,
    pub flags: u32,
    reserved: u32,
    pub flow: FlowData,
}
#[repr(C)]
#[derive(Default)]
pub struct FlowData {
    pub id: u64,
    parent: u64,
    pub pid: u32,
    pub local: [u32; 4],
    pub remote: [u32; 4],
    pub port: u16,
    pub peer: u16,
    pub protocol: u8,
    padding: [u8; 7],
}
const _: () = assert!(size_of::<Address>() == 80);
#[link(name = "WinDivert", kind = "raw-dylib")]
extern "system" {
    #[cfg(test)]
    fn WinDivertHelperEvalFilter(
        filter: *const i8,
        packet: *const u8,
        len: u32,
        addr: *const Address,
    ) -> i32;
    fn WinDivertHelperCompileFilter(
        filter: *const i8,
        layer: i32,
        object: *mut i8,
        size: u32,
        error: *mut *const i8,
        position: *mut u32,
    ) -> i32;
    fn WinDivertOpen(filter: *const i8, layer: i32, priority: i16, flags: u64) -> isize;
    fn WinDivertRecv(
        h: isize,
        packet: *mut u8,
        len: u32,
        read: *mut u32,
        addr: *mut Address,
    ) -> i32;
    fn WinDivertSend(
        h: isize,
        packet: *const u8,
        len: u32,
        written: *mut u32,
        addr: *const Address,
    ) -> i32;
    fn WinDivertShutdown(h: isize, how: i32) -> i32;
    fn WinDivertClose(h: isize) -> i32;
    fn WinDivertSetParam(h: isize, key: i32, value: u64) -> i32;
    fn WinDivertHelperParsePacket(
        packet: *const u8,
        len: u32,
        ip: *mut *const u8,
        ipv6: *mut *const u8,
        protocol: *mut u8,
        icmp: *mut (),
        icmp6: *mut (),
        tcp: *mut *const u8,
        udp: *mut *const u8,
        data: *mut (),
        datalen: *mut (),
        next: *mut (),
        nextlen: *mut (),
    ) -> i32;
}
use std::ptr::{null, null_mut};
pub fn parse(packet: &[u8]) -> Option<(u8, u16, u16)> {
    let (mut tcp, mut udp, mut protocol) = (null(), null(), 0);
    unsafe {
        if WinDivertHelperParsePacket(
            packet.as_ptr(),
            packet.len() as u32,
            null_mut(),
            null_mut(),
            &mut protocol,
            null_mut(),
            null_mut(),
            &mut tcp,
            &mut udp,
            null_mut(),
            null_mut(),
            null_mut(),
            null_mut(),
        ) == 0
        {
            return None;
        }
        let ports = if tcp.is_null() { udp } else { tcp };
        if ports.is_null() {
            return None;
        }
        Some((
            protocol,
            u16::from_be_bytes([*ports, *ports.add(1)]),
            u16::from_be_bytes([*ports.add(2), *ports.add(3)]),
        ))
    }
}

pub struct Worker {
    h: isize,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<Result<(), DivertFailure>>>,
}
impl Worker {
    pub fn open(
        filter: &'static CStr,
        layer: i32,
        rate: Option<u64>,
        mut inspect: impl FnMut(&Address, &[u8]) + Send + 'static,
    ) -> Result<Self, DivertFailure> {
        // FLOW requires both SNIFF and RECV_ONLY. Never reinject sniffed copies.
        let h = unsafe {
            WinDivertOpen(
                filter.as_ptr(),
                layer,
                if rate.is_some() { -100 } else { 10 },
                if rate.is_some() { 0 } else { 5 },
            )
        };
        if h == 0 || h == -1 {
            return Err(DivertFailure::Open(unsafe { GetLastError() }));
        }
        let stop = Arc::new(AtomicBool::new(false));
        let done = stop.clone();
        let worker = thread::Builder::new()
            .spawn(move || unsafe {
                let timer = rate.is_some() && timeBeginPeriod(1) == 0;
                if rate.is_some() {
                    WinDivertSetParam(h, 2, 32 * 1024 * 1024);
                }
                let mut buffer = vec![0u8; 65535 + 40];
                let mut addr = Address::default();
                let mut pacer = Pacer::default();
                let start = Instant::now();
                let result = loop {
                    let mut len = 0;
                    let ok = if layer == 2 {
                        WinDivertRecv(h, null_mut(), 0, null_mut(), &mut addr)
                    } else {
                        WinDivertRecv(
                            h,
                            buffer.as_mut_ptr(),
                            buffer.len() as u32,
                            &mut len,
                            &mut addr,
                        )
                    };
                    if ok == 0 {
                        break Err(DivertFailure::Receive(GetLastError()));
                    }
                    if let Some(bits) = rate {
                        let now = start.elapsed().as_nanos() as u64;
                        let delay = pacer.wait_ns(now, len, bits);
                        let deadline = now + delay;
                        while !done.load(Ordering::Acquire) {
                            let left = deadline.saturating_sub(start.elapsed().as_nanos() as u64);
                            if left == 0 {
                                break;
                            }
                            thread::sleep(Duration::from_nanos(left.min(10_000_000)));
                        }
                        if WinDivertSend(h, buffer.as_ptr(), len, null_mut(), &addr) == 0 {
                            break Err(DivertFailure::Send(GetLastError()));
                        }
                    } else {
                        if done.load(Ordering::Acquire) {
                            break Ok(());
                        }
                        inspect(&addr, &buffer[..len as usize]);
                    }
                };
                if timer {
                    timeEndPeriod(1);
                }
                result
            })
            .map_err(|_| {
                unsafe {
                    WinDivertClose(h);
                }
                DivertFailure::Worker
            })?;
        Ok(Self {
            h,
            stop,
            worker: Some(worker),
        })
    }
    pub fn alive(&self) -> bool {
        self.worker.as_ref().is_some_and(|w| !w.is_finished())
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        // Stop receives first. Drain and return queued packets before closing.
        unsafe {
            WinDivertShutdown(self.h, 1);
        }
        if let Some(w) = self.worker.take() {
            let _ = w.join();
        }
        unsafe {
            WinDivertClose(self.h);
        }
    }
}
// Negation in WinDivert applies to one field test only. Keep the port
// comparison inside its protocol branch. DNS and short packets bypass pacing.
const DOWNLOAD: &CStr = c"inbound and !loopback and length > 256 and ((tcp and tcp.SrcPort != 53) or (udp and udp.SrcPort != 53))";
const UPLOAD: &CStr = c"outbound and !loopback and length > 256 and ((tcp and tcp.DstPort != 53) or (udp and udp.DstPort != 53))";

fn validate_filter(filter: &CStr, direction: Direction) -> Result<(), LimitError> {
    let mut position = 0;
    let valid = unsafe {
        WinDivertHelperCompileFilter(filter.as_ptr(), 0, null_mut(), 0, null_mut(), &mut position)
    };
    if valid == 0 {
        return Err(LimitError {
            direction,
            failure: DivertFailure::Filter(position),
        });
    }
    Ok(())
}

pub struct Limiter(pub [u64; 2], [Worker; 2]);
impl Limiter {
    pub fn new(r: [u64; 2]) -> Result<Self, LimitError> {
        // Check both filters before diverting traffic in either direction.
        validate_filter(DOWNLOAD, Direction::Download)?;
        validate_filter(UPLOAD, Direction::Upload)?;
        let start = |filter, rate, direction| {
            Worker::open(filter, 0, Some(rate), |_, _| {})
                .map_err(|failure| LimitError { direction, failure })
        };
        let down = start(DOWNLOAD, r[0], Direction::Download)?;
        let up = start(UPLOAD, r[1], Direction::Upload)?;
        Ok(Self(r, [down, up]))
    }

    pub fn failure(&mut self) -> Option<LimitError> {
        for (worker, direction) in self
            .1
            .iter_mut()
            .zip([Direction::Download, Direction::Upload])
        {
            if !worker.alive() {
                let failure = worker
                    .worker
                    .take()
                    .and_then(|w| w.join().ok())
                    .and_then(Result::err)
                    .unwrap_or(DivertFailure::Worker);
                return Some(LimitError { direction, failure });
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bundled_dll_compiles_both_filters_without_a_driver() {
        validate_filter(DOWNLOAD, Direction::Download).unwrap();
        validate_filter(UPLOAD, Direction::Upload).unwrap();
        assert!(validate_filter(c"!(tcp or udp)", Direction::Download).is_err());
    }
    // Pure helper API. These fixtures never open a driver handle or use a network.
    fn packet(v6: bool, out: bool, proto: u8, len: usize, port: u16) -> Vec<u8> {
        let mut bytes = vec![0u8; len];
        let offset = if v6 {
            bytes[0] = 0x60;
            bytes[4..6].copy_from_slice(&((len - 40) as u16).to_be_bytes());
            bytes[6] = proto;
            bytes[7] = 64;
            40
        } else {
            bytes[0] = 0x45;
            bytes[2..4].copy_from_slice(&(len as u16).to_be_bytes());
            bytes[8] = 64;
            bytes[9] = proto;
            20
        };
        let (src, dst) = if out {
            (37000u16, port)
        } else {
            (port, 37000u16)
        };
        bytes[offset..offset + 2].copy_from_slice(&src.to_be_bytes());
        bytes[offset + 2..offset + 4].copy_from_slice(&dst.to_be_bytes());
        match proto {
            6 => bytes[offset + 12] = 0x50,
            17 => bytes[offset + 4..offset + 6]
                .copy_from_slice(&((len - offset) as u16).to_be_bytes()),
            _ => {}
        }
        bytes
    }

    #[test]
    fn verify_direction_protocol_size_loopback_and_dns() {
        for v6 in [false, true] {
            for out in [false, true] {
                for local in [false, true] {
                    let addr = Address {
                        flags: (u32::from(out) << 17)
                            | (u32::from(local) << 18)
                            | (u32::from(v6) << 20),
                        ..Default::default()
                    };
                    for proto in [6, 17, if v6 { 58 } else { 1 }] {
                        for len in [256, 257, 1500] {
                            for port in [53, 443] {
                                let packet = packet(v6, out, proto, len, port);
                                let eligible =
                                    !local && matches!(proto, 6 | 17) && len > 256 && port != 53;
                                for (filter, is_upload) in [(DOWNLOAD, false), (UPLOAD, true)] {
                                    let matches = unsafe {
                                        WinDivertHelperEvalFilter(
                                            filter.as_ptr(),
                                            packet.as_ptr(),
                                            len as u32,
                                            &addr,
                                        ) != 0
                                    };
                                    if !matches {
                                        assert_eq!(unsafe { GetLastError() }, 0);
                                    }
                                    assert_eq!(matches,eligible && out==is_upload,"v6={v6}, out={out}, local={local}, proto={proto}, len={len}, port={port}, upload={is_upload}");
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
