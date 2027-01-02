import type {
  Account,
  AccountBalance,
  BudgetSnapshot,
  Category,
  CategoryGroup,
  Cents,
  MonthSummary,
  Transaction,
  TransactionFilter,
  WorkerInitResult,
  WorkerMethod,
  WorkerMethodMap,
  WorkerRequest,
  WorkerResponse,
} from './types';

interface PendingCall {
  resolve: (value: unknown) => void;
  reject: (reason: Error) => void;
  startedAt: number;
}

/**
 * Typed async RPC client that communicates with the dedicated `budget-wasm` Web Worker.
 * All heavy budgeting math runs off the main thread so scrolling and taps stay smooth.
 */
export class BudgetWorkerClient {
  private readonly worker: Worker;
  private readonly pending = new Map<number, PendingCall>();
  private nextId = 1;
  private disposed = false;

  /** Execution time (ms) reported by the worker for the most recent call. */
  public lastWorkerMs = 0;
  /** End-to-end round-trip time (ms) on the main thread for the most recent call. */
  public lastRoundTripMs = 0;

  constructor(worker?: Worker) {
    this.worker =
      worker ??
      new Worker(new URL('./worker.ts', import.meta.url), {
        type: 'module',
      });

    this.worker.onmessage = (event: MessageEvent<WorkerResponse>) => {
      const response = event.data;
      const call = this.pending.get(response.id);
      if (!call) {
        return;
      }
      this.pending.delete(response.id);
      this.lastWorkerMs = response.durationMs;
      this.lastRoundTripMs = Math.round((performance.now() - call.startedAt) * 100) / 100;

      if (response.ok) {
        call.resolve(response.data);
      } else {
        call.reject(new Error(response.error));
      }
    };

    this.worker.onerror = (event: ErrorEvent) => {
      const err = new Error(event.message || 'Budget Web Worker crashed');
      this.rejectAll(err);
    };
  }

  private call<M extends WorkerMethod>(
    method: M,
    params: WorkerMethodMap[M]['params'],
  ): Promise<WorkerMethodMap[M]['result']> {
    if (this.disposed) {
      return Promise.reject(new Error('BudgetWorkerClient has been disposed'));
    }

    const id = this.nextId++;
    const request: WorkerRequest<M> = { id, method, params };

    return new Promise<WorkerMethodMap[M]['result']>((resolve, reject) => {
      this.pending.set(id, {
        resolve: resolve as (value: unknown) => void,
        reject,
        startedAt: performance.now(),
      });
      this.worker.postMessage(request);
    });
  }

  private rejectAll(error: Error): void {
    for (const call of this.pending.values()) {
      call.reject(error);
    }
    this.pending.clear();
  }

  /** Terminates the underlying Web Worker and rejects any in-flight requests. */
  dispose(): void {
    if (this.disposed) {
      return;
    }
    this.disposed = true;
    this.rejectAll(new Error('BudgetWorkerClient disposed'));
    this.worker.terminate();
  }

  init(): Promise<WorkerInitResult> {
    return this.call('init', undefined);
  }

  async loadBudget(snapshot: BudgetSnapshot): Promise<void> {
    await this.call('loadBudget', { snapshot });
  }

  exportBudget(): Promise<BudgetSnapshot> {
    return this.call('exportBudget', undefined);
  }

  async addAccount(account: Account): Promise<void> {
    await this.call('addAccount', { account });
  }

  async addCategoryGroup(group: CategoryGroup): Promise<void> {
    await this.call('addCategoryGroup', { group });
  }

  async addCategory(category: Category): Promise<void> {
    await this.call('addCategory', { category });
  }

  async setAssigned(month: string, categoryId: number, amountCents: Cents): Promise<void> {
    await this.call('setAssigned', { month, categoryId, amountCents });
  }

  async setCreditCardAssigned(month: string, accountId: number, amountCents: Cents): Promise<void> {
    await this.call('setCreditCardAssigned', { month, accountId, amountCents });
  }

  async addTransaction(transaction: Transaction): Promise<void> {
    await this.call('addTransaction', { transaction });
  }

  async upsertTransaction(transaction: Transaction): Promise<void> {
    await this.call('upsertTransaction', { transaction });
  }

  deleteTransaction(txId: number): Promise<boolean> {
    return this.call('deleteTransaction', { txId });
  }

  calculateMonth(month: string): Promise<MonthSummary> {
    return this.call('calculateMonth', { month });
  }

  calculateMonths(fromMonth: string, toMonth: string): Promise<MonthSummary[]> {
    return this.call('calculateMonths', { fromMonth, toMonth });
  }

  accountBalance(accountId: number): Promise<Cents> {
    return this.call('accountBalance', { accountId });
  }

  accountBalanceThrough(accountId: number, month: string): Promise<Cents> {
    return this.call('accountBalanceThrough', { accountId, month });
  }

  accountBalances(): Promise<AccountBalance[]> {
    return this.call('accountBalances', undefined);
  }

  searchTransactions(filter: TransactionFilter = {}): Promise<Transaction[]> {
    return this.call('searchTransactions', { filter });
  }
}

let sharedClient: BudgetWorkerClient | null = null;

/** Returns the shared singleton `BudgetWorkerClient` instance for the app. */
export function getBudgetWorker(): BudgetWorkerClient {
  if (!sharedClient) {
    sharedClient = new BudgetWorkerClient();
  }
  return sharedClient;
}
