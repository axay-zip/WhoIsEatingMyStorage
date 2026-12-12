<!--
  Contents of the current zoom root, largest first, kept in sync with the chart:
  hovering a row highlights its shape and vice versa. At most ~500 rows exist
  because the view folds items below 0.2 % of the folder.
-->
<script lang="ts">
  import { formatBytes, formatCount, relativeTime } from "../format";
  import { app, zoomTo } from "../stores.svelte";
  import { FLAG, type VizNode } from "../types";
  import { categoryColor, categoryOf, dominantCategory } from "../viz/colors";
  import { keyOf } from "../viz/renderer";

  interface Props {
    dark: boolean;
    oncontext: (node: VizNode, x: number, y: number) => void;
  }
  let { dark, oncontext }: Props = $props();

  const root = $derived(app.view);
  const rootKey = $derived(root ? keyOf(root, null) : null);
  const rows = $derived(root?.children ?? []);

  let rowEls: Record<string, HTMLElement> = {};

  // Chart hover scrolls the matching row into view.
  $effect(() => {
    const k = app.hoveredKey;
    if (k && rowEls[k]) rowEls[k].scrollIntoView({ block: "nearest" });
  });

  function swatch(n: VizNode) {
    return categoryColor(n.kind === "file" ? categoryOf(n.ext) : dominantCategory(n), dark);
  }
</script>

<div class="table" role="table" aria-label="Folder contents">
  <div class="head small muted" role="row">
    <span role="columnheader">Name</span>
    <span role="columnheader" class="r">Size</span>
    <span role="columnheader" class="r">Files</span>
    <span role="columnheader" class="r">{app.compare ? "Change" : "Modified"}</span>
  </div>
  <div class="body">
    {#each rows as n (keyOf(n, rootKey))}
      {@const k = keyOf(n, rootKey)}
      {@const pct = root && root.size ? n.size / root.size : 0}
      <div
        class="row"
        role="row"
        tabindex="-1"
        class:hover={app.hoveredKey === k}
        class:selected={n.id != null && app.selectedId === n.id}
        bind:this={rowEls[k]}
        onmouseenter={() => (app.hoveredKey = k)}
        onmouseleave={() => (app.hoveredKey = null)}
        onclick={() => (app.selectedId = n.id)}
        onkeydown={(e) => e.key === "Enter" && n.kind === "dir" && n.hasChildren && n.id != null && zoomTo(n.id)}
        ondblclick={() => n.kind === "dir" && n.hasChildren && n.id != null && zoomTo(n.id)}
        oncontextmenu={(e) => {
          if (n.id == null) return;
          e.preventDefault();
          oncontext(n, e.clientX, e.clientY);
        }}
      >
        <span class="name" role="cell" title={n.name}>
          <span class="dot" style:background={swatch(n)}></span>
          {#if n.kind === "dir"}<span class="icon" aria-label="folder">▸</span>{/if}
          <span class="txt">{n.name}</span>
          {#if n.flags & FLAG.DENIED}<span class="badge" title="Could not be read">locked</span>{/if}
          {#if n.flags & FLAG.CLOUD_PLACEHOLDER}<span class="badge" title="Online-only cloud file">cloud</span>{/if}
        </span>
        <span class="r size" role="cell">
          <span class="pct" style:width="{pct * 100}%"></span>
          <span class="val">{formatBytes(n.size)}</span>
        </span>
        <span class="r muted" role="cell">{n.kind === "file" ? "" : formatCount(n.files)}</span>
        {#if app.compare}
          <span class="r" role="cell" class:up={(n.delta ?? 0) > 0} class:down={(n.delta ?? 0) < 0}>
            {n.delta == null ? "—" : `${n.delta >= 0 ? "+" : "−"}${formatBytes(Math.abs(n.delta))}`}
          </span>
        {:else}
          <span class="r muted" role="cell">{relativeTime(n.modified)}</span>
        {/if}
      </div>
    {/each}
  </div>
</div>

<style>
  .table {
    display: flex;
    flex-direction: column;
    min-height: 0;
    height: 100%;
  }
  .head,
  .row {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 84px 60px 78px;
    gap: 8px;
    align-items: center;
    padding: 0 10px;
  }
  .head {
    padding-bottom: 6px;
    border-bottom: 1px solid var(--border);
  }
  .body {
    overflow: auto;
    min-height: 0;
    flex: 1;
  }
  .row {
    height: 30px;
    font-size: 13px;
    cursor: default;
    border-radius: 6px;
  }
  .row.hover {
    background: var(--track);
  }
  .row.selected {
    outline: 1.5px solid var(--accent);
    outline-offset: -1.5px;
  }
  .r {
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  .name {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }
  .txt {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .dot {
    width: 10px;
    height: 10px;
    border-radius: 3px;
    flex: none;
  }
  .icon {
    color: var(--text-3);
    font-size: 11px;
  }
  .size {
    position: relative;
  }
  .pct {
    position: absolute;
    right: 0;
    top: 50%;
    height: 18px;
    transform: translateY(-50%);
    background: var(--accent-soft);
    border-radius: 3px;
  }
  .val {
    position: relative;
  }
  .up {
    color: var(--danger);
  }
  .down {
    color: var(--accent);
  }
  .badge {
    font-size: 10px;
    padding: 1px 5px;
    border-radius: 4px;
    background: var(--track);
    color: var(--text-2);
    flex: none;
  }
</style>
