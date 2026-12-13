<!-- Settings: theme, close-button behaviour, version and data folder. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { revealItemInDir } from "@tauri-apps/plugin-opener";
  import { appInfo, getSettings, setSettings } from "../api";
  import { app, setPref } from "../stores.svelte";
  import { THEMES } from "../theme";
  import type { AppInfo, CloseBehavior, Settings } from "../types";

  let settings = $state<Settings | null>(null);
  let info = $state<AppInfo | null>(null);
  let saving = $state(false);
  let error = $state<string | null>(null);
  const isMac = navigator.userAgent.includes("Mac");

  onMount(async () => {
    try {
      [settings, info] = await Promise.all([getSettings(), appInfo()]);
    } catch (e) {
      error = String(e);
    }
  });

  async function setClose(v: CloseBehavior) {
    await save({ closeBehavior: v });
  }

  async function save(patch: Partial<Settings>) {
    if (!settings) return;
    const next = { ...settings, ...patch };
    saving = true;
    error = null;
    try {
      await setSettings(next);
      settings = next;
    } catch (e) {
      error = String(e);
    } finally {
      saving = false;
    }
  }
</script>

<section class="page">
  <header class="page-head">
    <div>
      <h1>Settings</h1>
    </div>
  </header>

  <h2>Theme</h2>
  <div class="themes" role="radiogroup" aria-label="Theme">
    {#each THEMES as t (t.id)}
      <button
        class="theme panel"
        class:active={app.prefs.theme === t.id}
        role="radio"
        aria-checked={app.prefs.theme === t.id}
        onclick={() => setPref("theme", t.id)}
      >
        <span class="preview" style:background={t.swatch[0]}>
          {#if t.id === "system"}
            <span class="half" style:background={t.swatch[1]}></span>
          {:else}
            <span class="card" style:background={t.swatch[1]}></span>
          {/if}
          <span class="accent" style:background={t.swatch[2]}></span>
        </span>
        <span class="name">{t.label}</span>
        <span class="small muted">{t.description}</span>
      </button>
    {/each}
  </div>

  <h2>When I close the window</h2>
  {#if settings}
    <div class="choices" role="radiogroup" aria-label="When I close the window">
      <label class="choice panel" class:active={settings.closeBehavior === "quit"}>
        <input type="radio" name="close" disabled={saving} checked={settings.closeBehavior === "quit"} onchange={() => setClose("quit")} />
        <span><b>Quit the app</b><br /><span class="muted small">Nothing keeps running.</span></span>
      </label>
      <label class="choice panel" class:active={settings.closeBehavior === "tray"}>
        <input type="radio" name="close" disabled={saving} checked={settings.closeBehavior === "tray"} onchange={() => setClose("tray")} />
        <span>
          <b>Keep running in the {isMac ? "menu bar" : "system tray"}</b><br />
          <span class="muted small">
            The window hides; reopen it from the tray icon. While it runs, drive usage is checked about once an hour for the
            forecast (no scanning). Quit from the tray menu.
          </span>
        </span>
      </label>
    </div>
  {/if}

  <h2>Which apps write to the disk</h2>
  {#if settings}
    <label class="choice panel toggle">
      <input type="checkbox" disabled={saving} checked={settings.trackWriters} onchange={(e) => save({ trackWriters: e.currentTarget.checked })} />
      <span>
        <b>Track how much each app writes</b><br />
        <span class="muted small">
          Reads each app's "bytes written" counter about once a minute while this app runs, for the Writers page. Only
          totals per app are kept, on this computer, for 60 days. No admin rights are used.
        </span>
      </span>
    </label>
  {/if}

  <h2>About</h2>
  {#if info}
    <dl class="about">
      <dt>Version</dt>
      <dd class="num">{info.version}</dd>
      <dt>History folder</dt>
      <dd>
        <span class="mono small path">{info.dataDir}</span>
        <button class="link" onclick={() => revealItemInDir(info!.dataDir).catch((e) => (error = String(e)))}>Show</button>
      </dd>
    </dl>
    <p class="small muted">History and settings stay on this computer. The app makes no network connections.</p>
  {/if}
  {#if error}<p class="error small">{error}</p>{/if}
</section>

<style>
  h2 {
    font-size: 15px;
    margin: 26px 0 10px;
  }
  h2:first-of-type {
    margin-top: 6px;
  }
  .themes {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
    gap: 12px;
    max-width: 900px;
  }
  .theme {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 10px;
    text-align: left;
    color: inherit;
    font: inherit;
    cursor: pointer;
    transition: transform 0.2s var(--ease);
  }
  .theme:active {
    transform: var(--press);
  }
  .theme.active,
  .choice.active {
    /* Outline works in every theme, including Clay, which has no borders. */
    outline: 3px solid var(--accent);
    outline-offset: 2px;
  }
  .preview {
    position: relative;
    height: 64px;
    border-radius: var(--radius-sm);
    overflow: hidden;
    margin-bottom: 6px;
    border: 1px solid color-mix(in srgb, var(--border) 70%, transparent);
  }
  .card {
    position: absolute;
    left: 12px;
    right: 12px;
    top: 12px;
    bottom: 0;
    border-radius: 6px 6px 0 0;
  }
  .half {
    position: absolute;
    left: 50%;
    right: 0;
    top: 0;
    bottom: 0;
  }
  .accent {
    position: absolute;
    left: 22px;
    top: 24px;
    width: 34px;
    height: 8px;
    border-radius: 4px;
  }
  .name {
    font-weight: 600;
  }
  .choices {
    display: grid;
    gap: 10px;
    max-width: 640px;
  }
  .choice {
    display: flex;
    gap: 12px;
    align-items: flex-start;
    padding: 12px 14px;
    cursor: pointer;
  }
  .toggle {
    max-width: 640px;
  }
  .choice input {
    margin-top: 3px;
  }
  .about {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 6px 18px;
    margin: 0;
  }
  dt {
    color: var(--text-2);
  }
  dd {
    margin: 0;
  }
  .path {
    word-break: break-all;
  }
  .link {
    border: 0;
    background: none;
    color: var(--accent);
    cursor: pointer;
    font: inherit;
    padding-left: 6px;
  }
</style>
