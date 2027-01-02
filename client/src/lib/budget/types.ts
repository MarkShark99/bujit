/** Monetary amount stored as whole cents (e.g., 1250 = $12.50, -500 = -$5.00). */
export type Cents = number;

export type AccountType = 'checking' | 'savings' | 'creditCard' | 'cash';

export interface Account {
  id: number;
  name: string;
  accountType: AccountType;
  closed?: boolean;
}

export interface CategoryGroup {
  id: number;
  name: string;
  sortOrder?: number;
}

export interface Category {
  id: number;
  groupId: number;
  name: string;
  sortOrder?: number;
  hidden?: boolean;
}

export interface MonthlyBudget {
  /** Calendar month in "YYYY-MM" format. */
  month: string;
  assigned: Record<string, Cents>;
  creditCardAssigned: Record<string, Cents>;
}

export type TransactionCategory =
  | { type: 'readyToAssign' }
  | { type: 'category'; categoryId: number };

export interface SplitLine {
  category: TransactionCategory;
  amount: Cents;
  memo?: string | null;
}

export type TransactionKind =
  | { type: 'standard'; category: TransactionCategory }
  | { type: 'split'; lines: SplitLine[] }
  | { type: 'transfer'; toAccountId: number };

export interface Transaction {
  id: number;
  accountId: number;
  /** Calendar date in "YYYY-MM-DD" format. */
  date: string;
  amount: Cents;
  payee: string;
  memo?: string | null;
  cleared?: boolean;
  kind: TransactionKind;
}

export interface BudgetSnapshot {
  accounts: Account[];
  categoryGroups: CategoryGroup[];
  categories: Category[];
  monthlyBudgets: MonthlyBudget[];
  transactions: Transaction[];
}

export interface CategoryMonthSummary {
  categoryId: number;
  carryover: Cents;
  assigned: Cents;
  activity: Cents;
  available: Cents;
  cashOverspending: Cents;
  creditCardOverspending: Cents;
}

export interface CreditCardPaymentSummary {
  accountId: number;
  carryover: Cents;
  assigned: Cents;
  budgetedSpending: Cents;
  payments: Cents;
  available: Cents;
}

export interface MonthSummary {
  month: string;
  readyToAssign: Cents;
  inflowReadyToAssign: Cents;
  prevMonthCashOverspending: Cents;
  totalAssigned: Cents;
  totalActivity: Cents;
  totalAvailable: Cents;
  totalCashOverspending: Cents;
  totalCreditCardOverspending: Cents;
  categories: CategoryMonthSummary[];
  creditCardPayments: CreditCardPaymentSummary[];
}

export interface AccountBalance {
  accountId: number;
  name: string;
  accountType: AccountType;
  closed: boolean;
  balance: Cents;
}

export interface TransactionFilter {
  query?: string;
  accountId?: number;
  categoryId?: number;
  limit?: number;
}

export interface WorkerInitResult {
  status: string;
  initMs: number;
}

export interface WorkerMethodMap {
  init: { params: undefined; result: WorkerInitResult };
  loadBudget: { params: { snapshot: BudgetSnapshot }; result: null };
  exportBudget: { params: undefined; result: BudgetSnapshot };
  addAccount: { params: { account: Account }; result: null };
  addCategoryGroup: { params: { group: CategoryGroup }; result: null };
  addCategory: { params: { category: Category }; result: null };
  setAssigned: { params: { month: string; categoryId: number; amountCents: Cents }; result: null };
  setCreditCardAssigned: {
    params: { month: string; accountId: number; amountCents: Cents };
    result: null;
  };
  addTransaction: { params: { transaction: Transaction }; result: null };
  upsertTransaction: { params: { transaction: Transaction }; result: null };
  deleteTransaction: { params: { txId: number }; result: boolean };
  calculateMonth: { params: { month: string }; result: MonthSummary };
  calculateMonths: { params: { fromMonth: string; toMonth: string }; result: MonthSummary[] };
  accountBalance: { params: { accountId: number }; result: Cents };
  accountBalanceThrough: { params: { accountId: number; month: string }; result: Cents };
  accountBalances: { params: undefined; result: AccountBalance[] };
  searchTransactions: { params: { filter: TransactionFilter }; result: Transaction[] };
}

export type WorkerMethod = keyof WorkerMethodMap;

export type WorkerRequest<M extends WorkerMethod = WorkerMethod> = {
  id: number;
  method: M;
  params: WorkerMethodMap[M]['params'];
};

export type WorkerResponse<M extends WorkerMethod = WorkerMethod> =
  | {
      id: number;
      ok: true;
      data: WorkerMethodMap[M]['result'];
      durationMs: number;
    }
  | {
      id: number;
      ok: false;
      error: string;
      durationMs: number;
    };
