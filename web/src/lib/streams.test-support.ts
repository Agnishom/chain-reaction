// Responses for tests whose bodies are streamed: shared by download.test.ts and the service
// worker's tests (src/sw/offline.test.ts).

/** A response whose body yields `chunks`, then ends. */
export function responseOf(chunks: readonly Uint8Array[], init?: ResponseInit): Response {
  return new Response(
    new ReadableStream<Uint8Array>({
      start(controller) {
        chunks.forEach((chunk) => {
          controller.enqueue(chunk);
        });
        controller.close();
      },
    }),
    init,
  );
}

/** A response whose body yields what is pushed into it, and ends or fails when told to. */
export function controlledResponse(init?: ResponseInit) {
  let body: ReadableStreamDefaultController<Uint8Array> | undefined;
  const response = new Response(
    new ReadableStream<Uint8Array>({
      start(controller) {
        body = controller;
      },
    }),
    init,
  );
  return {
    response,
    push: (chunk: Uint8Array) => body?.enqueue(chunk),
    end: () => body?.close(),
    fail: (error: Error) => body?.error(error),
  };
}
