<!--
  Explore: the chart (sunburst / treemap / icicle) with the synced folder
  table, tooltip, right-click actions, Move to Trash and image export.
-->
<script lang="ts">
  import { fade } from "svelte/transition";
  import { revealItemInDir } from "@tauri-apps/plugin-opener";
  import * as api from "../api";
  import { composeImage, copyImage, saveImage } from "../export";
  import { formatBytes, formatCount, middleEllipsis } from "../format";
  import { app, setPref, zoomOut, zoomTo } from "../stores.svelte";
  import type { VizNode } from "../types";
  import CanvasView from "../viz/CanvasView.svelte";
  import { legendItems } from "../viz/colors";
  import { icicleRenderer } from "../viz/icicle";
  import type { Shape, ViewRenderer } from "../viz/renderer";
  import { sunburstRenderer } from "../viz/sunburst";
  import { treemapRenderer } from "../viz/treemap";
  import Breadcrumbs from "../components/Breadcrumbs.svelte";
  import ConfirmTrash from "../components/ConfirmTrash.svelte";
  import ContextMenu from "../components/ContextMenu.svelte";
  import Legend from "../components/Legend.svelte";
  import Toolbar from "../components/Toolbar.svelte";
  import Tooltip from "../components/Tooltip.svelte";
  import TreeTable from "../components/TreeTable.svelte";

  interface Props {
    dark: boolean;
    palette: { surface: string; track: string; ink: string; muted: string; gap: string; gapW: number };
  }
  let { dark, palette }: Props = $props();

  const renderers: Record<string, ViewRenderer> = {
    sunburst: sunburstRenderer,
    treemap: treemapRenderer,
    icicle: icicleRenderer,
  };
  const viewLabels: Record<string, string> = { sunburst: "Sunburst", treemap: "Treemap", icicle: "Icicle" };

  let tip = $state<{ node: VizNode; x: number; y: number } | null>(null);
  let menu = $state<{ node: VizNode; x: number; y: number } | null>(null);
  let trash = $state<{ node: VizNode; path: string; busy: boolean; error: string | null } | null>(null);
  let actionError = $state<string | null>(null);
  let notice = $state<string | null>(null);
  let chartView = $state<{ getCanvas(): HTMLCanvasElement } | undefined>();
  let exporting = $state(false);

  const selectedKey = $derived(app.selectedId != null ? String(app.selectedId) : null);

  /** Saves or copies the current chart as a PNG with a title, the folder path and the legend. */
  async function exportChart(kind: "save" | "copy") {
    const canvas = chartView?.getCanvas();
    if (!canvas || !app.view) return;
    exporting = true;
    actionError = null;
    try {
      const path = app.crumbs.length ? app.crumbs.map(([, n]) => n).join(" › ") : (app.info?.root ?? "");
      const bytes = await composeImage(canvas, {
        path,
        subtitle: `${formatBytes(app.view.size)} ${app.prefs.sizeMode === "allocated" ? "on disk" : "content"}, ${viewLabels[app.prefs.viewMode].toLowerCase()} view`,
        note: app.compare ? `growth since ${new Date(app.compare.takenAt * 1000).toLocaleDateString()}` : undefined,
        legend: legendItems(app.prefs.colorMode, dark),
        dark,
        background: palette.surface,
        ink: palette.ink,
        muted: palette.muted,
      });
      if (kind === "copy") {
        await copyImage(bytes);
        notice = "Chart image copied.";
      } else {
        const saved = await saveImage(bytes, app.view.name);
        if (saved) notice = `Image saved: ${saved}`;
      }
    } catch (e) {
      actionError = `Could not ${kind} the image: ${e}`;
    } finally {
      exporting = false;
    }
  }

  // Hide the "saved/copied" notice after a few seconds.
  $effect(() => {
    if (!notice) return;
    const t = setTimeout(() => (notice = null), 4000);
    return () => clearTimeout(t);
  });

  function onhover(s: Shape | null, x: number, y: number) {
    app.hoveredKey = s && s.depth > 0 ? s.key : null;
    tip = s && s.depth > 0 ? { node: s.node, x, y } : null;
  }

  async function openTrash(node: VizNode) {
    menu = null;
    if (node.id == null || app.scanId == null) return;
    const path = await api.nodePath(app.scanId, node.id);
    trash = { node, path, busy: false, error: null };
  }

  async function confirmTrash() {
    if (!trash || trash.node.id == null || app.scanId == null) return;
    const t = trash;
    t.busy = true;
    try {
      await api.moveToTrash(app.scanId, t.node.id!);
      trash = null;
      app.selectedId = null;
      app.reclaim = null; // sizes changed; recomputed when the Reclaim page opens
      app.info = await api.getScanInfo(app.scanId);
      await zoomTo(app.zoomId);
    } catch (e) {
      t.busy = false;
      t.error = String(e);
    }
  }

  async function reveal(node: VizNode) {
    menu = null;
    if (node.id == null || app.scanId == null) return;
    try {
      await revealItemInDir(await api.nodePath(app.scanId, node.id));
    } catch (e) {
      actionError = String(e);
    }
  }

  function findSelected(): VizNode | null {
    const walk = (n: VizNode | null): VizNode | null => {
      if (!n) return null;
      if (n.id === app.selectedId) return n;
      for (const c of n.children) {
        const f = walk(c);
        if (f) return f;
      }
      return null;
    };
    return walk(app.view);
  }

  function onkeydown(e: KeyboardEvent) {
    if (trash || e.target instanceof HTMLInputElement || e.target instanceof HTMLSelectElement) return;
    if (e.key === "1") setPref("viewMode", "sunburst");
    else if (e.key === "2") setPref("viewMode", "treemap");
    else if (e.key === "3") setPref("viewMode", "icicle");
    else if (e.key.toLowerCase() === "f" && app.prefs.viewMode === "icicle")
      setPref("icicleOrientation", app.prefs.icicleOrientation === "icicle" ? "flame" : "icicle");
    else if (e.key === "Backspace" || e.key === "Escape") void zoomOut();
    else if (e.key === "Delete" && app.selectedId != null) {
      const n = findSelected();
      if (n) void openTrash(n);
    }
  }
</script>

<svelte:window {onkeydown} />

{#if app.view}
  <section class="explore">
    <header class="top">
      <div class="where">
        <h1 class="root" title={app.info?.root}>{middleEllipsis(app.info?.root ?? "", 60)}</h1>
        <div class="small muted num">
          {formatBytes(app.view.size)} in this view, {formatCount(app.info?.stats.files ?? 0)} files scanned
          {#if app.info?.stats.method === "ntfsMft"}
            <span class="fast" title="Read straight from the NTFS file table: fast, includes protected folders, counts hardlinks once">fast NTFS scan</span>
          {/if}
          {#if app.compare}
            <span class="cmp">comparing with {new Date(app.compare.takenAt * 1000).toLocaleDateString()}</span>
          {/if}
        </div>
      </div>
      <div class="head-actions">
        <button class="btn" disabled={exporting} onclick={() => exportChart("save")} title="Save the chart as a PNG image. It includes the folder path.">Save image…</button>
        <button class="btn" disabled={exporting} onclick={() => exportChart("copy")} title="Copy the chart image. It includes the folder path.">Copy image</button>
      </div>
    </header>

    <div class="tools">
      <Toolbar />
      <Breadcrumbs />
    </div>

    <div class="main">
      <section class="chart">
        <div class="stage panel">
          {#key app.prefs.viewMode}
            <div class="layer" transition:fade={{ duration: 220 }}>
              <CanvasView
                bind:this={chartView}
                renderer={renderers[app.prefs.viewMode]}
                root={app.view}
                orientation={app.prefs.icicleOrientation}
                colorMode={app.prefs.colorMode}
                {dark}
                {palette}
                hoveredKey={app.hoveredKey}
                {selectedKey}
                {onhover}
                onzoomin={(s) => s.node.id != null && zoomTo(s.node.id)}
                onzoomout={zoomOut}
                onselect={(s) => (app.selectedId = s.node.id)}
                oncontext={(s, x, y) => (menu = { node: s.node, x, y })}
              />
            </div>
          {/key}
        </div>
        <Legend {dark} />
        <p class="hint small muted">Click a folder to zoom in. Click the centre or top row, or press Backspace, to zoom out. Keys 1, 2 and 3 switch views.</p>
      </section>

      <aside class="side panel">
        <TreeTable {dark} oncontext={(node, x, y) => (menu = { node, x, y })} />
      </aside>
    </div>
  </section>
{/if}

{#if tip}<Tooltip node={tip.node} x={tip.x} y={tip.y} />{/if}
{#if menu}
  {@const m = menu}
  <ContextMenu
    node={m.node}
    x={m.x}
    y={m.y}
    onzoom={() => {
      menu = null;
      if (m.node.id != null) void zoomTo(m.node.id);
    }}
    onreveal={() => reveal(m.node)}
    ontrash={() => openTrash(m.node)}
    onclose={() => (menu = null)}
  />
{/if}
{#if trash}
  <ConfirmTrash node={trash.node} path={trash.path} busy={trash.busy} error={trash.error} onconfirm={confirmTrash} oncancel={() => (trash = null)} />
{/if}
{#if notice}<div class="toast small" role="status">{notice}</div>{/if}
{#if actionError}
  <div class="toast err small" role="alert">
    {actionError} <button class="link" onclick={() => (actionError = null)}>Dismiss</button>
  </div>
{/if}

<style>
  .explore {
    height: 100%;
    display: flex;
    flex-direction: column;
    padding: 20px 24px 16px;
    gap: 10px;
    min-height: 0;
  }
  .top {
    display: flex;
    align-items: flex-end;
    gap: 16px;
  }
  .root {
    font-size: 22px;
    margin: 0 0 2px;
  }
  .fast {
    margin-left: 6px;
    padding: 0 7px;
    border-radius: 999px;
    background: var(--accent-soft);
    color: var(--accent);
    font-weight: 600;
  }
  .cmp {
    color: var(--danger);
    margin-left: 6px;
  }
  .head-actions {
    margin-left: auto;
    display: flex;
    gap: 8px;
  }
  .tools {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .main {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: minmax(0, 1fr) clamp(320px, 30vw, 460px);
    gap: 14px;
  }
  .chart {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-height: 0;
  }
  .stage {
    position: relative;
    flex: 1;
    min-height: 0;
    overflow: hidden;
  }
  .layer {
    position: absolute;
    inset: 8px;
  }
  .hint {
    margin: 0;
  }
  .side {
    min-height: 0;
    padding: 12px 8px;
    display: flex;
    flex-direction: column;
  }
  .toast {
    position: fixed;
    bottom: 18px;
    left: 50%;
    transform: translateX(-50%);
    background: var(--panel);
    border: var(--border-w) solid var(--border);
    padding: 8px 14px;
    border-radius: var(--radius-sm);
    z-index: 50;
  }
  .toast.err {
    border-color: var(--danger);
  }
  .link {
    border: 0;
    background: none;
    color: var(--accent);
    cursor: pointer;
    font: inherit;
  }
  @media (max-width: 1100px) {
    .main {
      grid-template-columns: 1fr;
      grid-template-rows: minmax(0, 1fr) 240px;
    }
  }
</style>
