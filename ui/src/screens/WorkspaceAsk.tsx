import { createContext, useContext } from "react";
import type { ComponentProps, ReactNode } from "react";
import { AskPanel } from "./AskPanel";
import { useAsk } from "./useAsk";
import type { AskState } from "./useAsk";

const Ask = createContext<AskState | undefined>(undefined);

export function WorkspaceAsk({ input, children }: { input: Parameters<typeof useAsk>; children: ReactNode }) {
  return <Ask value={useAsk(...input)}>{children}</Ask>;
}

export function WorkspaceAskPanel(props: Omit<ComponentProps<typeof AskPanel>, "state">) {
  const state = useContext(Ask);
  if (!state) throw new Error("Asking is outside its workspace");
  return <AskPanel key={state.scope} {...props} state={state} />;
}
