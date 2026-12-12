<!--
  Root component: start screen → scan progress → results
  (chart + synced table + Ghost Space / History panel).
-->
<script lang="ts">
  import { onMount } from "svelte";
  import { fade } from "svelte/transition";
  import { revealItemInDir } from "@tauri-apps/plugin-opener";
  import * as api from "./lib/api";
  import { formatBytes, formatCount, middleEllipsis } from "./lib/format";
  import { app, backToPicker, finishScan, loadPrefs, setPref, zoomOut, zoomTo } from "./lib/stores.svelte";
  import type { VizNode } from "./lib/types";
  import CanvasView from "./lib/viz/CanvasView.svelte";
  import { icicleRenderer } from "./lib/viz/icicle";
  import type { Shape, ViewRenderer } from "./lib/viz/renderer";
  import { sunburstRenderer } from "./lib/viz/sunburst";
  import { treemapRenderer } from "./lib/viz/treemap";
  import Breadcrumbs from "./lib/components/Breadcrumbs.svelte";
  import ConfirmTrash from "./lib/components/ConfirmTrash.svelte";
  import ContextMenu from "./lib/components/ContextMenu.svelte";
  import GhostPanel from "./lib/components/GhostPanel.svelte";
  import HistoryPanel from "./lib/components/HistoryPanel.svelte";
  import SettingsDialog from "./lib/components/SettingsDialog.svelte";
  import { composeImage, copyImage, saveImage } from "./lib/export";
  import { legendItems } from "./lib/viz/colors";
  import { forecastText } from "./lib/trend";
  import Legend from "./lib/components/Legend.svelte";
  import PermissionBanner from "./lib/components/PermissionBanner.svelte";
  import ScanProgress from "./lib/components/ScanProgress.svelte";
  import Toolbar from "./lib/components/Toolbar.svelte";
  import Tooltip from "./lib/components/Tooltip.svelte";
  import TreeTable from "./lib/components/TreeTable.svelte";
  import VolumePicker from "./lib/components/VolumePicker.svelte";

  const renderers: Record<string, ViewRenderer> = {
    sunburst: sunburstRenderer,
    treemap: treemapRenderer,
    icicle: icicleRenderer,
  };

  // Follow the OS light/dark setting.
  const media = window.matchMedia("(prefers-color-scheme: dark)");
  let dark = $state(media.matches);

  let tip = $state<{ node: VizNode; x: number; y: number } | null>(null);
  let menu = $state<{ node: VizNode; x: number; y: number } | null>(null);
  let trash = $state<{ node: VizNode; path: string; busy: boolean; error: string | null } | null>(null);
  let actionError = $state<string | null>(null);
  let notice = $state<string | null>(null);
  let showSettings = $state(false);
  let sideTab = $state<"ghost" | "history">("ghost");
  let chartView = $state<{ getCanvas(): HTMLCanvasElement } | undefined>();
  let exporting = $state(false);

  const viewLabels: Record<string, string> = { sunburst: "Sunburst", treemap: "Treemap", icicle: "Icicle" };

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
        subtitle: `${formatBytes(app.view.size)} ${app.prefs.sizeMode === "allocated" ? "on disk" : "content"} · ${viewLabels[app.prefs.viewMode]}`,
        note: app.compare ? `Growth since ${new Date(app.compare.takenAt * 1000).toLocaleDateString()}` : undefined,
        legend: legendItems(app.prefs.colorMode, dark),
        dark,
      });
      if (kind === "copy") {
        await copyImage(bytes);
        notice = "Chart image copied to the clipboard.";
      } else {
        const saved = await saveImage(bytes, app.view.name);
        if (saved) notice = `Saved ${saved}`;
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

  const selectedKey = $derived(app.selectedId != null ? String(app.selectedId) : null);

  onMount(() => {
    loadPrefs();
    const onTheme = (e: MediaQueryListEvent) => (dark = e.matches);
    media.addEventListener("change", onTheme);
    const unlisten = Promise.all([
      api.onScanProgress((p) => {
        if (p.scanId === app.scanId) app.progress = p;
      }),
      api.onScanDone((d) => void finishScan(d.scanId).catch((e) => (app.error = String(e)))),
      api.onScanFailed((f) => {
        if (f.scanId !== app.scanId) return;
        app.phase = "pick";
        app.error = f.message;
      }),
    ]);
    return () => {
      media.removeEventListener("change", onTheme);
      void unlisten.then((fns) => fns.forEach((f) => f()));
    };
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
    if (app.phase !== "ready" || trash || showSettings || e.target instanceof HTMLInputElement || e.target instanceof HTMLSelectElement) return;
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

<div class="app" class:dark>
  <PermissionBanner />

  {#if app.phase === "pick"}
    <button class="btn gear-float" onclick={() => (showSettings = true)} title="Settings" aria-label="Settings">⚙ Settings</button>
    <VolumePicker />
  {:else if app.phase === "scanning"}
    <ScanProgress />
  {:else if app.view}
    <header class="top">
      <button class="btn" onclick={backToPicker}>← New scan</button>
      <div class="where">
        <div class="root mono" title={app.info?.root}>{middleEllipsis(app.info?.root ?? "", 70)}</div>
        <div class="small muted">
          {formatBytes(app.view.size)} in this view · {formatCount(app.info?.stats.files ?? 0)} files scanned
          {#if app.info?.volume}
            · drive {formatBytes(app.info.volume.used)} used of {formatBytes(app.info.volume.total)}
          {/if}
          {#if app.trend?.forecast?.daysToFull != null}
            · <button class="forecast" onclick={() => (sideTab = "history")} title={forecastText(app.trend.forecast, app.trend.samples.length)}>
              full in ~{Math.round(app.trend.forecast.daysToFull)} days
            </button>
          {/if}
        </div>
      </div>
      <div class="head-actions">
        <button class="btn" disabled={exporting} onclick={() => exportChart("save")} title="Save the chart as a PNG image (includes the folder path)">Save image…</button>
        <button class="btn" disabled={exporting} onclick={() => exportChart("copy")} title="Copy the chart image to the clipboard (includes the folder path)">Copy image</button>
        <button class="btn" onclick={() => (showSettings = true)} title="Settings" aria-label="Settings">⚙</button>
      </div>
    </header>

    <div class="tools">
      <Toolbar />
      <Breadcrumbs />
    </div>

    <main class="main">
      <section class="chart">
        <div class="stage">
          {#key app.prefs.viewMode}
            <div class="layer" transition:fade={{ duration: 250 }}>
              <CanvasView
                bind:this={chartView}
                renderer={renderers[app.prefs.viewMode]}
                root={app.view}
                orientation={app.prefs.icicleOrientation}
                colorMode={app.prefs.colorMode}
                {dark}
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
        <p class="hint small muted">Click a folder to zoom in · click the centre / top row or press Backspace to zoom out · 1 2 3 switch views</p>
      </section>

      <aside class="side">
        <TreeTable {dark} oncontext={(node, x, y) => (menu = { node, x, y })} />
        <div class="lower">
          <div class="tabs" role="tablist">
            <button role="tab" aria-selected={sideTab === "ghost"} class:active={sideTab === "ghost"} onclick={() => (sideTab = "ghost")}>Ghost Space</button>
            <button role="tab" aria-selected={sideTab === "history"} class:active={sideTab === "history"} onclick={() => (sideTab = "history")}>
              History{app.history.length > 1 ? ` (${app.history.length - 1})` : ""}
            </button>
          </div>
          <div class="tabbody">
            {#if sideTab === "ghost"}<GhostPanel />{:else}<HistoryPanel />{/if}
          </div>
        </div>
      </aside>
    </main>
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
  {#if showSettings}<SettingsDialog onclose={() => (showSettings = false)} />{/if}
  {#if notice}<div class="toast small" role="status">{notice}</div>{/if}
  {#if actionError}
    <div class="toast error small" role="alert">
      {actionError} <button class="link" onclick={() => (actionError = null)}>dismiss</button>
    </div>
  {/if}
</div>

<style>
  .app {
    height: 100vh;
    display: flex;
    flex-direction: column;
  }
  .top {
    display: flex;
    gap: 16px;
    align-items: center;
    padding: 12px 18px 6px;
  }
  .root {
    font-weight: 600;
  }
  .tools {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 6px 18px 8px;
  }
  .main {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: minmax(0, 1fr) clamp(380px, 34vw, 520px);
    gap: 14px;
    padding: 0 18px 14px;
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
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 14px;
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
    display: grid;
    grid-template-rows: minmax(0, 1fr) auto;
    gap: 10px;
    min-height: 0;
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 14px;
    padding: 12px 8px 12px 8px;
  }
  .lower {
    display: flex;
    flex-direction: column;
    min-height: 0;
    max-height: 42vh;
    border-top: 1px solid var(--border);
    padding-top: 8px;
  }
  .tabs {
    display: flex;
    gap: 4px;
    padding: 0 6px 8px;
  }
  .tabs button {
    border: 0;
    background: none;
    color: var(--text-2);
    font: inherit;
    font-weight: 600;
    padding: 4px 10px;
    border-radius: 7px;
    cursor: pointer;
  }
  .tabs button.active {
    background: var(--track);
    color: var(--text);
  }
  .tabbody {
    overflow: auto;
    min-height: 0;
    padding: 0 6px;
  }
  .tabbody :global(.ghost) {
    border-top: 0;
    padding-top: 0;
  }
  .head-actions {
    margin-left: auto;
    display: flex;
    gap: 8px;
  }
  .forecast {
    border: 0;
    background: none;
    padding: 0;
    font: inherit;
    color: var(--warn);
    cursor: pointer;
    text-decoration: underline dotted;
  }
  .gear-float {
    position: fixed;
    top: 52px;
    right: 18px;
    z-index: 5;
  }
  .toast {
    position: fixed;
    bottom: 16px;
    left: 50%;
    transform: translateX(-50%);
    background: var(--panel);
    border: 1px solid var(--danger);
    padding: 8px 14px;
    border-radius: 8px;
  }
  .link {
    border: 0;
    background: none;
    color: var(--accent);
    cursor: pointer;
    font: inherit;
  }
</style>
