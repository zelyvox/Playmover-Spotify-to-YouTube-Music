<script lang="ts">
  // A small animated illustration for a source card. `play`: "loop" while
  // the card is selected, "once" while it is hovered, "rest" otherwise. Every
  // keyframe set starts and ends on the resting picture, so a single play
  // returns to it and the global reduced-motion rule leaves it standing.
  // CSS only, transform and opacity only.
  let { kind, play = "rest" }: { kind: "web" | "export" | "link"; play?: "loop" | "once" | "rest" } = $props();

  const TILES = [
    { x: 56, y: 20, c: "var(--c1)" },
    { x: 71, y: 20, c: "var(--c2)" },
    { x: 86, y: 20, c: "var(--c3)" },
    { x: 56, y: 35, c: "var(--c4)" },
    { x: 71, y: 35, c: "var(--c1)" },
    { x: 86, y: 35, c: "var(--c2)" },
  ];
  // Fanned resting places of the export files, and the way back into the box.
  const FILES = [
    { at: "translate(28 8) rotate(-16)", fx: 16, fy: 30, fr: 16 },
    { at: "translate(53 2)", fx: 0, fy: 32, fr: 0 },
    { at: "translate(78 4) rotate(16)", fx: -16, fy: 30, fr: -16 },
  ];
</script>

<div class={["art", kind, { go: play !== "rest", loop: play === "loop" }]} aria-hidden="true">
  <svg viewBox="0 0 120 64" preserveAspectRatio="xMidYMid meet">
    {#if kind === "web"}
      <!-- An app window: a green avatar signs in, then library tiles pop in. -->
      <rect class="win" x="16" y="5" width="88" height="54" rx="5" />
      <line class="bar" x1="16" y1="13" x2="104" y2="13" />
      <circle class="dotc" cx="21" cy="9" r="1.3" />
      <circle class="dotc" cx="25.5" cy="9" r="1.3" />
      <circle class="dotc" cx="30" cy="9" r="1.3" />
      <g transform="translate(36 29)">
        <g class="a acc-av">
          <circle r="9" class="sp-fill" />
          <circle cy="-2.4" r="3.2" class="white" />
          <path d="M-5.6 6.2a5.6 4.6 0 0 1 11.2 0Z" class="white" />
        </g>
      </g>
      <rect class="a acc-btn sp-fill" x="26" y="44" width="20" height="5" rx="2.5" />
      {#each TILES as tile, i (i)}
        <rect class="a acc-tile" x={tile.x} y={tile.y} width="12" height="12" rx="2.5" style:fill={tile.c} style:animation-delay="{i * 70}ms" />
      {/each}
    {:else if kind === "export"}
      <!-- A zip box: the lid opens and the files fan out of it. -->
      {#each FILES as f, i (i)}
        <g transform={f.at}>
          <g class="a exp-file" style:--fx="{f.fx}px" style:--fy="{f.fy}px" style:--fr="{f.fr}deg" style:animation-delay="{i * 90}ms">
            <path class="paper" d="M2 0h8l4 4v14a2 2 0 0 1-2 2H2a2 2 0 0 1-2-2V2a2 2 0 0 1 2-2Z" />
            <path class="fold" d="M10 0v4h4" />
            <line class="txt" x1="3" y1="9" x2="11" y2="9" />
            <line class="txt" x1="3" y1="13" x2="9" y2="13" />
          </g>
        </g>
      {/each}
      <rect class="box" x="40" y="35" width="40" height="23" rx="3" />
      <line class="zip" x1="60" y1="36" x2="60" y2="57" />
      <rect class="a lid" x="38" y="29" width="44" height="7" rx="2" />
    {:else}
      <!-- A chain link clicks shut and a playlist card slides in. -->
      <rect class="chain" x="10" y="25" width="30" height="14" rx="7" />
      <rect class="a chain link-r" x="30" y="25" width="30" height="14" rx="7" />
      <g transform="translate(35 32)">
        <g class="a spark">
          <line x1="0" y1="-12" x2="0" y2="-16" />
          <line x1="8" y1="-9" x2="11" y2="-12" />
          <line x1="-8" y1="-9" x2="-11" y2="-12" />
          <line x1="0" y1="12" x2="0" y2="16" />
        </g>
      </g>
      <g transform="translate(72 10)">
        <g class="a link-card">
          <rect class="paper" width="38" height="44" rx="4" />
          <rect class="cover" x="5" y="5" width="28" height="15" rx="2" />
          <rect class="a pl-line" x="5" y="25" width="26" height="3" rx="1.5" />
          <rect class="a pl-line" x="5" y="31" width="20" height="3" rx="1.5" style:animation-delay="80ms" />
          <rect class="a pl-line" x="5" y="37" width="14" height="3" rx="1.5" style:animation-delay="160ms" />
        </g>
      </g>
    {/if}
  </svg>
</div>

<style>
  .art {
    --sp: #1db954;
    --cycle: 3.6s;
    --it: 1;
    display: grid;
    place-items: center;
    height: 68px;
    border-radius: var(--r);
    background: color-mix(in srgb, var(--tint) 9%, var(--surface-2));
    overflow: hidden;
  }
  .art.web {
    --tint: var(--sp);
  }
  .art.export {
    --tint: var(--c3);
  }
  .art.link {
    --tint: var(--accent);
  }
  .art.loop {
    --it: infinite;
  }
  svg {
    width: 100%;
    height: 64px;
    overflow: visible;
  }
  .a {
    transform-box: fill-box;
    transform-origin: center;
  }

  /* --- shared strokes and fills --- */
  .win,
  .paper {
    fill: var(--surface);
    stroke: var(--line-3);
    stroke-width: 1;
  }
  .bar {
    stroke: var(--line-2);
    stroke-width: 1;
  }
  .dotc {
    fill: var(--line-3);
  }
  .sp-fill {
    fill: var(--sp);
  }
  .white {
    fill: #fff;
  }
  .fold {
    fill: none;
    stroke: var(--line-3);
    stroke-width: 1;
  }
  .txt {
    stroke: var(--line-2);
    stroke-width: 1.6;
    stroke-linecap: round;
  }

  /* --- account --- */
  .go .acc-av {
    animation: acc-av var(--cycle) var(--ease-enter) var(--it);
  }
  .acc-btn {
    transform-origin: left center;
    opacity: 0.85;
  }
  .go .acc-btn {
    animation: acc-btn var(--cycle) var(--ease-enter) var(--it);
  }
  .go .acc-tile {
    animation: acc-tile var(--cycle) var(--ease-enter) var(--it);
  }
  @keyframes acc-av {
    0% {
      transform: scale(1);
      opacity: 1;
    }
    6%,
    14% {
      transform: scale(0);
      opacity: 0;
    }
    24% {
      transform: scale(1.15);
      opacity: 1;
    }
    30%,
    100% {
      transform: scale(1);
      opacity: 1;
    }
  }
  @keyframes acc-btn {
    0% {
      transform: scaleX(1);
    }
    6%,
    26% {
      transform: scaleX(0);
    }
    38%,
    100% {
      transform: scaleX(1);
    }
  }
  @keyframes acc-tile {
    0% {
      transform: scale(1);
      opacity: 1;
    }
    6%,
    40% {
      transform: scale(0);
      opacity: 0;
    }
    50% {
      transform: scale(1.14);
      opacity: 1;
    }
    56%,
    100% {
      transform: scale(1);
      opacity: 1;
    }
  }

  /* --- data export --- */
  .box {
    fill: color-mix(in srgb, var(--c3) 26%, var(--surface));
    stroke: color-mix(in srgb, var(--c3) 70%, var(--line-3));
    stroke-width: 1;
  }
  .zip {
    stroke: color-mix(in srgb, var(--c3) 70%, var(--line-3));
    stroke-width: 1.6;
    stroke-dasharray: 2 2;
  }
  .lid {
    fill: color-mix(in srgb, var(--c3) 45%, var(--surface));
    stroke: color-mix(in srgb, var(--c3) 70%, var(--line-3));
    stroke-width: 1;
    transform-origin: 0% 100%;
    transform: rotate(-12deg);
  }
  .go .lid {
    animation: exp-lid var(--cycle) var(--ease-enter) var(--it);
  }
  .go .exp-file {
    animation: exp-file var(--cycle) var(--ease-enter) var(--it);
  }
  @keyframes exp-lid {
    0% {
      transform: rotate(-12deg);
    }
    6%,
    20% {
      transform: rotate(0deg);
    }
    34%,
    100% {
      transform: rotate(-12deg);
    }
  }
  @keyframes exp-file {
    0% {
      transform: none;
      opacity: 1;
    }
    6%,
    24% {
      transform: translate(var(--fx), var(--fy)) rotate(var(--fr)) scale(0.4);
      opacity: 0;
    }
    30% {
      opacity: 1;
    }
    46%,
    100% {
      transform: none;
      opacity: 1;
    }
  }

  /* --- link --- */
  .chain {
    fill: none;
    stroke: var(--accent);
    stroke-width: 3;
  }
  .go .link-r {
    animation: link-r var(--cycle) var(--ease-enter) var(--it);
  }
  .spark {
    stroke: var(--accent);
    stroke-width: 1.6;
    stroke-linecap: round;
    opacity: 0;
  }
  .go .spark {
    animation: link-spark var(--cycle) var(--ease) var(--it);
  }
  .cover {
    fill: color-mix(in srgb, var(--accent) 30%, var(--surface));
  }
  .pl-line {
    fill: var(--line-2);
    transform-origin: left center;
  }
  .go .link-card {
    animation: link-card var(--cycle) var(--ease-enter) var(--it);
  }
  .go .pl-line {
    animation: link-line var(--cycle) var(--ease-enter) var(--it);
  }
  @keyframes link-r {
    0% {
      transform: none;
      opacity: 1;
    }
    6%,
    22% {
      transform: translateX(12px);
      opacity: 0.35;
    }
    32% {
      transform: translateX(-1.5px);
      opacity: 1;
    }
    38%,
    100% {
      transform: none;
      opacity: 1;
    }
  }
  @keyframes link-spark {
    0%,
    30% {
      transform: scale(0.6);
      opacity: 0;
    }
    36% {
      transform: scale(1);
      opacity: 1;
    }
    50%,
    100% {
      transform: scale(1.25);
      opacity: 0;
    }
  }
  @keyframes link-card {
    0% {
      transform: none;
      opacity: 1;
    }
    6%,
    36% {
      transform: translateX(14px);
      opacity: 0;
    }
    48% {
      transform: translateX(-2px);
      opacity: 1;
    }
    54%,
    100% {
      transform: none;
      opacity: 1;
    }
  }
  @keyframes link-line {
    0% {
      transform: scaleX(1);
    }
    6%,
    48% {
      transform: scaleX(0);
    }
    60%,
    100% {
      transform: scaleX(1);
    }
  }
</style>
