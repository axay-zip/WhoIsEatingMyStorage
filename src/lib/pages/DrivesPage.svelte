<!-- Home: drives to scan, folders scanned before, or live progress while scanning. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import { listVolumes, permissionsStatus, recentScans, relaunchElevated } from "../api";
  import { formatBytes } from "../format";
  import { app, beginScan } from "../stores.svelte";
  import type { SnapshotMeta, VolumeInfo } from "../types";
  import ScanProgress from "../components/ScanProgress.svelte";

  let volumes = $state<VolumeInfo[]>([]);
  let recent = $state<SnapshotMeta[]>([]);
  let loading = $state(true);
  /** Windows without admin rights: whole-drive scans could be much faster. */
  let fastTip = $state(false);

  onMount(async () => {
    try {
      [volumes, recent] = await Promise.all([listVolumes(), recentScans().catch(() => [])]);
      const p = await permissionsStatus().catch(() => null);
      fastTip = !!p && p.os === "windows" && !p.elevated && volumes.some((v) => v.fsType.toLowerCase() === "ntfs");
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

  const when = (t: number) => new Date(t * 1000).toLocaleDateString(undefined, { day: "numeric", month: "short", year: "numeric" });
</script>

{#if app.phase === "scanning"}
  <ScanProgress />
{:else}
  <section class="page">
    <header class="page-head">
      <div>
        <h1>What's filling your drives?</h1>
        <p class="muted">Pick a drive or a folder. The scan reads file sizes only, never file contents.</p>
      </div>
      <button class="btn" onclick={chooseFolder}>Scan a folder…</button>
    </header>

    {#if app.error}<p class="error" role="alert">{app.error}</p>{/if}

    {#if fastTip}
      <div class="tip panel">
        <span>
          <b>Scan whole drives in seconds.</b>
          <span class="muted">Running as administrator lets the app read the NTFS file table directly: typically 30× faster, it includes protected folders and counts hardlinks once.</span>
        </span>
        <button class="btn" onclick={() => relaunchElevated().catch((e) => (app.error = String(e)))}>Restart as admin</button>
      </div>
    {/if}

    <ul class="drives panel">
      {#if loading}<li class="muted">Looking for drives…</li>{/if}
      {#each volumes as v (v.mount)}
        {@const pct = v.total ? v.used / v.total : 0}
        <li>
          <button class="drive" onclick={() => beginScan(v.mount)}>
            <span class="name">
              <strong>{v.mount}</strong>
              <span class="muted small">{v.label || v.fsType}{v.removable ? ", removable" : ""}{v.network ? ", network" : ""}</span>
            </span>
            <span class="bar" aria-hidden="true"><span class="fill" class:warn={pct > 0.9} style:width="{pct * 100}%"></span></span>
            <span class="nums small num">
              <span>{formatBytes(v.used)} used</span>
              <span class="muted">{formatBytes(v.free)} free of {formatBytes(v.total)}</span>
            </span>
            <span class="go small">Scan</span>
          </button>
        </li>
      {/each}
    </ul>

    {#if recent.length}
      <h2 class="sub">Scanned before</h2>
      <ul class="recent panel">
        {#each recent as r (r.id)}
          <li>
            <button class="drive" onclick={() => beginScan(r.root)}>
              <span class="name">
                <strong class="mono path">{r.root}</strong>
                <span class="muted small">Last scan {when(r.takenAt)}: {formatBytes(r.scanned)}</span>
              </span>
              <span class="go small">Scan again</span>
            </button>
          </li>
        {/each}
      </ul>
    {/if}
  </section>
{/if}

<style>
  .tip {
    display: flex;
    gap: 16px;
    align-items: center;
    justify-content: space-between;
    padding: 12px 16px;
    margin-bottom: 14px;
    max-width: 880px;
  }
  .drives,
  .recent {
    list-style: none;
    margin: 0;
    padding: 6px;
    max-width: 880px;
  }
  .drive {
    width: 100%;
    display: grid;
    grid-template-columns: minmax(140px, 220px) 1fr 200px auto;
    align-items: center;
    gap: 18px;
    padding: 14px 14px;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
    border-radius: var(--radius-sm);
  }
  .recent .drive {
    grid-template-columns: 1fr auto;
  }
  li + li .drive {
    border-top: 1px solid var(--border);
    border-radius: 0;
  }
  .drive:hover {
    background: var(--track);
    border-radius: var(--radius-sm);
  }
  .name {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .name strong {
    font-size: 16px;
  }
  .path {
    font-size: 13px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .bar {
    height: 10px;
    border-radius: 5px;
    background: var(--track);
    overflow: hidden;
  }
  .fill {
    display: block;
    height: 100%;
    background: var(--accent);
    border-radius: 5px;
  }
  .fill.warn {
    background: var(--danger);
  }
  .nums {
    display: flex;
    flex-direction: column;
  }
  .go {
    color: var(--accent);
    font-weight: 600;
  }
  .sub {
    font-size: 15px;
    margin: 28px 0 10px;
  }
  @media (max-width: 1100px) {
    .drive {
      grid-template-columns: 1fr 1fr auto;
    }
    .nums {
      display: none;
    }
  }
</style>
