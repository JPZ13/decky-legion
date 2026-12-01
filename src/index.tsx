import { PanelSection, PanelSectionRow, ToggleField, staticClasses } from "@decky/ui";
import { callable, definePlugin } from "@decky/api";
import { useEffect, useState } from "react";
import { FaBatteryThreeQuarters } from "react-icons/fa";

type ChargeLimit = {
  enabled: boolean;
  backend: "sysfs" | "acpi_call";
};

const getChargeLimit = callable<[], ChargeLimit>("get_charge_limit");
const setChargeLimit = callable<[enabled: boolean], ChargeLimit>("set_charge_limit");

function Content() {
  const [status, setStatus] = useState<ChargeLimit>();
  const [error, setError] = useState<string>();
  const [busy, setBusy] = useState(false);

  async function load(request: Promise<ChargeLimit>) {
    setBusy(true);
    try {
      setStatus(await request);
      setError(undefined);
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  }

  useEffect(() => {
    load(getChargeLimit());
  }, []);

  const description = error ?? (status ? `Firmware reports: limit ${status.enabled ? "on" : "off"} (${status.backend})` : "Reading…");

  return (
    <PanelSection title="Battery">
      <PanelSectionRow>
        <ToggleField
          label="Limit charge to 80%"
          description={description}
          checked={status?.enabled ?? false}
          disabled={busy || status === undefined}
          onChange={(enabled) => load(setChargeLimit(enabled))}
        />
      </PanelSectionRow>
    </PanelSection>
  );
}

export default definePlugin(() => ({
  name: "Legion Controls",
  titleView: <div className={staticClasses.Title}>Legion Controls</div>,
  content: <Content />,
  icon: <FaBatteryThreeQuarters />,
}));
