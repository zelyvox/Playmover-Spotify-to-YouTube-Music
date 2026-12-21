<script lang="ts">
  // A small equalizer: bars that bounce out of phase while `active`, and rest
  // low and still otherwise (and under reduced motion, via the global rule).
  interface Props {
    active?: boolean;
    /** Box height in px; width follows the bar count. */
    size?: number;
    /** Bar colour; defaults to the current text colour. */
    color?: string;
    bars?: number;
  }
  let { active = false, size = 14, color, bars = 4 }: Props = $props();

  // Per-bar timing so the bars never move in step.
  const DUR = [0.92, 0.71, 1.04, 0.8, 0.66];
  const DELAY = [0, -0.34, -0.58, -0.17, -0.45];
  const bw = $derived(Math.max(2, Math.round(size / 6)));
  const gap = $derived(Math.max(1, Math.round(size / 9)));
</script>

<span
  class={["eq", { active }]}
  style:height="{size}px"
  style:gap="{gap}px"
  style:color={color}
  aria-hidden="true"
>
  {#each { length: bars } as _, i (i)}
    <span class="b" style:width="{bw}px" style:animation-duration="{DUR[i % 5]}s" style:animation-delay="{DELAY[i % 5]}s"></span>
  {/each}
</span>

<style>
  .eq {
    display: inline-flex;
    align-items: flex-end;
    flex: none;
  }
  .b {
    height: 100%;
    border-radius: 1px;
    background: currentColor;
    transform: scaleY(0.22);
    transform-origin: bottom;
    transition: transform var(--t-slow) var(--ease);
  }
  .eq.active .b {
    animation-name: eq-bounce;
    animation-timing-function: ease-in-out;
    animation-iteration-count: infinite;
    animation-direction: alternate;
  }
  @keyframes eq-bounce {
    0% {
      transform: scaleY(0.2);
    }
    35% {
      transform: scaleY(0.95);
    }
    60% {
      transform: scaleY(0.45);
    }
    100% {
      transform: scaleY(0.8);
    }
  }
</style>
