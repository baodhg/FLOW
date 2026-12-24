import { useEffect, useState } from "react";
import { readFile, toFailure } from "../core";
import type { Failure, OpenedFile } from "../core";

interface FileState {
  file?: OpenedFile;
  failure?: Failure;
}

export function useFile(path: string | undefined, version: string | undefined): FileState {
  const [state, setState] = useState<FileState>({});
  useEffect(() => {
    if (!path) return setState({});
    let isCurrent = true;
    readFile(path).then(
      (answer) => isCurrent && setState({ file: answer.data }),
      (reason: unknown) => isCurrent && setState({ failure: toFailure(reason) }),
    );
    return () => {
      isCurrent = false;
    };
  }, [path, version]);
  return state;
}
