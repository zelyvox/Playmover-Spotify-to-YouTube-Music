<script lang="ts">
  // Minimal hand-made SVG bar chart. Values share one scale; the peak is highlighted.
  let {
    values,
    labels,
    title,
    format = (v: number) => String(v),
    height = 150,
    width = 600,
    showEvery = 1,
  }: {
    values: number[];
    labels: string[];
    title: string;
    format?: (v: number) => string;
    height?: number;
    width?: number;
    showEvery?: number;
  } = $props();

  const uid = `bc${Math.random().toString(36).slice(2, 8)}`;
  const W = $derived(width);
  const padB = 22;
  const max = $derived(Math.max(1, ...values));
  const peak = $derived(values.indexOf(Math.max(...values)));
  const slot = $derived(W / Math.max(1, values.length));
  const bw = $derived(Math.max(4, slot * 0.62));
</script>

<svg viewBox="0 0 {W} {height}" role="img" aria-label={title} class="chart">
  <defs>
    <linearGradient id="{uid}-g" x1="0" y1="1" x2="0" y2="0">
      <stop offset="0" stop-color="#4fb8e8" stop-opacity="0.55" />
      <stop offset="1" stop-color="#9f8cff" stop-opacity="0.95" />
    </linearGradient>
    <linearGradient id="{uid}-p" x1="0" y1="1" x2="0" y2="0">
      <stop offset="0" stop-color="#9f8cff" />
      <stop offset="1" stop-color="#f2617a" />
    </linearGradient>
  </defs>
  {#each [0.25, 0.5, 0.75, 1] as g (g)}
    <line x1="0" x2={W} y1={(height - padB) * (1 - g)} y2={(height - padB) * (1 - g)} class="grid" />
  {/each}
  {#each values as v, i (i)}
    {@const h = Math.max(2, (v / max) * (height - padB - 6))}
    <rect
      x={i * slot + (slot - bw) / 2}
      y={height - padB - h}
      width={bw}
      height={h}
      rx={Math.min(4, bw / 2)}
      fill="url(#{uid}-{i === peak ? 'p' : 'g'})"
      class="bar"
      style:animation-delay="{i * 18}ms"
    >
      <title>{labels[i]}: {format(v)}</title>
    </rect>
    {#if i % showEvery === 0}
      <text x={i * slot + slot / 2} y={height - 6} class="lbl" text-anchor="middle">{labels[i]}</text>
    {/if}
  {/each}
</svg>

<style>
  .chart {
    width: 100%;
    height: auto;
    display: block;
    max-height: 240px;
    margin: 0 auto;
    overflow: visible;
  }
  .grid {
    stroke: rgba(255, 255, 255, 0.05);
    stroke-width: 1;
    vector-effect: non-scaling-stroke;
  }
  .lbl {
    fill: var(--faint);
    font-size: 11px;
    font-family: var(--font);
  }
  .bar {
    transform-box: fill-box;
    transform-origin: bottom;
    animation: grow 0.6s var(--ease) both;
  }
  @keyframes grow {
    from {
      transform: scaleY(0);
    }
  }
</style>
