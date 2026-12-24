import { useId, useLayoutEffect, useRef, useState } from "react";
import type { KeyboardEvent } from "react";
import { createPortal, flushSync } from "react-dom";
import type { WorktreeChoice } from "../core";
import { count } from "../format";
import { BranchIcon, ChevronDownIcon, useMorph } from "../kit";

export const branchName = (choice: WorktreeChoice) => choice.branch ?? "Không gắn nhánh";
const isOpenable = (choice: WorktreeChoice) => choice.id !== null;

interface WorktreePickerProps {
  choices: WorktreeChoice[];
  current: WorktreeChoice | undefined;
  onChoose: (id: string) => void;
}

export function WorktreePicker({ choices, current, onChoose }: WorktreePickerProps) {
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(0);
  const [anchor, setAnchor] = useState({ left: 0, top: 0, width: 0, height: 0, panel: 0 });
  const trigger = useRef<HTMLButtonElement>(null);
  const id = useId();
  const { panel, closing, grow, shrink } = useMorph<HTMLDivElement>(".rv-worktrees li");

  const show = () => {
    const rect = trigger.current!.getBoundingClientRect();
    const width = Math.min(Math.max(rect.width + 12, 420), innerWidth - rect.left - 2);
    setAnchor({ left: rect.left - 6, top: rect.top - 6, width: rect.width + 12, height: rect.height + 12, panel: width });
    closing.current = false;
    setActive(Math.max(0, current ? choices.indexOf(current) : 0));
    setOpen(true);
  };
  const hide = () =>
    shrink(anchor, () => {
      flushSync(() => setOpen(false));
      trigger.current?.focus();
    });
  const choose = (choice: WorktreeChoice | undefined) => {
    if (!choice?.id) return;
    onChoose(choice.id);
    hide();
  };

  useLayoutEffect(() => {
    if (!open) return;
    grow(anchor);
    panel.current?.querySelector("ul")?.focus();
  }, [open]);
  useLayoutEffect(() => {
    panel.current?.querySelector("[data-active]")?.scrollIntoView({ block: "nearest" });
  }, [active]);

  const onKeyDown = (event: KeyboardEvent) => {
    const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
    if (step !== undefined) setActive((active + step + choices.length) % choices.length);
    else if (event.key === "Enter" || event.key === " ") choose(choices[active]);
    else if (event.key === "Escape" || event.key === "Tab") hide();
    else return;
    event.preventDefault();
  };

  return (
    <>
      <button ref={trigger} type="button" className="fl-scope" aria-label={current ? `Worktree đang soát: ${branchName(current)}` : "Chọn worktree"} aria-haspopup="listbox" aria-expanded={open} onClick={show}>
        <BranchIcon />
        <b data-tip-overflow="">{current ? branchName(current) : "Chọn worktree"}</b>
        {current && <small data-tip-overflow=""><bdi dir="ltr">{current.path}</bdi></small>}
        <ChevronDownIcon />
      </button>
      {open &&
        createPortal(
          <div className="fl-palette-layer" onMouseDown={(event) => event.target === event.currentTarget && hide()}>
            <div ref={panel} className="fl-palette fl-scope-panel rv-worktrees" style={{ left: anchor.left, top: anchor.top, width: anchor.panel }}>
              <ul role="listbox" aria-label="Worktree" tabIndex={0} aria-activedescendant={`${id}-${active}`} onKeyDown={onKeyDown}>
                {choices.map((choice, index) => (
                  <li
                    key={choice.path}
                    id={`${id}-${index}`}
                    role="option"
                    aria-selected={choice === current}
                    aria-disabled={isOpenable(choice) ? undefined : true}
                    data-active={index === active || undefined}
                    onMouseMove={() => index !== active && setActive(index)}
                    onMouseDown={(event) => event.preventDefault()}
                    onClick={() => choose(choice)}
                  >
                    <BranchIcon />
                    <span className="fl-scope-name">
                      <b data-tip-overflow="">{branchName(choice)}</b>
                      <small data-tip-overflow="">{isOpenable(choice) ? choice.repository : `Ngoài thư mục đang mở hoặc không còn trên đĩa: ${choice.path}`}</small>
                    </span>
                    {isOpenable(choice) && <em>{choice.changed + choice.untracked > 0 ? `${count(choice.changed + choice.untracked)} tệp chưa commit` : "Đã commit hết"}</em>}
                  </li>
                ))}
              </ul>
            </div>
          </div>,
          trigger.current?.closest(".fl-root") ?? document.body,
        )}
    </>
  );
}
