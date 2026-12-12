<!-- View switcher (Sunburst | Treemap | Icicle, plus Icicle/Flame), colour mode and size mode. -->
<script lang="ts">
  import { app, setPref } from "../stores.svelte";
  import type { ColorMode, SizeMode, ViewMode } from "../types";

  const views: { id: ViewMode; label: string; key: string }[] = [
    { id: "sunburst", label: "Sunburst", key: "1" },
    { id: "treemap", label: "Treemap", key: "2" },
    { id: "icicle", label: "Icicle", key: "3" },
  ];
</script>

<div class="toolbar">
  <div class="seg" role="tablist" aria-label="Chart type">
    {#each views as v (v.id)}
      <button
        role="tab"
        aria-selected={app.prefs.viewMode === v.id}
        class:active={app.prefs.viewMode === v.id}
        title="{v.label} (key {v.key})"
        onclick={() => setPref("viewMode", v.id)}>{v.label}</button
      >
    {/each}
  </div>

  {#if app.prefs.viewMode === "icicle"}
    <div class="seg" aria-label="Orientation">
      <button class:active={app.prefs.icicleOrientation === "icicle"} onclick={() => setPref("icicleOrientation", "icicle")} title="Root on top (F)">
        Icicle ↓
      </button>
      <button class:active={app.prefs.icicleOrientation === "flame"} onclick={() => setPref("icicleOrientation", "flame")} title="Root at the bottom (F)">
        Flame ↑
      </button>
    </div>
  {/if}

  <span class="spacer"></span>

  <label class="small">
    Colour
    <select value={app.prefs.colorMode} onchange={(e) => setPref("colorMode", e.currentTarget.value as ColorMode)}>
      <option value="type">File type</option>
      <option value="age">Last modified</option>
      <option value="depth">Folder depth</option>
      <option value="growth" disabled={!app.compare}>Growth{app.compare ? "" : " (compare a scan first)"}</option>
    </select>
  </label>
  <label class="small">
    Size
    <select value={app.prefs.sizeMode} onchange={(e) => setPref("sizeMode", e.currentTarget.value as SizeMode)}>
      <option value="allocated">On disk</option>
      <option value="logical">Content size</option>
    </select>
  </label>
</div>

<style>
  .toolbar {
    display: flex;
    gap: 12px;
    align-items: center;
    flex-wrap: wrap;
  }
  .spacer {
    flex: 1;
  }
  .seg {
    display: inline-flex;
    background: var(--track);
    border-radius: 9px;
    padding: 3px;
  }
  .seg button {
    border: 0;
    background: transparent;
    color: var(--text-2);
    font: inherit;
    font-size: 13px;
    padding: 5px 12px;
    border-radius: 7px;
    cursor: pointer;
  }
  .seg button.active {
    background: var(--panel);
    color: var(--text);
    box-shadow: 0 1px 2px rgba(0, 0, 0, 0.2);
  }
  label {
    display: inline-flex;
    gap: 6px;
    align-items: center;
    color: var(--text-2);
  }
  select {
    font: inherit;
    background: var(--panel);
    color: var(--text);
    border: var(--border-w) solid var(--border);
    border-radius: 7px;
    padding: 4px 6px;
  }
</style>
