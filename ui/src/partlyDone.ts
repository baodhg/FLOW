import { toFailure } from "./core.ts";

export async function landing<T>(action: () => Promise<T>, onLanded: () => void): Promise<T> {
  try {
    const answer = await action();
    onLanded();
    return answer;
  } catch (reason) {
    if (toFailure(reason).error.code === "partly_done") onLanded();
    throw reason;
  }
}
