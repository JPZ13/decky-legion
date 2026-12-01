# Thin shim: Decky loads plugin backends as Python. All hardware logic lives
# in the Rust binary bin/legion-ctl, which accepts only fixed commands.
import asyncio
import json
import os

import decky

BINARY = os.path.join(decky.DECKY_PLUGIN_DIR, "bin", "legion-ctl")


async def run(*command):
    process = await asyncio.create_subprocess_exec(
        BINARY,
        "--state-dir",
        decky.DECKY_PLUGIN_SETTINGS_DIR,
        *command,
        stdout=asyncio.subprocess.PIPE,
        stderr=asyncio.subprocess.PIPE,
    )
    stdout, stderr = await asyncio.wait_for(process.communicate(), timeout=10)
    if process.returncode != 0:
        raise RuntimeError(stderr.decode().strip())
    return json.loads(stdout)


class Plugin:
    async def get_charge_limit(self):
        return await run("charge-limit", "get")

    async def set_charge_limit(self, enabled: bool):
        return await run("charge-limit", "on" if enabled else "off")

    async def _main(self):
        try:
            await run("restore")
        except Exception as err:
            decky.logger.error(f"restore failed: {err}")
