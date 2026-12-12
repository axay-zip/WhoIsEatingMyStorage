<!-- Confirmation before moving an item to the Recycle Bin / Trash. Nothing is deleted permanently. -->
<script lang="ts">
  import { formatBytes } from "../format";
  import type { VizNode } from "../types";

  interface Props {
    node: VizNode;
    path: string;
    busy: boolean;
    error: string | null;
    onconfirm: () => void;
    oncancel: () => void;
  }
  let { node, path, busy, error, onconfirm, oncancel }: Props = $props();
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && oncancel()} />

<div class="backdrop" role="presentation" onclick={oncancel}>
  <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="trash-title" tabindex="-1" onclick={(e) => e.stopPropagation()} onkeydown={() => {}}>
    <h3 id="trash-title">Move to Trash?</h3>
    <p class="mono small path">{path}</p>
    <p>
      {formatBytes(node.allocated)} on disk{node.kind === "dir" ? `, ${node.files.toLocaleString("en-US")} files` : ""}. You can restore it from the
      Recycle Bin / Trash until you empty it.
    </p>
    {#if error}<p class="error small">{error}</p>{/if}
    <div class="actions">
      <button class="btn" onclick={oncancel} disabled={busy}>Cancel</button>
      <button class="btn danger" onclick={onconfirm} disabled={busy}>{busy ? "Moving…" : "Move to Trash"}</button>
    </div>
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.45);
    display: grid;
    place-items: center;
    z-index: 40;
  }
  .dialog {
    width: min(520px, 92vw);
    background: var(--panel);
    border: var(--border-w) solid var(--border);
    border-radius: var(--radius-sm);
    padding: 20px;
  }
  h3 {
    margin: 0 0 8px;
  }
  .path {
    word-break: break-all;
    background: var(--track);
    padding: 6px 8px;
    border-radius: 6px;
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 16px;
  }
  .danger {
    background: var(--danger);
    border-color: var(--danger);
    color: #fff;
  }
</style>
