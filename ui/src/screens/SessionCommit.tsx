import { useEffect, useRef, useState } from "react";
import { failureReason, readSessionDiff } from "../core";
import { nearestKey, ownPicks } from "../localChanges";
import type { AuthoredPath } from "../localChanges";
import type { DiffSource } from "../sessionDiff";
import { ChangeDialog } from "./ChangeDialog";
import type { ChangeView } from "./ChangeDialog";
import { toReviewFile } from "./reviewFile";
import { useLocalChanges } from "./useLocalChanges";

interface Props extends ChangeView {
  source: DiffSource;
  guessed: string[];
  onClose: () => void;
}

async function authoredBy(id: number, worktree: string): Promise<AuthoredPath[]> {
  const { files } = await readSessionDiff(id, worktree);
  return files.map(({ path, added, removed, added_total, removed_total, problem }) => ({ id, path, added, removed, isPartial: problem !== null || added.length < added_total || removed.length < removed_total }));
}

export function SessionCommit({ source, guessed, onClose, modelServer, ...view }: Props) {
  const state = useLocalChanges(source.worktree, source.path, undefined, undefined, modelServer);
  const [opened, setOpened] = useState<string>();
  const [notice, setNotice] = useState<{ text: string; tip?: string }>();
  const started = useRef(false);
  const { data } = state;
  useEffect(() => {
    if (!data || started.current) return;
    started.current = true;
    const { id, worktree, isTracked, name } = source;
    if (!isTracked) return setNotice({ text: `${name} #${id} không báo dòng đã sửa, chọn tệp để stage` });
    const peers = source.peers.filter((peer) => peer.isTracked && peer.id !== id);
    const prepare = async () => {
      const authored = (await Promise.all([id, ...peers.map((peer) => peer.id)].map((peer) => authoredBy(peer, worktree)))).flat();
      const { picks, left } = ownPicks(id, data.unstaged.files.map((file) => toReviewFile(file)), authored, guessed);
      if (left.length > 0) setNotice({ text: `${left.length} tệp còn dòng chưa rõ tác giả hoặc đã che, không stage`, tip: left.join("\n") });
      else if (picks.length === 0) setNotice({ text: `Không còn dòng chưa stage của ${name} #${id}` });
      if (picks.length > 0) await state.stage(picks);
    };
    prepare().catch((error) => setNotice({ text: failureReason(error) }));
  }, [data]);
  const staged = nearestKey(state.entries, "staged", 0);
  return <ChangeDialog {...view} state={state} opened={opened ?? staged} onOpen={setOpened} onClose={onClose}
    notice={notice && <p className="lc-notice" role="status" data-tip={notice.tip}>{notice.text}</p>} />;
}
