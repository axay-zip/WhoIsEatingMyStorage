<!-- Live scan progress with growing bars for finished top-level folders. -->
<script lang="ts">
  import { formatBytes, formatCount, middleEllipsis } from "../format";
  import { app, backToPicker } from "../stores.svelte";

  const p = $derived(app.progress);
  const top = $derived([...(p?.topLevel ?? [])].sort((a, b) => b[1] - a[1]).slice(0, 12));
  const max = $derived(top.length ? top[0][1] : 1);
</script>

<section class="progress">
  <h2>Scanning…</h2>
  {#if (p?.files ?? 0) === 0 && (p?.dirs ?? 0) === 0}
    <p class="muted small">Starting. On a whole NTFS drive with administrator rights this reads the file table first, which takes a few seconds.</p>
  {/if}
  <div class="stats">
    <div><span class="num">{formatCount(p?.files ?? 0)}</span><span class="muted">files</span></div>
    <div><span class="num">{formatCount(p?.dirs ?? 0)}</span><span class="muted">folders</span></div>
    <div><span class="num">{formatBytes(p?.bytes ?? 0)}</span><span class="muted">found</span></div>
    {#if (p?.errors ?? 0) > 0}
      <div><span class="num">{formatCount(p?.errors ?? 0)}</span><span class="muted">skipped</span></div>
    {/if}
  </div>
  <p class="current muted small mono" title={p?.current}>{middleEllipsis(p?.current ?? "", 90)}</p>

  <ul class="top">
    {#each top as [name, bytes] (name)}
      <li>
        <span class="name">{name}</span>
        <span class="bar"><span class="fill" style:width="{(bytes / max) * 100}%"></span></span>
        <span class="muted small">{formatBytes(bytes)}</span>
      </li>
    {/each}
  </ul>

  <button class="btn" onclick={backToPicker}>Cancel</button>
</section>

<style>
  .progress {
    max-width: 720px;
    margin: 0 auto;
    padding: 56px 24px;
  }
  .stats {
    display: flex;
    gap: 32px;
    margin: 18px 0 8px;
  }
  .stats div {
    display: flex;
    flex-direction: column;
  }
  .num {
    font-size: 24px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  .current {
    height: 1.4em;
    overflow: hidden;
  }
  .top {
    list-style: none;
    padding: 0;
    margin: 24px 0;
    display: grid;
    gap: 8px;
  }
  .top li {
    display: grid;
    grid-template-columns: 180px 1fr 80px;
    gap: 12px;
    align-items: center;
  }
  .name {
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
    transition: width 0.3s;
  }
</style>
