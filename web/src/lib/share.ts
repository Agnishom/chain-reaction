// Sharing a link through the device's share sheet (the Web Share API), where the browser has one.

/** Whether the browser can share through the device's share sheet: read once, when loaded. */
export const shareable: boolean = typeof navigator !== "undefined" && "share" in navigator;

/**
 * How a share ended: the link was shared, the player closed the sheet (`cancelled`), a share was
 * already open (`busy`), or the browser could not share it (`failed`), which the caller makes up
 * for some other way.
 */
export type ShareOutcome = "shared" | "cancelled" | "busy" | "failed";

/** How a share ended, from the promise that `share` starts (a throw counts as a rejection). */
export async function shareOutcome(share: () => Promise<void>): Promise<ShareOutcome> {
  try {
    await share();
    return "shared";
  } catch (error) {
    if (error instanceof DOMException) {
      if (error.name === "AbortError") {
        return "cancelled";
      }
      if (error.name === "InvalidStateError") {
        return "busy";
      }
    }
    return "failed";
  }
}
