<!-- Right-click menu for a node: zoom in, show in file manager, move to Trash. -->
<script lang="ts">
  import type { VizNode } from "../types";

  interface Props {
    node: VizNode;
    x: number;
    y: number;
    onzoom: () => void;
    onreveal: () => void;
    ontrash: () => void;
    onclose: () => void;
  }
  let { node, x, y, onzoom, onreveal, ontrash, onclose }: Props = $props();
  const reveal = navigator.userAgent.includes("Mac") ? "Show in Finder" : navigator.userAgent.includes("Windows") ? "Show in Explorer" : "Show in Files";
</script>

<svelte:window onclick={onclose} onkeydown={(e) => e.key === "Escape" && onclose()} />

<div class="menu" style:left="{x}px" style:top="{y}px" role="menu">
  {#if node.kind === "dir" && node.hasChildren}
    <button role="menuitem" onclick={onzoom}>Zoom in</button>
  {/if}
  <button role="menuitem" onclick={onreveal}>{reveal}</button>
  <button role="menuitem" class="danger" onclick={ontrash}>Move to Trash…</button>
</div>

<style>
  .menu {
    position: fixed;
    z-index: 30;
    min-width: 180px;
    background: var(--panel);
    border: var(--border-w) solid var(--border);
    border-radius: var(--radius-sm);
    padding: 4px;
    box-shadow: var(--shadow-pop);
    display: flex;
    flex-direction: column;
  }
  button {
    text-align: left;
    border: 0;
    background: none;
    color: var(--text);
    font: inherit;
    font-size: 13px;
    padding: 6px 10px;
    border-radius: 5px;
    cursor: pointer;
  }
  button:hover {
    background: var(--track);
  }
  .danger {
    color: var(--danger);
  }
</style>
