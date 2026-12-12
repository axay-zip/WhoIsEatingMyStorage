<!-- Colour legend for the active colour mode (identity is never colour-only: rows and tooltips name every item). -->
<script lang="ts">
  import { app } from "../stores.svelte";
  import { AGE_LABELS, ageColor, CATEGORIES, categoryColor, depthColor } from "../viz/colors";

  let { dark }: { dark: boolean } = $props();

  const items = $derived.by(() => {
    if (app.prefs.colorMode === "type")
      return [...CATEGORIES.map((c) => ({ label: c, color: categoryColor(c, dark) })), { label: "other", color: categoryColor("other", dark) }];
    if (app.prefs.colorMode === "age") return AGE_LABELS.map((label, i) => ({ label, color: ageColor(i) }));
    return [0, 1, 2, 3, 4, 5].map((d) => ({ label: d === 0 ? "top" : `level ${d}`, color: depthColor(d, dark) }));
  });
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
    text-transform: capitalize;
  }
  .sw {
    width: 10px;
    height: 10px;
    border-radius: 3px;
  }
</style>
