import initWasm, { WasmBudgetEngine, status_message } from 'budget-wasm';
import type {
  AccountBalance,
  BudgetSnapshot,
  MonthSummary,
  Transaction,
  WorkerInitResult,
  WorkerMethod,
  WorkerMethodMap,
  WorkerRequest,
  WorkerResponse,
} from './types';

interface WorkerGlobalScopeLike {
  onmessage: ((event: MessageEvent<WorkerRequest>) => void) | null;
  postMessage: (message: WorkerResponse) => void;
}

const workerScope = self as unknown as WorkerGlobalScopeLike;

let engine: WasmBudgetEngine | null = null;
let initPromise: Promise<WorkerInitResult> | null = null;
let cachedInitResult: WorkerInitResult | null = null;

/** Initializes the WASM module once and creates the in-memory budget engine. */
async function ensureEngine(): Promise<{ engine: WasmBudgetEngine; initResult: WorkerInitResult }> {
  if (engine && cachedInitResult) {
    return { engine, initResult: cachedInitResult };
  }

  if (!initPromise) {
    initPromise = (async () => {
      const start = performance.now();
      await initWasm();
      engine = new WasmBudgetEngine();
      const result: WorkerInitResult = {
        status: status_message(),
        initMs: Math.round((performance.now() - start) * 100) / 100,
      };
      cachedInitResult = result;
      return result;
    })().catch((err) => {
      initPromise = null;
      throw err;
    });
  }

  const initResult = await initPromise;
  if (!engine) {
    throw new Error('WASM budget engine failed to initialize');
  }
  return { engine, initResult };
}

async function handleRequest<M extends WorkerMethod>(
  request: WorkerRequest<M>,
): Promise<WorkerMethodMap[M]['result']> {
  const { engine: eng, initResult } = await ensureEngine();

  switch (request.method) {
    case 'init':
      return initResult as WorkerMethodMap[M]['result'];
    case 'loadBudget': {
      const { snapshot } = request.params as WorkerMethodMap['loadBudget']['params'];
      eng.load_budget(JSON.stringify(snapshot));
      return null as WorkerMethodMap[M]['result'];
    }
    case 'exportBudget': {
      const snapshot = JSON.parse(eng.export_budget()) as BudgetSnapshot;
      return snapshot as WorkerMethodMap[M]['result'];
    }
    case 'addAccount': {
      const { account } = request.params as WorkerMethodMap['addAccount']['params'];
      eng.add_account(JSON.stringify(account));
      return null as WorkerMethodMap[M]['result'];
    }
    case 'addCategoryGroup': {
      const { group } = request.params as WorkerMethodMap['addCategoryGroup']['params'];
      eng.add_category_group(JSON.stringify(group));
      return null as WorkerMethodMap[M]['result'];
    }
    case 'addCategory': {
      const { category } = request.params as WorkerMethodMap['addCategory']['params'];
      eng.add_category(JSON.stringify(category));
      return null as WorkerMethodMap[M]['result'];
    }
    case 'setAssigned': {
      const { month, categoryId, amountCents } =
        request.params as WorkerMethodMap['setAssigned']['params'];
      eng.set_assigned(month, categoryId, amountCents);
      return null as WorkerMethodMap[M]['result'];
    }
    case 'setCreditCardAssigned': {
      const { month, accountId, amountCents } =
        request.params as WorkerMethodMap['setCreditCardAssigned']['params'];
      eng.set_credit_card_assigned(month, accountId, amountCents);
      return null as WorkerMethodMap[M]['result'];
    }
    case 'addTransaction': {
      const { transaction } = request.params as WorkerMethodMap['addTransaction']['params'];
      eng.add_transaction(JSON.stringify(transaction));
      return null as WorkerMethodMap[M]['result'];
    }
    case 'upsertTransaction': {
      const { transaction } = request.params as WorkerMethodMap['upsertTransaction']['params'];
      eng.upsert_transaction(JSON.stringify(transaction));
      return null as WorkerMethodMap[M]['result'];
    }
    case 'deleteTransaction': {
      const { txId } = request.params as WorkerMethodMap['deleteTransaction']['params'];
      return eng.delete_transaction(txId) as WorkerMethodMap[M]['result'];
    }
    case 'calculateMonth': {
      const { month } = request.params as WorkerMethodMap['calculateMonth']['params'];
      const summary = JSON.parse(eng.calculate_month(month)) as MonthSummary;
      return summary as WorkerMethodMap[M]['result'];
    }
    case 'calculateMonths': {
      const { fromMonth, toMonth } = request.params as WorkerMethodMap['calculateMonths']['params'];
      const summaries = JSON.parse(eng.calculate_months(fromMonth, toMonth)) as MonthSummary[];
      return summaries as WorkerMethodMap[M]['result'];
    }
    case 'accountBalance': {
      const { accountId } = request.params as WorkerMethodMap['accountBalance']['params'];
      return eng.account_balance(accountId) as WorkerMethodMap[M]['result'];
    }
    case 'accountBalanceThrough': {
      const { accountId, month } =
        request.params as WorkerMethodMap['accountBalanceThrough']['params'];
      return eng.account_balance_through(accountId, month) as WorkerMethodMap[M]['result'];
    }
    case 'accountBalances': {
      const balances = JSON.parse(eng.account_balances()) as AccountBalance[];
      return balances as WorkerMethodMap[M]['result'];
    }
    case 'searchTransactions': {
      const { filter } = request.params as WorkerMethodMap['searchTransactions']['params'];
      const results = JSON.parse(eng.search_transactions(JSON.stringify(filter))) as Transaction[];
      return results as WorkerMethodMap[M]['result'];
    }
  }
}

workerScope.onmessage = async (event: MessageEvent<WorkerRequest>) => {
  const request = event.data;
  const start = performance.now();

  try {
    const data = await handleRequest(request);
    const durationMs = Math.round((performance.now() - start) * 100) / 100;
    workerScope.postMessage({
      id: request.id,
      ok: true,
      data,
      durationMs,
    });
  } catch (err) {
    const durationMs = Math.round((performance.now() - start) * 100) / 100;
    const message = err instanceof Error ? err.message : String(err);
    workerScope.postMessage({
      id: request.id,
      ok: false,
      error: message,
      durationMs,
    });
  }
};
