# Legion Controls

A [Decky Loader](https://decky.xyz) plugin for Lenovo Legion Go hardware settings on SteamOS.
It starts with one setting: the firmware's 80% battery charge limit.

## Why this project exists

On Windows, Lenovo's Legion Space app controls firmware settings such as the charge limit, fan curves, and the power LED.
SteamOS has no built-in controls for these.
[Handheld Daemon](https://github.com/hhd-dev/hhd) and several Decky plugins already cover much of this.
This project tries a narrower design for one use case: a Legion Go that stays docked as a living room machine, where the battery sits at full charge for weeks.

## Goals

- Keep the privileged code small. A Rust binary does all hardware work and accepts only a fixed list of commands. It never takes a raw ACPI call or a file path from the UI.
- Prefer kernel interfaces. The plugin uses the kernel's `charge_types` battery file when it exists. It falls back to `acpi_call` only on the first-generation Legion Go (`83E1`).
- Leave the operating system alone. The plugin does not unlock the system partition, install packages, or change the SteamOS updater.
- Ship releases from CI only. CI builds each release from a tagged commit and publishes a SHA-256 checksum with it. The plugin does not update itself.
- Add features one at a time, each as a new fixed command.

## Status

The charge limit is a toggle between off and 80%, because the firmware offers no other levels.
The plugin applies your saved choice again each time Decky loads it.
Other Legion Space features may follow.

## Requirements

- Decky Loader
- A first-generation Legion Go
- Either a kernel that exposes `charge_types` with `Long_Life`, or the `acpi_call` module, which you install yourself

## Install

1. Download `decky-legion.zip` and `decky-legion.zip.sha256` from the latest release.
2. Check the file with `sha256sum -c decky-legion.zip.sha256`.
3. In Decky, go to `Settings`, then `Developer`, then `Install plugin from ZIP file`.

## How it works

The UI in `src/` calls a short Python shim, `main.py`, because Decky loads plugin backends as Python.
The shim runs `bin/legion-ctl` with a fixed command and returns its JSON output.
`legion-ctl` lives in `backend/` and reads or writes the hardware.

## Building

[devenv](https://devenv.sh) provides the Rust and Node toolchains.

```bash
devenv shell -- ./scripts/package.sh
```

The script runs the tests and writes `out/decky-legion.zip`.

## Credits

The WMI method and feature ID for the charge limit come from [Handheld Daemon](https://github.com/hhd-dev/hhd).

## License

BSD 3-Clause. See `LICENSE`.
