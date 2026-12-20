//! Mirror only complete, enabled Traffic Limit firewall pairs. Each EXE
//! gets an isolated dynamic WFP session scoped to its exact ALE app ID.
use std::{
    collections::BTreeMap,
    ptr::{null, null_mut},
    sync::{mpsc, Arc, Mutex},
    thread::{self, JoinHandle},
    time::Duration,
};
use traffic_limit::{
    block::{reconcile, Report},
    rules,
};
use windows_sys::{
    core::GUID,
    Win32::{
        Foundation::HANDLE,
        NetworkManagement::WindowsFilteringPlatform::*,
        System::{Com::CoCreateGuid, Rpc::RPC_C_AUTHN_WINNT},
    },
};

const LAYERS: [GUID; 4] = [
    FWPM_LAYER_ALE_AUTH_CONNECT_V4,
    FWPM_LAYER_ALE_AUTH_CONNECT_V6,
    FWPM_LAYER_ALE_AUTH_RECV_ACCEPT_V4,
    FWPM_LAYER_ALE_AUTH_RECV_ACCEPT_V6,
];
fn same(a: GUID, b: GUID) -> bool {
    a.data1 == b.data1 && a.data2 == b.data2 && a.data3 == b.data3 && a.data4 == b.data4
}
fn check(stage: &str, code: u32) -> Result<(), String> {
    if code == 0 {
        Ok(())
    } else {
        Err(format!("WFP {stage} 0x{code:08X}"))
    }
}

struct Owned<T>(*mut T);
impl<T> Drop for Owned<T> {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { FwpmFreeMemory0((&mut self.0 as *mut *mut T).cast()) }
        }
    }
}
struct Session {
    engine: HANDLE,
    sublayer: GUID,
    ids: [u64; 4],
    app: Owned<FWP_BYTE_BLOB>,
}
impl Drop for Session {
    fn drop(&mut self) {
        // Ending a dynamic session also aborts any uncommitted transaction.
        unsafe {
            FwpmEngineClose0(self.engine);
        }
    }
}
impl Session {
    fn install(path: &str) -> Result<Self, String> {
        let file: Vec<_> = path.encode_utf16().chain([0]).collect();
        let mut name: Vec<_> = "Traffic Limit / App block"
            .encode_utf16()
            .chain([0])
            .collect();
        let display = FWPM_DISPLAY_DATA0 {
            name: name.as_mut_ptr(),
            description: null_mut(),
        };
        let mut app = Owned(null_mut());
        unsafe {
            check(
                "AppId",
                FwpmGetAppIdFromFileName0(file.as_ptr(), &mut app.0),
            )?;
            if app.0.is_null() || (*app.0).size <= 2 || (*app.0).data.is_null() {
                return Err("WFP не определила EXE".into());
            }
            let mut sublayer = GUID::default();
            check("GUID", CoCreateGuid(&mut sublayer) as u32)?;
            let settings = FWPM_SESSION0 {
                flags: FWPM_SESSION_FLAG_DYNAMIC,
                displayData: display,
                txnWaitTimeoutInMSec: 2000,
                ..Default::default()
            };
            let mut engine = null_mut();
            check(
                "Open",
                FwpmEngineOpen0(null(), RPC_C_AUTHN_WINNT, null(), &settings, &mut engine),
            )?;
            let mut s = Self {
                engine,
                sublayer,
                app,
                ids: [0; 4],
            };
            check("Begin", FwpmTransactionBegin0(engine, 0))?;
            let layer = FWPM_SUBLAYER0 {
                subLayerKey: sublayer,
                displayData: display,
                weight: 0x8000,
                ..Default::default()
            };
            check("Sublayer", FwpmSubLayerAdd0(engine, &layer, null_mut()))?;
            let mut condition = FWPM_FILTER_CONDITION0 {
                fieldKey: FWPM_CONDITION_ALE_APP_ID,
                matchType: FWP_MATCH_EQUAL,
                conditionValue: FWP_CONDITION_VALUE0 {
                    r#type: FWP_BYTE_BLOB_TYPE,
                    Anonymous: FWP_CONDITION_VALUE0_0 { byteBlob: s.app.0 },
                },
            };
            for (layer, id) in LAYERS.iter().zip(&mut s.ids) {
                let filter = FWPM_FILTER0 {
                    displayData: display,
                    layerKey: *layer,
                    subLayerKey: sublayer,
                    action: FWPM_ACTION0 {
                        r#type: FWP_ACTION_BLOCK,
                        ..Default::default()
                    },
                    numFilterConditions: 1,
                    filterCondition: &mut condition,
                    ..Default::default()
                };
                check("Add", FwpmFilterAdd0(engine, &filter, null_mut(), id))?;
            }
            check("Commit", FwpmTransactionCommit0(engine))?;
            Ok(s)
        }
    }

    fn verified(&self) -> bool {
        // A successful Add alone is not confirmation. Read back the committed
        // rule, including the single condition and its actual binary app ID.
        LAYERS.iter().zip(self.ids).all(|(layer, id)| unsafe {
            let mut result = Owned(null_mut());
            if FwpmFilterGetById0(self.engine, id, &mut result.0) != 0 {
                return false;
            }
            let Some(filter) = result.0.as_ref() else {
                return false;
            };
            if !same(filter.layerKey, *layer)
                || !same(filter.subLayerKey, self.sublayer)
                || filter.action.r#type != FWP_ACTION_BLOCK
                || filter.flags & FWPM_FILTER_FLAG_DISABLED != 0
                || filter.numFilterConditions != 1
            {
                return false;
            }
            let Some(c) = filter.filterCondition.as_ref() else {
                return false;
            };
            if !same(c.fieldKey, FWPM_CONDITION_ALE_APP_ID)
                || c.matchType != FWP_MATCH_EQUAL
                || c.conditionValue.r#type != FWP_BYTE_BLOB_TYPE
            {
                return false;
            }
            let Some(blob) = c.conditionValue.Anonymous.byteBlob.as_ref() else {
                return false;
            };
            let app = &*self.app.0;
            blob.size == app.size
                && !blob.data.is_null()
                && std::slice::from_raw_parts(blob.data, blob.size as usize)
                    == std::slice::from_raw_parts(app.data, app.size as usize)
        })
    }
}

fn read_pairs() -> Result<rules::Blocks, String> {
    let error = |e: windows::core::Error| format!("Брандмауэр 0x{:08X}", e.code().0);
    unsafe {
        let policy = rules::policy().map_err(error)?;
        let pairs = rules::list(&policy.Rules().map_err(error)?).map_err(error)?;
        if !pairs.is_empty() && !rules::enabled(&policy).map_err(error)? {
            return Err("Проверьте активные профили и политику брандмауэра Windows".into());
        }
        Ok(pairs)
    }
}

/// All COM and WFP objects stay on this worker. IPC can only request a
/// re-read of firewall state. It cannot provide a path or a filter.
pub struct Guard {
    wake: Option<mpsc::SyncSender<()>>,
    report: Arc<Mutex<Option<Report>>>,
    worker: Option<JoinHandle<()>>,
}
impl Guard {
    pub fn start() -> Self {
        let (wake, rx) = mpsc::sync_channel(1);
        let report = Arc::new(Mutex::new(None));
        let shared = report.clone();
        let worker = thread::spawn(move || {
            let apartment = rules::Apartment::open();
            let mut sessions = BTreeMap::new();
            loop {
                let pairs = if apartment.is_ok() {
                    read_pairs()
                } else {
                    Err("Ошибка инициализации COM".into())
                };
                let status = match pairs {
                    Ok(pairs) => {
                        reconcile(&mut sessions, &pairs, Session::verified, Session::install)
                    }
                    Err(error) => {
                        sessions.clear();
                        Report {
                            error: Some(error),
                            ..Default::default()
                        }
                    }
                };
                *shared.lock().unwrap() = Some(status);
                // Coalesce bursts of UI refreshes and poll for external changes.
                thread::sleep(Duration::from_millis(300));
                if matches!(
                    rx.recv_timeout(Duration::from_secs(15)),
                    Err(mpsc::RecvTimeoutError::Disconnected)
                ) {
                    break;
                }
            }
        });
        Self {
            wake: Some(wake),
            report,
            worker: Some(worker),
        }
    }
    pub fn refresh(&self) {
        if let Some(tx) = &self.wake {
            let _ = tx.try_send(());
        }
    }
    pub fn status(&self) -> Option<Report> {
        self.report.lock().unwrap().clone()
    }
}
impl Drop for Guard {
    fn drop(&mut self) {
        drop(self.wake.take());
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

// Opt in only on a Windows test host. The test binary blocks its own sockets
// to loopback temporarily, without modifying persistent firewall rules.
#[cfg(test)]
#[test]
#[ignore = "requires an elevated Windows test process and the BFE service"]
fn local_wfp_roundtrip() {
    use std::net::{TcpListener, TcpStream};
    let _apartment = rules::Apartment::open().unwrap();
    let listeners = [
        TcpListener::bind("127.0.0.1:0").unwrap(),
        TcpListener::bind("[::1]:0").unwrap(),
    ];
    let connect = |l: &TcpListener| {
        TcpStream::connect_timeout(&l.local_addr().unwrap(), Duration::from_secs(2))
    };
    for listener in &listeners {
        connect(listener).unwrap();
    }
    let path = std::env::current_exe().unwrap();
    let session = Session::install(path.to_str().unwrap()).unwrap();
    assert!(session.verified());
    for listener in &listeners {
        assert!(connect(listener).is_err());
    }
    drop(session);
    for listener in &listeners {
        connect(listener).unwrap();
    }
}
