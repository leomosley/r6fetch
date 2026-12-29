import type { History } from "./history";

const PLATFORMS = ["pc", "ps", "xbox"] as const;
const QUEUES = ["solo", "flex"] as const;

type Platform = (typeof PLATFORMS)[number];

export type StatsPath = `/${Platform}/${string}`;

function isPlatform(value: string): value is Platform {
  return PLATFORMS.some((platform) => platform === value);
}

function nextOption(options: readonly string[], typed: string): string | null {
  const exact = options.indexOf(typed);
  if (exact !== -1) {
    return options[(exact + 1) % options.length] ?? null;
  }
  return options.find((option) => option.startsWith(typed)) ?? null;
}

function completePlatform(typed: string): string | null {
  const platform = PLATFORMS.find((option) => option.startsWith(typed));
  return platform === undefined ? null : `${platform}/`;
}

function completeUsername(value: string, history: History): string | null {
  return history.findLast((entry) => entry !== value && entry.startsWith(value)) ?? null;
}

export function complete(value: string, history: History): string | null {
  const [platform = "", username, queue, ...extra] = value.split("/");
  if (username === undefined) {
    return completePlatform(platform.toLowerCase());
  }
  if (username === "" && queue === undefined) {
    const next = nextOption(PLATFORMS, platform.toLowerCase());
    return next === null ? null : `${next}/`;
  }
  if (queue === undefined) {
    return completeUsername(value, history);
  }
  if (extra.length > 0) {
    return null;
  }
  const next = nextOption(QUEUES, queue.toLowerCase());
  return next === null ? null : `${platform}/${username}/${next}`;
}

export function toStatsPath(value: string): StatsPath | null {
  const [platform = "", username = "", queue = "", ...extra] = value
    .split("/")
    .map((segment) => segment.trim());
  const normalizedPlatform = platform.toLowerCase();
  if (!isPlatform(normalizedPlatform) || username === "" || extra.length > 0) {
    return null;
  }
  const player: StatsPath = `/${normalizedPlatform}/${encodeURIComponent(username)}`;
  return queue === "" ? player : `${player}/${encodeURIComponent(queue)}`;
}
