<!--
  The match's controls: back to the start screen (leaving an online game), a new game of the same
  setup (hot-seat and against the computer), the invitation to a game hosted here, taking your
  last move back (the analysis mode only), replaying the last move, skipping an animation (or
  stopping the reaction of a move that never ends), and the game's end rule, to look up. The
  review of a finished game has no replay or skip, and goes back to the game instead.
-->
<script lang="ts">
  import { tick } from "svelte";
  import type { EndRule } from "./engine";
  import Icon from "./Icon.svelte";
  import Invite from "./Invite.svelte";
  import type { QrMatrix } from "./net";
  import type { Seat } from "./online.svelte";
  import { ruleName, ruleSummary } from "./rules-text";

  let {
    leaves,
    invitation,
    stoppable,
    canReplay,
    canUndo,
    rule,
    onhome,
    onnewgame,
    onundo,
    onreplay,
    onskip,
    onback,
  }: {
    /** Whether going home leaves an online game, or the attempt to join one. */
    leaves: boolean;
    /** The invitation to the game hosted here, if this device hosts one. */
    invitation:
      | {
          readonly link: string;
          readonly qr: QrMatrix | undefined;
          readonly seats: readonly Seat[];
        }
      | undefined;
    /** Whether an animation, or the reaction of a move that never ends, can be stopped. */
    stoppable: boolean;
    canReplay: boolean;
    /** Whether there is a move of yours to take back. */
    canUndo: boolean;
    /** The game's end rule. */
    rule: EndRule;
    /** Goes back to the start screen. */
    onhome: () => void;
    /** Starts a new game of the same setup, where that is offered (hot-seat). */
    onnewgame: (() => void) | undefined;
    /** Takes your last move back, and the replies after it, where that is offered (analysis). */
    onundo: (() => void) | undefined;
    /** Replays the last move, where that is offered (not in a review). */
    onreplay: (() => void) | undefined;
    /** Skips the animation, where that is offered (not in a review). */
    onskip: (() => void) | undefined;
    /** Leaves the review for the game it was opened from, where that is offered. */
    onback?: (() => void) | undefined;
  } = $props();

  /** Whether the invitation's popover is open; its content is made afresh at each opening. */
  let inviting = $state(false);
  /** The invitation in the popover, while it is open. */
  let invite = $state<{ focus: () => void }>();

  /** Moves the focus into the popover once it is open and its content is made. */
  async function focusInvite(): Promise<void> {
    await tick();
    invite?.focus();
  }

  const home = $derived(leaves ? "Leave game" : "Home");
  const ruleTitle = $derived(`End rule: ${ruleName(rule.kind)}`);
</script>

<div class="toolbar">
  <button type="button" class="tool tap-area" title={home} aria-label={home} onclick={onhome}>
    <Icon name="home" />
  </button>
  {#if onnewgame !== undefined}
    <button
      type="button"
      class="tool tap-area"
      title="New game"
      aria-label="New game"
      onclick={() => {
        onnewgame();
      }}
    >
      <Icon name="newGame" />
    </button>
  {/if}
  {#if invitation !== undefined}
    <button
      type="button"
      class="tool tap-area"
      title="Invite"
      aria-label="Invite"
      popovertarget="invite-popover"
    >
      <Icon name="invite" />
    </button>
  {/if}
  {#if onundo !== undefined}
    <button
      type="button"
      class="tool tap-area"
      title="Undo your last move"
      aria-label="Undo your last move"
      aria-keyshortcuts="Control+Z Meta+Z"
      disabled={!canUndo}
      onclick={() => {
        onundo();
      }}
    >
      <Icon name="undo" />
    </button>
  {/if}
  {#if onback !== undefined}
    <button
      type="button"
      class="tool tap-area"
      title="Back to the game"
      aria-label="Back to the game"
      onclick={() => {
        onback();
      }}
    >
      <Icon name="dismiss" />
    </button>
  {/if}
  {#if onreplay !== undefined}
    <button
      type="button"
      class="tool tap-area"
      title="Replay last move"
      aria-label="Replay last move"
      disabled={!canReplay}
      onclick={() => {
        onreplay();
      }}
    >
      <Icon name="replay" />
    </button>
  {/if}
  {#if onskip !== undefined}
    <button
      type="button"
      class="tool tap-area"
      title="Skip animation"
      aria-label="Skip animation"
      aria-keyshortcuts="Escape"
      disabled={!stoppable}
      onclick={() => {
        onskip();
      }}
    >
      <Icon name="skip" />
    </button>
  {/if}
  <button
    type="button"
    class="tool tap-area"
    title={ruleTitle}
    aria-label={ruleTitle}
    popovertarget="rule-popover"
  >
    <Icon name="info" />
  </button>
</div>

<div id="rule-popover" class="popover rule" popover="auto" role="dialog" aria-label="End rule">
  <h2>{ruleName(rule.kind)}</h2>
  <p>{ruleSummary(rule)}</p>
</div>

{#if invitation !== undefined}
  <div
    id="invite-popover"
    class="popover"
    popover="auto"
    role="dialog"
    aria-label="Invite"
    onbeforetoggle={(event: ToggleEvent) => {
      inviting = event.newState === "open";
    }}
    ontoggle={(event: ToggleEvent) => {
      if (event.newState === "open") {
        void focusInvite();
      }
    }}
  >
    {#if inviting}
      <Invite
        bind:this={invite}
        link={invitation.link}
        qr={invitation.qr}
        seats={invitation.seats}
      />
    {/if}
  </div>
{/if}

<style>
  /* The buttons look 40px wide, narrower than a tap needs, so that the bar takes no more of a
     phone's width; each takes the tap in an area of --tap around it (`tap-area`, app.css)
     [ref:tap-size]. The gap is what those areas add, so that they meet without overlapping: a tap
     between two buttons goes to the nearer. */
  .toolbar {
    --tool: 40px;
    display: flex;
    gap: calc(var(--tap) - var(--tool));
  }

  .tool {
    display: inline-grid;
    place-items: center;
    width: var(--tool);
    height: var(--tool);
    padding: 0;
    border: 1px solid var(--cell-border);
    border-radius: 8px;
    background: var(--cell-bg);
    color: var(--fg);
    cursor: pointer;
    touch-action: manipulation;
  }

  .tool:hover:not(:disabled) {
    border-color: var(--fg);
  }

  .tool:disabled {
    color: var(--muted);
    opacity: 0.5;
    cursor: not-allowed;
  }

  .tool:focus-visible {
    outline: 3px solid var(--focus);
    outline-offset: 1px;
  }

  .popover {
    box-sizing: border-box;
    width: min(26rem, calc(100vw - 32px));
    /* Below the notch and the status bar, if they reach that far [ref:safe-areas]. */
    margin: max(64px, calc(env(safe-area-inset-top) + 16px)) auto auto;
    padding: 16px;
    border: 1px solid var(--cell-border);
    border-radius: 12px;
    background: var(--bg);
    color: var(--fg);
    box-shadow: 0 8px 24px var(--shadow);
  }

  .rule {
    width: min(20rem, calc(100vw - 32px));
  }

  .rule h2 {
    margin: 0 0 4px;
    font-size: 1rem;
  }

  .rule p {
    margin: 0;
    color: var(--muted);
  }
</style>
