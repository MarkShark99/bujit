import type { BudgetSnapshot, Cents } from './types';

export const SAMPLE_MONTH = '2027-01';

export const SAMPLE_CATEGORIES = [
  { id: 1, name: 'Groceries' },
  { id: 2, name: 'Dining Out' },
  { id: 3, name: 'Rent' },
] as const;

/** Creates a starter budget snapshot used to smoke-test the WASM Web Worker. */
export function createSampleBudget(): BudgetSnapshot {
  return {
    accounts: [
      { id: 1, name: 'Checking', accountType: 'checking', closed: false },
      { id: 2, name: 'Visa', accountType: 'creditCard', closed: false },
    ],
    categoryGroups: [{ id: 1, name: 'Essentials', sortOrder: 0 }],
    categories: [
      { id: 1, groupId: 1, name: 'Groceries', sortOrder: 0, hidden: false },
      { id: 2, groupId: 1, name: 'Dining Out', sortOrder: 1, hidden: false },
      { id: 3, groupId: 1, name: 'Rent', sortOrder: 2, hidden: false },
    ],
    monthlyBudgets: [
      {
        month: SAMPLE_MONTH,
        assigned: {
          '1': 50_000,
          '2': 15_000,
          '3': 150_000,
        },
        creditCardAssigned: {},
      },
    ],
    transactions: [
      {
        id: 1,
        accountId: 1,
        date: '2027-01-01',
        amount: 300_000,
        payee: 'Employer',
        memo: 'January paycheck',
        cleared: true,
        kind: { type: 'standard', category: { type: 'readyToAssign' } },
      },
    ],
  };
}

/** Formats whole-cent integers as USD strings (e.g., -1250 -> "-$12.50"). */
export function formatCents(cents: Cents): string {
  const sign = cents < 0 ? '-' : '';
  const abs = Math.abs(cents);
  const dollars = Math.floor(abs / 100);
  const remainder = String(abs % 100).padStart(2, '0');
  return `${sign}$${dollars.toLocaleString('en-US')}.${remainder}`;
}
