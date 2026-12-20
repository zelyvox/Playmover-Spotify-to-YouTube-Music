<script lang="ts">
  // A locale-formatted number that eases to its new value instead of jumping.
  import { untrack } from "svelte";
  import { Tween } from "svelte/motion";
  import { cubicOut } from "svelte/easing";
  import { num } from "$lib/i18n/index.svelte";
  import { dur } from "$lib/motion.svelte";

  let { value }: { value: number } = $props();

  const tw = new Tween(0, { easing: cubicOut });
  $effect(() => {
    const v = value;
    const gap = untrack(() => Math.abs(v - tw.current));
    void tw.set(v, { duration: dur(Math.min(900, 380 + gap * 0.6)) });
  });
</script>

{num(Math.round(tw.current))}
