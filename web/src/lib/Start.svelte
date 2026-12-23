<!--
  The start screen, where the mode is chosen: the setup of the game, at the defaults or as last
  chosen in this browser, and one button per way to play. Against the computer joins them once the
  algorithm exists. While a game is being opened online, it stays here, and so does why it could
  not be opened.
-->
<script lang="ts">
  import type { Setup, SetupLimits } from "./engine";
  import Glyph from "./Glyph.svelte";
  import Icon from "./Icon.svelte";
  import { openErrorText } from "./online-text";
  import type { Mode } from "./play.svelte";
  import { type SetupField, adjust } from "./setup";

  let {
    setup,
    limits,
    mode,
    onsetup,
    onplayhere,
    onhost,
  }: {
    setup: Setup;
    limits: SetupLimits;
    mode: Mode;
    /** Changes the setup shown. */
    onsetup: (setup: Setup) => void;
    /** Starts a hot-seat game of the setup shown. */
    onplayhere: () => void;
    /** Opens a game of the setup shown, for guests to join. */
    onhost: () => void;
  } = $props();

  /** The steppers of the setup. */
  const FIELDS = [
    { key: "players", name: "Players", fewer: "Fewer players", more: "More players" },
    { key: "rows", name: "Rows", fewer: "Fewer rows", more: "More rows" },
    { key: "cols", name: "Columns", fewer: "Fewer columns", more: "More columns" },
  ] as const satisfies readonly { key: SetupField; name: string; fewer: string; more: string }[];

  const opening = $derived(mode.kind === "opening");
  /** Why the game could not be opened, if it could not. */
  const failure = $derived(
    mode.kind === "failed" && mode.failure.kind === "open" ? mode.failure.error : undefined,
  );

  let playHere = $state<HTMLButtonElement>();

  // The likeliest choice has the focus, so that a key starts a game.
  $effect(() => {
    playHere?.focus({ preventScroll: true });
  });

  function step(field: SetupField, delta: number): void {
    onsetup(adjust(setup, field, delta, limits));
  }
</script>

<main class="start">
  <h1>Chain Reaction</h1>
  <div class="preview" aria-hidden="true">
    <div
      class="grid"
      style:--rows={setup.rows}
      style:--cols={setup.cols}
      style:width="min(100%, {String((10 * setup.cols) / setup.rows)}rem)"
    >
      {#each { length: setup.rows * setup.cols }, cell (cell)}
        <span class="cell"></span>
      {/each}
    </div>
    <div class="players">
      {#each { length: setup.players }, player (player)}
        <Glyph {player} />
      {/each}
    </div>
  </div>
  <fieldset class="setup" disabled={opening}>
    <legend class="visually-hidden">Setup</legend>
    {#each FIELDS as field (field.key)}
      <div class="field">
        <span class="name" id="setup-{field.key}">{field.name}</span>
        <button
          type="button"
          class="step"
          title={field.fewer}
          aria-label={field.fewer}
          disabled={setup[field.key] <= limits[field.key].min}
          onclick={() => {
            step(field.key, -1);
          }}
        >
          <Icon name="minus" />
        </button>
        <output class="value" aria-labelledby="setup-{field.key}">{setup[field.key]}</output>
        <button
          type="button"
          class="step"
          title={field.more}
          aria-label={field.more}
          disabled={setup[field.key] >= limits[field.key].max}
          onclick={() => {
            step(field.key, 1);
          }}
        >
          <Icon name="plus" />
        </button>
      </div>
    {/each}
  </fieldset>
  <!-- The live regions are always there, so that what appears in them is announced. -->
  <div class="messages">
    <p class="message" role="status">
      {#if opening}<Icon name="online" />Opening the game…{/if}
    </p>
    <p class="message error" role="alert">
      {#if failure !== undefined}<Icon name="warning" />{openErrorText(failure)}{/if}
    </p>
  </div>
  <div class="choices">
    <button bind:this={playHere} type="button" class="choice primary" onclick={onplayhere}>
      <Icon name="here" />
      Play here
    </button>
    <!-- Not disabled while the game is being opened, which would drop the focus it holds. -->
    <button
      type="button"
      class="choice"
      aria-disabled={opening}
      onclick={(event) => {
        // A click does not focus a button everywhere (Safari): the focus follows the choice.
        event.currentTarget.focus();
        if (!opening) {
          onhost();
        }
      }}
    >
      <Icon name="online" />
      Host online
    </button>
  </div>
</main>

<style>
  .start {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 20px;
    box-sizing: border-box;
    min-height: 100dvh;
    max-width: 28rem;
    margin: 0 auto;
    padding: 32px 16px;
  }

  h1 {
    margin: 0;
    font-size: 1.75rem;
    letter-spacing: 0.01em;
  }

  .preview {
    display: grid;
    justify-items: center;
    gap: 10px;
    width: 100%;
  }

  /* The board of the setup, in miniature: as wide as its cells need, at most the screen. */
  .grid {
    display: grid;
    grid-template-columns: repeat(var(--cols), 1fr);
    grid-template-rows: repeat(var(--rows), 1fr);
    gap: 3px;
    box-sizing: border-box;
    aspect-ratio: var(--cols) / var(--rows);
    padding: 6px;
    border-radius: 10px;
    background: var(--board-bg);
  }

  .cell {
    border: 1px solid var(--cell-border);
    border-radius: 3px;
    background: var(--cell-bg);
  }

  .players {
    display: flex;
    gap: 6px;
    font-size: 1.25rem;
  }

  .setup {
    display: grid;
    gap: 8px;
    margin: 0;
    padding: 0;
    border: none;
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

  .step,
  .choice {
    border: 1px solid var(--cell-border);
    border-radius: 8px;
    background: var(--cell-bg);
    color: var(--fg);
    font: inherit;
    cursor: pointer;
    touch-action: manipulation;
  }

  .step {
    display: inline-grid;
    place-items: center;
    width: 40px;
    height: 40px;
    padding: 0;
  }

  .step:hover:not(:disabled),
  .choice:hover:not([aria-disabled="true"]) {
    border-color: var(--fg);
  }

  .step:disabled,
  .choice[aria-disabled="true"] {
    color: var(--muted);
    opacity: 0.5;
    cursor: not-allowed;
  }

  .step:focus-visible,
  .choice:focus-visible {
    outline: 3px solid var(--focus);
    outline-offset: 2px;
  }

  .choices {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(10rem, 1fr));
    gap: 10px;
    width: 100%;
  }

  .choice {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    min-height: 48px;
    padding: 0 16px;
    font-weight: 600;
  }

  .choice.primary {
    border-color: var(--fg);
    background: var(--fg);
    color: var(--bg);
  }

  .messages {
    display: grid;
    justify-items: center;
  }

  .message {
    display: flex;
    align-items: center;
    gap: 6px;
    margin: 0;
    color: var(--muted);
  }

  .error {
    color: var(--fg);
    font-weight: 600;
  }
</style>
