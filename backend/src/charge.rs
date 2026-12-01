use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

// Lenovo's firmware charge limit stops charging at 80%. It is on or off, with
// no other levels. Feature ID and WMI method come from hhd-dev/hhd.
const ACPI_METHOD: &str = r"\_SB.GZFD.WMAE";
const ACPI_FEATURE_CHARGE_LIMIT: u32 = 0x0301_0001;
const ACPI_GET: u8 = 0x11;
const ACPI_SET: u8 = 0x12;

// DMI product name of the first Legion Go. The WMI feature IDs are
// model specific, so the ACPI backend refuses to run on anything else.
const LEGION_GO_PRODUCT: &str = "83E1";

const STANDARD: &str = "Standard";
const LONG_LIFE: &str = "Long_Life";

/// Paths to the kernel interfaces. Tests point these at a temporary directory.
pub struct Host {
    pub power_supply_dir: PathBuf,
    pub acpi_call: PathBuf,
    pub dmi_product_name: PathBuf,
}

impl Host {
    pub fn system() -> Self {
        Host {
            power_supply_dir: PathBuf::from("/sys/class/power_supply"),
            acpi_call: PathBuf::from("/proc/acpi/call"),
            dmi_product_name: PathBuf::from("/sys/class/dmi/id/product_name"),
        }
    }
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Backend {
    Sysfs,
    AcpiCall,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Status {
    pub enabled: bool,
    pub backend: Backend,
}

enum Interface {
    ChargeTypes(PathBuf),
    AcpiCall(PathBuf),
}

pub fn status(host: &Host) -> Result<Status, String> {
    match find_interface(host)? {
        Interface::ChargeTypes(path) => {
            let enabled = read_charge_types(&path)?;
            Ok(Status { enabled, backend: Backend::Sysfs })
        }
        Interface::AcpiCall(path) => {
            let reply = acpi_call(&path, &acpi_get_command())?;
            let enabled = parse_acpi_reply(&reply)? != 0;
            Ok(Status { enabled, backend: Backend::AcpiCall })
        }
    }
}

/// Sets the limit, then reads it back. acpi_call reports a failed set only
/// in its reply text, so the read-back is the check that the write worked.
pub fn set(host: &Host, enabled: bool) -> Result<Status, String> {
    match find_interface(host)? {
        Interface::ChargeTypes(path) => write_charge_types(&path, enabled)?,
        Interface::AcpiCall(path) => {
            acpi_call(&path, &acpi_set_command(enabled))?;
        }
    }
    let status = status(host)?;
    if status.enabled != enabled {
        return Err(format!(
            "firmware still reports the limit {} after the write",
            if status.enabled { "on" } else { "off" }
        ));
    }
    Ok(status)
}

fn find_interface(host: &Host) -> Result<Interface, String> {
    if let Some(path) = find_charge_types(&host.power_supply_dir) {
        return Ok(Interface::ChargeTypes(path));
    }

    let product = fs::read_to_string(&host.dmi_product_name).unwrap_or_default();
    if product.trim() != LEGION_GO_PRODUCT {
        return Err(format!(
            "no charge_types interface, and the ACPI fallback only supports Legion Go {LEGION_GO_PRODUCT} (this is '{}')",
            product.trim()
        ));
    }
    if !host.acpi_call.exists() {
        return Err(format!(
            "no charge_types interface, and {} is missing. Load the acpi_call module.",
            host.acpi_call.display()
        ));
    }
    Ok(Interface::AcpiCall(host.acpi_call.clone()))
}

fn find_charge_types(power_supply_dir: &Path) -> Option<PathBuf> {
    let supplies = fs::read_dir(power_supply_dir).ok()?;
    for supply in supplies.flatten() {
        let path = supply.path().join("charge_types");
        let Ok(raw) = fs::read_to_string(&path) else {
            continue;
        };
        let offered: Vec<&str> = raw
            .split_whitespace()
            .map(|value| value.trim_matches(['[', ']']))
            .collect();
        if offered.contains(&STANDARD) && offered.contains(&LONG_LIFE) {
            return Some(path);
        }
    }
    None
}

fn read_charge_types(path: &Path) -> Result<bool, String> {
    let raw = fs::read_to_string(path).map_err(|err| format!("read {}: {err}", path.display()))?;
    match active_charge_type(&raw) {
        Some(LONG_LIFE) => Ok(true),
        Some(STANDARD) => Ok(false),
        _ => Err(format!("unexpected charge_types value '{}'", raw.trim())),
    }
}

// The kernel marks the active charge type with brackets: "[Standard] Long_Life".
fn active_charge_type(raw: &str) -> Option<&str> {
    raw.split_whitespace()
        .find(|value| value.starts_with('[') && value.ends_with(']'))
        .map(|value| value.trim_matches(['[', ']']))
}

fn write_charge_types(path: &Path, enabled: bool) -> Result<(), String> {
    let value = if enabled { LONG_LIFE } else { STANDARD };
    fs::write(path, value).map_err(|err| format!("write {}: {err}", path.display()))
}

fn acpi_get_command() -> String {
    let feature = ACPI_FEATURE_CHARGE_LIMIT.to_le_bytes();
    format!("{ACPI_METHOD} 0x00 0x{ACPI_GET:02x} b{}", hex(&feature))
}

fn acpi_set_command(enabled: bool) -> String {
    let mut payload = ACPI_FEATURE_CHARGE_LIMIT.to_le_bytes().to_vec();
    payload.extend_from_slice(&u32::from(enabled).to_le_bytes());
    format!("{ACPI_METHOD} 0x00 0x{ACPI_SET:02x} b{}", hex(&payload))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

// acpi_call answers each write on the next read of the same file.
fn acpi_call(path: &Path, command: &str) -> Result<String, String> {
    fs::write(path, command).map_err(|err| format!("write {}: {err}", path.display()))?;
    fs::read_to_string(path).map_err(|err| format!("read {}: {err}", path.display()))
}

// An integer reply looks like "0x1\0". Anything else is an error string from
// acpi_call, such as "Error: AE_NOT_FOUND".
fn parse_acpi_reply(reply: &str) -> Result<u64, String> {
    let value = reply.trim_end_matches(['\0', '\n']).trim();
    let digits = value
        .strip_prefix("0x")
        .ok_or_else(|| format!("unexpected acpi_call reply '{value}'"))?;
    u64::from_str_radix(digits, 16).map_err(|_| format!("unexpected acpi_call reply '{value}'"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_host(name: &str) -> Host {
        let root = std::env::temp_dir().join(format!("legion-ctl-test-{name}"));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("power_supply")).unwrap();
        Host {
            power_supply_dir: root.join("power_supply"),
            acpi_call: root.join("acpi_call"),
            dmi_product_name: root.join("product_name"),
        }
    }

    fn add_battery(host: &Host, charge_types: &str) -> PathBuf {
        let battery = host.power_supply_dir.join("BAT0");
        fs::create_dir_all(&battery).unwrap();
        let path = battery.join("charge_types");
        fs::write(&path, charge_types).unwrap();
        path
    }

    #[test]
    fn sysfs_reports_active_type() {
        let host = temp_host("sysfs-status");
        add_battery(&host, "Standard [Long_Life]\n");

        let status = status(&host).unwrap();

        assert_eq!(status, Status { enabled: true, backend: Backend::Sysfs });
    }

    #[test]
    fn sysfs_write_uses_kernel_names() {
        let host = temp_host("sysfs-write");
        let path = add_battery(&host, "[Standard] Long_Life\n");

        write_charge_types(&path, true).unwrap();

        assert_eq!(fs::read_to_string(&path).unwrap(), "Long_Life");
    }

    #[test]
    fn sysfs_ignores_supplies_without_long_life() {
        let host = temp_host("sysfs-other");
        add_battery(&host, "[Standard] Fast\n");
        fs::write(&host.dmi_product_name, "83E1\n").unwrap();

        let err = find_interface(&host).err().unwrap();

        assert!(err.contains("acpi_call"), "{err}");
    }

    #[test]
    fn acpi_refuses_other_models() {
        let host = temp_host("acpi-model");
        fs::write(&host.dmi_product_name, "83L3\n").unwrap();
        fs::write(&host.acpi_call, "").unwrap();

        let err = find_interface(&host).err().unwrap();

        assert!(err.contains("83L3"), "{err}");
    }

    #[test]
    fn acpi_commands_match_hhd() {
        assert_eq!(acpi_get_command(), r"\_SB.GZFD.WMAE 0x00 0x11 b01000103");
        assert_eq!(acpi_set_command(true), r"\_SB.GZFD.WMAE 0x00 0x12 b0100010301000000");
        assert_eq!(acpi_set_command(false), r"\_SB.GZFD.WMAE 0x00 0x12 b0100010300000000");
    }

    #[test]
    fn acpi_reply_parsing() {
        assert_eq!(parse_acpi_reply("0x1\0"), Ok(1));
        assert_eq!(parse_acpi_reply("0x0\0"), Ok(0));
        assert!(parse_acpi_reply("Error: AE_NOT_FOUND\0").is_err());
        assert!(parse_acpi_reply("not called\0").is_err());
    }
}
