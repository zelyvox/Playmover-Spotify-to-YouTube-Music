<script lang="ts">
  // Hand-made SVG bar chart (Fluent): thin bars in one series colour, hairline
  // grid, the peak in full colour with its value. Drawn at the size it is
  // shown, so the text never scales.
  let {
    values,
    labels,
    title,
    format = (v: number) => String(v),
    height = 150,
    width = 600,
    showEvery = 1,
    color = "var(--accent)",
  }: {
    values: number[];
    labels: string[];
    title: string;
    format?: (v: number) => string;
    height?: number;
    /** Fallback width until the real one is measured. */
    width?: number;
    showEvery?: number;
    /** Series colour (a CSS colour or token). */
    color?: string;
  } = $props();

  let measured = $state(0);
  const W = $derived(measured || width);
  const padB = 22;
  const padT = 18;
  const plotH = $derived(height - padB - padT);
  const max = $derived(Math.max(1, ...values));
  const peak = $derived(values.indexOf(Math.max(...values)));
  const slot = $derived(W / Math.max(1, values.length));
  const bw = $derived(Math.max(3, Math.min(16, slot * 0.46)));
</script>

<div class="wrap" bind:clientWidth={measured} style:--sc={color}>
  <svg width={W} height={height} viewBox="0 0 {W} {height}" role="img" aria-label={title} class="chart">
    {#each [0.25, 0.5, 0.75] as g (g)}
      <line x1="0" x2={W} y1={padT + plotH * (1 - g)} y2={padT + plotH * (1 - g)} class="grid" />
    {/each}
    <line x1="0" x2={W} y1={padT + plotH + 0.5} y2={padT + plotH + 0.5} class="base" />
    {#each values as v, i (i)}
      {const h = $derived(Math.max(2, (v / max) * plotH))}
      {const x = $derived(i * slot + (slot - bw) / 2)}
      <rect {x} y={padT + plotH - h} width={bw} height={h} rx={Math.min(2, bw / 2)} class={["bar", { peak: i === peak }]} style:animation-delay="{i * 14}ms">
        <title>{labels[i]}: {format(v)}</title>
      </rect>
      {#if i === peak && v > 0}
        <text x={Math.min(W - 4, Math.max(4, x + bw / 2))} y={padT + plotH - h - 6} class="pv" text-anchor="middle">{format(v)}</text>
      {/if}
      {#if i % showEvery === 0}
        <text x={i * slot + slot / 2} y={height - 6} class="lbl" text-anchor="middle">{labels[i]}</text>
      {/if}
    {/each}
  </svg>
</div>

<style>
  .wrap {
    width: 100%;
    min-width: 0;
  }
  .chart {
    display: block;
    overflow: visible;
  }
  .grid {
    stroke: var(--line);
    stroke-width: 1;
    shape-rendering: crispEdges;
  }
  .base {
    stroke: var(--line-2);
    stroke-width: 1;
    shape-rendering: crispEdges;
  }
  .lbl {
    fill: var(--faint);
    font-size: 11px;
    font-family: var(--font);
  }
  .pv {
    fill: var(--text-2);
    font-size: 11px;
    font-family: var(--font);
    font-variant-numeric: tabular-nums;
  }
  .bar {
    fill: color-mix(in srgb, var(--sc) 42%, transparent);
    transform-box: fill-box;
    transform-origin: bottom;
    animation: grow 0.6s var(--ease) both;
    transition: fill var(--t-fast) var(--ease-soft);
  }
  .bar:hover,
  .bar.peak {
    fill: var(--sc);
  }
  @keyframes grow {
    from {
      transform: scaleY(0);
    }
  }
</style>
