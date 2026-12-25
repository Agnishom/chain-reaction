import * as fc from "fast-check";
import { afterEach, describe, expect, it, vi } from "vitest";
import { STALL_MS, createDownloadTracker, shareOf } from "./download.svelte";

/** A response whose body yields `chunks`, then ends. */
function responseOf(chunks: readonly Uint8Array[]): Response {
  return new Response(
    new ReadableStream<Uint8Array>({
      start(controller) {
        chunks.forEach((chunk) => {
          controller.enqueue(chunk);
        });
        controller.close();
      },
    }),
  );
}

/** A response whose body yields what is pushed into it, and fails when told to. */
function controlledResponse() {
  let body: ReadableStreamDefaultController<Uint8Array> | undefined;
  const response = new Response(
    new ReadableStream<Uint8Array>({
      start(controller) {
        body = controller;
      },
    }),
  );
  return {
    response,
    push: (chunk: Uint8Array) => body?.enqueue(chunk),
    fail: (error: Error) => body?.error(error),
  };
}

const chunksArb = fc.array(fc.uint8Array({ minLength: 1, maxLength: 64 }), { maxLength: 12 });

describe("createDownloadTracker", () => {
  afterEach(() => {
    vi.useRealTimers();
  });

  it("passes the body through unchanged, counting every byte as it is read", async () => {
    await fc.assert(
      fc.property(chunksArb, fc.nat(1024), async (chunks, total) => {
        const tracker = createDownloadTracker();
        const reader = tracker.follow(responseOf(chunks), total).body?.getReader();
        if (reader === undefined) {
          throw new Error("the followed response has no body");
        }
        const read: number[] = [];
        for (let chunk = await reader.read(); !chunk.done; chunk = await reader.read()) {
          read.push(...chunk.value);
          const download = tracker.current;
          expect(download).toEqual({
            kind: "running",
            received: read.length,
            total,
            stalled: false,
          });
          if (download.kind === "running") {
            const share = shareOf(download);
            expect(share === undefined).toBe(read.length > total);
            expect(share ?? 0).toBeLessThanOrEqual(1);
          }
        }
        expect(read).toEqual(chunks.flatMap((chunk) => [...chunk]));
        expect(tracker.current).toEqual({ kind: "idle" });
      }),
    );
  });

  it("reports a download stalled after a while without a byte, and running again at the next", async () => {
    vi.useFakeTimers();
    const tracker = createDownloadTracker();
    const { response, push } = controlledResponse();
    const reader = tracker.follow(response, 10).body?.getReader();
    const reading = reader?.read();
    vi.advanceTimersByTime(STALL_MS - 1);
    expect(tracker.current).toMatchObject({ kind: "running", stalled: false });
    vi.advanceTimersByTime(1);
    expect(tracker.current).toMatchObject({ kind: "running", stalled: true });
    push(new Uint8Array(3));
    await reading;
    expect(tracker.current).toEqual({ kind: "running", received: 3, total: 10, stalled: false });
  });

  it("forgets a download that failed, which the reader is told of", async () => {
    const tracker = createDownloadTracker();
    const { response, push, fail } = controlledResponse();
    const reader = tracker.follow(response, 10).body?.getReader();
    push(new Uint8Array(4));
    await reader?.read();
    fail(new Error("offline"));
    await expect(reader?.read()).rejects.toThrow("offline");
    expect(tracker.current).toEqual({ kind: "idle" });
  });

  it("shows only the last download followed", async () => {
    const tracker = createDownloadTracker();
    const first = controlledResponse();
    const second = controlledResponse();
    const firstReader = tracker.follow(first.response, 10).body?.getReader();
    tracker.follow(second.response, 20);
    first.fail(new Error("gone"));
    await expect(firstReader?.read()).rejects.toThrow("gone");
    expect(tracker.current).toEqual({ kind: "running", received: 0, total: 20, stalled: false });
  });

  it("does not follow a response that failed", () => {
    const tracker = createDownloadTracker();
    const missing = new Response("not found", { status: 404 });
    expect(tracker.follow(missing, 10)).toBe(missing);
    expect(tracker.current).toEqual({ kind: "idle" });
  });
});
