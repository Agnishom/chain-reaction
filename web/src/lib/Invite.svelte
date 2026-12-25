<!--
  The invitation to a game hosted here: the link that guests join with, a button to share it
  (where the browser has a share sheet), a button to copy it, a button for its QR code, and the
  seats as they fill.
-->
<script lang="ts">
  import { onDestroy } from "svelte";
  import Glyph from "./Glyph.svelte";
  import Icon from "./Icon.svelte";
  import type { IconName } from "./icons";
  import type { QrMatrix } from "./net";
  import type { Seat } from "./online.svelte";
  import { playerColour, playerTitle } from "./players";
  import QrCode from "./QrCode.svelte";
  import { shareOutcome, shareable } from "./share";

  let {
    link,
    qr,
    seats,
    qrShown = $bindable(true),
  }: {
    link: string;
    /** The QR code of the link, if it fits in one: otherwise the link itself remains. */
    qr: QrMatrix | undefined;
    seats: readonly Seat[];
    qrShown?: boolean;
  } = $props();

  /** How long the copy button shows that the link was copied. */
  const COPIED_MS = 2000;

  /** Whether the link was just copied. */
  let copied = $state(false);
  /** Ends the showing that the link was copied. */
  let uncopy: ReturnType<typeof setTimeout> | undefined;
  let linkField = $state<HTMLInputElement>();
  let copyButton = $state<HTMLButtonElement>();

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
      // No clipboard (permission denied, or an insecure page): select the link to copy by hand,
      // with the focus in its field so that a copy takes it and a screen reader says so.
      linkField?.focus();
      linkField?.select();
    }
  }

  /** Shares the link through the share sheet; if the browser cannot, copies it instead. */
  async function share(): Promise<void> {
    const outcome = await shareOutcome(() =>
      navigator.share({ title: "Chain Reaction", url: link }),
    );
    switch (outcome) {
      case "shared":
      case "cancelled":
      case "busy":
        return;
      case "failed":
        await copy();
        return;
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
    {#if shareable}
      <button
        type="button"
        class="copy"
        title="Share link"
        aria-label="Share link"
        onclick={() => {
          void share();
        }}
      >
        <Icon name="share" />
      </button>
    {/if}
    <button
      bind:this={copyButton}
      type="button"
      class="copy"
      title={copied ? "Copied" : "Copy link"}
      aria-label="Copy link"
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
  <!-- The copy said once, wherever the focus is: after the copy button, or after a share that
       failed and copied instead. The button's own name stays, so it is not said twice. -->
  <p class="visually-hidden" role="status" aria-live="polite">{copied ? "Link copied" : ""}</p>
  {#if qrShown && qr !== undefined}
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
  /* One column, no wider than its container: the link's field narrows to fit a 320px screen
     beside its buttons, rather than widening the column to its own width. */
  .invite {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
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
    min-height: var(--tap); /* [ref:tap-size] */
    box-sizing: border-box;
    padding: 0 8px;
    border: 1px solid var(--cell-border);
    border-radius: 8px;
    background: var(--cell-bg);
    color: var(--fg);
    font: inherit;
    font-family: ui-monospace, monospace;
    /* At least 16px, or iOS zooms in when it is focused [ref:no-focus-zoom]. */
    font-size: 1rem;
  }

  .copy {
    display: inline-grid;
    place-items: center;
    width: var(--tap); /* [ref:tap-size] */
    height: var(--tap);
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

  /* Only where the device hovers: a tap leaves a hover behind, which would draw a button as the
     QR button pressed. */
  @media (hover: hover) {
    .copy:hover {
      border-color: var(--fg);
    }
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
