import type { GroundingStreamEvent } from "./contract";

// One JSON object per line. The browser splits on "\n" and parses each line alone.
export const encodeEvent = (event: GroundingStreamEvent): string => JSON.stringify(event) + "\n";

export const ndjson = async function* (events: AsyncIterable<GroundingStreamEvent>): AsyncGenerator<string> {
  for await (const event of events) {
    yield encodeEvent(event);
  }
};
