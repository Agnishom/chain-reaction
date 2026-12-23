<!--
  The match's controls: a new game, the setup of the next game, replaying the last move and
  skipping an animation. A new setup applies only when its game is started from the popover.
  In an online game, leaving it takes the place of a new game and its setup.
-->
<script lang="ts">
  import type { Setup, SetupLimits } from "./engine";
  import Icon from "./Icon.svelte";

  let {
    setup,
    limits,
    animating,
    canReplay,
    online,
    onnewgame,
    onreplay,
    onskip,
    onleave,
  }: {
    /** The setup of the game in progress. */
    setup: Setup;
    limits: SetupLimits;
    animating: boolean;
    canReplay: boolean;
    /** Whether this device is in an online game, or on its way to one. */
    online: boolean;
    /** Starts a new game, with `setup` if given and otherwise the same one. */
    onnewgame: (setup?: Setup) => void;
    onreplay: () => void;
    onskip: () => void;
    /** Leaves the online game. */
    onleave: () => void;
  } = $props();

  /** The steppers of the setup popover. */
  const FIELDS = [
    { key: "players", name: "Players", fewer: "Fewer players", more: "More players" },
    { key: "rows", name: "Rows", fewer: "Fewer rows", more: "More rows" },
    { key: "cols", name: "Columns", fewer: "Fewer columns", more: "More columns" },
  ] as const satisfies readonly {
    key: keyof Setup & keyof SetupLimits;
    name: string;
    fewer: string;
    more: string;
  }[];

  let popover = $state<HTMLElement>();
  /** The setup being edited in the popover while it is open, from the game's setup. */
  let draft = $state<Setup>();

  function onbeforetoggle(event: ToggleEvent): void {
    draft = event.newState === "open" ? { ...setup } : undefined;
  }

  function start(edited: Setup): void {
    popover?.hidePopover();
    onnewgame({ ...edited });
  }
</script>

<div class="toolbar">
  {#if online}
    <button
      type="button"
      class="tool"
      title="Leave online game"
      aria-label="Leave online game"
      onclick={onleave}
    >
      <Icon name="leave" />
    </button>
  {:else}
    <button
      type="button"
      class="tool"
      title="New game"
      aria-label="New game"
      onclick={() => {
        onnewgame();
      }}
    >
      <Icon name="newGame" />
    </button>
    <button
      type="button"
      class="tool"
      title="Setup"
      aria-label="Setup"
      popovertarget="setup-popover"
    >
      <Icon name="setup" />
    </button>
  {/if}
  <button
    type="button"
    class="tool"
    title="Replay last move"
    aria-label="Replay last move"
    disabled={!canReplay}
    onclick={onreplay}
  >
    <Icon name="replay" />
  </button>
  <button
    type="button"
    class="tool"
    title="Skip animation"
    aria-label="Skip animation"
    aria-keyshortcuts="Escape"
    disabled={!animating}
    onclick={onskip}
  >
    <Icon name="skip" />
  </button>
</div>

<div bind:this={popover} id="setup-popover" class="popover" popover="auto" {onbeforetoggle}>
  {#if draft !== undefined}
    {@render form(draft)}
  {/if}
</div>

{#snippet form(edited: Setup)}
  <form
    class="setup"
    aria-label="Setup"
    onsubmit={(event) => {
      event.preventDefault();
      start(edited);
    }}
  >
    {#each FIELDS as field (field.key)}
      <div class="field">
        <span class="name" id="setup-{field.key}">{field.name}</span>
        <button
          type="button"
          class="step"
          title={field.fewer}
          aria-label={field.fewer}
          disabled={edited[field.key] <= limits[field.key].min}
          onclick={() =>
            (edited[field.key] = Math.max(limits[field.key].min, edited[field.key] - 1))}
        >
          <Icon name="minus" />
        </button>
        <output class="value" aria-labelledby="setup-{field.key}">{edited[field.key]}</output>
        <button
          type="button"
          class="step"
          title={field.more}
          aria-label={field.more}
          disabled={edited[field.key] >= limits[field.key].max}
          onclick={() =>
            (edited[field.key] = Math.min(limits[field.key].max, edited[field.key] + 1))}
        >
          <Icon name="plus" />
        </button>
      </div>
    {/each}
    <button type="submit" class="start">
      <Icon name="start" />
      New game
    </button>
  </form>
{/snippet}

<style>
  .toolbar {
    display: flex;
    gap: 4px;
  }

  .tool,
  .step {
    display: inline-grid;
    place-items: center;
    width: 40px;
    height: 40px;
    padding: 0;
    border: 1px solid var(--cell-border);
    border-radius: 8px;
    background: var(--cell-bg);
    color: var(--fg);
    cursor: pointer;
    touch-action: manipulation;
  }

  .tool:hover:not(:disabled),
  .step:hover:not(:disabled) {
    border-color: var(--fg);
  }

  .tool:disabled,
  .step:disabled {
    color: var(--muted);
    opacity: 0.5;
    cursor: not-allowed;
  }

  .tool:focus-visible,
  .step:focus-visible,
  .start:focus-visible {
    outline: 3px solid var(--focus);
    outline-offset: 1px;
  }

  .popover {
    margin: 64px auto auto;
    padding: 16px;
    border: 1px solid var(--cell-border);
    border-radius: 12px;
    background: var(--bg);
    color: var(--fg);
    box-shadow: 0 8px 24px var(--shadow);
  }

  .setup {
    display: grid;
    gap: 10px;
  }

  .field {
    display: grid;
    grid-template-columns: 6rem 40px 3ch 40px;
    align-items: center;
    gap: 8px;
  }

  .value {
    text-align: center;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }

  .start {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    min-height: 40px;
    margin-top: 4px;
    border: none;
    border-radius: 8px;
    background: var(--fg);
    color: var(--bg);
    font: inherit;
    font-weight: 600;
    cursor: pointer;
  }
</style>
