import { complete, toStatsPath } from "./command";
import {
  type History,
  parseHistory,
  type Recall,
  recalledText,
  recallNewer,
  recallOlder,
  remember,
  startRecall,
} from "./history";
import { commandLine, outputBlock } from "./output";
import { fetchStats } from "./stats";

const HISTORY_KEY = "r6fetch:history";
const USAGE = "  Start with pc, ps or xbox, then a username.\n  For example: pc/mosly";

type TerminalElements = {
  readonly terminal: HTMLElement;
  readonly transcript: HTMLElement;
  readonly form: HTMLFormElement;
  readonly input: HTMLInputElement;
  readonly prefix: string;
};

function findElements(): TerminalElements | null {
  const terminal = document.querySelector<HTMLElement>("#terminal");
  const transcript = document.querySelector<HTMLElement>("#transcript");
  const form = document.querySelector<HTMLFormElement>("#prompt");
  const input = document.querySelector<HTMLInputElement>("#command");
  const prefix = document.querySelector("#prefix")?.textContent ?? null;
  if (!terminal || !transcript || !form || !input || prefix === null) {
    return null;
  }
  return { terminal, transcript, form, input, prefix };
}

function loadHistory(): History {
  try {
    return parseHistory(localStorage.getItem(HISTORY_KEY));
  } catch {
    return [];
  }
}

function saveHistory(history: History): boolean {
  try {
    localStorage.setItem(HISTORY_KEY, JSON.stringify(history));
    return true;
  } catch {
    return false;
  }
}

export function mountTerminal(): void {
  const elements = findElements();
  if (elements === null) {
    return;
  }
  const { terminal, transcript, form, input, prefix } = elements;
  let recall: Recall = startRecall(loadHistory());

  const show = (block: HTMLElement): void => {
    transcript.append(block);
    terminal.scrollTop = terminal.scrollHeight;
  };

  const setBusy = (busy: boolean): void => {
    form.ariaBusy = String(busy);
    input.readOnly = busy;
  };

  const setInput = (value: string): void => {
    input.value = value;
    input.setSelectionRange(value.length, value.length);
  };

  const recallWith = (step: typeof recallOlder): void => {
    recall = step(recall, input.value);
    setInput(recalledText(recall));
  };

  const keyActions: Readonly<Record<string, () => void>> = {
    ArrowUp: () => recallWith(recallOlder),
    ArrowDown: () => recallWith(recallNewer),
    Tab: () => setInput(complete(input.value, recall.entries) ?? input.value),
  };

  const run = async (value: string): Promise<void> => {
    show(commandLine(`${prefix}${value}`));
    setInput("");
    const path = toStatsPath(value);
    if (path === null) {
      recall = startRecall(recall.entries);
      show(outputBlock(USAGE));
      return;
    }
    const history = remember(recall.entries, value);
    saveHistory(history);
    recall = startRecall(history);
    setBusy(true);
    show(outputBlock(await fetchStats(path)));
    setBusy(false);
    terminal.scrollTop = terminal.scrollHeight;
  };

  input.addEventListener("keydown", (event) => {
    const action = keyActions[event.key];
    const hasModifier = event.shiftKey || event.ctrlKey || event.altKey || event.metaKey;
    if (action === undefined || hasModifier) {
      return;
    }
    event.preventDefault();
    if (!input.readOnly) {
      action();
    }
  });

  form.addEventListener("submit", (event) => {
    event.preventDefault();
    if (!input.readOnly) {
      void run(input.value.trim());
    }
  });

  terminal.addEventListener("click", () => {
    if (getSelection()?.isCollapsed ?? true) {
      input.focus({ preventScroll: true });
    }
  });

  if (matchMedia("(pointer: fine)").matches) {
    input.focus({ preventScroll: true });
  }
}
