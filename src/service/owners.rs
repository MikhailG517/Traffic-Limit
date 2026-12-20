use super::divert::{self, Worker};
use std::{
    collections::HashMap,
    ptr::null_mut,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use traffic_limit::{Bytes, Counters, Snapshot};
use windows_sys::Win32::{Foundation::*, NetworkManagement::IpHelper::*, System::Threading::*};

type Ip = [u8; 16];
#[derive(Clone, Copy, Hash, Eq, PartialEq)]
struct Key {
    local: Ip,
    remote: Ip,
    port: u16,
    peer: u16,
    protocol: u8,
}
fn v4(a: [u8; 4]) -> Ip {
    std::net::Ipv4Addr::from(a).to_ipv6_mapped().octets()
}
fn addr(a: [u32; 4]) -> Ip {
    let mut bytes = [0; 16];
    for (i, n) in a.iter().rev().enumerate() {
        bytes[i * 4..i * 4 + 4].copy_from_slice(&n.to_be_bytes());
    }
    bytes
}
fn process(pid: u32) -> Option<Arc<str>> {
    if pid == 4 {
        return Some("System".into());
    }
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return None;
        }
        let mut name = [0u16; 2048];
        let mut len = name.len() as u32;
        let ok = QueryFullProcessImageNameW(h, 0, name.as_mut_ptr(), &mut len);
        CloseHandle(h);
        if ok == 0 {
            return None;
        }
        // Do not expose other users' directory names over IPC.
        let name = String::from_utf16_lossy(&name[..len as usize]);
        Some(name.rsplit('\\').next()?.to_owned().into())
    }
}
#[derive(Default)]
struct Owners {
    flows: HashMap<Key, (u64, Arc<str>, Instant)>,
    ports: HashMap<(u8, bool, u16), Option<Arc<str>>>,
    active: HashMap<String, (u32, u32)>,
    totals: HashMap<Arc<str>, Bytes>,
}
impl Owners {
    fn packet(&mut self, k: Key, out: bool, n: u64) {
        let owner = if let Some((_, name, last)) = self.flows.get_mut(&k) {
            *last = Instant::now();
            Some(name.clone())
        } else {
            self.ports
                .get(&(k.protocol, k.local[..12] != v4([0; 4])[..12], k.port))
                .cloned()
                .flatten()
        };
        if let Some(name) = owner {
            *self.totals.entry(name).or_default() += if out { Bytes(0, n) } else { Bytes(n, 0) };
        }
    }
}
pub struct Monitor {
    owners: Arc<Mutex<Owners>>,
    workers: [Option<Worker>; 2],
}
impl Monitor {
    pub fn new() -> Self {
        let owners = Arc::new(Mutex::new(Owners::default()));
        let flow = owners.clone();
        let f = Worker::open(c"true", 2, None, move |a, _| {
            let d = &a.flow;
            let key = Key {
                local: addr(d.local),
                remote: addr(d.remote),
                port: d.port,
                peer: d.peer,
                protocol: d.protocol,
            };
            if (a.flags >> 8) & 255 == 1 {
                if let Some(name) = process(d.pid) {
                    flow.lock()
                        .unwrap()
                        .flows
                        .insert(key, (d.id, name, Instant::now()));
                }
            } else {
                let mut state = flow.lock().unwrap();
                if state.flows.get(&key).is_some_and(|v| v.0 == d.id) {
                    state.flows.remove(&key);
                }
            }
        });
        let packet = owners.clone();
        let p = Worker::open(c"!loopback and (tcp or udp)", 0, None, move |a, b| {
            let Some((protocol, mut port, mut peer)) = divert::parse(b) else {
                return;
            };
            let (mut local, mut remote) = match b.first().map(|x| x >> 4) {
                Some(4) if b.len() >= 20 => (
                    v4(b[12..16].try_into().unwrap()),
                    v4(b[16..20].try_into().unwrap()),
                ),
                Some(6) if b.len() >= 40 => {
                    (b[8..24].try_into().unwrap(), b[24..40].try_into().unwrap())
                }
                _ => return,
            };
            let out = a.flags & (1 << 17) != 0;
            if !out {
                std::mem::swap(&mut local, &mut remote);
                std::mem::swap(&mut port, &mut peer);
            }
            packet.lock().unwrap().packet(
                Key {
                    local,
                    remote,
                    port,
                    peer,
                    protocol,
                },
                out,
                b.len() as u64,
            );
        });
        Self {
            owners,
            workers: [f.ok(), p.ok()],
        }
    }
    pub fn prepare(&self, snap: &mut Snapshot, refresh: bool) {
        if refresh {
            let mut fresh = Owners::default();
            let mut cache = HashMap::new();
            let mut add = |proto: u8, v6: bool, port: u32, pid: u32| {
                if pid == 0 {
                    return;
                }
                let Some(name) = cache.entry(pid).or_insert_with(|| process(pid)).clone() else {
                    return;
                };
                let identity = fresh.active.entry(name.to_string()).or_insert((pid, 0));
                identity.0 = identity.0.min(pid);
                identity.1 += 1;
                fresh
                    .ports
                    .entry((proto, v6, u16::from_be(port as u16)))
                    .and_modify(|x| {
                        if x.as_ref() != Some(&name) {
                            *x = None
                        }
                    })
                    .or_insert(Some(name));
            };
            unsafe {
                table::<MIB_TCPROW_OWNER_PID>(true, 2, |r| {
                    add(6, false, r.dwLocalPort, r.dwOwningPid)
                });
                table::<MIB_TCP6ROW_OWNER_PID>(true, 23, |r| {
                    add(6, true, r.dwLocalPort, r.dwOwningPid)
                });
                table::<MIB_UDPROW_OWNER_PID>(false, 2, |r| {
                    add(17, false, r.dwLocalPort, r.dwOwningPid)
                });
                table::<MIB_UDP6ROW_OWNER_PID>(false, 23, |r| {
                    add(17, true, r.dwLocalPort, r.dwOwningPid)
                });
            }
            let mut o = self.owners.lock().unwrap();
            o.ports = fresh.ports;
            o.active = fresh.active;
            o.flows
                .retain(|_, (_, _, t)| t.elapsed() < Duration::from_secs(3600));
        }
        let o = self.owners.lock().unwrap();
        snap.active = o.active.clone();
        snap.driver = self.workers[1].as_ref().is_some_and(Worker::alive);
        snap.apps = o
            .totals
            .iter()
            .map(|(n, b)| (n.to_string(), *b))
            .collect::<Counters>();
    }
}
// All four OWNER_PID row types have DWORD alignment and a DWORD count prefix.
unsafe fn table<T>(tcp: bool, family: u32, mut callback: impl FnMut(&T)) {
    let read = |b, n| {
        if tcp {
            GetExtendedTcpTable(b, n, 0, family, TCP_TABLE_OWNER_PID_ALL, 0)
        } else {
            GetExtendedUdpTable(b, n, 0, family, UDP_TABLE_OWNER_PID, 0)
        }
    };
    let mut n = 0;
    if read(null_mut(), &mut n) != ERROR_INSUFFICIENT_BUFFER {
        return;
    }
    let mut data = vec![0u32; (n as usize).div_ceil(4)];
    if read(data.as_mut_ptr().cast(), &mut n) != 0 || n < 4 {
        return;
    }
    let count = (data[0] as usize).min((data.len() - 1) * 4 / size_of::<T>());
    for row in std::slice::from_raw_parts(data.as_ptr().add(1).cast::<T>(), count) {
        callback(row)
    }
}
