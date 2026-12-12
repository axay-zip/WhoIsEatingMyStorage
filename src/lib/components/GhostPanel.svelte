<!--
  Ghost Space: OS-reported "used" vs what the scan found, and the reasons
  for the difference, item by item.
-->
<script lang="ts">
  import { relaunchElevated } from "../api";
  import { formatBytes, ghostBarSegments } from "../format";
  import { app } from "../stores.svelte";

  let open = $state(true);
  const report = $derived(app.ghost);
  const segments = $derived(report ? ghostBarSegments(report) : []);
  const colors: Record<string, string> = { scanned: "var(--accent)", item: "var(--ghost)", unexplained: "var(--track-strong)" };
  let relaunchError = $state<string | null>(null);

  async function elevate() {
    try {
      await relaunchElevated();
    } catch (e) {
      relaunchError = String(e);
    }
  }
</script>

<section class="ghost">
  <button class="title" onclick={() => (open = !open)} aria-expanded={open}>
    <span>{open ? "▾" : "▸"}</span> Ghost Space
    {#if report?.type === "report"}
      <span class="muted small">{formatBytes(report.gap)} not found by the scan</span>
    {/if}
  </button>

  {#if open && report}
    {#if report.type === "notApplicable"}
      <p class="muted small">{report.reason}</p>
    {:else}
      <div class="bar" aria-label="Breakdown of used space">
        {#each segments as s (s.key)}
          <span class="seg" style:width="{s.width * 100}%" style:background={colors[s.kind]} title="{s.label}"></span>
        {/each}
      </div>
      <div class="sums small">
        <span><b>{formatBytes(report.volumeUsed)}</b> used on drive</span>
        <span><b>{formatBytes(report.scanned)}</b> found by scan</span>
        <span><b>{formatBytes(Math.max(0, report.unexplained))}</b> unexplained</span>
      </div>
      {#if report.gap < 0}
        <p class="small muted">The scan found more than the drive reports as used — usually hardlinks counted more than once.</p>
      {/if}
      <ul class="items">
        {#each report.items as it (it.id)}
          <li>
            <div class="head">
              <span class="label">{it.label}</span>
              <span class="small conf {it.confidence}">{it.confidence}</span>
            </div>
            <p class="small muted">{it.explanation}</p>
            {#if it.requiresAdmin}
              <span class="small admin">Needs admin rights to measure</span>
              {#if app.ghost && navigator.userAgent.includes("Windows")}
                <button class="link small" onclick={elevate}>Restart as admin</button>
              {/if}
            {/if}
          </li>
        {/each}
      </ul>
      {#if relaunchError}<p class="error small">{relaunchError}</p>{/if}
    {/if}
  {/if}
</section>

<style>
  .ghost {
    border-top: 1px solid var(--border);
    padding-top: 10px;
    overflow: auto;
  }
  .title {
    display: flex;
    gap: 8px;
    align-items: baseline;
    border: 0;
    background: none;
    color: var(--text);
    font: inherit;
    font-weight: 600;
    cursor: pointer;
    padding: 0;
  }
  .bar {
    display: flex;
    height: 12px;
    border-radius: 6px;
    overflow: hidden;
    margin: 10px 0 6px;
    gap: 2px;
    background: var(--panel);
  }
  .seg {
    height: 100%;
  }
  .sums {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 14px;
    color: var(--text-2);
  }
  .items {
    list-style: none;
    padding: 0;
    margin: 10px 0 0;
    display: grid;
    gap: 10px;
  }
  .head {
    display: flex;
    justify-content: space-between;
    gap: 8px;
  }
  .label {
    font-size: 13px;
    font-weight: 500;
  }
  li p {
    margin: 2px 0;
  }
  .conf {
    padding: 0 6px;
    border-radius: 4px;
    background: var(--track);
    flex: none;
  }
  .conf.measured {
    color: var(--good);
  }
  .admin {
    color: var(--warn);
  }
  .link {
    border: 0;
    background: none;
    color: var(--accent);
    cursor: pointer;
    font: inherit;
    padding: 0 0 0 8px;
  }
</style>
