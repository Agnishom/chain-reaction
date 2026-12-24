<!--
  A QR code, drawn from its module matrix. Always dark modules on a light background with a quiet
  zone, in both themes: an inverted code scans badly on many phones.
-->
<script lang="ts">
  import type { QrMatrix } from "./engine";
  import { drawQr } from "./qr";

  let { matrix, label }: { matrix: QrMatrix; label: string } = $props();

  const drawing = $derived(drawQr(matrix));
</script>

<svg
  class="qr"
  viewBox="0 0 {drawing.size} {drawing.size}"
  role="img"
  aria-label={label}
  shape-rendering="crispEdges"
>
  <rect width={drawing.size} height={drawing.size} fill="#fff" />
  <path d={drawing.path} fill="#000" />
</svg>

<style>
  .qr {
    display: block;
    width: min(100%, 14rem);
    height: auto;
    justify-self: center;
    border-radius: 6px;
  }
</style>
