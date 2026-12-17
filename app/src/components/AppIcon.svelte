<script lang="ts">
  // App icon from the running apps, or a letter avatar.
  let { src, name, size = 26 }: { src: string | null | undefined; name: string; size?: number } = $props();
</script>

{#if src}
  <img {src} alt="" width={size} height={size} />
{:else}
  <span class="ph" aria-hidden="true" style:width="{size}px" style:height="{size}px" style:font-size="{Math.round(size * 0.5)}px"
    >{name.trim().slice(0, 1).toUpperCase()}</span
  >
{/if}

<style>
  img { flex: none; }
  .ph {
    flex: none; border-radius: 22%; display: grid; place-items: center; font-weight: 600;
    background: var(--selected); color: var(--text-2);
  }
</style>
