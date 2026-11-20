<script lang="ts" generics="T extends string | number">
  interface Props {
    options: { value: T; label: string }[];
    value: T;
    onchange: (v: T) => void;
    label: string;
  }
  let { options, value, onchange, label }: Props = $props();
</script>

<div class="seg" role="group" aria-label={label}>
  {#each options as o (o.value)}
    <button type="button" aria-pressed={o.value === value} onclick={() => onchange(o.value)}>{o.label}</button>
  {/each}
</div>
