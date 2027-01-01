import { readHarnessStatus, readMcpAccess } from "../core";
import type { McpAccess } from "../mcpServers";
import type { HarnessStatus } from "../projectStatus";
import { usePolling } from "./useResources";

const ACCESS_INTERVAL = 15_000;
const HARNESS_INTERVAL = 300_000;
const nothing = new Promise<never>(() => undefined);

export const useMcpAccess = (folder: string | undefined) =>
  usePolling<McpAccess>(() => (folder === undefined ? nothing : readMcpAccess()), () => ACCESS_INTERVAL, `access:${folder}`);

export const useHarnessStatus = (folder: string | undefined, isUsed: boolean) =>
  usePolling<HarnessStatus>(() => (folder === undefined || !isUsed ? nothing : readHarnessStatus()), () => HARNESS_INTERVAL, `harness:${folder}:${isUsed}`);
