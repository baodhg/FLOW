import { useEffect, useRef, useState } from "react";
import { failureReason } from "../core";
import { nearestKey } from "../localChanges";
import type { DiffSource } from "../sessionDiff";
import { ChangeDialog } from "./ChangeDialog";
import type { ChangeView } from "./ChangeDialog";
import { ownChanges } from "./ownChanges";
import { useLocalChanges } from "./useLocalChanges";

interface Props extends ChangeView {
  source: DiffSource;
  guessed: string[];
  onClose: () => void;
}

export function SessionCommit({ source, guessed, onClose, modelServer, ...view }: Props) {
  const state = useLocalChanges(source.worktree, source.path, undefined, undefined, modelServer);
  const [opened, setOpened] = useState<string>();
  const [left, setLeft] = useState<string[]>([]);
  const [notice, setNotice] = useState<{ text: string; isError?: boolean }>();
  const started = useRef(false);
  const { data } = state;
  useEffect(() => {
    if (!data || started.current) return;
    started.current = true;
    const { id, isTracked, name } = source;
    if (!isTracked) return setNotice({ text: `${name} #${id} không báo dòng đã sửa, chọn tệp để stage` });
    const prepare = async () => {
      const { picks, left } = await ownChanges(source, data.unstaged, guessed);
      setLeft(left);
      if (picks.length === 0) setNotice({ text: `Không còn dòng chưa stage của ${name} #${id}` });
      if (picks.length > 0) await state.stage(picks);
    };
    prepare().catch((error) => setNotice({ text: failureReason(error), isError: true }));
  }, [data]);
  const staged = nearestKey(state.entries, "staged", 0);
  return <ChangeDialog {...view} state={state} opened={opened ?? staged} onOpen={setOpened} onClose={onClose} left={left}
    notice={notice && <p className={notice.isError ? "lc-problem" : "lc-empty"} role={notice.isError ? "alert" : "status"}>{notice.text}</p>} />;
}
