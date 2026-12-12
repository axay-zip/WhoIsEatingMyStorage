<!-- Start screen: one card per drive, plus "Choose folder…". -->
<script lang="ts">
  import { onMount } from "svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import { listVolumes } from "../api";
  import { formatBytes } from "../format";
  import { app, beginScan } from "../stores.svelte";
  import type { VolumeInfo } from "../types";

  let volumes = $state<VolumeInfo[]>([]);
  let loading = $state(true);

  onMount(async () => {
    try {
      volumes = await listVolumes();
    } catch (e) {
      app.error = String(e);
    } finally {
      loading = false;
    }
  });

  async function chooseFolder() {
    const picked = await open({ directory: true, multiple: false, title: "Choose a folder to scan" });
    if (typeof picked === "string") await beginScan(picked);
  }
</script>

<section class="picker">
  <header>
    <h1>Who is eating my storage?</h1>
    <p class="muted">Pick a drive or a folder. Scanning only reads file sizes — never file contents.</p>
  </header>

  {#if app.error}
    <p class="error" role="alert">{app.error}</p>
  {/if}

  <div class="grid">
    {#if loading}
      <p class="muted">Looking for drives…</p>
    {/if}
    {#each volumes as v (v.mount)}
      {@const pct = v.total ? v.used / v.total : 0}
      <button class="card" onclick={() => beginScan(v.mount)}>
        <div class="row">
          <strong>{v.mount}</strong>
          <span class="muted small">{v.label || v.fsType}{v.removable ? " · removable" : ""}{v.network ? " · network" : ""}</span>
        </div>
        <div class="bar" aria-hidden="true">
          <div class="fill" class:warn={pct > 0.9} style:width="{pct * 100}%"></div>
        </div>
        <div class="row small">
          <span>{formatBytes(v.used)} used</span>
          <span class="muted">{formatBytes(v.free)} free of {formatBytes(v.total)}</span>
        </div>
      </button>
    {/each}
    <button class="card folder" onclick={chooseFolder}>
      <strong>Choose folder…</strong>
      <span class="muted small">Scan just one folder (Ghost Space needs a whole drive)</span>
    </button>
  </div>
</section>

<style>
  .picker {
    max-width: 920px;
    margin: 0 auto;
    padding: 48px 24px;
  }
  h1 {
    font-size: 28px;
    margin: 0 0 6px;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(260px, 1fr));
    gap: 14px;
    margin-top: 28px;
  }
  .card {
    display: flex;
    flex-direction: column;
    gap: 10px;
    text-align: left;
    padding: 16px;
    border-radius: 12px;
    border: 1px solid var(--border);
    background: var(--panel);
    color: inherit;
    font: inherit;
    cursor: pointer;
    transition: border-color 0.15s, transform 0.15s;
  }
  .card:hover {
    border-color: var(--accent);
    transform: translateY(-1px);
  }
  .folder {
    justify-content: center;
    border-style: dashed;
  }
  .row {
    display: flex;
    justify-content: space-between;
    gap: 8px;
    align-items: baseline;
  }
  .bar {
    height: 8px;
    border-radius: 4px;
    background: var(--track);
    overflow: hidden;
  }
  .fill {
    height: 100%;
    border-radius: 4px;
    background: var(--accent);
  }
  .fill.warn {
    background: var(--danger);
  }
</style>
