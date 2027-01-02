<script lang="ts">
  import { onMount } from 'svelte';
  import { getBudgetWorker } from './lib/budget/client';
  import {
    SAMPLE_CATEGORIES,
    SAMPLE_MONTH,
    createSampleBudget,
    formatCents,
  } from './lib/budget/sample';
  import type { AccountBalance, MonthSummary, Transaction } from './lib/budget/types';

  const worker = getBudgetWorker();
  const categoryNames = new Map<number, string>(SAMPLE_CATEGORIES.map((c) => [c.id, c.name]));

  let serverStatus = $state<string>('Not checked');
  let serverLoading = $state(false);

  let workerStatus = $state<string>('Starting Web Worker...');
  let initMs = $state<number | null>(null);
  let lastCalcMs = $state<number | null>(null);
  let initializing = $state(true);
  let workerError = $state<string | null>(null);

  let summary = $state<MonthSummary | null>(null);
  let balances = $state<AccountBalance[]>([]);
  let recentTransactions = $state<Transaction[]>([]);
  let nextTxId = $state(2);

  async function pingServer() {
    serverLoading = true;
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
      serverLoading = false;
    }
  }

  async function refreshBudgetView() {
    const [monthSummary, accountBalances, transactions] = await Promise.all([
      worker.calculateMonth(SAMPLE_MONTH),
      worker.accountBalances(),
      worker.searchTransactions({ limit: 5 }),
    ]);
    summary = monthSummary;
    balances = accountBalances;
    recentTransactions = transactions;
    lastCalcMs = worker.lastWorkerMs;
  }

  async function loadSampleBudget() {
    initializing = true;
    workerError = null;
    try {
      const initResult = await worker.init();
      workerStatus = initResult.status;
      initMs = initResult.initMs;
      await worker.loadBudget(createSampleBudget());
      nextTxId = 2;
      await refreshBudgetView();
    } catch (err) {
      workerError = err instanceof Error ? err.message : String(err);
      workerStatus = 'Error';
    } finally {
      initializing = false;
    }
  }

  async function addSampleTransaction(kind: 'coffee' | 'groceries') {
    workerError = null;
    try {
      const id = nextTxId++;
      const tx: Transaction =
        kind === 'coffee'
          ? {
              id,
              accountId: 1,
              date: '2027-01-06',
              amount: -1250,
              payee: 'Corner Coffee',
              memo: 'Sample cash outflow',
              cleared: false,
              kind: { type: 'standard', category: { type: 'category', categoryId: 2 } },
            }
          : {
              id,
              accountId: 2,
              date: '2027-01-07',
              amount: -4500,
              payee: 'Neighborhood Market',
              memo: 'Sample credit card purchase',
              cleared: false,
              kind: { type: 'standard', category: { type: 'category', categoryId: 1 } },
            };

      await worker.addTransaction(tx);
      await refreshBudgetView();
    } catch (err) {
      workerError = err instanceof Error ? err.message : String(err);
    }
  }

  onMount(() => {
    void loadSampleBudget();
  });
</script>

<main class="mx-auto flex min-h-dvh w-full max-w-md flex-col gap-5 overflow-x-hidden px-5 py-8">
  <header>
    <h1 class="text-3xl font-semibold tracking-tight">bujit</h1>
    <p class="mt-1 text-sm text-neutral-400">Personal zero-based budgeting</p>
  </header>

  <section class="rounded-2xl border border-neutral-800 bg-neutral-900 p-5">
    <div class="flex items-center justify-between gap-4">
      <div class="min-w-0">
        <div class="text-xs font-medium uppercase tracking-wider text-neutral-400">
          Server Status
        </div>
        <div class="mt-1 truncate text-sm font-mono text-neutral-100">{serverStatus}</div>
      </div>

      <button
        type="button"
        onclick={pingServer}
        disabled={serverLoading}
        class="shrink-0 touch-manipulation select-none rounded-xl bg-emerald-600 px-4 py-2 text-sm font-medium text-white active:scale-95 disabled:opacity-50"
      >
        {serverLoading ? 'Checking...' : 'Ping'}
      </button>
    </div>
  </section>

  <section class="flex flex-col gap-4 rounded-2xl border border-neutral-800 bg-neutral-900 p-5">
    <div class="flex items-start justify-between gap-3">
      <div>
        <div class="text-xs font-medium uppercase tracking-wider text-neutral-400">
          WASM Web Worker
        </div>
        <div class="mt-1 text-sm font-mono text-neutral-100">{workerStatus}</div>
        {#if initMs !== null}
          <div class="mt-0.5 text-xs text-neutral-400">
            Init {initMs} ms{#if lastCalcMs !== null} · Calc {lastCalcMs} ms{/if}
          </div>
        {/if}
      </div>

      <button
        type="button"
        onclick={loadSampleBudget}
        disabled={initializing}
        class="shrink-0 touch-manipulation select-none rounded-xl border border-neutral-700 px-3 py-1.5 text-xs font-medium text-neutral-200 active:scale-95 disabled:opacity-50"
      >
        Reset
      </button>
    </div>

    {#if workerError}
      <div class="rounded-xl border border-red-900 bg-red-950/60 p-3 text-xs text-red-200">
        {workerError}
      </div>
    {/if}

    <div class="grid grid-cols-2 gap-2.5">
      <button
        type="button"
        onclick={() => addSampleTransaction('coffee')}
        disabled={!summary}
        class="min-w-0 touch-manipulation select-none rounded-xl bg-sky-600 px-3 py-2.5 text-xs font-medium text-white active:scale-95 disabled:opacity-50"
      >
        - $12.50 Coffee (Cash)
      </button>
      <button
        type="button"
        onclick={() => addSampleTransaction('groceries')}
        disabled={!summary}
        class="min-w-0 touch-manipulation select-none rounded-xl bg-indigo-600 px-3 py-2.5 text-xs font-medium text-white active:scale-95 disabled:opacity-50"
      >
        - $45.00 Groceries (Visa)
      </button>
    </div>

    {#if summary}
      <div class="rounded-xl bg-neutral-950/70 p-3.5">
        <div class="flex items-baseline justify-between gap-3">
          <span class="min-w-0 text-xs uppercase tracking-wider text-neutral-400">
            Ready to Assign ({summary.month})
          </span>
          <span
            class="shrink-0 font-mono text-lg font-semibold {summary.readyToAssign < 0
              ? 'text-red-400'
              : 'text-emerald-400'}"
          >
            {formatCents(summary.readyToAssign)}
          </span>
        </div>
      </div>

      <div class="flex flex-col gap-2">
        <div class="text-xs font-medium uppercase tracking-wider text-neutral-400">Categories</div>
        {#each summary.categories as cat (cat.categoryId)}
          <div class="flex items-center justify-between gap-3 rounded-xl bg-neutral-950/50 px-3 py-2">
            <div class="min-w-0">
              <div class="truncate text-sm font-medium text-neutral-100">
                {categoryNames.get(cat.categoryId) ?? `Category ${cat.categoryId}`}
              </div>
              <div class="truncate text-xs text-neutral-400">
                Assigned {formatCents(cat.assigned)} · Activity {formatCents(cat.activity)}
              </div>
            </div>
            <div
              class="shrink-0 font-mono text-sm font-semibold {cat.available < 0
                ? 'text-amber-400'
                : 'text-emerald-400'}"
            >
              {formatCents(cat.available)}
            </div>
          </div>
        {/each}
      </div>

      {#if summary.creditCardPayments.length > 0}
        <div class="flex flex-col gap-2">
          <div class="text-xs font-medium uppercase tracking-wider text-neutral-400">
            Credit Card Payments
          </div>
          {#each summary.creditCardPayments as cc (cc.accountId)}
            <div class="flex items-center justify-between gap-3 rounded-xl bg-neutral-950/50 px-3 py-2">
              <div class="min-w-0 truncate text-sm font-medium text-neutral-100">Visa Payment</div>
              <div class="shrink-0 font-mono text-sm font-semibold text-sky-400">
                {formatCents(cc.available)}
              </div>
            </div>
          {/each}
        </div>
      {/if}

      <div class="flex flex-col gap-2">
        <div class="text-xs font-medium uppercase tracking-wider text-neutral-400">Accounts</div>
        {#each balances as acc (acc.accountId)}
          <div class="flex items-center justify-between gap-3 rounded-xl bg-neutral-950/50 px-3 py-2">
            <div class="min-w-0 truncate text-sm text-neutral-100">{acc.name}</div>
            <div class="shrink-0 font-mono text-sm text-neutral-200">{formatCents(acc.balance)}</div>
          </div>
        {/each}
      </div>

      {#if recentTransactions.length > 0}
        <div class="flex flex-col gap-1.5">
          <div class="text-xs font-medium uppercase tracking-wider text-neutral-400">
            Recent Transactions
          </div>
          {#each recentTransactions as tx (tx.id)}
            <div class="flex items-center justify-between gap-3 text-xs text-neutral-300">
              <span class="min-w-0 truncate">{tx.date} · {tx.payee}</span>
              <span class="shrink-0 font-mono">{formatCents(tx.amount)}</span>
            </div>
          {/each}
        </div>
      {/if}
    {/if}
  </section>
</main>
