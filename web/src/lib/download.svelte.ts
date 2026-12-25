// How far a download has come, for a progress bar: a response's body is counted as it is read,
// against the size the build recorded (a compressed response's Content-Length gives the compressed
// size, while its body yields the bytes as sent before compression). Used for the network's
// module (network.ts, docs/design/wasm-split.md).

/** A download, as a progress bar shows it. */
export type Download =
  /** Nothing is being downloaded. */
  | { readonly kind: "idle" }
  /**
   * `received` bytes have arrived of the `total` expected; `stalled` if none arrived for a while.
   */
  | {
      readonly kind: "running";
      readonly received: number;
      readonly total: number;
      readonly stalled: boolean;
    };

/**
 * The share of a running download that has arrived, between 0 and 1; none if more bytes arrived
 * than expected, so that a wrong total shows an indeterminate bar rather than a wrong share.
 */
export function shareOf(download: Download & { readonly kind: "running" }): number | undefined {
  return download.received <= download.total ? download.received / download.total : undefined;
}

/** The download in progress, if any, and a way to follow one. */
export interface DownloadTracker {
  readonly current: Download;
  /**
   * `response`, whose body is counted as it is read, against the `total` bytes expected. A
   * response that failed, or has no body, is returned as it is, and not followed.
   */
  follow(response: Response, total: number): Response;
}

/**
 * The header with which the service worker marks a response it answered from its cache of files
 * stored on first use (src/sw/offline.ts) [ref:cache-hit-header]. The page and the worker share no
 * module, so the name is written in both.
 */
export const CACHE_HIT_HEADER = "x-chain-reaction-cache";

/**
 * `response`, followed by `tracker` unless the service worker answered it from its cache: then it
 * arrives at once, and no progress bar is shown at all.
 */
export function followUnlessCached(
  response: Response,
  tracker: Pick<DownloadTracker, "follow">,
  total: number,
): Response {
  return response.headers.get(CACHE_HIT_HEADER) === "hit"
    ? response
    : tracker.follow(response, total);
}

/** How long without a byte before a download is stalled, in milliseconds. */
export const STALL_MS = 5000;

/** A tracker of one download at a time: following a second one forgets the first. */
export function createDownloadTracker(): DownloadTracker {
  let current = $state.raw<Download>({ kind: "idle" });
  /** How many downloads were followed: only the last one is shown. */
  let followed = 0;

  return {
    get current() {
      return current;
    },
    follow(response, total) {
      const body = response.body;
      if (!response.ok || body === null) {
        return response;
      }
      followed += 1;
      const download = followed;
      const reader = body.getReader();
      let received = 0;
      let stall: ReturnType<typeof setTimeout> | undefined;
      // The download is shown as it stands, and stalls if no byte arrives in time.
      const show = (stalled: boolean): void => {
        clearTimeout(stall);
        if (download === followed) {
          current = { kind: "running", received, total, stalled };
          stall = stalled ? undefined : setTimeout(show, STALL_MS, true);
        }
      };
      const finish = (): void => {
        clearTimeout(stall);
        if (download === followed) {
          current = { kind: "idle" };
        }
      };
      show(false);
      const counted = new ReadableStream<Uint8Array>({
        async pull(controller) {
          try {
            const chunk = await reader.read();
            if (chunk.done) {
              finish();
              controller.close();
            } else {
              received += chunk.value.byteLength;
              show(false);
              controller.enqueue(chunk.value);
            }
          } catch (error: unknown) {
            finish();
            controller.error(error);
          }
        },
        async cancel(reason: unknown) {
          finish();
          await reader.cancel(reason);
        },
      });
      return new Response(counted, {
        status: response.status,
        statusText: response.statusText,
        headers: response.headers,
      });
    },
  };
}
