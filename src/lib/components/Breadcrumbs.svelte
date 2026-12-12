<!-- Path from the scan root to the current zoom root; click to zoom back out. -->
<script lang="ts">
  import { app, zoomTo } from "../stores.svelte";
</script>

<nav class="crumbs small" aria-label="Current folder">
  {#each app.crumbs as [id, name], i (id)}
    {#if i > 0}<span class="sep">›</span>{/if}
    {#if i === app.crumbs.length - 1}
      <span class="here">{name}</span>
    {:else}
      <button onclick={() => zoomTo(id)}>{name}</button>
    {/if}
  {/each}
</nav>

<style>
  .crumbs {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px;
    min-height: 24px;
  }
  button {
    border: 0;
    background: none;
    color: var(--accent);
    font: inherit;
    cursor: pointer;
    padding: 2px 4px;
    border-radius: 4px;
  }
  button:hover {
    background: var(--track);
  }
  .sep {
    color: var(--text-3);
  }
  .here {
    font-weight: 600;
    padding: 2px 4px;
  }
</style>
