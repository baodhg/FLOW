import { execFile } from "node:child_process";
import { promisify } from "node:util";

const execute = promisify(execFile);
const STEP = 200;

export interface Process {
  id: number;
  parent: number;
  started: string;
  kilobytes: number;
  seconds: number;
  command: string;
}

export const pause = (time: number) => new Promise((resolve) => setTimeout(resolve, time));

export async function until<Found>(what: string, patience: number, look: () => Promise<Found | undefined | false>): Promise<Found> {
  const end = Date.now() + patience;
  for (;;) {
    const found = await look();
    if (found) return found;
    if (Date.now() > end) throw new Error(`waited ${patience} ms for ${what}`);
    await pause(STEP);
  }
}

const secondsOf = (time: string) => time.split(":").reduce((sum, part) => sum * 60 + Number(part), 0);

export async function processes(): Promise<Process[]> {
  const { stdout } = await execute("/bin/ps", ["-axww", "-o", "pid=,ppid=,lstart=,rss=,time=,command="], { maxBuffer: 1 << 26, env: { LC_ALL: "C" } });
  return stdout.split("\n").flatMap((line) => {
    const found = /^\s*(\d+)\s+(\d+)\s+(\S+\s+\S+\s+\d+\s+\S+\s+\d+)\s+(\d+)\s+(\S+)\s+(.*)$/.exec(line);
    return found ? [{ id: Number(found[1]), parent: Number(found[2]), started: found[3]!, kilobytes: Number(found[4]), seconds: secondsOf(found[5]!), command: found[6]! }] : [];
  });
}

export function descendants(all: Process[], roots: Process[]): Process[] {
  const found = new Map(roots.map((process) => [process.id, process]));
  for (let before = -1; before !== found.size; ) {
    before = found.size;
    for (const process of all) if (found.has(process.parent)) found.set(process.id, process);
  }
  return [...found.values()];
}

interface OpenFile {
  process: number;
  device?: string;
  name?: string;
}

async function openFiles(ids: number[], ...only: string[]): Promise<OpenFile[]> {
  if (!ids.length) return [];
  const { stdout } = await execute("/usr/sbin/lsof", ["-nPw", ...only, "-a", "-p", ids.join(","), "-F", "fdn"], { maxBuffer: 1 << 26 }).catch((error) => {
    if (typeof error.stdout === "string" && error.code === 1) return error as { stdout: string };
    throw error;
  });
  const files: OpenFile[] = [];
  let process = 0;
  for (const line of stdout.split("\n")) {
    const value = line.slice(1);
    if (line.startsWith("p")) process = Number(value);
    else if (line.startsWith("f")) files.push({ process });
    else if (line.startsWith("d")) files.at(-1)!.device = value;
    else if (line.startsWith("n")) files.at(-1)!.name = value;
  }
  return files;
}

export const openFileCount = async (ids: number[]) => (await openFiles(ids)).length;

export async function connectedHosts(desk: number, hosts: number[]): Promise<number> {
  const sockets = await openFiles([desk, ...hosts], "-U");
  const peers = new Set(sockets.flatMap(({ process, name }) => (process === desk && name?.startsWith("->") ? [name.slice(2)] : [])));
  return hosts.filter((host) => sockets.some(({ process, device }) => process === host && device && peers.has(device))).length;
}
