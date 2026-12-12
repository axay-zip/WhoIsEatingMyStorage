<!-- Ghost Space as its own page. -->
<script lang="ts">
  import GhostPanel from "../components/GhostPanel.svelte";
</script>

<section class="page">
  <header class="page-head">
    <div>
      <h1>Ghost Space</h1>
      <p class="muted">
        The difference between what your drive reports as used and what the scan found, and the reasons for it.
      </p>
    </div>
  </header>
  <div class="wrap"><GhostPanel /></div>
</section>

<style>
  .wrap {
    max-width: 820px;
  }
</style>
