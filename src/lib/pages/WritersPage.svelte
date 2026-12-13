<!--
  Writers: which apps wrote the most to disk, measured from the OS's own
  per-process counters while this app runs (no admin rights needed).
-->
<script lang="ts">
  import { onMount } from "svelte";
  import { getSettings, getWriters, setSettings } from "../api";
  import { formatBytes } from "../format";
  import type { Settings, WritersReport } from "../types";

  let days = $state(7);
  let report = $state<WritersReport | null>(null);
  let settings = $state<Settings | null>(null);
  let error = $state<string | null>(null);

  async function load() {
    try {
      report = await getWriters(days);
    } catch (e) {
      error = String(e);
    }
  }

  onMount(() => {
    getSettings()
      .then((s) => (settings = s))
      .catch(() => {});
    void load();
    // Counters are sampled every minute; refresh the list now and then.
    const t = setInterval(load, 60_000);
    return () => clearInterval(t);
  });

  async function enable() {
    if (!settings) return;
    const next = { ...settings, trackWriters: true };
    await setSettings(next);
    settings = next;
  }

  const periods = [
    { d: 1, label: "Today" },
    { d: 7, label: "7 days" },
    { d: 30, label: "30 days" },
  ];
  const max = $derived(report?.apps[0]?.bytes ?? 1);
  const since = $derived(report?.firstSample ? new Date(report.firstSample * 1000).toLocaleDateString(undefined, { day: "numeric", month: "short", year: "numeric" }) : null);

  /** Small bar sparkline of daily bytes. */
  function bars(daily: number[]) {
    const m = Math.max(1, ...daily);
    return daily.map((v) => Math.max(v > 0 ? 2 : 0, Math.round((v / m) * 20)));
  }
</script>

<section class="page">
  <header class="page-head">
    <div>
      <h1>Who's writing to your disk</h1>
      <p class="muted">
        Apps ranked by how much they wrote, measured about once a minute while this app is open or in the tray. Apps that
        write a lot are usually the ones filling your drive.
      </p>
    </div>
    <div class="seg" role="tablist" aria-label="Period">
      {#each periods as p (p.d)}
        <button role="tab" aria-selected={days === p.d} class:active={days === p.d} onclick={() => ((days = p.d), load())}>{p.label}</button>
      {/each}
    </div>
  </header>

  {#if settings && !settings.trackWriters}
    <div class="notice panel">
      <p>Tracking is off, so nothing new is being recorded.</p>
      <button class="btn primary" onclick={enable}>Turn on tracking</button>
    </div>
  {/if}
  {#if error}<p class="error">{error}</p>{/if}

  {#if report}
    <div class="summary">
      <span class="amount num">{formatBytes(report.total)}</span>
      <span class="muted">written by {report.apps.length} app{report.apps.length === 1 ? "" : "s"} {days === 1 ? "today" : `in the last ${days} days`}</span>
    </div>

    {#if report.apps.length === 0}
      <p class="muted empty">
        {report.firstSample
          ? "Nothing recorded for this period yet. Keep the app open (or in the tray) and check back in a few minutes."
          : "Measuring has just started. The first numbers appear after about two minutes."}
      </p>
    {:else}
      <ol class="list panel">
        {#each report.apps as a, i (a.key)}
          <li>
            <span class="rank num muted">{i + 1}</span>
            <span class="name" title={a.key}>{a.display}</span>
            <span class="bar" aria-hidden="true"><span class="fill" style:width="{(a.bytes / max) * 100}%"></span></span>
            <span class="spark" aria-label="Daily writes">
              {#if a.daily.length > 1}
                {#each bars(a.daily) as h, j (j)}<span class="b" style:height="{h}px"></span>{/each}
              {/if}
            </span>
            <span class="bytes num">{formatBytes(a.bytes)}</span>
            <span class="share num muted small">{(a.share * 100).toFixed(a.share < 0.1 ? 1 : 0)}%</span>
          </li>
        {/each}
      </ol>
    {/if}

    <ul class="notes small muted">
      {#if since}<li>Measured since {since}, only while this app was running.</li>{/if}
      {#if report.includesAllIo}
        <li>On Windows the counters include all of an app's input/output, including some network and pipe traffic, so these numbers are an upper bound.</li>
      {/if}
      <li>Small writes may stay in memory for a while before reaching the disk, so short-lived numbers can lag.</li>
      <li>Apps running as administrator or another user may be missing unless this app runs with the same rights.</li>
    </ul>
  {/if}
</section>

<style>
  .seg {
    display: inline-flex;
    background: var(--track);
    border-radius: var(--radius-sm);
    padding: 3px;
  }
  .seg button {
    border: 0;
    background: transparent;
    color: var(--text-2);
    font: inherit;
    font-size: 13px;
    padding: 5px 12px;
    border-radius: calc(var(--radius-sm) - 2px);
    cursor: pointer;
  }
  .seg button.active {
    background: var(--panel);
    color: var(--text);
    box-shadow: var(--shadow-btn);
  }
  .notice {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 12px 16px;
    margin-bottom: 16px;
    max-width: 900px;
  }
  .notice p {
    margin: 0;
  }
  .summary {
    display: flex;
    align-items: baseline;
    gap: 12px;
    margin: 4px 0 16px;
  }
  .amount {
    font-family: var(--font-display);
    font-size: 36px;
    font-weight: 700;
    letter-spacing: -0.03em;
  }
  .list {
    list-style: none;
    margin: 0;
    padding: 6px 10px;
    max-width: 900px;
  }
  .list li {
    display: grid;
    grid-template-columns: 26px minmax(120px, 220px) 1fr 96px 84px 44px;
    align-items: center;
    gap: 12px;
    padding: 8px 4px;
  }
  .list li + li {
    border-top: 1px solid var(--border);
  }
  .rank {
    text-align: right;
  }
  .name {
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .bar {
    height: 10px;
    background: var(--track);
    border-radius: 5px;
    overflow: hidden;
  }
  .fill {
    display: block;
    height: 100%;
    background: var(--accent);
    border-radius: 5px;
  }
  .spark {
    display: flex;
    align-items: flex-end;
    gap: 1px;
    height: 20px;
  }
  .b {
    flex: 1;
    min-width: 2px;
    background: var(--ghost);
    border-radius: 1px;
  }
  .bytes {
    text-align: right;
    font-weight: 600;
  }
  .share {
    text-align: right;
  }
  .notes {
    max-width: 75ch;
    margin-top: 18px;
    padding-left: 18px;
  }
  .empty {
    margin-top: 12px;
  }
  @media (max-width: 1100px) {
    .list li {
      grid-template-columns: 26px 1fr 84px 44px;
    }
    .bar,
    .spark {
      display: none;
    }
  }
</style>
