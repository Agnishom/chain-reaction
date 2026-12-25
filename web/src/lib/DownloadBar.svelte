<!--
  A download in progress, as a slim bar: its share, or indeterminate if the share is unknown, and
  a note if it has stalled. It appears only once the download has run for a moment, so that a
  module already cached shows nothing.
-->
<script lang="ts">
  import { type Download, shareOf } from "./download.svelte";

  let { download, label }: { download: Download; label: string } = $props();

  /** The share of the download that has arrived, if it is running and the share is known. */
  const share = $derived(download.kind === "running" ? shareOf(download) : undefined);
</script>

{#if download.kind === "running"}
  <div class="download">
    <!-- A progress element without a value is indeterminate. -->
    {#if share === undefined}
      <progress aria-label={label}></progress>
    {:else}
      <progress aria-label={label} value={share}></progress>
    {/if}
    {#if download.stalled}
      <span class="stalled">Slow connection</span>
    {/if}
  </div>
{/if}

<style>
  .download {
    display: grid;
    /* Aligned as its container aligns its own items: centred on the start screen. */
    justify-items: inherit;
    gap: 4px;
    padding-top: 6px;
    /* Hidden, from screen readers too, until the download has run for a moment. */
    visibility: hidden;
    animation: appear 0s 300ms forwards;
  }

  @keyframes appear {
    to {
      visibility: visible;
    }
  }

  progress {
    width: 240px;
    max-width: 100%;
    height: 6px;
    border: none;
    border-radius: 3px;
    background: var(--cell-border);
    color: var(--fg);
    appearance: none;
  }

  progress::-webkit-progress-bar {
    border-radius: 3px;
    background: var(--cell-border);
  }

  progress::-webkit-progress-value {
    border-radius: 3px;
    background: var(--fg);
  }

  progress::-moz-progress-bar {
    border-radius: 3px;
    background: var(--fg);
  }

  /* Unknown share: a segment slides along the track. */
  progress:indeterminate {
    background:
      linear-gradient(90deg, transparent 40%, var(--fg) 40% 60%, transparent 60%) 0 0 / 250% 100%,
      var(--cell-border);
    animation: slide 1.2s linear infinite;
  }

  progress:indeterminate::-webkit-progress-bar {
    background: transparent;
  }

  progress:indeterminate::-moz-progress-bar {
    background: transparent;
  }

  @keyframes slide {
    from {
      background-position-x: 100%;
    }
    to {
      background-position-x: 0%;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    progress:indeterminate {
      animation: none;
      background-position-x: 50%;
    }
  }

  .stalled {
    color: var(--muted);
    font-size: 0.875rem;
  }
</style>
