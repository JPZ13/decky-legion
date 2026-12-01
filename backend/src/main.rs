// legion-ctl runs as root under Decky. It accepts only the fixed commands
// below, never a raw ACPI string or a path to write.
mod charge;

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use charge::Host;

const USAGE: &str = "usage: legion-ctl --state-dir <dir> (charge-limit (get|on|off) | restore)";
const CHARGE_LIMIT_STATE: &str = "charge-limit";

enum Command {
    Get,
    Set(bool),
    Restore,
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = parse(&args).and_then(|(state_dir, command)| run(&Host::system(), &state_dir, command));
    match result {
        Ok(json) => {
            println!("{json}");
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("{err}");
            ExitCode::FAILURE
        }
    }
}

fn parse(args: &[String]) -> Result<(PathBuf, Command), String> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let (state_dir, rest) = match args.as_slice() {
        ["--state-dir", dir, rest @ ..] => (PathBuf::from(dir), rest),
        _ => return Err(USAGE.to_string()),
    };
    let command = match rest {
        ["charge-limit", "get"] => Command::Get,
        ["charge-limit", "on"] => Command::Set(true),
        ["charge-limit", "off"] => Command::Set(false),
        ["restore"] => Command::Restore,
        _ => return Err(USAGE.to_string()),
    };
    Ok((state_dir, command))
}

fn run(host: &Host, state_dir: &Path, command: Command) -> Result<String, String> {
    let status = match command {
        Command::Get => Some(charge::status(host)?),
        Command::Set(enabled) => {
            let status = charge::set(host, enabled)?;
            save_charge_limit(state_dir, enabled)?;
            Some(status)
        }
        Command::Restore => match load_charge_limit(state_dir) {
            Some(enabled) => Some(charge::set(host, enabled)?),
            None => None,
        },
    };
    serde_json::to_string(&status).map_err(|err| err.to_string())
}

// The saved choice lets restore apply it again at boot, in case the
// firmware resets the limit.
fn save_charge_limit(state_dir: &Path, enabled: bool) -> Result<(), String> {
    let value = if enabled { "on" } else { "off" };
    fs::create_dir_all(state_dir).map_err(|err| format!("create {}: {err}", state_dir.display()))?;
    let path = state_dir.join(CHARGE_LIMIT_STATE);
    write_without_following_links(&path, value)
}

// The deck user owns the settings dir and this binary runs as root. A plain
// write would follow a symlink planted there; create_new and rename do not.
fn write_without_following_links(path: &Path, value: &str) -> Result<(), String> {
    let temp = path.with_extension("tmp");
    let _ = fs::remove_file(&temp);
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)
        .map_err(|err| format!("create {}: {err}", temp.display()))?;
    file.write_all(value.as_bytes())
        .map_err(|err| format!("write {}: {err}", temp.display()))?;
    fs::rename(&temp, path).map_err(|err| format!("rename to {}: {err}", path.display()))
}

fn load_charge_limit(state_dir: &Path) -> Option<bool> {
    let saved = fs::read_to_string(state_dir.join(CHARGE_LIMIT_STATE)).ok()?;
    match saved.trim() {
        "on" => Some(true),
        "off" => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_replaces_a_planted_symlink() {
        let dir = std::env::temp_dir().join("legion-ctl-test-symlink");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let target = dir.join("root-owned-file");
        fs::write(&target, "original").unwrap();
        std::os::unix::fs::symlink(&target, dir.join(CHARGE_LIMIT_STATE)).unwrap();

        save_charge_limit(&dir, true).unwrap();

        assert_eq!(fs::read_to_string(&target).unwrap(), "original");
        assert_eq!(load_charge_limit(&dir), Some(true));
    }
}
