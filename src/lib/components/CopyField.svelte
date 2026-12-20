<script lang="ts">
  import { t } from "$lib/i18n/index.svelte";
  import Icon from "./Icon.svelte";

  let { value }: { value: string } = $props();
  let copied = $state(false);
  let timer: ReturnType<typeof setTimeout> | undefined;

  async function copy() {
    try {
      await navigator.clipboard.writeText(value);
      copied = true;
      clearTimeout(timer);
      timer = setTimeout(() => (copied = false), 1600);
    } catch {
      copied = false;
    }
  }
</script>

<div class="cf">
  <code>{value}</code>
  <button class="btn sm" onclick={copy} aria-label={t("common.copy")}>
    <Icon name={copied ? "check" : "copy"} size={14} stroke={copied ? 2.4 : 1.8} />
    {copied ? t("common.copied") : t("common.copy")}
  </button>
  <span class="sr-only" aria-live="polite">{copied ? t("common.copied") : ""}</span>
</div>

<style>
  .cf {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-top: 8px;
    padding: 6px 6px 6px 12px;
    border-radius: var(--r);
    background: var(--bg-2);
    border: 1px solid var(--line-2);
    max-width: 480px;
  }
  code {
    flex: 1;
    min-width: 0;
    font-family: var(--mono);
    font-size: var(--fs-sm);
    color: var(--text);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
