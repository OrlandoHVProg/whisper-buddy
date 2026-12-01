// Replay final captions from an isolated SQLite copy without invoking a provider.
const { readFileSync } = require("node:fs");
const { stripTypeScriptTypes } = require("node:module");
const { DatabaseSync } = require("node:sqlite");
const vm = require("node:vm");

const [database, meetingId, ...versions] = process.argv.slice(2);
if (!database || !meetingId || versions.length === 0) {
  console.error("Usage: node scripts/test-whisperbuddy-auto-answer-replay.cjs DB MEETING_ID VERSION.ts [VERSION.ts ...]");
  process.exit(2);
}

const db = new DatabaseSync(database, { readOnly: true });
const turns = db.prepare(`SELECT id, start_ms AS startMs, end_ms AS endMs, channel,
  original_speaker AS speaker, original_text AS text FROM segments
  WHERE meeting_id = ? ORDER BY end_ms, start_ms, id`).all(meetingId);
db.close();
if (turns.length === 0) throw new Error("No final captions for the selected meeting");

function replay(path) {
  let clock = 0;
  let sequence = 0;
  const timers = new Map();
  const runtime = {
    exports: {},
    setTimeout(run, delay) {
      const id = ++sequence;
      timers.set(id, { run, due: clock + delay });
      return id;
    },
    clearTimeout(id) { timers.delete(id); },
  };
  const code = stripTypeScriptTypes(readFileSync(path, "utf8"), { mode: "transform" })
    .replace(/^export /gm, "");
  vm.runInNewContext(`${code}\nexports.AutoAnswer = AutoAnswer;`, runtime);

  const dispatchMs = [];
  const filter = new runtime.exports.AutoAnswer(() => {
    dispatchMs.push(clock);
    filter.settled();
  }, () => {});

  function advance(target) {
    for (;;) {
      const next = [...timers].sort(([, a], [, b]) => a.due - b.due)[0];
      if (!next || next[1].due > target) break;
      const [id, { run, due }] = next;
      timers.delete(id);
      clock = due;
      run();
    }
    clock = target;
  }

  for (const turn of turns) {
    advance(turn.endMs);
    if (turn.text.trim()) filter.feed(turn, true);
  }
  advance(clock + 2_000);
  return { captions: turns.length, candidates: dispatchMs.length, dispatchMs };
}

console.log(JSON.stringify(versions.map((path) => ({ path, ...replay(path) })), null, 2));
