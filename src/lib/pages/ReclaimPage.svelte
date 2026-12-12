<!--
  Smart Reclaim: what can be freed, grouped by kind, with how safe it is and
  how to clean it. Trash-type items can be ticked and moved to the Trash
  (after a confirmation). Command and manual items show what to run or do.
-->
<script lang="ts">
  import { onMount } from "svelte";
  import { writeText } from "@tauri-apps/plugin-clipboard-manager";
  import { getScanInfo, reclaim } from "../api";
  import { formatBytes, formatCount, relativeTime } from "../format";
  import { app, loadReclaim, zoomTo } from "../stores.svelte";
  import type { ReclaimGroup, ReclaimResult, Safety } from "../types";

  let loading = $state(false);
  let error = $state<string | null>(null);
  let open = $state<Record<string, boolean>>({});
  /** Ticked items: `${ruleId}:${nodeId}`. */
  let picked = $state<Record<string, boolean>>({});
  let confirm = $state(false);
  let busy = $state(false);
  let result = $state<ReclaimResult | null>(null);
  let copied = $state<string | null>(null);

  const SAFETY: Record<Safety, { label: string; hint: string }> = {
    regenerable: { label: "Rebuilt automatically", hint: "Recreated or downloaded again when needed." },
    probablySafe: { label: "Probably safe", hint: "Usually fine to remove; apps may need to recreate some data." },
    reviewFirst: { label: "Review first", hint: "May hold something you want. Look before removing." },
  };

  onMount(async () => {
    if (!app.reclaim) await refresh();
  });

  async function refresh() {
    loading = true;
    error = null;
    try {
      await loadReclaim();
    } catch (e) {
      error = String(e);
    } finally {
      loading = false;
    }
  }

  const report = $derived(app.reclaim);
  const total = $derived(report ? report.totals.regenerable + report.totals.probablySafe + report.totals.reviewFirst : 0);
  const isTrash = (g: ReclaimGroup) => g.cleanup.kind.startsWith("trash");
  const key = (g: ReclaimGroup, nodeId: number) => `${g.ruleId}:${nodeId}`;

  const selection = $derived.by(() => {
    let size = 0;
    let count = 0;
    const picks: { ruleId: string; nodeId: number }[] = [];
    for (const g of report?.groups ?? []) {
      for (const it of g.items) {
        if (picked[key(g, it.nodeId)]) {
          size += it.size;
          count++;
          picks.push({ ruleId: g.ruleId, nodeId: it.nodeId });
        }
      }
    }
    return { size, count, picks };
  });

  function toggleGroup(g: ReclaimGroup, on: boolean) {
    const next = { ...picked };
    for (const it of g.items) next[key(g, it.nodeId)] = on;
    picked = next;
  }

  function groupState(g: ReclaimGroup): "all" | "some" | "none" {
    const n = g.items.filter((it) => picked[key(g, it.nodeId)]).length;
    return n === 0 ? "none" : n === g.items.length ? "all" : "some";
  }

  async function run() {
    if (app.scanId == null) return;
    busy = true;
    error = null;
    try {
      result = await reclaim(app.scanId, selection.picks);
      picked = {};
      confirm = false;
      app.info = await getScanInfo(app.scanId);
      await Promise.all([loadReclaim(), zoomTo(app.zoomId)]);
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  async function copy(text: string) {
    try {
      await writeText(text);
      copied = text;
      setTimeout(() => (copied = null), 2000);
    } catch (e) {
      error = String(e);
    }
  }

  const places = (n: number) => (n === 1 ? "1 place" : `${formatCount(n)} places`);
</script>

<section class="page">
  <header class="page-head">
    <div>
      <h1>Reclaim space</h1>
      <p class="muted">
        Caches, build output, temporary files and old downloads found in this scan. Anything you remove goes to the
        {navigator.userAgent.includes("Windows") ? "Recycle Bin" : "Trash"}, so you can restore it until you empty it.
      </p>
    </div>
    <button class="btn" onclick={refresh} disabled={loading}>{loading ? "Checking…" : "Check again"}</button>
  </header>

  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#if result}
    <p class="result" role="status">
      Moved {formatCount(result.moved)} items ({formatBytes(result.freed)}) to the Trash.
      {#if result.failed.length}{formatCount(result.failed.length)} could not be moved (in use or no permission).{/if}
      <button class="link" onclick={() => (result = null)}>Dismiss</button>
    </p>
  {/if}

  {#if report}
    <div class="summary">
      <div class="big">
        <span class="amount num">{formatBytes(total)}</span>
        <span class="muted">found in {places(report.groups.reduce((n, g) => n + g.items.length, 0))}</span>
      </div>
      <div class="split" aria-label="By safety">
        {#each [["regenerable", report.totals.regenerable], ["probablySafe", report.totals.probablySafe], ["reviewFirst", report.totals.reviewFirst]] as [s, v] (s)}
          <div class="part {s}">
            <span class="sw"></span>
            <span><b class="num">{formatBytes(v as number)}</b><br /><span class="small muted">{SAFETY[s as Safety].label}</span></span>
          </div>
        {/each}
      </div>
    </div>

    {#if report.groups.length === 0}
      <p class="muted empty">Nothing of 1 MB or more to reclaim here. Try scanning your whole drive or your user folder.</p>
    {/if}

    <ul class="groups">
      {#each report.groups as g (g.ruleId)}
        {@const st = groupState(g)}
        <li class="group panel {g.safety}">
          <div class="g-row">
            {#if isTrash(g)}
              <input
                type="checkbox"
                checked={st === "all"}
                indeterminate={st === "some"}
                aria-label="Select all of {g.title}"
                onchange={(e) => toggleGroup(g, e.currentTarget.checked)}
              />
            {:else}
              <span class="cb-space"></span>
            {/if}
            <button class="g-title" onclick={() => (open = { ...open, [g.ruleId]: !open[g.ruleId] })} aria-expanded={!!open[g.ruleId]}>
              <span class="chev">{open[g.ruleId] ? "▾" : "▸"}</span>
              <span class="t">{g.title}</span>
              <span class="badge {g.safety}" title={SAFETY[g.safety].hint}>{SAFETY[g.safety].label}</span>
            </button>
            <span class="muted small">{places(g.items.length)}</span>
            <span class="size num">{formatBytes(g.total)}</span>
          </div>
          <p class="explain small muted">{g.explanation}</p>
          {#if g.cleanup.kind === "command"}
            <div class="how small">
              <span class="muted">Run:</span>
              <code class="mono">{g.cleanup.text}</code>
              <button class="link" onclick={() => copy((g.cleanup as { text: string }).text)}>{copied === g.cleanup.text ? "Copied" : "Copy"}</button>
            </div>
          {:else if g.cleanup.kind === "manual"}
            <div class="how small"><span class="muted">How:</span> {g.cleanup.text}</div>
          {:else if g.cleanup.kind === "trashContents"}
            <div class="how small muted">Moves what is inside to the Trash and keeps the folder.</div>
          {/if}

          {#if open[g.ruleId]}
            <ul class="items">
              {#each g.items as it (it.nodeId)}
                <li>
                  {#if isTrash(g)}
                    <input
                      type="checkbox"
                      checked={!!picked[key(g, it.nodeId)]}
                      aria-label="Select {it.path}"
                      onchange={(e) => (picked = { ...picked, [key(g, it.nodeId)]: e.currentTarget.checked })}
                    />
                  {:else}
                    <span class="cb-space"></span>
                  {/if}
                  <button class="path mono small" title="Show in Explore" onclick={() => zoomTo(it.nodeId).then(() => (app.page = "explore"))}>{it.path}</button>
                  <span class="small muted">{g.cleanup.kind === "trashFiles" ? `${formatCount(it.files)} files` : relativeTime(it.modified)}</span>
                  <span class="size num small">{formatBytes(it.size)}</span>
                </li>
              {/each}
            </ul>
          {/if}
        </li>
      {/each}
    </ul>
  {:else if loading}
    <p class="muted">Checking this scan…</p>
  {/if}

  {#if selection.count > 0}
    <div class="actionbar panel" role="region" aria-label="Selection">
      <span><b class="num">{formatBytes(selection.size)}</b> selected in {places(selection.count)}</span>
      <button class="btn" onclick={() => (picked = {})}>Clear</button>
      <button class="btn primary" onclick={() => (confirm = true)}>Move to Trash…</button>
    </div>
  {/if}
</section>

{#if confirm}
  <div class="backdrop" role="presentation" onclick={() => !busy && (confirm = false)}>
    <div class="dialog panel" role="dialog" aria-modal="true" aria-labelledby="rc-title" tabindex="-1" onclick={(e) => e.stopPropagation()} onkeydown={() => {}}>
      <h3 id="rc-title">Move {places(selection.count)} to the Trash?</h3>
      <p>
        This frees about <b>{formatBytes(selection.size)}</b> once you empty the Trash. Files that are open in another app
        are skipped. You can restore everything from the Trash until it is emptied.
      </p>
      <div class="actions">
        <button class="btn" disabled={busy} onclick={() => (confirm = false)}>Cancel</button>
        <button class="btn danger" disabled={busy} onclick={run}>{busy ? "Moving…" : "Move to Trash"}</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .summary {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: 24px 40px;
    margin: 4px 0 22px;
  }
  .big {
    display: flex;
    flex-direction: column;
  }
  .amount {
    font-family: var(--font-display);
    font-size: 40px;
    font-weight: 700;
    letter-spacing: -0.03em;
    line-height: 1;
  }
  .split {
    display: flex;
    gap: 26px;
  }
  .part {
    display: flex;
    gap: 8px;
    align-items: flex-start;
  }
  .sw {
    width: 10px;
    height: 10px;
    border-radius: 3px;
    margin-top: 5px;
  }
  .regenerable .sw,
  .badge.regenerable {
    background: color-mix(in srgb, var(--good) 22%, transparent);
    color: var(--good);
  }
  .regenerable .sw {
    background: var(--good);
  }
  .probablySafe .sw {
    background: var(--warn);
  }
  .reviewFirst .sw {
    background: var(--danger);
  }
  .badge.probablySafe {
    background: color-mix(in srgb, var(--warn) 22%, transparent);
    color: var(--warn);
  }
  .badge.reviewFirst {
    background: color-mix(in srgb, var(--danger) 18%, transparent);
    color: var(--danger);
  }
  .groups {
    list-style: none;
    margin: 0;
    padding: 0 0 80px;
    display: grid;
    gap: 8px;
    max-width: 980px;
  }
  .group {
    padding: 10px 14px;
    border-left: 4px solid var(--good);
  }
  .group.probablySafe {
    border-left-color: var(--warn);
  }
  .group.reviewFirst {
    border-left-color: var(--danger);
  }
  .g-row,
  .items li {
    display: grid;
    grid-template-columns: 20px 1fr auto 90px;
    align-items: center;
    gap: 10px;
  }
  .g-title {
    display: flex;
    align-items: center;
    gap: 8px;
    border: 0;
    background: none;
    color: var(--text);
    font: inherit;
    font-weight: 600;
    text-align: left;
    padding: 4px 0;
    cursor: pointer;
    min-width: 0;
  }
  .t {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .chev {
    color: var(--text-3);
    width: 10px;
  }
  .badge {
    font-size: 11px;
    font-weight: 600;
    padding: 1px 8px;
    border-radius: 999px;
    flex: none;
  }
  .size {
    text-align: right;
    font-weight: 600;
  }
  .explain {
    margin: 0 0 4px 30px;
    max-width: 75ch;
  }
  .how {
    margin: 2px 0 2px 30px;
    display: flex;
    gap: 8px;
    align-items: center;
    flex-wrap: wrap;
  }
  code {
    background: var(--track);
    padding: 2px 6px;
    border-radius: 6px;
  }
  .items {
    list-style: none;
    margin: 8px 0 4px;
    padding: 6px 0 0;
    border-top: 1px solid var(--border);
    display: grid;
    gap: 2px;
  }
  .path {
    border: 0;
    background: none;
    color: var(--text-2);
    text-align: left;
    cursor: pointer;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    direction: rtl;
    padding: 3px 0;
  }
  .path:hover {
    color: var(--accent);
  }
  .cb-space {
    width: 16px;
  }
  .link {
    border: 0;
    background: none;
    color: var(--accent);
    cursor: pointer;
    font: inherit;
  }
  .result {
    padding: 10px 14px;
    border-radius: var(--radius-sm);
    background: color-mix(in srgb, var(--good) 15%, transparent);
  }
  .empty {
    margin-top: 20px;
  }
  .actionbar {
    position: sticky;
    bottom: 0;
    display: flex;
    gap: 12px;
    align-items: center;
    justify-content: flex-end;
    padding: 12px 16px;
    max-width: 980px;
    box-shadow: 0 -6px 18px rgba(0, 0, 0, 0.12);
  }
  .actionbar span {
    margin-right: auto;
  }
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
    padding: 20px;
  }
  .dialog h3 {
    margin: 0 0 8px;
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 16px;
  }
</style>
