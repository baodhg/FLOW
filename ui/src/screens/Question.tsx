import type { ReactNode } from "react";
import { Button, CloseIcon, IconButton, TrashIcon } from "../kit";

export function Question({ label = "Bỏ", icon = <TrashIcon />, onYes, onNo }: { label?: string; icon?: ReactNode; onYes: () => void; onNo: () => void }) {
  return (
    <span className="lc-question" role="group" aria-label={`${label}?`} onClick={(event) => event.stopPropagation()}>
      <Button variant="danger" icon={icon} autoFocus onClick={onYes}>{label}</Button>
      <IconButton label="Giữ lại" onClick={onNo}><CloseIcon /></IconButton>
    </span>
  );
}
