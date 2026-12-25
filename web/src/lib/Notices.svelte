<!--
  Problems reported, one line each, until dismissed: online play's (OnlineStatus) and the saved
  game's (the start screen and the game screen).
-->
<script lang="ts">
  import { tick } from "svelte";
  import Icon from "./Icon.svelte";

  let {
    notices,
    onfocuslost,
  }: {
    /** Each problem: a key, unique among them, its line, and what dismisses it. */
    notices: readonly {
      readonly key: string;
      readonly text: string;
      readonly dismiss: () => void;
    }[];
    /** Gives the focus back to the screen, after a dismiss took it and no line is left to take it. */
    onfocuslost?: () => void;
  } = $props();

  /**
   * How long the region is in the page, empty, before it shows its lines, in milliseconds: lines
   * that a live region holds as it appears are not announced, and it appears with its screen,
   * which may show with a problem already reported (or one told a moment later, as another tab
   * answers). So every line is added to a region already there, and is announced; a line still
   * open is announced again on the next screen.
   */
  const SETTLE_MS = 100;

  /** Whether the region has been in the page long enough to announce what is added to it. */
  let settled = $state(false);
  $effect(() => {
    const timer = setTimeout(() => {
      settled = true;
    }, SETTLE_MS);
    return () => {
      clearTimeout(timer);
    };
  });
  const shown = $derived(settled ? notices : []);

  let list = $state<HTMLUListElement>();

  /**
   * Dismisses the line at `index`, whose button goes with it: if the focus went too, it moves to
   * the line that takes its place (or the one before), or, with none left, back to the screen.
   */
  async function dismiss(index: number, notice: (typeof notices)[number]): Promise<void> {
    notice.dismiss();
    await tick();
    const active = document.activeElement;
    if (active !== null && active !== document.body) {
      return;
    }
    const buttons = list?.querySelectorAll<HTMLButtonElement>("button.dismiss") ?? [];
    const next = buttons[Math.min(index, buttons.length - 1)];
    if (next === undefined) {
      onfocuslost?.();
    } else {
      next.focus();
    }
  }
</script>

<!-- The live region is there, empty, before any line is added, so that a line is announced. -->
<ul
  bind:this={list}
  class={["notices", { empty: shown.length === 0 }]}
  role="log"
  aria-live="assertive"
>
  {#each shown as notice, index (notice.key)}
    <li class="notice">
      <Icon name="warning" />
      <span class="text">{notice.text}</span>
      <button
        type="button"
        class="dismiss"
        title="Dismiss"
        aria-label="Dismiss"
        onclick={() => {
          void dismiss(index, notice);
        }}
      >
        <Icon name="dismiss" />
      </button>
    </li>
  {/each}
</ul>

<style>
  .notices {
    display: grid;
    gap: 4px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  /* Empty, it takes no room (nor a gap of its container's), but stays in the page to be heard. */
  .notices.empty {
    position: absolute;
  }

  .notice {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 4px 4px 4px 10px;
    border: 1px solid var(--cell-border);
    border-left: 4px solid var(--fg);
    border-radius: 8px;
    background: var(--cell-bg);
  }

  .text {
    flex: 1 1 auto;
    min-width: 0;
  }

  .dismiss {
    display: inline-grid;
    place-items: center;
    width: var(--tap); /* [ref:tap-size] */
    height: var(--tap);
    flex: none;
    padding: 0;
    border: none;
    border-radius: 6px;
    background: transparent;
    color: var(--fg);
    cursor: pointer;
  }

  .dismiss:hover {
    background: var(--pill-bg);
  }

  .dismiss:focus-visible {
    outline: 3px solid var(--focus);
    outline-offset: 1px;
  }
</style>
