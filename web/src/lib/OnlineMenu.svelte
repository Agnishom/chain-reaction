<!--
  Hosting a game online: a toolbar button and its popover. Before the game is opened, the
  popover is the lobby, where each seat is here or open; once it is open, it holds the link that
  guests join with, and the seats as they fill.
-->
<script lang="ts">
  import type { SeatChoice } from "./engine";
  import Glyph from "./Glyph.svelte";
  import Icon from "./Icon.svelte";
  import type { IconName } from "./icons";
  import { openErrorText } from "./online-text";
  import type { Seat } from "./online.svelte";
  import { type Play, defaultChoices } from "./play.svelte";
  import { playerColour, playerTitle } from "./players";

  let { play, players }: { play: Play; players: number } = $props();

  const mode = $derived(play.mode);

  /** The lobby's choices while the popover is open, one per player. */
  let choices = $state<SeatChoice[]>([]);
  /** Whether the link was just copied. */
  let copied = $state(false);
  let linkField = $state<HTMLInputElement>();

  function onbeforetoggle(event: ToggleEvent): void {
    if (event.newState === "open") {
      choices = defaultChoices(players);
      copied = false;
    }
  }

  const anyOpen = $derived(choices.some((choice) => choice.kind === "open"));

  async function copy(link: string): Promise<void> {
    try {
      await navigator.clipboard.writeText(link);
      copied = true;
    } catch {
      // No clipboard (permission denied, or an insecure page): select the link to copy by hand.
      linkField?.select();
    }
  }

  /** How a seat of the open game is shown: an icon and its state. */
  function stateOf(seat: Seat): { readonly icon: IconName; readonly text: string } {
    switch (seat.kind) {
      case "here":
        return { icon: "here", text: "Here" };
      case "remote":
        return seat.connected
          ? { icon: "remote", text: "Joined" }
          : { icon: "disconnected", text: "Disconnected" };
      case "open":
        return { icon: "open", text: "Waiting" };
    }
  }

  /** The two choices of a seat. */
  const OPTIONS = [
    { kind: "here", icon: "here", text: "Here" },
    { kind: "open", icon: "open", text: "Open" },
  ] as const satisfies readonly { kind: SeatChoice["kind"]; icon: IconName; text: string }[];
</script>

<button
  type="button"
  class={["tool", { active: mode.kind === "hosting" }]}
  title="Play online"
  aria-label="Play online"
  popovertarget="online-popover"
>
  <Icon name="online" />
</button>

<div id="online-popover" class="popover" popover="auto" {onbeforetoggle}>
  {#if mode.kind === "hosting"}
    {@render hosting(mode.link, mode.online.seats)}
  {:else if mode.kind === "opening"}
    <p class="message" role="status">Opening the game…</p>
  {:else}
    <form
      class="lobby"
      aria-label="Seats"
      onsubmit={(event) => {
        event.preventDefault();
        void play.host(choices);
      }}
    >
      {#if mode.kind === "failed" && mode.failure.kind === "open"}
        <p class="message error" role="alert">
          <Icon name="warning" />{openErrorText(mode.failure.error)}
        </p>
      {/if}
      {#each choices as choice, player (player)}
        <fieldset class="seat" style:--colour={playerColour(player)}>
          <legend class="visually-hidden">{playerTitle(player)}</legend>
          <Glyph {player} />
          <span class="name" aria-hidden="true">{playerTitle(player)}</span>
          <span class="options">
            {#each OPTIONS as option (option.kind)}
              <label class="option">
                <input
                  type="radio"
                  name="seat-{player}"
                  value={option.kind}
                  checked={choice.kind === option.kind}
                  onchange={() => {
                    choices[player] = { kind: option.kind };
                  }}
                />
                <Icon name={option.icon} />{option.text}
              </label>
            {/each}
          </span>
        </fieldset>
      {/each}
      <button type="submit" class="start" disabled={!anyOpen}>
        <Icon name="online" />
        Open game
      </button>
    </form>
  {/if}
</div>

{#snippet hosting(link: string, seats: readonly Seat[])}
  <div class="hosting">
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
        type="button"
        class="tool"
        title={copied ? "Copied" : "Copy link"}
        aria-label={copied ? "Copied" : "Copy link"}
        onclick={() => {
          void copy(link);
        }}
      >
        <Icon name={copied ? "copied" : "copy"} />
      </button>
    </div>
    <ul class="seats" aria-label="Seats">
      {#each seats as seat, player (player)}
        <li class="seat" style:--colour={playerColour(player)}>
          <Glyph {player} />
          <span class="name">{playerTitle(player)}</span>
          {@render seatState(seat)}
        </li>
      {/each}
    </ul>
  </div>
{/snippet}

{#snippet seatState(seat: Seat)}
  <span class={["state", seat.kind]}><Icon name={stateOf(seat).icon} />{stateOf(seat).text}</span>
{/snippet}

<style>
  .tool {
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

  .tool:hover {
    border-color: var(--fg);
  }

  .tool.active {
    border-color: var(--fg);
    border-width: 2px;
  }

  .tool:focus-visible,
  .start:focus-visible,
  .option:focus-within,
  .link input:focus-visible {
    outline: 3px solid var(--focus);
    outline-offset: 1px;
  }

  .popover {
    box-sizing: border-box;
    width: min(26rem, calc(100vw - 32px));
    margin: 64px auto auto;
    padding: 16px;
    border: 1px solid var(--cell-border);
    border-radius: 12px;
    background: var(--bg);
    color: var(--fg);
    box-shadow: 0 8px 24px var(--shadow);
  }

  .lobby,
  .hosting {
    display: grid;
    gap: 10px;
  }

  .seats {
    display: grid;
    gap: 6px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .seat {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    margin: 0;
    padding: 0;
    border: none;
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

  .options {
    display: inline-flex;
    flex: none;
    border: 1px solid var(--cell-border);
    border-radius: 8px;
    overflow: hidden;
  }

  .option {
    position: relative;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    min-height: 36px;
    padding: 0 10px;
    background: var(--cell-bg);
    cursor: pointer;
  }

  .option:has(input:checked) {
    background: var(--fg);
    color: var(--bg);
    font-weight: 600;
  }

  /* The radio buttons are drawn by their labels; the inputs stay focusable. */
  .option input {
    position: absolute;
    opacity: 0;
    pointer-events: none;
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

  .link {
    display: flex;
    gap: 6px;
  }

  .link input {
    flex: 1 1 auto;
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

  .message {
    display: flex;
    align-items: center;
    gap: 6px;
    margin: 0;
  }

  .error {
    color: var(--fg);
    font-weight: 600;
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

  .start:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }
</style>
