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
use traffic_limit::Pacer;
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
    worker: Option<JoinHandle<()>>,
}
impl Worker {
    pub fn open(
        filter: &'static CStr,
        layer: i32,
        rate: Option<u64>,
        mut inspect: impl FnMut(&Address, &[u8]) + Send + 'static,
    ) -> Option<Self> {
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
            return None;
        }
        let stop = Arc::new(AtomicBool::new(false));
        let done = stop.clone();
        let worker = thread::spawn(move || unsafe {
            let timer = rate.is_some() && timeBeginPeriod(1) == 0;
            if rate.is_some() {
                WinDivertSetParam(h, 2, 32 * 1024 * 1024);
            }
            let mut buffer = vec![0u8; 65535 + 40];
            let mut addr = Address::default();
            let mut pacer = Pacer::default();
            let start = Instant::now();
            loop {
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
                    break;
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
                        break;
                    }
                } else {
                    if done.load(Ordering::Acquire) {
                        break;
                    }
                    inspect(&addr, &buffer[..len as usize]);
                }
            }
            if timer {
                timeEndPeriod(1);
            }
        });
        Some(Self {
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
pub struct Limiter(pub [u64; 2], pub [Worker; 2]);
impl Limiter {
    pub fn new(r: [u64; 2]) -> Option<Self> {
        // Skip small control packets and DNS before queueing.
        let down=Worker::open(c"inbound and !loopback and (tcp or udp) and length > 256 and !((udp.SrcPort == 53) or (tcp.SrcPort == 53))",0,Some(r[0]),|_,_|{})?;
        let up=Worker::open(c"outbound and !loopback and (tcp or udp) and length > 256 and !((udp.DstPort == 53) or (tcp.DstPort == 53))",0,Some(r[1]),|_,_|{})?;
        Some(Self(r, [down, up]))
    }
}
