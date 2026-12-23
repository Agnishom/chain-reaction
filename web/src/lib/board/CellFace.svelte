<!--
  What a cell holds, drawn in a 100 × 100 box. A cell has threshold − 1 slots, the most chips a
  stable vertex holds, so the threshold reads without numbers; chips fill the slots in their
  owner's glyph and colour. A vertex with more chips than slots is unstable, which happens only
  during an animation: it shows its count in a burst. The ghost is the chip that adding one here
  would add, shown by the board on hover and focus.
-->
<script lang="ts">
  import type { Content, Player } from "../engine";
  import { glyphPath, identity, playerColour } from "../players";

  let {
    threshold,
    content,
    ghost,
  }: { threshold: number; content: Content; ghost: Player | undefined } = $props();

  type Point = readonly [number, number];

  /** Where `count` slots sit: one in the centre, two on a diagonal, three in a triangle, … */
  function slotsOf(count: number): readonly Point[] {
    if (count === 1) {
      return [[50, 50]];
    }
    const start = count === 2 ? (-3 * Math.PI) / 4 : -Math.PI / 2;
    const radius = count <= 3 ? 21 : 30;
    return Array.from({ length: count }, (_, i) => {
      const angle = start + (2 * Math.PI * i) / count;
      return [50 + radius * Math.cos(angle), 50 + radius * Math.sin(angle)] as const;
    });
  }

  /** The radius of a chip, when there are `count` slots. */
  function chipRadius(count: number): number {
    return count <= 1 ? 24 : count === 2 ? 18 : count === 3 ? 16 : 12;
  }

  /** An eight-pointed burst around the centre, for an unstable vertex. */
  const BURST = Array.from({ length: 16 }, (_, i) => {
    const angle = -Math.PI / 2 + (Math.PI * i) / 8;
    const radius = i % 2 === 0 ? 47 : 36;
    return `${(50 + radius * Math.cos(angle)).toFixed(2)},${(50 + radius * Math.sin(angle)).toFixed(2)}`;
  }).join(" ");

  const slots = $derived(slotsOf(Math.max(threshold - 1, 0)));
  const radius = $derived(chipRadius(slots.length));
  const chips = $derived.by(() => {
    switch (content.kind) {
      case "empty":
        return 0;
      case "owned":
        return content.chips;
    }
  });
  const owner = $derived.by(() => {
    switch (content.kind) {
      case "empty":
        return undefined;
      case "owned":
        return content.owner;
    }
  });
  /** Where the ghost goes: the next free slot, or the centre if the chip would make it fire. */
  const ghostAt = $derived(slots[chips] ?? ([50, 50] as const));
</script>

<svg class="face" viewBox="0 0 100 100" aria-hidden="true">
  {#if owner !== undefined && chips > slots.length}
    <polygon class="burst" points={BURST} style:stroke={playerColour(owner)} />
    <text x="50" y="52" class="count" style:fill={playerColour(owner)}>{chips}</text>
  {:else}
    {#each slots as [x, y], i (i)}
      {#if owner !== undefined && i < chips}
        <path
          class="chip"
          d={glyphPath(identity(owner).glyph)}
          transform="translate({x} {y}) scale({radius})"
          style:fill={playerColour(owner)}
        />
      {:else}
        <circle class="slot" cx={x} cy={y} r={radius * 0.72} />
      {/if}
    {/each}
  {/if}
  {#if ghost !== undefined}
    <path
      class="ghost"
      d={glyphPath(identity(ghost).glyph)}
      transform="translate({ghostAt[0]} {ghostAt[1]}) scale({radius})"
      style:fill={playerColour(ghost)}
    />
  {/if}
</svg>

<style>
  .face {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    pointer-events: none;
  }

  .slot {
    fill: none;
    stroke: var(--slot);
    stroke-width: 1.25px;
    vector-effect: non-scaling-stroke;
  }

  .chip {
    stroke: var(--chip-edge);
    stroke-width: 1px;
    vector-effect: non-scaling-stroke;
  }

  .burst {
    fill: none;
    stroke-width: 2px;
    stroke-linejoin: round;
    vector-effect: non-scaling-stroke;
  }

  .count {
    font-size: 40px;
    font-weight: 700;
    text-anchor: middle;
    dominant-baseline: middle;
  }

  /* The board shows the ghost on hover and focus of a playable cell. */
  .ghost {
    opacity: 0;
    transition: opacity 120ms;
  }
</style>
