<script lang="ts">
  // macOS-style switch. Accessible as a checkbox with role="switch".
  let {
    checked = $bindable(false),
    label,
    disabled = false,
    onchange,
  }: { checked?: boolean; label: string; disabled?: boolean; onchange?: (v: boolean) => void } = $props();
</script>

<label class="switch" title={label}>
  <input
    type="checkbox"
    role="switch"
    aria-label={label}
    bind:checked
    {disabled}
    onchange={(e) => onchange?.(e.currentTarget.checked)}
  />
  <span aria-hidden="true"></span>
</label>

<style>
  .switch { position: relative; display: inline-block; width: 32px; height: 19px; flex: none; }
  input { position: absolute; inset: 0; opacity: 0; margin: 0; width: 100%; height: 100%; z-index: 1; }
  span {
    position: absolute; inset: 0; border-radius: 10px;
    background: color-mix(in srgb, var(--text) 18%, transparent);
    transition: background 0.15s;
  }
  span::after {
    content: ""; position: absolute; top: 2px; left: 2px; width: 15px; height: 15px; border-radius: 50%;
    background: #fff; box-shadow: 0 1px 2px rgba(0, 0, 0, 0.3); transition: transform 0.15s;
  }
  input:checked + span { background: var(--accent); }
  input:checked + span::after { transform: translateX(13px); }
  input:disabled + span { opacity: 0.45; }
  input:focus-visible + span { outline: 3px solid color-mix(in srgb, var(--accent) 50%, transparent); }
</style>
