<!-- History as its own page: usage trend and forecast, comparisons, earlier scans. -->
<script lang="ts">
  import HistoryPanel from "../components/HistoryPanel.svelte";
</script>

<section class="page">
  <header class="page-head">
    <div>
      <h1>History</h1>
      <p class="muted">
        Every scan is saved on this computer. Compare with an earlier scan to see what grew, and watch how fast the drive fills up.
      </p>
    </div>
  </header>
  <div class="wrap"><HistoryPanel /></div>
</section>

<style>
  .wrap {
    max-width: 820px;
  }
</style>
