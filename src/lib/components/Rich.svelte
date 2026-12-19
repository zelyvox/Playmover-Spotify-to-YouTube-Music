<script lang="ts">
  // Renders translation text with **bold** and `code` markers, without {@html}.
  let { text }: { text: string } = $props();

  const parts = $derived.by(() => {
    const out: { kind: "t" | "b" | "c"; v: string }[] = [];
    const re = /\*\*(.+?)\*\*|`(.+?)`/g;
    let last = 0;
    let m: RegExpExecArray | null;
    while ((m = re.exec(text))) {
      if (m.index > last) out.push({ kind: "t", v: text.slice(last, m.index) });
      out.push(m[1] !== undefined ? { kind: "b", v: m[1] } : { kind: "c", v: m[2] });
      last = re.lastIndex;
    }
    if (last < text.length) out.push({ kind: "t", v: text.slice(last) });
    return out;
  });
</script>

{#each parts as p, i (i)}{#if p.kind === "b"}<strong>{p.v}</strong>{:else if p.kind === "c"}<code class="inline">{p.v}</code>{:else}{p.v}{/if}{/each}
