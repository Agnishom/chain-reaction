// The QR code of the join link: its drawing from a matrix, and the invitation's button for it.

import { render } from "svelte/server";
import { describe, expect, it } from "vitest";
import Invite from "./Invite.svelte";
import { loadNet } from "./net";
import { QUIET_ZONE, drawQr } from "./qr";
// The module of online play, which computes the code, inlined as a `data:` URL, since the tests
// run outside a browser. [ref:wasm-output]
import wasm from "./wasm/chain_reaction_wasm_net_bg.wasm?inline";

const { qrMatrix } = await loadNet(wasm);

const LINK = "https://example.org/#join=abc";
const SEATS = [{ kind: "here" }, { kind: "open" }] as const;

describe("drawQr", () => {
  it("draws a run of dark modules as one rectangle, inside the quiet zone", () => {
    // Row 0: dark dark light; row 1: light dark dark; row 2: dark light dark.
    const modules = [true, true, false, false, true, true, true, false, true];
    const { size, path } = drawQr({ width: 3, modules });
    expect(size).toBe(3 + 2 * QUIET_ZONE);
    expect(path).toBe("M4 4h2v1h-2zM5 5h2v1h-2zM4 6h1v1h-1zM6 6h1v1h-1z");
  });

  it("draws nothing for a light matrix", () => {
    expect(drawQr({ width: 2, modules: [false, false, false, false] }).path).toBe("");
  });

  it("covers exactly the dark modules of the engine's code", () => {
    const matrix = qrMatrix(LINK);
    const { path } = drawQr(matrix);
    const dark = matrix.modules.filter(Boolean).length;
    const area = [...path.matchAll(/h(\d+)v1/g)].reduce((sum, run) => sum + Number(run[1]), 0);
    expect(area).toBe(dark);
  });
});

describe("the invitation's QR code", () => {
  const html = (qrShown: boolean): string =>
    render(Invite, { props: { link: LINK, qr: qrMatrix(LINK), seats: SEATS, qrShown } }).body;

  it("is hidden until its button is pressed", () => {
    const body = html(false);
    expect(body).not.toContain("QR code of the join link");
    expect(body).toContain('aria-label="Show QR code"');
    expect(body).toContain('aria-pressed="false"');
  });

  it("is shown when toggled on, with an accessible name and the button to hide it", () => {
    const body = html(true);
    expect(body).toContain('role="img"');
    expect(body).toContain('aria-label="QR code of the join link"');
    expect(body).toContain('aria-label="Hide QR code"');
    expect(body).toContain(`d="${drawQr(qrMatrix(LINK)).path}"`);
  });

  it("draws dark modules on a light background, whatever the theme", () => {
    const body = html(true);
    expect(body).toContain('fill="#fff"');
    expect(body).toContain('fill="#000"');
  });
});
