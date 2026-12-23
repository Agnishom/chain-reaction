<!-- A line icon, in the current colour. Decorative: its button or its title names it. -->

<script lang="ts">
  import { type IconName, iconPath } from "./icons";

  let { name }: { name: IconName } = $props();
</script>

<svg class="icon" viewBox="0 0 24 24" aria-hidden="true">
  <path d={iconPath(name)} />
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
