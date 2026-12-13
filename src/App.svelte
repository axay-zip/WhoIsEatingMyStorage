<!--
  App shell: sidebar navigation on the left, the current page on the right.
  Also applies the chosen theme and listens for scan events.
-->
<script lang="ts">
  import { onMount } from "svelte";
  import * as api from "./lib/api";
  import { app, finishScan, loadPrefs } from "./lib/stores.svelte";
  import { applyTheme, cssVar } from "./lib/theme";
  import PermissionBanner from "./lib/components/PermissionBanner.svelte";
  import Sidebar from "./lib/components/Sidebar.svelte";
  import DrivesPage from "./lib/pages/DrivesPage.svelte";
  import ExplorePage from "./lib/pages/ExplorePage.svelte";
  import GhostPage from "./lib/pages/GhostPage.svelte";
  import HistoryPage from "./lib/pages/HistoryPage.svelte";
  import ReclaimPage from "./lib/pages/ReclaimPage.svelte";
  import SettingsPage from "./lib/pages/SettingsPage.svelte";
  import WritersPage from "./lib/pages/WritersPage.svelte";

  const media = window.matchMedia("(prefers-color-scheme: dark)");
  let systemDark = $state(media.matches);
  let dark = $state(false);
  /** Theme colours the canvas needs (CSS variables cannot be used in canvas drawing). */
  let palette = $state({ surface: "#ffffff", track: "#e6eaf0", ink: "#17212b", muted: "#5a6573", gap: "#ffffff", gapW: 1.5 });

  // Apply the theme whenever the choice or the OS setting changes.
  $effect(() => {
    dark = applyTheme(app.prefs.theme, systemDark) === "dark";
    palette = {
      surface: cssVar("--panel"),
      track: cssVar("--track"),
      ink: cssVar("--text"),
      muted: cssVar("--text-2"),
      gap: cssVar("--chart-gap") || cssVar("--panel"),
      gapW: Number(cssVar("--chart-gap-w")) || 1.5,
    };
  });

  onMount(() => {
    loadPrefs();
    const onOsTheme = (e: MediaQueryListEvent) => (systemDark = e.matches);
    media.addEventListener("change", onOsTheme);
    const unlisten = Promise.all([
      api.onScanProgress((p) => {
        if (p.scanId === app.scanId) app.progress = p;
      }),
      api.onScanDone((d) => void finishScan(d.scanId).catch((e) => (app.error = String(e)))),
      api.onScanFailed((f) => {
        if (f.scanId !== app.scanId) return;
        app.phase = "pick";
        app.error = f.message;
      }),
    ]);
    return () => {
      media.removeEventListener("change", onOsTheme);
      void unlisten.then((fns) => fns.forEach((f) => f()));
    };
  });
</script>

<div class="shell">
  <Sidebar />
  <main class="content">
    <PermissionBanner />
    <div class="pagewrap">
      {#if app.page === "explore" && app.view}
        <ExplorePage {dark} {palette} />
      {:else if app.page === "reclaim" && app.view}
        <ReclaimPage />
      {:else if app.page === "history" && app.view}
        <HistoryPage />
      {:else if app.page === "ghost" && app.view}
        <GhostPage />
      {:else if app.page === "writers"}
        <WritersPage />
      {:else if app.page === "settings"}
        <SettingsPage />
      {:else}
        <DrivesPage />
      {/if}
    </div>
  </main>
</div>

<style>
  .shell {
    height: 100vh;
    display: flex;
  }
  .content {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .pagewrap {
    flex: 1;
    min-height: 0;
  }
</style>
