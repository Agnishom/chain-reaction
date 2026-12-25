<!--
  The start screen, where the mode is chosen: the setup of the game (the board, previewed as it
  will be played, its size, the players and, under Advanced, the end rule and whether reactions
  are previewed), at the defaults or as last chosen in this browser, and one button per way to
  play: here, against the computer (with the analysis panel, or not), or online; and first, the
  saved game, if there is one (saved-game.ts): "Resume game" if it is unfinished, "Last game" (its
  review) if it is over. While a game is being opened online, it stays here, and so does why it
  could not be opened.
-->
<script lang="ts">
  import { untrack } from "svelte";
  import type { Download } from "./download.svelte";
  import DownloadBar from "./DownloadBar.svelte";
  import type { Board, EndRule, Setup, SetupLimits } from "./engine";
  import Glyph from "./Glyph.svelte";
  import Icon from "./Icon.svelte";
  import { cellsOf, extent, outline, tilingOf } from "./layout";
  import Notices from "./Notices.svelte";
  import { openErrorText } from "./online-text";
  import { type Mode, reloadSafe } from "./play.svelte";
  import { ruleName, ruleSummary, unavailabilityText } from "./rules-text";
  import type { Offer } from "./saved-game";
  import { type Update, offersUpdate } from "./update.svelte";
  import { type YouPlay, offered, youPlayChoices, youPlayName } from "./you-play";
  import {
    BOARD_KINDS,
    type BoardOracle,
    type Change,
    RULE_KINDS,
    type SetupField,
    choose,
    ruleOfKind,
    unavailability,
  } from "./setup";

  let {
    setup,
    limits,
    boards,
    mode,
    youPlay,
    onyouplay,
    previews,
    onpreviews,
    onsetup,
    onplayhere,
    oncomputer,
    onanalysis,
    onhost,
    download,
    onnearhost,
    update,
    onupdate,
    offer,
    onresume,
    notices,
  }: {
    setup: Setup;
    limits: SetupLimits;
    boards: BoardOracle;
    mode: Mode;
    /** The seat the player takes against the computer and when hosting, as chosen. */
    youPlay: YouPlay;
    /** Changes the seat the player takes. */
    onyouplay: (choice: YouPlay) => void;
    /** Whether a move whose reaction spreads is previewed before it is made. */
    previews: boolean;
    /** Turns the previews on or off. */
    onpreviews: (on: boolean) => void;
    /** Changes the setup shown. */
    onsetup: (setup: Setup) => void;
    /** Starts a hot-seat game of the setup shown. */
    onplayhere: () => void;
    /** Starts a game of the setup shown against the computer. */
    oncomputer: () => void;
    /** Starts a game of the setup shown against the computer, with the analysis panel. */
    onanalysis: () => void;
    /** Opens a game of the setup shown, for guests to join. */
    onhost: () => void;
    /** The download of what online play needs, shown while the game is being opened. */
    download: Download;
    /** The player is near *Host online* (pointer or focus on it): what it needs can be fetched. */
    onnearhost: () => void;
    /** Where the page stands with respect to a newer build of the site. */
    update: Update;
    /** Moves the page to the newer build: the only way it reloads for one. */
    onupdate: () => void;
    /** What is offered of the saved game, if anything. */
    offer: Offer | undefined;
    /** Opens the saved game: where it was, or its review if it is over. */
    onresume: () => void;
    /** Problems with saving games, each in a line until dismissed. */
    notices: readonly {
      readonly key: string;
      readonly text: string;
      readonly dismiss: () => void;
    }[];
  } = $props();

  /** The icon's source, and its licence, as the credits link them. */
  const BUBBLES = "https://game-icons.net/1x1/lorc/bubbles.html";
  const CC_BY = "https://creativecommons.org/licenses/by/3.0/";

  /** The steppers of the setup. */
  const FIELDS = [
    { key: "players", name: "Players", fewer: "Fewer players", more: "More players" },
    { key: "rows", name: "Rows", fewer: "Fewer rows", more: "More rows" },
    { key: "cols", name: "Columns", fewer: "Fewer columns", more: "More columns" },
  ] as const satisfies readonly { key: SetupField; name: string; fewer: string; more: string }[];

  /** The name of each kind of board on the start screen. */
  function boardName(kind: Board["kind"]): string {
    switch (kind) {
      case "classic":
        return "Classic";
      case "holes":
        return "Random";
      case "hexagon":
        return "Hexagon";
    }
  }

  const opening = $derived(mode.kind === "opening");
  /** Why the game could not be opened, if it could not. */
  const failure = $derived(
    mode.kind === "failed" && mode.failure.kind === "open" ? mode.failure.error : undefined,
  );

  /** A fresh seed for a random board: the randomness stays here, at the edge. */
  function drawSeed(): number {
    return crypto.getRandomValues(new Uint32Array(1))[0] ?? 0;
  }

  /** The seed of the random board shown, or of the next one. */
  let seed = drawSeed();

  /** What changed by itself in the last change, if anything did: a rule that fell back. */
  let note = $state<string>();

  /** Makes `asked`, and returns the setup it leads to. */
  function change(asked: Change): Setup {
    const next = choose(setup, asked, { limits, boards, seed });
    const was = setup.endRule.kind;
    const why = unavailability(was, next.players);
    note =
      asked.kind !== "rule" && next.endRule.kind !== was && why !== undefined
        ? `${ruleName(was)} is ${unavailabilityText(why).toLowerCase()}: the end rule is now ${ruleName(next.endRule.kind)}.`
        : undefined;
    onsetup(next);
    return next;
  }

  function reroll(): void {
    seed = drawSeed();
    change({ kind: "board", board: "holes" });
  }

  /** The board of the setup, in miniature, as it will be played. */
  const preview = $derived.by(() => {
    const tiling = tilingOf(setup.board);
    const size = extent(setup.rows, setup.cols, tiling);
    return {
      size,
      cells: cellsOf(setup).map((cell) => outline(cell, tiling, tiling === "square" ? 0.84 : 0.9)),
    };
  });

  /** The horizons that the board shown allows. */
  const horizons = $derived(boards.horizons(setup.rows, setup.cols, setup.board));

  /** Each rule as the setup would take it, and why it is not offered, if it is not. */
  const rules = $derived(
    RULE_KINDS.map((kind) => {
      const rule: EndRule = ruleOfKind(setup, kind, boards);
      return { kind, rule, why: unavailability(kind, setup.players) };
    }),
  );

  /** The seat shown: the choice, or the first if the players are too few for it. */
  const seat = $derived(offered(youPlay, setup.players));
  const seatChoices = $derived(youPlayChoices(setup.players));

  /** The saved game's button, if it is offered, and the first way to play. */
  let saved = $state<HTMLButtonElement>();
  let first = $state<HTMLButtonElement>();

  /** The words on the saved game's button. */
  function offerWords(saved: Offer): string {
    switch (saved.kind) {
      case "resume":
        return "Resume game";
      case "last":
        return "Last game";
    }
  }

  /** Whether the start screen gave the focus to its likeliest choice. */
  let focused = false;
  // The likeliest choice has the focus when the screen shows, so that a key starts a game: the
  // saved game, if offered. An offer that comes later (another tab saved) does not take the focus
  // from what the player is using; it moves only if the focus was lost (its button went away).
  $effect(() => {
    const likeliest = saved ?? first;
    untrack(() => {
      const active = document.activeElement;
      if (likeliest !== undefined && (!focused || active === null || active === document.body)) {
        focused = true;
        likeliest.focus({ preventScroll: true });
      }
    });
  });

  /** Sets the moves of a fixed horizon to what `input` holds, within the board's bounds. */
  function setHorizon(input: HTMLInputElement): void {
    const moves = input.valueAsNumber;
    const next = Number.isInteger(moves) ? change({ kind: "horizon", moves }) : setup;
    // The input shows the moves taken, also when they are those it showed before.
    input.value = next.endRule.kind === "fixedHorizon" ? String(next.endRule.moves) : "";
  }
</script>

<main class="start">
  <div class="title">
    <h1>Chain Reaction</h1>
    {#if offersUpdate(update) && reloadSafe(mode)}
      <button
        type="button"
        class="update"
        disabled={update.kind === "applying"}
        aria-busy={update.kind === "applying"}
        aria-label="Update to the latest version"
        onclick={onupdate}
      >
        <Icon name="update" />Update
      </button>
    {/if}
  </div>
  <div class="preview">
    <svg
      class="board"
      viewBox="-0.15 -0.15 {String(preview.size.x + 0.3)} {String(preview.size.y + 0.3)}"
      style:width="min(100%, {String((10 * preview.size.x) / preview.size.y)}rem)"
      aria-hidden="true"
    >
      {#each preview.cells as cell, i (i)}
        <path class="cell" d={cell} />
      {/each}
    </svg>
    <div class="players" aria-hidden="true">
      {#each { length: setup.players }, player (player)}
        <Glyph {player} />
      {/each}
    </div>
  </div>
  <div class="board-choice">
    <span></span>
    <fieldset class="kinds" disabled={opening}>
      <legend class="visually-hidden">Board</legend>
      {#each BOARD_KINDS as kind (kind)}
        <label class="kind">
          <input
            type="radio"
            class="visually-hidden"
            name="board"
            value={kind}
            checked={setup.board.kind === kind}
            onchange={() => {
              change({ kind: "board", board: kind });
            }}
          />
          {boardName(kind)}
        </label>
      {/each}
    </fieldset>
    <button
      type="button"
      class={["step", "reroll", { hidden: setup.board.kind !== "holes" }]}
      title="New random board"
      aria-label="New random board"
      disabled={opening}
      onclick={reroll}
    >
      <Icon name="shuffle" />
    </button>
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
            change({ kind: "step", field: field.key, delta: -1 });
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
            change({ kind: "step", field: field.key, delta: 1 });
          }}
        >
          <Icon name="plus" />
        </button>
      </div>
    {/each}
  </fieldset>
  <details class="advanced">
    <summary>
      Advanced<span class="current">{ruleName(setup.endRule.kind)}</span>
    </summary>
    <fieldset class="rules" disabled={opening}>
      <legend class="visually-hidden">End rule</legend>
      {#each rules as { kind, rule, why } (kind)}
        <label
          class={["rule", { unavailable: why !== undefined }]}
          title={why === undefined ? undefined : unavailabilityText(why)}
        >
          <input
            type="radio"
            name="end-rule"
            value={kind}
            checked={setup.endRule.kind === kind}
            disabled={why !== undefined}
            aria-describedby="rule-{kind}"
            onchange={() => {
              change({ kind: "rule", rule: kind });
            }}
          />
          <span class="rule-name">{ruleName(kind)}</span>
          <span class="rule-line" id="rule-{kind}">
            {why === undefined ? ruleSummary(rule) : unavailabilityText(why)}
          </span>
        </label>
      {/each}
      {#if setup.endRule.kind === "fixedHorizon"}
        <div class="horizon">
          <label for="horizon-moves">Moves</label>
          <input
            id="horizon-moves"
            type="number"
            inputmode="numeric"
            min={horizons?.moves.min}
            max={horizons?.moves.max}
            value={setup.endRule.moves}
            aria-describedby={horizons === undefined ? undefined : "horizon-range"}
            onchange={(event) => {
              setHorizon(event.currentTarget);
            }}
          />
          {#if horizons !== undefined}
            <span class="range" id="horizon-range">
              from {horizons.moves.min} to {horizons.moves.max}
            </span>
          {/if}
        </div>
      {/if}
    </fieldset>
    <label class="option">
      <input
        type="checkbox"
        checked={previews}
        onchange={(event) => {
          onpreviews(event.currentTarget.checked);
        }}
      />
      <span class="rule-name">Preview reactions</span>
    </label>
  </details>
  <!-- The live regions are always there, so that what appears in them is announced. -->
  <div class="messages">
    <p class="message" role="status">
      {#if opening}<Icon name="online" />Opening the game…{:else if note !== undefined}{note}{/if}
    </p>
    {#if opening}
      <DownloadBar {download} label="Downloading online play" />
    {/if}
    <p class="message error" role="alert">
      {#if failure !== undefined}<Icon name="warning" />{openErrorText(failure)}{/if}
    </p>
    <Notices
      {notices}
      onfocuslost={() => {
        (saved ?? first)?.focus({ preventScroll: true });
      }}
    />
  </div>
  <div class="choices">
    {#if offer !== undefined}
      <!-- Its name says the mode its icon shows, after the words on it. -->
      <button
        bind:this={saved}
        type="button"
        class="choice primary saved"
        aria-label={`${offerWords(offer)}, ${offer.name}`}
        onclick={onresume}
      >
        <Icon name={offer.icon} />
        {offerWords(offer)}
      </button>
    {/if}
    <label
      class="seat"
      title="The seat you take against the computer (with or without analysis), or when hosting online"
    >
      <span>You play</span>
      <select
        value={String(seat)}
        onchange={(event) => {
          const value = event.currentTarget.value;
          onyouplay(value === "random" ? "random" : Number(value));
        }}
      >
        {#each seatChoices as choice (choice)}
          <option value={String(choice)}>{youPlayName(choice)}</option>
        {/each}
      </select>
    </label>
    <button
      bind:this={first}
      type="button"
      class={["choice", { primary: offer === undefined }]}
      onclick={oncomputer}
    >
      <Icon name="computer" />
      Against the computer
    </button>
    <button type="button" class="choice" onclick={onanalysis}>
      <Icon name="tree" />
      Analyse against the computer
    </button>
    <!-- Not disabled while the game is being opened, which would drop the focus it holds. -->
    <button
      type="button"
      class="choice"
      aria-disabled={opening}
      onpointerenter={onnearhost}
      onfocus={onnearhost}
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
    <button type="button" class="choice hot-seat" onclick={onplayhere}>
      <Icon name="here" />
      Hot-seat
    </button>
  </div>
  <button type="button" class="credits" popovertarget="credits-popover">Credits</button>
</main>

<!-- The credits: the game's licence, the icon's (CC BY 3.0 asks for it), and the licences of the
     software it ships, on a page the build writes (scripts/licenses-page [ref:licenses-page]).
     Links open in a new tab: an installed app has no Back button to return from them. -->
<div id="credits-popover" class="popover" popover="auto" role="dialog" aria-label="Credits">
  <h2>Credits</h2>
  <p>
    Chain Reaction is under the
    <a href="./licenses.html" target="_blank" rel="noopener">MIT licence</a>.
  </p>
  <p>
    Icon adapted from <a href={BUBBLES} target="_blank" rel="noopener">Bubbles</a> by Lorc,
    game-icons.net, <a href={CC_BY} target="_blank" rel="noopener">CC BY 3.0</a>.
  </p>
  <p>
    <a class="licences" href="./licenses.html" target="_blank" rel="noopener">
      Licences of the software it uses
    </a>
  </p>
</div>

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
    /* Clear of the notch and the home indicator [ref:safe-areas]. */
    padding: max(32px, env(safe-area-inset-top)) max(16px, env(safe-area-inset-right))
      max(32px, env(safe-area-inset-bottom)) max(16px, env(safe-area-inset-left));
  }

  h1 {
    margin: 0;
    font-size: 1.75rem;
    letter-spacing: 0.01em;
  }

  /* At the foot of the start screen, quiet; as tall as a tap needs [ref:tap-size]. */
  .credits {
    margin-top: auto;
    min-height: var(--tap);
    padding: 8px 12px;
    border: none;
    background: none;
    color: var(--muted);
    font: inherit;
    font-size: 0.875rem;
    text-decoration: underline;
    cursor: pointer;
  }

  .credits:focus-visible {
    outline: 3px solid var(--focus);
    outline-offset: 2px;
  }

  .popover {
    box-sizing: border-box;
    width: min(22rem, calc(100vw - 32px));
    /* Below the notch and the status bar, if they reach that far [ref:safe-areas]. */
    margin: max(64px, calc(env(safe-area-inset-top) + 16px)) auto auto;
    padding: 16px;
    border: 1px solid var(--cell-border);
    border-radius: 12px;
    background: var(--bg);
    color: var(--fg);
    box-shadow: 0 8px 24px var(--shadow);
  }

  .popover h2 {
    margin: 0 0 8px;
    font-size: 1.125rem;
  }

  .popover p {
    margin: 8px 0 0;
    line-height: 1.45;
  }

  .popover a {
    color: inherit;
  }

  /* The link on a line of its own is as tall as a tap needs; those in a sentence are text
     [ref:tap-size]. */
  .popover .licences {
    display: inline-flex;
    align-items: center;
    min-height: var(--tap);
  }

  .popover a:focus-visible {
    outline: 3px solid var(--focus);
    outline-offset: 2px;
  }

  /* The title, and beside it the update button when a newer build waits; under it on a screen
     too narrow for both (320px). */
  .title {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: center;
    gap: 8px 12px;
  }

  /* Its icon and its word, as tall as a tap needs [ref:tap-size]. */
  .update {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-height: var(--tap);
    padding: 0 14px 0 10px;
  }

  .preview {
    display: grid;
    justify-items: center;
    gap: 10px;
    width: 100%;
  }

  /* The board of the setup, in miniature: as wide as its cells need, at most the screen. */
  .board {
    box-sizing: border-box;
    padding: 6px;
    border-radius: 10px;
    background: var(--board-bg);
  }

  .cell {
    fill: var(--cell-bg);
    stroke: var(--cell-border);
    stroke-width: 1px;
    stroke-linejoin: round;
    vector-effect: non-scaling-stroke;
  }

  /* The kinds of board, as one segmented control; the reroll beside it, under Random. The
     spacer on the left keeps the control centred, and gives way first on a narrow screen; then
     the segments narrow their padding, so that the row fits a 320px screen. Each control is as
     tall as a tap needs [ref:tap-size]. */
  .board-choice {
    display: grid;
    grid-template-columns: minmax(0, var(--tap)) auto var(--tap);
    align-items: center;
    gap: 8px;
    max-width: 100%;
  }

  .kinds {
    display: flex;
    margin: 0;
    padding: 0;
    border: none;
  }

  .kind {
    display: inline-grid;
    place-items: center;
    box-sizing: border-box;
    min-height: var(--tap);
    padding: 0 clamp(6px, 2vw, 12px);
    border: 1px solid var(--cell-border);
    background: var(--cell-bg);
    cursor: pointer;
    touch-action: manipulation;
  }

  .kind + .kind {
    margin-left: -1px;
  }

  .kind:first-of-type {
    border-radius: 8px 0 0 8px;
  }

  .kind:last-of-type {
    border-radius: 0 8px 8px 0;
  }

  .kind:hover {
    border-color: var(--fg);
    z-index: 1;
  }

  .kind:has(:checked) {
    border-color: var(--fg);
    background: var(--fg);
    color: var(--bg);
    font-weight: 600;
    z-index: 1;
  }

  .kind:has(:focus-visible) {
    outline: 3px solid var(--focus);
    outline-offset: 2px;
    z-index: 2;
  }

  .kinds:disabled .kind {
    opacity: 0.5;
    cursor: not-allowed;
  }

  .reroll.hidden {
    visibility: hidden;
  }

  /* The end rule, under a disclosure: one radio per rule, its line beside it. */
  .advanced {
    width: 100%;
  }

  /* Its one line in the middle of a tap's height [ref:tap-size]; a list item still, so that it
     keeps its disclosure marker. */
  .advanced summary {
    width: fit-content;
    margin: 0 auto;
    padding: calc((var(--tap) - 1lh) / 2) 8px;
    border-radius: 8px;
    cursor: pointer;
    font-weight: 600;
  }

  .advanced summary:focus-visible {
    outline: 3px solid var(--focus);
    outline-offset: 2px;
  }

  .current {
    margin-left: 0.5em;
    color: var(--muted);
    font-weight: 400;
  }

  .current::before {
    content: "· ";
  }

  .rules {
    display: grid;
    gap: 4px;
    margin: 8px 0 0;
    padding: 0;
    border: none;
  }

  /* Each rule and option is a row a tap can hit [ref:tap-size]. */
  .rule {
    display: grid;
    grid-template-columns: auto 1fr;
    column-gap: 10px;
    align-items: baseline;
    box-sizing: border-box;
    min-height: var(--tap);
    padding: 6px 10px;
    border: 1px solid transparent;
    border-radius: 8px;
    cursor: pointer;
  }

  .rule:hover:not(.unavailable) {
    border-color: var(--cell-border);
  }

  .rule:has(:checked) {
    border-color: var(--fg);
    background: var(--pill-bg);
  }

  .rule input {
    margin: 0;
    accent-color: var(--fg);
  }

  .rule-name {
    font-weight: 600;
  }

  .rule-line {
    grid-column: 2;
    color: var(--muted);
    font-size: 0.875rem;
  }

  .rule.unavailable {
    cursor: not-allowed;
    opacity: 0.55;
  }

  .option {
    display: flex;
    align-items: center;
    gap: 10px;
    box-sizing: border-box;
    min-height: var(--tap);
    margin-top: 8px;
    padding: 6px 10px;
    border: 1px solid transparent;
    border-radius: 8px;
    cursor: pointer;
  }

  .option:hover {
    border-color: var(--cell-border);
  }

  .option input {
    margin: 0;
    accent-color: var(--fg);
  }

  .horizon {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: flex-end;
    gap: 8px;
    padding: 4px 10px;
  }

  .horizon .range {
    color: var(--muted);
    font-size: 0.85rem;
    font-variant-numeric: tabular-nums;
  }

  .horizon input {
    box-sizing: border-box;
    width: 6rem;
    min-height: var(--tap); /* [ref:tap-size] */
    padding: 0 8px;
    border: 1px solid var(--cell-border);
    border-radius: 8px;
    background: var(--cell-bg);
    color: var(--fg);
    font: inherit;
    /* At least 16px, or iOS zooms in when it is focused [ref:no-focus-zoom]. */
    font-size: 1rem;
    font-variant-numeric: tabular-nums;
  }

  .horizon input:focus-visible {
    outline: 3px solid var(--focus);
    outline-offset: 2px;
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

  /* The steppers, as wide and tall as a tap needs [ref:tap-size]. */
  .field {
    display: grid;
    grid-template-columns: 6rem var(--tap) 3ch var(--tap);
    align-items: center;
    gap: 8px;
  }

  .value {
    text-align: center;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }

  .step,
  .update,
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
    width: var(--tap);
    height: var(--tap);
    padding: 0;
  }

  .step:hover:not(:disabled),
  .update:hover:not(:disabled),
  .choice:hover:not([aria-disabled="true"]) {
    border-color: var(--fg);
  }

  .step:disabled,
  .update:disabled,
  .choice[aria-disabled="true"] {
    color: var(--muted);
    opacity: 0.5;
    cursor: not-allowed;
  }

  .step:focus-visible,
  .update:focus-visible,
  .choice:focus-visible {
    outline: 3px solid var(--focus);
    outline-offset: 2px;
  }

  /* One way to play per row: three side by side would not fit their labels. */
  .choices {
    display: grid;
    grid-template-columns: 1fr;
    gap: 10px;
    width: 100%;
  }

  /* The seat taken against the computer and online, above the three ways to play that use it. */
  .seat {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    color: var(--muted);
    font-size: 0.85rem;
  }

  /* The saved game comes first, set apart from the ways to play a new one. */
  .saved {
    margin-bottom: 14px;
  }

  /* Hot-seat comes last, set apart from the three ways to play that use the seat. */
  .hot-seat {
    margin-top: 14px;
  }

  .seat select {
    min-height: var(--tap); /* [ref:tap-size] */
    border: 1px solid var(--cell-border);
    border-radius: 8px;
    background: var(--cell-bg);
    color: var(--fg);
    font: inherit;
    /* At least 16px, or iOS zooms in when it is focused [ref:no-focus-zoom]. */
    font-size: 1rem;
    cursor: pointer;
  }

  .seat select:hover {
    border-color: var(--fg);
  }

  .seat select:focus-visible {
    outline: 3px solid var(--focus);
    outline-offset: 2px;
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
