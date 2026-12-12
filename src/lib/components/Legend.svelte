<!-- Colour legend for the active colour mode (identity is never colour-only: rows and tooltips name every item). -->
<script lang="ts">
  import { app } from "../stores.svelte";
  import { legendItems } from "../viz/colors";

  let { dark }: { dark: boolean } = $props();
  const items = $derived(legendItems(app.prefs.colorMode, dark));
</script>

<ul class="legend small">
  {#each items as it (it.label)}
    <li><span class="sw" style:background={it.color}></span>{it.label}</li>
  {/each}
</ul>

<style>
  .legend {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 14px;
    list-style: none;
    margin: 0;
    padding: 0;
    color: var(--text-2);
  }
  li {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  li:first-letter {
    text-transform: uppercase;
  }
  .sw {
    width: 10px;
    height: 10px;
    border-radius: 3px;
  }
</style>
