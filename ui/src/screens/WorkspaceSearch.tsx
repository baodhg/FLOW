import { createContext, useContext } from "react";
import type { ComponentProps, ReactNode } from "react";
import type { ExactHit } from "../core";
import { FileTab } from "./FileTab";
import { SearchPanel } from "./SearchPanel";
import { useCodeSearch } from "./useCodeSearch";
import type { CodeSearchState } from "./useCodeSearch";

const NO_HITS: ExactHit[] = [];
const Search = createContext<CodeSearchState | undefined>(undefined);

function useSearchState(): CodeSearchState {
  const state = useContext(Search);
  if (!state) throw new Error("Code search is outside its workspace");
  return state;
}

export function WorkspaceSearch({ input, children }: { input: Parameters<typeof useCodeSearch>; children: ReactNode }) {
  return <Search value={useCodeSearch(...input)}>{children}</Search>;
}

export function WorkspaceSearchPanel(props: Omit<ComponentProps<typeof SearchPanel>, "search">) {
  return <SearchPanel {...props} search={useSearchState()} />;
}

export function SearchedFileTab({ version, ...props }: Omit<ComponentProps<typeof FileTab>, "hits" | "current" | "step" | "version"> & { version: number }) {
  const { meta, hits, current, step } = useSearchState();
  return <FileTab {...props} version={`${meta?.request_id}:${version}`} hits={props.revision ? NO_HITS : hits} current={current} step={step} />;
}
