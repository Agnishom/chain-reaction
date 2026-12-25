<!--
  The state of online play, at a glance: the connection to the game (or why there is none), and
  every problem reported, until it is dismissed. Shown only while this device is in an online
  game, or on its way to one.
-->
<script lang="ts">
  import type { Download } from "./download.svelte";
  import DownloadBar from "./DownloadBar.svelte";
  import Icon from "./Icon.svelte";
  import type { IconName } from "./icons";
  import { connectionText, joinErrorText, openErrorText, problemText } from "./online-text";
  import type { Connection, Notice } from "./online.svelte";
  import type { Mode } from "./play.svelte";

  let {
    mode,
    download,
    ondismiss,
  }: {
    mode: Mode;
    /** The download of what online play needs, shown while the game is being joined or opened. */
    download: Download;
    ondismiss: (id: number) => void;
  } = $props();

  function iconOf(connection: Connection): IconName {
    switch (connection.kind) {
      case "hosting":
      case "connected":
        return "remote";
      case "connecting":
        return "online";
      case "reconnecting":
      case "closed":
      case "ended":
        return "disconnected";
    }
  }

  /** How the link to the game is shown, if this device has one or is making one. */
  const status = $derived.by((): { readonly icon: IconName; readonly text: string } | undefined => {
    switch (mode.kind) {
      case "start":
      case "hotSeat":
      case "computer":
      case "review":
        return undefined;
      case "opening":
        return { icon: "online", text: "Opening the game…" };
      case "joining":
        return { icon: "online", text: "Joining…" };
      case "hosting":
      case "guest":
        return {
          icon: iconOf(mode.online.connection),
          text: connectionText(mode.online.connection),
        };
      case "failed":
        switch (mode.failure.kind) {
          case "open":
            return { icon: "warning", text: openErrorText(mode.failure.error) };
          case "join":
            return { icon: "warning", text: joinErrorText(mode.failure.error) };
        }
    }
  });

  const notices = $derived.by((): readonly Notice[] => {
    switch (mode.kind) {
      case "hosting":
      case "guest":
        return mode.online.notices;
      case "start":
      case "hotSeat":
      case "computer":
      case "opening":
      case "joining":
      case "failed":
      case "review":
        return [];
    }
  });
</script>

{#if status !== undefined}
  <section class="online" aria-label="Online game">
    <p class="status" role="status">
      <Icon name={status.icon} />
      <span>{status.text}</span>
    </p>
    {#if mode.kind === "opening" || mode.kind === "joining"}
      <DownloadBar {download} label="Downloading online play" />
    {/if}
    {#if notices.length > 0}
      <ul class="notices" role="log" aria-live="assertive">
        {#each notices as notice (notice.id)}
          <li class="notice">
            <Icon name="warning" />
            <span class="text">{problemText(notice.problem)}</span>
            <button
              type="button"
              class="dismiss"
              title="Dismiss"
              aria-label="Dismiss"
              onclick={() => {
                ondismiss(notice.id);
              }}
            >
              <Icon name="dismiss" />
            </button>
          </li>
        {/each}
      </ul>
    {/if}
  </section>
{/if}

<style>
  .online {
    display: grid;
    gap: 6px;
  }

  .status {
    display: flex;
    align-items: center;
    gap: 6px;
    margin: 0;
    color: var(--muted);
  }

  .notices {
    display: grid;
    gap: 4px;
    margin: 0;
    padding: 0;
    list-style: none;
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
    width: 32px;
    height: 32px;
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
