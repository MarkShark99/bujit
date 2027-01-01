<script lang="ts">
  let serverStatus = $state<string>('Not checked');
  let loading = $state(false);

  async function pingServer() {
    loading = true;
    try {
      const res = await fetch('/api/health');
      if (!res.ok) {
        serverStatus = `Error: HTTP ${res.status}`;
        return;
      }
      const data = await res.json();
      serverStatus = `${data.status} (${data.core})`;
    } catch (err) {
      serverStatus = `Unreachable: ${err instanceof Error ? err.message : String(err)}`;
    } finally {
      loading = false;
    }
  }
</script>

<main class="mx-auto flex min-h-dvh max-w-md flex-col justify-center gap-6 px-6 py-12">
  <header>
    <h1 class="text-3xl font-semibold tracking-tight">bujit</h1>
    <p class="mt-1 text-sm text-neutral-400">Personal zero-based budgeting</p>
  </header>

  <section class="rounded-2xl border border-neutral-800 bg-neutral-900 p-5">
    <div class="flex items-center justify-between gap-4">
      <div>
        <div class="text-xs font-medium uppercase tracking-wider text-neutral-400">
          Server Status
        </div>
        <div class="mt-1 text-sm font-mono text-neutral-100">{serverStatus}</div>
      </div>

      <button
        type="button"
        onclick={pingServer}
        disabled={loading}
        class="rounded-xl bg-emerald-600 px-4 py-2 text-sm font-medium text-white active:scale-95 disabled:opacity-50"
      >
        {loading ? 'Checking...' : 'Ping'}
      </button>
    </div>
  </section>
</main>
