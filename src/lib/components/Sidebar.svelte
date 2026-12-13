<!--
  App navigation. Pages that need a finished scan are disabled until there is one.
  At the bottom: a segmented fill gauge for the scanned drive (the one bold
  element of the layout), then Settings and the version.
-->
<script lang="ts">
  import { onMount } from "svelte";
  import { appInfo } from "../api";
  import { formatBytes } from "../format";
  import { app, type Page } from "../stores.svelte";
  import { THEMES } from "../theme";

  let version = $state("");
  onMount(() => {
    appInfo()
      .then((i) => (version = i.version))
      .catch(() => {});
  });

  const ready = $derived(app.phase === "ready" && app.view != null);
  const items: { id: Page; label: string; needsScan: boolean; icon: string }[] = [
    { id: "drives", label: "Drives", needsScan: false, icon: "drive" },
    { id: "explore", label: "Explore", needsScan: true, icon: "explore" },
    { id: "reclaim", label: "Reclaim", needsScan: true, icon: "reclaim" },
    { id: "history", label: "History", needsScan: true, icon: "history" },
    { id: "writers", label: "Writers", needsScan: false, icon: "writers" },
    { id: "ghost", label: "Ghost Space", needsScan: true, icon: "ghost" },
  ];

  /** Funky 90s swaps the line icons for emoji. */
  const emoji = $derived(THEMES.find((t) => t.id === app.prefs.theme)?.icons === "emoji");
  const EMOJI: Record<string, string> = { drive: "💽", explore: "🍩", reclaim: "♻️", history: "⏳", writers: "✍️", ghost: "👻", settings: "⚙️" };

  const vol = $derived(app.info?.volume ?? null);
  const pct = $derived(vol && vol.total ? vol.used / vol.total : 0);
  const SEGMENTS = 12;
  const lit = $derived(Math.round(pct * SEGMENTS));
  const days = $derived(app.trend?.forecast?.daysToFull ?? null);
  const reclaimable = $derived(
    app.reclaim ? app.reclaim.totals.regenerable + app.reclaim.totals.probablySafe : null,
  );
</script>

<nav class="sidebar" aria-label="Main">
  <div class="brand">
    <svg viewBox="0 0 32 32" width="26" height="26" aria-hidden="true">
      <circle cx="16" cy="16" r="5" fill="var(--warn)" />
      <path d="M16 7 A9 9 0 1 1 8.2 20.5" fill="none" stroke="var(--good)" stroke-width="4.5" />
      <path d="M8.2 20.5 A9 9 0 0 1 16 7" fill="none" stroke="var(--danger)" stroke-width="4.5" />
      <path d="M16 2.5 A13.5 13.5 0 0 1 29.5 16" fill="none" stroke="var(--accent)" stroke-width="3.5" />
      <circle cx="25" cy="8" r="5" fill="var(--sidebar)" />
    </svg>
    <span>who is eating<br />my storage</span>
  </div>

  <ul class="nav">
    {#each items as it (it.id)}
      {@const disabled = it.needsScan && !ready}
      <li>
        <button
          class:active={app.page === it.id}
          {disabled}
          aria-current={app.page === it.id ? "page" : undefined}
          title={disabled ? "Scan a drive or folder first" : it.label}
          onclick={() => (app.page = it.id)}
        >
          {#if emoji}<span class="emo" aria-hidden="true">{EMOJI[it.icon]}</span>{:else}
          <svg viewBox="0 0 24 24" width="18" height="18" aria-hidden="true" class="ico">
            {#if it.icon === "drive"}
              <rect x="3" y="6" width="18" height="12" rx="3" /><circle cx="16.5" cy="12" r="1.3" class="fill" /><path d="M6.5 12h5" />
            {:else if it.icon === "explore"}
              <circle cx="12" cy="12" r="3" /><path d="M12 4a8 8 0 1 1-7 4.1" /><path d="M5 8.1A8 8 0 0 1 12 4" class="dim" />
            {:else if it.icon === "reclaim"}
              <path d="M4 12a8 8 0 0 1 13.7-5.6L20 8.6" /><path d="M20 4v4.6h-4.6" /><path d="M20 12a8 8 0 0 1-13.7 5.6L4 15.4" /><path d="M4 20v-4.6h4.6" />
            {:else if it.icon === "history"}
              <circle cx="12" cy="12" r="8" /><path d="M12 7.5V12l3 2" />
            {:else if it.icon === "writers"}
              <path d="M4 20h16" /><path d="M14.5 4.5l4 4L9 18H5v-4z" />
            {:else}
              <path d="M6 20V11a6 6 0 0 1 12 0v9l-2-1.5-2 1.5-2-1.5-2 1.5-2-1.5z" /><circle cx="10" cy="11" r="0.9" class="fill" /><circle cx="14" cy="11" r="0.9" class="fill" />
            {/if}
          </svg>
          {/if}
          <span class="label">{it.label}</span>
          {#if it.id === "reclaim" && reclaimable}
            <span class="pill num">{formatBytes(reclaimable)}</span>
          {/if}
          {#if it.id === "history" && app.compare}
            <span class="dot" title="Comparing with an earlier scan"></span>
          {/if}
        </button>
      </li>
    {/each}
  </ul>

  <div class="spacer"></div>

  {#if app.phase === "scanning"}
    <div class="gauge scanning" aria-live="polite">
      <div class="g-title small">Scanning…</div>
      <div class="g-sub small num">{formatBytes(app.progress?.bytes ?? 0)} found</div>
    </div>
  {:else if vol}
    <div class="gauge" title="{formatBytes(vol.used)} used of {formatBytes(vol.total)}">
      <div class="g-head">
        <span class="g-pct num">{Math.round(pct * 100)}<small>%</small></span>
        <span class="g-name small">{vol.mount} full</span>
      </div>
      <div class="segments" role="meter" aria-valuenow={Math.round(pct * 100)} aria-valuemin="0" aria-valuemax="100" aria-label="Drive fill">
        {#each Array(SEGMENTS) as _, i (i)}
          <span class="seg" class:on={i < lit} class:hot={i < lit && pct > 0.85}></span>
        {/each}
      </div>
      <div class="g-sub small">
        {formatBytes(vol.total - vol.used)} free{#if days != null}, full in ~{Math.round(days)} days{/if}
      </div>
    </div>
  {/if}

  <button class="settings" class:active={app.page === "settings"} onclick={() => (app.page = "settings")}>
    {#if emoji}<span class="emo" aria-hidden="true">{EMOJI.settings}</span>{:else}
    <svg viewBox="0 0 24 24" width="18" height="18" aria-hidden="true" class="ico">
      <circle cx="12" cy="12" r="3" />
      <path d="M12 2.8v2.4M12 18.8v2.4M2.8 12h2.4M18.8 12h2.4M5.5 5.5l1.7 1.7M16.8 16.8l1.7 1.7M5.5 18.5l1.7-1.7M16.8 7.2l1.7-1.7" />
    </svg>
    {/if}
    <span class="label">Settings</span>
    {#if version}<span class="ver small">v{version}</span>{/if}
  </button>
</nav>

<style>
  .sidebar {
    width: 220px;
    flex: none;
    height: 100%;
    display: flex;
    flex-direction: column;
    background: var(--sidebar);
    color: var(--sidebar-ink);
    padding: 16px 12px 12px;
    border-right: var(--border-w) solid var(--border);
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 4px 8px 18px;
    font-family: var(--font-display);
    font-weight: 700;
    font-size: 13px;
    line-height: 1.15;
  }
  .nav {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 2px;
  }
  .nav button,
  .settings {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 10px;
    border: 0;
    background: none;
    color: var(--sidebar-ink);
    font: inherit;
    font-size: 14px;
    padding: 8px 10px;
    border-radius: var(--radius-sm);
    cursor: pointer;
    text-align: left;
  }
  .nav button:hover:not(:disabled),
  .settings:hover {
    background: color-mix(in srgb, var(--sidebar-active) 60%, transparent);
  }
  .nav button.active,
  .settings.active {
    background: var(--nav-active-bg);
    color: var(--nav-active-ink);
    font-weight: 600;
    box-shadow: var(--nav-active-shadow);
  }
  .nav button,
  .settings {
    /* Microinteraction: nav items nudge when pressed. */
    transition:
      transform 0.18s var(--ease),
      background-color 0.15s;
  }
  .nav button:active:not(:disabled),
  .settings:active {
    transform: var(--press);
  }
  .emo {
    width: 18px;
    text-align: center;
    font-size: 16px;
    line-height: 1;
    flex: none;
  }
  .nav button:disabled {
    color: var(--sidebar-muted);
    opacity: 0.55;
    cursor: default;
  }
  .ico {
    flex: none;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.8;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .ico :global(.fill) {
    fill: currentColor;
    stroke: none;
  }
  .ico :global(.dim) {
    opacity: 0.45;
  }
  .pill {
    margin-left: auto;
    font-size: 11px;
    padding: 1px 7px;
    border-radius: 999px;
    background: var(--accent-soft);
    color: var(--accent);
    font-weight: 600;
  }
  .dot {
    margin-left: auto;
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--danger);
  }
  .spacer {
    flex: 1;
  }
  .gauge {
    margin: 10px 4px 12px;
    padding: 12px;
    border-radius: var(--radius);
    background: var(--panel);
    color: var(--text);
    border: var(--border-w) solid var(--border);
    box-shadow: var(--shadow);
  }
  .g-head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 6px;
  }
  .g-pct {
    font-family: var(--font-display);
    font-size: 30px;
    font-weight: 700;
    line-height: 1;
    letter-spacing: -0.03em;
  }
  .g-pct small {
    font-size: 15px;
    font-weight: 600;
    margin-left: 1px;
  }
  .g-name {
    color: var(--sidebar-muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .segments {
    display: grid;
    grid-template-columns: repeat(12, 1fr);
    gap: 3px;
    margin: 10px 0 8px;
  }
  .seg {
    height: 14px;
    border-radius: 3px;
    background: color-mix(in srgb, var(--sidebar-muted) 22%, transparent);
  }
  .seg.on {
    background: var(--gauge-fill);
  }
  .seg.hot {
    background: var(--gauge-warn);
  }
  .g-sub {
    color: var(--sidebar-muted);
  }
  .scanning .g-title {
    font-weight: 600;
  }
  .ver {
    margin-left: auto;
    color: var(--sidebar-muted);
  }
  .active .ver {
    color: inherit;
    opacity: 0.7;
  }
  .label {
    white-space: nowrap;
  }

  @media (max-width: 980px) {
    .sidebar {
      width: 64px;
      padding: 14px 8px;
    }
    .brand span,
    .label,
    .pill,
    .ver,
    .g-name,
    .g-sub {
      display: none;
    }
    .nav button,
    .settings {
      justify-content: center;
    }
    .gauge {
      padding: 8px 4px;
    }
    .g-pct {
      font-size: 16px;
    }
    .segments {
      grid-template-columns: 1fr;
    }
    .seg {
      height: 4px;
    }
  }
</style>
