<!-- A player's glyph, in the player's colour. Decorative: the accessible name is given nearby. -->
<script lang="ts">
  import type { Player } from "./engine";
  import { glyphPath, identity, playerColour } from "./players";

  let { player }: { player: Player } = $props();
</script>

<svg class="glyph" viewBox="-1.2 -1.2 2.4 2.4" aria-hidden="true">
  <path d={glyphPath(identity(player).glyph)} style:fill={playerColour(player)} />
</svg>

<style>
  .glyph {
    width: 1em;
    height: 1em;
    flex: none;
    vertical-align: -0.125em;
  }
</style>
