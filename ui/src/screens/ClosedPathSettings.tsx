import { useEffect, useRef, useState } from "react";
import { closePathToAgents, failureReason, openPathToAgents, readClosedPaths } from "../core";
import type { ClosedPaths } from "../core";
import { EyeOffIcon, SettingRow } from "../kit";
import { t } from "../language";
import { Chips, Field } from "./AgentSettings";

const shown = (path: string) => `~/${path}`;

export function ClosedPathSettings() {
  const [paths, setPaths] = useState<ClosedPaths>();
  const [problem, setProblem] = useState<string>();
  const isBusy = useRef(false);
  const use = async (request: () => Promise<ClosedPaths>) => {
    if (isBusy.current) return;
    isBusy.current = true;
    try {
      setPaths(await request());
      setProblem(undefined);
    } catch (reason) {
      setProblem(failureReason(reason));
    } finally {
      isBusy.current = false;
    }
  };
  useEffect(() => void use(readClosedPaths), []);
  const closeAgain = async () => {
    let now = paths!;
    for (const path of now.opened) now = await closePathToAgents(path);
    return now;
  };
  return (
    <>
      <SettingRow icon={<EyeOffIcon />} label={t("closedToAgents")} detail={t("closedToAgentsDetail")} error={problem} />
      {paths && (
        <div className="st-fields">
          <Field label={t("closedPlaces")} notes={paths.opened.length ? [t("openedToAgents", { paths: paths.opened.map(shown).join(", ") })] : undefined} resetLabel={t("closeDefaultsAgain")} onReset={paths.opened.length ? () => void use(closeAgain) : undefined}>
            <Chips label={t("addClosedPath")} placeholder="~/.ssh" chips={paths.closed.map(({ path }) => ({ key: path, text: shown(path), onRemove: () => void use(() => openPathToAgents(path)) }))} onAdd={(path) => use(() => closePathToAgents(path))} />
          </Field>
        </div>
      )}
    </>
  );
}
