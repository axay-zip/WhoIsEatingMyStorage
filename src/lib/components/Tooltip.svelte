<!-- Hover card for a chart shape: name, sizes, files, age and flag badges. -->
<script lang="ts">
  import { formatBytes, formatCount, relativeTime } from "../format";
  import { FLAG, type VizNode } from "../types";

  interface Props {
    node: VizNode;
    x: number;
    y: number;
  }
  let { node, x, y }: Props = $props();

  const badges = $derived(
    [
      [FLAG.DENIED, "Could not be read"],
      [FLAG.CLOUD_PLACEHOLDER, "Online-only cloud file"],
      [FLAG.HARDLINK_DUP, "Hardlink, counted once"],
      [FLAG.MOUNT_BOUNDARY, "Other drive mounted here"],
      [FLAG.ERROR, "Read error"],
    ].filter(([bit]) => node.flags & (bit as number)),
  );
  // Keep the card on screen: flip left/up near the window edges.
  const left = $derived(x + 300 > window.innerWidth ? x - 296 : x + 16);
  const top = $derived(y + 150 > window.innerHeight ? y - 140 : y + 16);
</script>

<div class="tip" style:left="{left}px" style:top="{top}px" role="tooltip">
  <div class="name">{node.name}</div>
  <div class="grid small">
    <span class="muted">On disk</span><span>{formatBytes(node.allocated)}</span>
    {#if node.logical !== node.allocated}
      <span class="muted">Content</span><span>{formatBytes(node.logical)}</span>
    {/if}
    {#if node.kind !== "file"}
      <span class="muted">Files</span><span>{formatCount(node.files)}</span>
    {/if}
    {#if node.delta != null}
      <span class="muted">Change</span><span>{node.delta >= 0 ? "+" : "−"}{formatBytes(Math.abs(node.delta))}</span>
    {/if}
    {#if node.modified != null}
      <span class="muted">Modified</span><span>{relativeTime(node.modified)}</span>
    {/if}
  </div>
  {#if node.id == null}
    <div class="small muted">Items too small to draw at this zoom level.</div>
  {:else if node.kind === "dir" && node.hasChildren}
    <div class="small muted">Click to zoom in · right-click for actions</div>
  {/if}
  {#each badges as [, text] (text)}
    <span class="badge">{text}</span>
  {/each}
</div>

<style>
  .tip {
    position: fixed;
    z-index: 20;
    width: 280px;
    pointer-events: none;
    background: var(--panel);
    border: var(--border-w) solid var(--border);
    border-radius: var(--radius-sm);
    padding: 10px 12px;
    box-shadow: var(--shadow-pop);
  }
  .name {
    font-weight: 600;
    word-break: break-all;
    margin-bottom: 6px;
  }
  .grid {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 2px 12px;
    margin-bottom: 4px;
    font-variant-numeric: tabular-nums;
  }
  .badge {
    display: inline-block;
    margin: 4px 4px 0 0;
    font-size: 11px;
    padding: 1px 6px;
    border-radius: 4px;
    background: var(--track);
  }
</style>
