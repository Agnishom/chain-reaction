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
  import Notices from "./Notices.svelte";
  import { connectionText, joinErrorText, openErrorText, problemText } from "./online-text";
  import type { Connection, Notice } from "./online.svelte";
  import type { Mode } from "./play.svelte";

  let {
    mode,
    download,
    ondismiss,
    onfocuslost,
  }: {
    mode: Mode;
    /** The download of what online play needs, shown while the game is being joined or opened. */
    download: Download;
    ondismiss: (id: number) => void;
    /** Gives the focus back to the screen, after a dismiss took it with the last problem. */
    onfocuslost: () => void;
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
    <Notices
      notices={notices.map((notice) => ({
        key: String(notice.id),
        text: problemText(notice.problem),
        dismiss: () => {
          ondismiss(notice.id);
        },
      }))}
      {onfocuslost}
    />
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
</style>
