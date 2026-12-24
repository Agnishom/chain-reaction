<!--
  The invitation to a game hosted here: the link that guests join with, a button to copy it, and
  a button for its QR code, and the seats as they fill.
-->
<script lang="ts">
  import { onDestroy } from "svelte";
  import Glyph from "./Glyph.svelte";
  import Icon from "./Icon.svelte";
  import { type QrMatrix, qrMatrix } from "./engine";
  import type { IconName } from "./icons";
  import type { Seat } from "./online.svelte";
  import { playerColour, playerTitle } from "./players";
  import QrCode from "./QrCode.svelte";

  let {
    link,
    seats,
    qrShown = $bindable(true),
  }: { link: string; seats: readonly Seat[]; qrShown?: boolean } = $props();

  /** How long the copy button shows that the link was copied. */
  const COPIED_MS = 2000;

  /** Whether the link was just copied. */
  let copied = $state(false);
  /** Ends the showing that the link was copied. */
  let uncopy: ReturnType<typeof setTimeout> | undefined;
  let linkField = $state<HTMLInputElement>();
  let copyButton = $state<HTMLButtonElement>();

  /** The QR code of the link, while it is shown. */
  const qr = $derived.by((): QrMatrix | undefined => {
    if (!qrShown) return undefined;
    try {
      return qrMatrix(link);
    } catch {
      return undefined; // a link too long for any code: the link itself remains
    }
  });

  onDestroy(() => {
    clearTimeout(uncopy);
  });

  /** Moves the focus to the copy button. */
  export function focus(): void {
    copyButton?.focus();
  }

  async function copy(): Promise<void> {
    try {
      await navigator.clipboard.writeText(link);
      copied = true;
      clearTimeout(uncopy);
      uncopy = setTimeout(() => {
        copied = false;
      }, COPIED_MS);
    } catch {
      // No clipboard (permission denied, or an insecure page): select the link to copy by hand.
      linkField?.select();
    }
  }

  /** How a seat is shown: an icon and its state. */
  function stateOf(seat: Seat): { readonly icon: IconName; readonly text: string } {
    switch (seat.kind) {
      case "here":
        return { icon: "you", text: "You" };
      case "remote":
        return seat.connected
          ? { icon: "remote", text: "Joined" }
          : { icon: "disconnected", text: "Disconnected" };
      case "open":
        return { icon: "open", text: "Waiting" };
    }
  }
</script>

<div class="invite">
  <div class="link">
    <input
      bind:this={linkField}
      type="text"
      readonly
      value={link}
      aria-label="Link to the game"
      onfocus={(event) => {
        event.currentTarget.select();
      }}
    />
    <button
      bind:this={copyButton}
      type="button"
      class="copy"
      title={copied ? "Copied" : "Copy link"}
      aria-label={copied ? "Copied" : "Copy link"}
      onclick={() => {
        void copy();
      }}
    >
      <Icon name={copied ? "copied" : "copy"} />
    </button>
    <button
      type="button"
      class="copy"
      title={qrShown ? "Hide QR code" : "Show QR code"}
      aria-label={qrShown ? "Hide QR code" : "Show QR code"}
      aria-pressed={qrShown}
      onclick={() => {
        qrShown = !qrShown;
      }}
    >
      <Icon name="qr" />
    </button>
  </div>
  {#if qr}
    <QrCode matrix={qr} label="QR code of the join link" />
  {/if}
  <ul class="seats" aria-label="Seats">
    {#each seats as seat, player (player)}
      <li class="seat" style:--colour={playerColour(player)}>
        <Glyph {player} />
        <span class="name">{playerTitle(player)}</span>
        <span class={["state", seat.kind]}>
          <Icon name={stateOf(seat).icon} />{stateOf(seat).text}
        </span>
      </li>
    {/each}
  </ul>
</div>

<style>
  .invite {
    display: grid;
    gap: 10px;
  }

  .link {
    display: flex;
    gap: 6px;
  }

  /* Narrow: the link is for copying or scanning, not for reading. */
  .link input {
    flex: 0 1 18rem;
    min-width: 0;
    min-height: 40px;
    box-sizing: border-box;
    padding: 0 8px;
    border: 1px solid var(--cell-border);
    border-radius: 8px;
    background: var(--cell-bg);
    color: var(--fg);
    font: inherit;
    font-family: ui-monospace, monospace;
    font-size: 0.85rem;
  }

  .copy {
    display: inline-grid;
    place-items: center;
    width: 40px;
    height: 40px;
    flex: none;
    padding: 0;
    border: 1px solid var(--cell-border);
    border-radius: 8px;
    background: var(--cell-bg);
    color: var(--fg);
    cursor: pointer;
    touch-action: manipulation;
  }

  .copy[aria-pressed="true"] {
    border-color: var(--fg);
  }

  .copy:hover {
    border-color: var(--fg);
  }

  .copy:focus-visible,
  .link input:focus-visible {
    outline: 3px solid var(--focus);
    outline-offset: 1px;
  }

  .seats {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(11rem, 1fr));
    gap: 6px 16px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .seat {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }

  .name {
    flex: 1 1 auto;
    min-width: 0;
    overflow: hidden;
    color: var(--colour);
    font-weight: 600;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .state {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    flex: none;
  }

  .state.open {
    color: var(--muted);
  }
</style>
