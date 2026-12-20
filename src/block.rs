//! Identity and transaction logic shared by the Windows adapter and its tests.
pub const OWNER: &str = "Traffic Limit / Network block v1";

pub fn executable(name: &str) -> bool {
    name.len() > 4 && name.to_ascii_lowercase().ends_with(".exe") && literal(name)
}

fn literal(name: &str) -> bool {
    !name.chars().any(|c| {
        c.is_control()
            || r#"\/*?:"<>|%"#.contains(c)
            || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
    })
}

// Only literal local paths. Never pass shell syntax, wildcard filters,
// alternate streams, UNC paths or environment-variable references to a rule.
pub fn valid_path(path: &str) -> bool {
    let bytes = path.as_bytes();
    if !(3..=32000).contains(&bytes.len())
        || !bytes[0].is_ascii_alphabetic()
        || &bytes[1..3] != b":\\"
    {
        return false;
    }
    let mut parts = path[3..].rsplit('\\');
    executable(parts.next().unwrap_or_default())
        && parts.all(|part| !part.is_empty() && !part.ends_with(['.', ' ']) && literal(part))
}

pub fn same_name(path: &str, name: &str) -> bool {
    valid_path(path)
        && path
            .rsplit('\\')
            .next()
            .is_some_and(|s| s.to_lowercase() == name.to_lowercase())
}

// This stable identifier keeps the firewall rule name short. Never use the
// identifier alone to authorize deletion. Verify the owner and full path.
pub fn rule_name(path: &str, outgoing: bool) -> String {
    let id = path
        .to_lowercase()
        .bytes()
        .fold(0xcbf29ce484222325u64, |v, b| {
            (v ^ b as u64).wrapping_mul(0x100000001b3)
        });
    let side = if outgoing { "OUT" } else { "IN" };
    format!("Traffic Limit [{id:016X}] {side}")
}

pub fn owned(path: &str, outgoing: bool, name: &str, owner: &str) -> bool {
    valid_path(path) && owner == OWNER && name == rule_name(path, outgoing)
}

pub fn install_pair<E>(
    existing: [bool; 2],
    mut add: impl FnMut(bool) -> Result<(), E>,
    mut rollback: impl FnMut(bool),
) -> Result<(), E> {
    if !existing[0] {
        add(false)?;
    }
    if !existing[1] {
        if let Err(e) = add(true) {
            if !existing[0] {
                rollback(false);
            }
            return Err(e);
        }
    }
    Ok(())
}
