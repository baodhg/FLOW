import { useEffect, useState } from "react";
import { readFile, readVersion, toFailure } from "../core";
import type { Failure, OpenedFile } from "../core";

interface FileState {
  file?: OpenedFile;
  failure?: Failure;
}

async function readHead(worktree: string, path: string): Promise<OpenedFile> {
  const { data } = await readVersion(worktree, path, { kind: "head" });
  return { ...data, path };
}

export function useFile(path: string | undefined, version: string | undefined, request?: object, headOf?: string): FileState {
  const [state, setState] = useState<FileState & { request?: object }>({});
  useEffect(() => {
    if (!path) return setState({});
    let isCurrent = true;
    const read = headOf === undefined ? readFile(path).then(({ data }) => data) : readHead(headOf, path);
    read.then(
      (file) => isCurrent && setState({ request, file }),
      (reason: unknown) => isCurrent && setState({ request, failure: toFailure(reason) }),
    );
    return () => {
      isCurrent = false;
    };
  }, [path, version, request, headOf]);
  return state.request === request ? state : {};
}
