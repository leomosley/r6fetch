export type History = readonly string[];

export type Recall = {
  readonly entries: History;
  readonly position: number;
  readonly draft: string;
};

const MAX_ENTRIES = 50;

export function parseHistory(raw: string | null): History {
  if (raw === null) {
    return [];
  }
  try {
    const parsed: unknown = JSON.parse(raw);
    if (!Array.isArray(parsed)) {
      return [];
    }
    return parsed.filter((entry) => typeof entry === "string").slice(-MAX_ENTRIES);
  } catch {
    return [];
  }
}

export function remember(history: History, entry: string): History {
  return history
    .filter((existing) => existing !== entry)
    .concat(entry)
    .slice(-MAX_ENTRIES);
}

export function startRecall(entries: History): Recall {
  return { entries, position: entries.length, draft: "" };
}

export function recallOlder(recall: Recall, typed: string): Recall {
  const isDraft = recall.position === recall.entries.length;
  return {
    ...recall,
    position: Math.max(0, recall.position - 1),
    draft: isDraft ? typed : recall.draft,
  };
}

export function recallNewer(recall: Recall, typed: string): Recall {
  const isDraft = recall.position === recall.entries.length;
  return {
    ...recall,
    position: Math.min(recall.entries.length, recall.position + 1),
    draft: isDraft ? typed : recall.draft,
  };
}

export function recalledText(recall: Recall): string {
  return recall.entries[recall.position] ?? recall.draft;
}
