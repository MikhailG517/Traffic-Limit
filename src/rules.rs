//! Read Traffic Limit rules only. Mutations stay in the UAC desktop helper.
use crate::block::owned;
use std::collections::BTreeMap;
use windows::{
    core::{Interface, Result},
    Win32::{
        Foundation::VARIANT_TRUE,
        NetworkManagement::WindowsFirewall::*,
        System::{Com::*, Ole::IEnumVARIANT, Variant::VARIANT},
    },
};

pub struct Apartment;
impl Apartment {
    pub fn open() -> Result<Self> {
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? }
        Ok(Self)
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}

/// # Safety
/// The caller must initialize COM on this thread for the lifetime of the interfaces.
pub unsafe fn policy() -> Result<INetFwPolicy2> {
    CoCreateInstance(&NetFwPolicy2, None, CLSCTX_INPROC_SERVER)
}
pub type Blocks = BTreeMap<String, [bool; 2]>;

// Enumerate on demand, never on a sampling tick. Discover partial pairs too,
// so users can remove them even after an interrupted update or a file move.
/// # Safety
/// The caller must initialize COM on this thread for the lifetime of the interfaces.
pub unsafe fn list(rules: &INetFwRules) -> Result<Blocks> {
    let iter: IEnumVARIANT = rules._NewEnum()?.cast()?;
    let mut found = Blocks::new();
    loop {
        let mut item = [VARIANT::default()];
        let mut n = 0;
        iter.Next(&mut item, &mut n).ok()?;
        if n == 0 {
            break;
        }
        let rule: INetFwRule = IDispatch::try_from(&item[0])?.cast()?;
        let name = rule.Name()?.to_string();
        if !name.starts_with("Traffic Limit [") {
            continue;
        }
        let path = rule.ApplicationName()?.to_string();
        let out = name.ends_with(" OUT");
        if owned(&path, out, &name, &rule.Description()?.to_string()) {
            found.entry(path).or_default()[out as usize] = active(&rule, out)?;
        }
    }
    Ok(found)
}
pub fn direction(out: bool) -> NET_FW_RULE_DIRECTION {
    if out {
        NET_FW_RULE_DIR_OUT
    } else {
        NET_FW_RULE_DIR_IN
    }
}
/// # Safety
/// The caller must initialize COM on this thread for the lifetime of the interfaces.
pub unsafe fn active(r: &INetFwRule, out: bool) -> Result<bool> {
    Ok(r.Enabled()? == VARIANT_TRUE
        && r.Action()? == NET_FW_ACTION_BLOCK
        && r.Direction()? == direction(out)
        && r.Protocol()? == NET_FW_IP_PROTOCOL_ANY.0
        && r.Profiles()? & 7 == 7
        // Do not widen a pair that was manually scoped to specific hosts.
        && matches!(r.LocalAddresses()?.to_string().as_str(), "" | "*")
        && matches!(r.RemoteAddresses()?.to_string().as_str(), "" | "*"))
}

/// # Safety
/// The caller must initialize COM on this thread for the lifetime of the interfaces.
pub unsafe fn enabled(policy: &INetFwPolicy2) -> Result<bool> {
    if policy.LocalPolicyModifyState()? != NET_FW_MODIFY_STATE_OK {
        return Ok(false);
    }
    let profiles = policy.CurrentProfileTypes()?;
    for profile in [
        NET_FW_PROFILE2_DOMAIN,
        NET_FW_PROFILE2_PRIVATE,
        NET_FW_PROFILE2_PUBLIC,
    ] {
        if profiles & profile.0 != 0 && policy.get_FirewallEnabled(profile)? != VARIANT_TRUE {
            return Ok(false);
        }
    }
    Ok(true)
}
