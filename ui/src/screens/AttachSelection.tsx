import { useEffect, useState } from "react";
import { AttachLinesIcon, IconButton } from "../kit";
import { t } from "../language";

const MISSED_MS = 2500;

interface AttachSelectionProps<Selection> {
  disabled?: boolean;
  read: () => Selection | undefined;
  onAttach: (selection: Selection) => void;
}

export function AttachSelection<Selection>({ disabled, read, onAttach }: AttachSelectionProps<Selection>) {
  const [misses, setMisses] = useState(0);
  useEffect(() => {
    if (misses === 0) return;
    const timer = window.setTimeout(() => setMisses(0), MISSED_MS);
    return () => clearTimeout(timer);
  }, [misses]);

  const attach = () => {
    const selection = read();
    if (selection === undefined) return setMisses((count) => count + 1);
    setMisses(0);
    onAttach(selection);
  };

  return (
    <>
      {misses > 0 && <small className="aw-missed" role="alert">{t("noLinesSelected")}</small>}
      <IconButton label={t("assignTaskWithSelectedLines")} disabled={disabled} onMouseDown={(event) => event.preventDefault()} onClick={attach}>
        <AttachLinesIcon />
      </IconButton>
    </>
  );
}
