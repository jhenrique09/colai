<script lang="ts">
  // In-app modal sheet built on <dialog> (focus trap + Esc for free). Never uses alert/confirm.
  import type { Snippet } from "svelte";

  let {
    open = $bindable(false),
    title,
    width = 460,
    children,
    actions,
    onclose,
  }: {
    open?: boolean;
    title: string;
    width?: number;
    children: Snippet;
    actions?: Snippet;
    onclose?: () => void;
  } = $props();

  let el: HTMLDialogElement | undefined = $state();
  const titleId = `dlg-${Math.random().toString(36).slice(2)}`;

  $effect(() => {
    if (!el) return;
    if (open && !el.open) el.showModal();
    if (!open && el.open) el.close();
  });
</script>

<dialog
  bind:this={el}
  aria-labelledby={titleId}
  style:width="{width}px"
  onclose={() => {
    open = false;
    onclose?.();
  }}
>
  {#if open}
    <h3 id={titleId}>{title}</h3>
    <div class="body">{@render children()}</div>
    {#if actions}<div class="actions">{@render actions()}</div>{/if}
  {/if}
</dialog>

<style>
  dialog {
    border: 1px solid var(--card-border);
    border-radius: 12px;
    padding: 18px 20px 16px;
    background: var(--card);
    color: var(--text);
    box-shadow: var(--shadow);
    max-height: 90vh;
    max-width: 92vw;
  }
  dialog::backdrop { background: rgba(0, 0, 0, 0.25); }
  h3 { margin: 0 0 12px; font-size: 14px; }
  .body { overflow: auto; }
  .actions { display: flex; justify-content: flex-end; gap: 8px; margin-top: 16px; }
</style>
