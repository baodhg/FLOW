import type { ReactNode } from "react";
import { Button, CloseIcon, IconButton, TrashIcon } from "../kit";
import { t } from "../language";

export function Question({ label = t("discard"), icon = <TrashIcon />, onYes, onNo }: { label?: string; icon?: ReactNode; onYes: () => void; onNo: () => void }) {
  return (
    <span className="lc-question" role="group" aria-label={`${label}?`} onClick={(event) => event.stopPropagation()}>
      <Button variant="danger" icon={icon} autoFocus onClick={onYes}>{label}</Button>
      <IconButton label={t("keep")} onClick={onNo}><CloseIcon /></IconButton>
    </span>
  );
}
