import assert from "node:assert/strict";
import { test } from "node:test";

import { parseAnsi } from "./ansi";
import { complete, toStatsPath } from "./command";
import {
  parseHistory,
  recalledText,
  recallNewer,
  recallOlder,
  remember,
  startRecall,
} from "./history";

test("tab completes platforms, known players and queues", () => {
  const history = ["pc/mosly", "ps/Pengu"];
  const completions = [
    ["", "pc/"],
    ["p", "pc/"],
    ["x", "xbox/"],
    ["pc", "pc/"],
    ["pc/", "ps/"],
    ["xbox/", "pc/"],
    ["pc/mo", "pc/mosly"],
    ["pc/mosly/", "pc/mosly/solo"],
    ["pc/mosly/f", "pc/mosly/flex"],
    ["pc/mosly/solo", "pc/mosly/flex"],
    ["switch", null],
    ["pc/unknown", null],
  ] as const;
  completions.forEach(([typed, expected]) => {
    assert.equal(complete(typed, history), expected, typed);
  });
});

test("only platform and username commands become request paths", () => {
  assert.equal(toStatsPath("PC/mosly"), "/pc/mosly");
  assert.equal(toStatsPath("xbox/Some Player/flex"), "/xbox/Some%20Player/flex");
  assert.equal(toStatsPath("pc/a?b#c"), "/pc/a%3Fb%23c");
  assert.equal(toStatsPath("pc/"), null);
  assert.equal(toStatsPath("docs"), null);
  assert.equal(toStatsPath("pc/mosly/solo/extra"), null);
});

test("arrow recall walks history and returns to the unsent draft", () => {
  const newest = recallOlder(startRecall(["pc/a", "ps/b"]), "xb");
  assert.equal(recalledText(newest), "ps/b");
  const oldest = recallOlder(recallOlder(newest, "ps/b"), "pc/a");
  assert.equal(recalledText(oldest), "pc/a");
  const draft = recallNewer(recallNewer(oldest, "pc/a"), "ps/b");
  assert.equal(recalledText(draft), "xb");
});

test("history survives bad storage and keeps one copy of each entry", () => {
  assert.deepEqual(parseHistory("{broken"), []);
  assert.deepEqual(parseHistory('{"a":1}'), []);
  assert.deepEqual(parseHistory('["pc/a",3]'), ["pc/a"]);
  assert.deepEqual(remember(["pc/a", "ps/b"], "pc/a"), ["ps/b", "pc/a"]);
});

test("ansi runs carry their colour and stop at a reset", () => {
  assert.deepEqual(parseAnsi("\u001b[1m\u001b[38;2;1;2;3mhi\u001b[0m there"), [
    { text: "hi", style: { color: "rgb(1,2,3)", bold: true, dim: false } },
    { text: " there", style: { color: null, bold: false, dim: false } },
  ]);
});
