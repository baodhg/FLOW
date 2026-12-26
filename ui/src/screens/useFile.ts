import { useEffect, useState } from "react";
import { readFile, toFailure } from "../core";
import type { Failure, OpenedFile } from "../core";

interface FileState {
  file?: OpenedFile;
  failure?: Failure;
}

export function useFile(path: string | undefined, version: string | undefined, request?: object): FileState {
  const [state, setState] = useState<FileState & { request?: object }>({});
  useEffect(() => {
    if (!path) return setState({});
    let isCurrent = true;
    readFile(path).then(
      (answer) => isCurrent && setState({ request, file: answer.data }),
      (reason: unknown) => isCurrent && setState({ request, failure: toFailure(reason) }),
    );
    return () => {
      isCurrent = false;
    };
  }, [path, version, request]);
  return state.request === request ? state : {};
}
