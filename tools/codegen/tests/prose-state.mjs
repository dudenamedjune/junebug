import { readFileSync } from "node:fs";
import { mount } from "../../../hosts/web/host.mjs";

const session = mount(readFileSync(process.argv[2]));
if (session.status !== 0) {
  console.error(session.stderr);
  process.exit(2);
}

function jsonAt(i) {
  const snap = session.states[i];
  if (!snap || snap[0] !== 1) {
    console.error("missing state", i, session.states.length);
    process.exit(3);
  }
  return new TextDecoder().decode(snap.subarray(1));
}

const start = JSON.parse(jsonAt(0));
if (start.count !== 0) {
  console.error(jsonAt(0));
  process.exit(1);
}
session.sendEvent("addOne");
const added = JSON.parse(jsonAt(1));
if (added.count !== 1) {
  console.error(jsonAt(1));
  process.exit(1);
}
session.sendEvent("stay");
const stayed = JSON.parse(jsonAt(2));
if (stayed.count !== 1) {
  console.error(jsonAt(2));
  process.exit(1);
}
