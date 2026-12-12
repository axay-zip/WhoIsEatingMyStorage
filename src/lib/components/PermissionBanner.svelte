<!-- Explains what more access would add, with the right action per OS. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { openFullDiskAccessSettings, permissionsStatus, relaunchElevated } from "../api";
  import type { PermissionStatus } from "../types";

  let status = $state<PermissionStatus | null>(null);
  let dismissed = $state(false);
  let error = $state<string | null>(null);

  onMount(async () => {
    try {
      status = await permissionsStatus();
    } catch {
      status = null;
    }
  });

  async function act(fn: () => Promise<void>) {
    try {
      await fn();
    } catch (e) {
      error = String(e);
    }
  }
</script>

{#if status && !dismissed}
  {#if status.os === "windows" && !status.elevated}
    <div class="banner small">
      Some system folders and Ghost Space items (shadow copies, NTFS table) need administrator rights.
      <button onclick={() => act(relaunchElevated)}>Restart as admin</button>
      <button class="x" onclick={() => (dismissed = true)} aria-label="Dismiss">✕</button>
    </div>
  {:else if status.os === "macos" && status.fullDiskAccess === false}
    <div class="banner small">
      macOS hides Mail, Messages, Safari and other folders until you grant Full Disk Access.
      <button onclick={() => act(openFullDiskAccessSettings)}>Open settings</button>
      <button class="x" onclick={() => (dismissed = true)} aria-label="Dismiss">✕</button>
    </div>
  {:else if status.os === "linux" && !status.elevated}
    <div class="banner small">
      Running as a normal user: other users' folders and their open files are not counted. Start the app with
      <code>sudo -E</code> or <code>pkexec</code> to include them.
      <button class="x" onclick={() => (dismissed = true)} aria-label="Dismiss">✕</button>
    </div>
  {/if}
  {#if error}<div class="banner error small">{error}</div>{/if}
{/if}

<style>
  .banner {
    display: flex;
    gap: 10px;
    align-items: center;
    padding: 8px 14px;
    background: var(--banner);
    border-bottom: 1px solid var(--border);
  }
  button {
    font: inherit;
    border: var(--border-w) solid var(--border);
    background: var(--panel);
    color: var(--text);
    border-radius: 6px;
    padding: 3px 10px;
    cursor: pointer;
  }
  .x {
    margin-left: auto;
    border: 0;
    background: none;
  }
  code {
    background: var(--track);
    padding: 0 4px;
    border-radius: 4px;
  }
</style>
