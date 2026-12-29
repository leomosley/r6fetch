import type { StatsPath } from "./command";

const REQUEST_TIMEOUT_MS = 15_000;
const UNREACHABLE = "  Could not reach r6fetch.\n  Check your connection and try again.";
const UNREADABLE = "  r6fetch sent back something unexpected.\n  Try again in a moment.";

export async function fetchStats(path: StatsPath): Promise<string> {
  try {
    const response = await fetch(path, { signal: AbortSignal.timeout(REQUEST_TIMEOUT_MS) });
    const isText = response.headers.get("content-type")?.startsWith("text/plain") ?? false;
    return isText ? await response.text() : UNREADABLE;
  } catch {
    return UNREACHABLE;
  }
}
