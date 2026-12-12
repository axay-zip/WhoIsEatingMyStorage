<!-- Settings: what the close button does, app version and where data is kept. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { revealItemInDir } from "@tauri-apps/plugin-opener";
  import { appInfo, getSettings, setSettings } from "../api";
  import type { AppInfo, CloseBehavior, Settings } from "../types";

  let { onclose }: { onclose: () => void } = $props();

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
    if (!settings) return;
    const next = { ...settings, closeBehavior: v };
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

<svelte:window onkeydown={(e) => e.key === "Escape" && onclose()} />

<div class="backdrop" role="presentation" onclick={onclose}>
  <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="settings-title" tabindex="-1" onclick={(e) => e.stopPropagation()} onkeydown={() => {}}>
    <div class="head">
      <h3 id="settings-title">Settings</h3>
      <button class="x" onclick={onclose} aria-label="Close settings">✕</button>
    </div>

    {#if settings}
      <fieldset disabled={saving}>
        <legend>When I close the window</legend>
        <label>
          <input type="radio" name="close" checked={settings.closeBehavior === "quit"} onchange={() => setClose("quit")} />
          <span><b>Quit the app</b><br /><span class="muted small">Nothing keeps running.</span></span>
        </label>
        <label>
          <input type="radio" name="close" checked={settings.closeBehavior === "tray"} onchange={() => setClose("tray")} />
          <span>
            <b>Keep running in the {isMac ? "menu bar" : "system tray"}</b><br />
            <span class="muted small">
              The window hides; reopen it from the tray icon. While running, drive usage is sampled about once an hour for the
              forecast (no scanning). Quit from the tray menu.
            </span>
          </span>
        </label>
      </fieldset>
    {/if}

    {#if info}
      <dl class="small">
        <dt>Version</dt>
        <dd>{info.version}</dd>
        <dt>History folder</dt>
        <dd class="mono path">
          {info.dataDir}
          <button class="link" onclick={() => revealItemInDir(info!.dataDir).catch((e) => (error = String(e)))}>Show</button>
        </dd>
      </dl>
      <p class="small muted">History and settings never leave this computer.</p>
    {/if}
    {#if error}<p class="error small">{error}</p>{/if}
  </div>
</div>

<style>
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
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 12px;
    padding: 20px;
  }
  .head {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
  h3 {
    margin: 0;
  }
  .x {
    border: 0;
    background: none;
    color: var(--text-2);
    cursor: pointer;
    font-size: 16px;
  }
  fieldset {
    border: 1px solid var(--border);
    border-radius: 10px;
    margin: 16px 0;
    padding: 10px 14px 14px;
    display: grid;
    gap: 10px;
  }
  legend {
    font-weight: 600;
    padding: 0 4px;
  }
  label {
    display: flex;
    gap: 10px;
    align-items: flex-start;
    cursor: pointer;
  }
  input {
    margin-top: 3px;
  }
  dl {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 6px 14px;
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
