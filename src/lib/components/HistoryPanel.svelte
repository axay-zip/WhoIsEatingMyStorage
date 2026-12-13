<!--
  History: earlier scans of this folder, "Compare with…", what grew or shrank,
  and the drive-usage trend with the disk-full forecast.
-->
<script lang="ts">
  import { deleteSnapshot } from "../api";
  import { formatBytes } from "../format";
  import { app, compareWith, loadHistory, zoomTo } from "../stores.svelte";
  import type { SnapshotMeta } from "../types";
  import { forecastText, sparklinePoints } from "../trend";
  import { onMount } from "svelte";
  import { getWriters } from "../api";
  import type { WriterStat } from "../types";
  import { likelyWriter } from "../writers";

  // Writers of the last 30 days, for "probably written by" hints.
  let writers = $state<WriterStat[]>([]);
  onMount(() => {
    getWriters(30)
      .then((r) => (writers = r.apps))
      .catch(() => {});
  });

  let busy = $state<string | null>(null);
  let error = $state<string | null>(null);
  let hoverIdx = $state<number | null>(null);

  // The newest entry is the scan on screen; older ones can be compared.
  const older = $derived(app.history.slice(1));
  const trend = $derived(app.trend);
  const W = 760;
  const H = 140;
  const pts = $derived(trend ? sparklinePoints(trend.samples, trend.total, W, H) : []);

  const date = (t: number) =>
    new Date(t * 1000).toLocaleString(undefined, { day: "numeric", month: "short", year: "numeric", hour: "2-digit", minute: "2-digit" });

  async function run(id: string, fn: () => Promise<void>) {
    busy = id;
    error = null;
    try {
      await fn();
    } catch (e) {
      error = String(e);
    } finally {
      busy = null;
    }
  }

  function changeText(s: SnapshotMeta) {
    const now = app.history[0]?.scanned ?? 0;
    const d = now - s.scanned;
    return `${d >= 0 ? "+" : "−"}${formatBytes(Math.abs(d))} since`;
  }
</script>

<section class="history">
  <div class="block">
    <h4>Drive usage</h4>
    {#if trend && trend.samples.length > 0}
      <svg viewBox="0 0 {W} {H}" class="spark" role="img" aria-label="Drive usage over time" onmouseleave={() => (hoverIdx = null)}>
        <line x1="0" x2={W} y1="1" y2="1" class="full" />
        {#if pts.length > 1}
          <polyline points={pts.map((p) => `${p.x},${p.y}`).join(" ")} class="line" />
        {/if}
        {#each pts as p, i (i)}
          <circle cx={p.x} cy={p.y} r={hoverIdx === i ? 4 : 2.5} class="dot" />
          <rect x={p.x - 8} y="0" width="16" height={H} fill="transparent" role="presentation" onmouseenter={() => (hoverIdx = i)} />
        {/each}
      </svg>
      <p class="small muted">
        {#if hoverIdx != null}
          {date(trend.samples[hoverIdx].t)}: {formatBytes(trend.samples[hoverIdx].used)} used of {formatBytes(trend.total)}
        {:else}
          {forecastText(trend.forecast, trend.samples.length)}
        {/if}
      </p>
    {:else}
      <p class="small muted">No usage samples yet. They are recorded after each scan and about once an hour while the app is running.</p>
    {/if}
  </div>

  {#if app.compare}
    <div class="block">
      <div class="row">
        <h4>Compared with {date(app.compare.takenAt)}</h4>
        <button class="link small" onclick={() => run("stop", () => compareWith(null))}>Stop comparing</button>
      </div>
      {#if app.growers.length === 0 && app.shrinkers.length === 0}
        <p class="small muted">No folder changed by more than a few MB.</p>
      {/if}
      {#if app.growers.length}
        <p class="small muted label">Grew the most</p>
        <ul class="changes">
          {#each app.growers as g (g.id)}
            {@const who = likelyWriter(g.path, writers)}
            <li>
              <button class="name" title={g.path} onclick={() => zoomTo(g.id)}>{g.path || "(scan root)"}</button>
              {#if who}<span class="who small muted" title="A guess based on the folder name and what this app wrote recently">probably {who.display}</span>{/if}
              <span class="up">+{formatBytes(g.delta)}</span>
            </li>
          {/each}
        </ul>
      {/if}
      {#if app.shrinkers.length}
        <p class="small muted label">Shrank the most</p>
        <ul class="changes">
          {#each app.shrinkers as g (g.id)}
            <li>
              <button class="name" title={g.path} onclick={() => zoomTo(g.id)}>{g.path || "(scan root)"}</button>
              <span class="down">−{formatBytes(-g.delta)}</span>
            </li>
          {/each}
        </ul>
      {/if}
      <p class="small muted note">Only folders of 1 MB or more are kept in history, so a "new" folder may have existed before at a smaller size.</p>
    </div>
  {/if}

  <div class="block">
    <h4>Earlier scans of this folder</h4>
    {#if older.length === 0}
      <p class="small muted">This is the first saved scan. Scan again later to see what grew.</p>
    {/if}
    <ul class="scans">
      {#each older as s (s.id)}
        <li class:active={app.compare?.id === s.id}>
          <div>
            <div class="small">{date(s.takenAt)}</div>
            <div class="small muted">{formatBytes(s.scanned)} · {changeText(s)}</div>
          </div>
          <div class="actions">
            {#if app.compare?.id !== s.id}
              <button class="btn small" disabled={busy != null} onclick={() => run(s.id, () => compareWith(s))}>
                {busy === s.id ? "Loading…" : "Compare"}
              </button>
            {/if}
            <button
              class="icon small"
              title="Delete this saved scan"
              aria-label="Delete this saved scan"
              disabled={busy != null}
              onclick={() =>
                run(s.id, async () => {
                  if (app.compare?.id === s.id) await compareWith(null);
                  await deleteSnapshot(s.id);
                  await loadHistory();
                })}>✕</button
            >
          </div>
        </li>
      {/each}
    </ul>
    {#if error}<p class="error small">{error}</p>{/if}
  </div>
</section>

<style>
  .history {
    display: grid;
    gap: 14px;
  }
  h4 {
    margin: 0 0 6px;
    font-size: 13px;
  }
  .row {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    gap: 8px;
  }
  .spark {
    width: 100%;
    height: auto;
    aspect-ratio: 760 / 140;
    display: block;
  }
  .full {
    stroke: var(--danger);
    stroke-dasharray: 3 3;
    stroke-width: 1;
  }
  .line {
    fill: none;
    stroke: var(--accent);
    stroke-width: 2;
  }
  .dot {
    fill: var(--accent);
    stroke: var(--panel);
    stroke-width: 2;
  }
  p {
    margin: 4px 0;
  }
  .label {
    margin-top: 8px;
  }
  .note {
    margin-top: 8px;
    font-style: italic;
  }
  .changes,
  .scans {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 2px;
  }
  .changes li {
    display: flex;
    justify-content: space-between;
    gap: 8px;
    font-size: 12px;
  }
  .name {
    border: 0;
    background: none;
    color: var(--text);
    font: inherit;
    padding: 2px 0;
    cursor: pointer;
    text-align: left;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    direction: rtl; /* keep the end of long paths visible */
  }
  .name:hover {
    color: var(--accent);
  }
  .who {
    flex: none;
    font-style: italic;
  }
  .up {
    color: var(--danger);
    font-variant-numeric: tabular-nums;
    flex: none;
  }
  .down {
    color: var(--accent);
    font-variant-numeric: tabular-nums;
    flex: none;
  }
  .scans li {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 6px 8px;
    border-radius: 8px;
  }
  .scans li.active {
    background: var(--accent-soft);
  }
  .actions {
    display: flex;
    gap: 6px;
    align-items: center;
  }
  .icon {
    border: 0;
    background: none;
    color: var(--text-3);
    cursor: pointer;
  }
  .link {
    border: 0;
    background: none;
    color: var(--accent);
    cursor: pointer;
    font: inherit;
  }
</style>
