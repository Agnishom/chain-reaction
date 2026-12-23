<!-- A line icon, in the current colour. Decorative: its button or its title names it. -->
<script lang="ts" module>
  export type IconName =
    | "newGame"
    | "setup"
    | "replay"
    | "skip"
    | "crown"
    | "skipped"
    | "endless"
    | "minus"
    | "plus"
    | "start";

  function pathOf(name: IconName): string {
    switch (name) {
      case "newGame":
        return "M20 12a8 8 0 1 1-2.6-5.9L20 8.5M20 3.5v5h-5";
      case "setup":
        return "M4 6h9M17 6h3M15 4v4M4 12h3M11 12h9M9 10v4M4 18h11M19 18h1M17 16v4";
      case "replay":
        return "M4 12a8 8 0 1 0 2.6-5.9L4 8.5M4 3.5v5h5M10 9l5 3-5 3z";
      case "skip":
        return "M5 5l10 7-10 7zM19 5v14";
      case "crown":
        return "M3 8l4.5 4L12 5l4.5 7L21 8l-2 10H5z";
      case "skipped":
        return "M3 17a9 8 0 0 1 16-5M19 6v6h-6";
      case "endless":
        return "M12 12c-2-2.7-4-4-6-4a4 4 0 0 0 0 8c2 0 4-1.3 6-4zm0 0c2 2.7 4 4 6 4a4 4 0 0 0 0-8c-2 0-4 1.3-6 4z";
      case "minus":
        return "M5 12h14";
      case "plus":
        return "M12 5v14M5 12h14";
      case "start":
        return "M7 4l13 8-13 8z";
    }
  }
</script>

<script lang="ts">
  let { name }: { name: IconName } = $props();
</script>

<svg class="icon" viewBox="0 0 24 24" aria-hidden="true">
  <path d={pathOf(name)} />
</svg>

<style>
  .icon {
    width: 1.25em;
    height: 1.25em;
    flex: none;
    fill: none;
    stroke: currentColor;
    stroke-width: 2;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
</style>
