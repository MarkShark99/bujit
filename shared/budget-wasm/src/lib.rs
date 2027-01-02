//! WebAssembly bridge exposing `budget-core` to the browser Web Worker.

mod dto;

use budget_core::{
    Account, AccountId, Budget, Category, CategoryGroup, CategoryId, Cents, Transaction,
    TransactionCategory, TransactionId, TransactionKind,
};
use wasm_bindgen::prelude::*;

use crate::dto::{
    AccountBalanceDto, AccountDto, BudgetSnapshotDto, CategoryDto, CategoryGroupDto,
    MonthSummaryDto, TransactionDto, TransactionFilterDto, parse_year_month,
};

const MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_991.0;

/// Returns a simple status message to verify the WASM module is wired up.
#[wasm_bindgen]
pub fn status_message() -> String {
    budget_core::status_message().to_string()
}

/// Stateful in-memory budgeting engine hosted inside the browser Web Worker.
#[wasm_bindgen]
pub struct WasmBudgetEngine {
    budget: Budget,
}

impl Default for WasmBudgetEngine {
    fn default() -> Self {
        Self::new()
    }
}

#[wasm_bindgen]
impl WasmBudgetEngine {
    /// Creates a new empty budgeting engine.
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self {
            budget: Budget::new(),
        }
    }

    /// Replaces the in-memory budget state from a JSON [`BudgetSnapshotDto`].
    pub fn load_budget(&mut self, snapshot_json: &str) -> Result<(), JsValue> {
        self.load_budget_inner(snapshot_json).map_err(js_err)
    }

    /// Serializes the full in-memory budget state to a JSON [`BudgetSnapshotDto`].
    pub fn export_budget(&self) -> Result<String, JsValue> {
        self.export_budget_inner().map_err(js_err)
    }

    /// Inserts or updates an account from a JSON [`AccountDto`].
    pub fn add_account(&mut self, account_json: &str) -> Result<(), JsValue> {
        self.add_account_inner(account_json).map_err(js_err)
    }

    /// Inserts or updates a category group from a JSON [`CategoryGroupDto`].
    pub fn add_category_group(&mut self, group_json: &str) -> Result<(), JsValue> {
        self.add_category_group_inner(group_json).map_err(js_err)
    }

    /// Inserts or updates a category from a JSON [`CategoryDto`].
    pub fn add_category(&mut self, category_json: &str) -> Result<(), JsValue> {
        self.add_category_inner(category_json).map_err(js_err)
    }

    /// Sets the assigned amount (in cents) for a category in a `"YYYY-MM"` month.
    pub fn set_assigned(
        &mut self,
        month: &str,
        category_id: f64,
        amount_cents: f64,
    ) -> Result<(), JsValue> {
        self.set_assigned_inner(month, category_id, amount_cents)
            .map_err(js_err)
    }

    /// Sets the directly assigned amount (in cents) for a credit card payment bucket.
    pub fn set_credit_card_assigned(
        &mut self,
        month: &str,
        account_id: f64,
        amount_cents: f64,
    ) -> Result<(), JsValue> {
        self.set_credit_card_assigned_inner(month, account_id, amount_cents)
            .map_err(js_err)
    }

    /// Validates and appends a transaction from a JSON [`TransactionDto`].
    pub fn add_transaction(&mut self, tx_json: &str) -> Result<(), JsValue> {
        self.add_transaction_inner(tx_json).map_err(js_err)
    }

    /// Validates and replaces an existing transaction by id, or appends if not found.
    pub fn upsert_transaction(&mut self, tx_json: &str) -> Result<(), JsValue> {
        self.upsert_transaction_inner(tx_json).map_err(js_err)
    }

    /// Deletes a transaction by id, returning `true` if a transaction was removed.
    pub fn delete_transaction(&mut self, tx_id: f64) -> Result<bool, JsValue> {
        self.delete_transaction_inner(tx_id).map_err(js_err)
    }

    /// Calculates the monthly summary for a `"YYYY-MM"` month as JSON.
    pub fn calculate_month(&self, month: &str) -> Result<String, JsValue> {
        self.calculate_month_inner(month).map_err(js_err)
    }

    /// Calculates monthly summaries across an inclusive `"YYYY-MM"` range as JSON.
    pub fn calculate_months(&self, from_month: &str, to_month: &str) -> Result<String, JsValue> {
        self.calculate_months_inner(from_month, to_month)
            .map_err(js_err)
    }

    /// Computes the current balance (in cents) for a single account.
    pub fn account_balance(&self, account_id: f64) -> Result<f64, JsValue> {
        self.account_balance_inner(account_id).map_err(js_err)
    }

    /// Computes the balance (in cents) for an account through the end of a `"YYYY-MM"` month.
    pub fn account_balance_through(&self, account_id: f64, month: &str) -> Result<f64, JsValue> {
        self.account_balance_through_inner(account_id, month)
            .map_err(js_err)
    }

    /// Returns all accounts with their current balances as JSON.
    pub fn account_balances(&self) -> Result<String, JsValue> {
        self.account_balances_inner().map_err(js_err)
    }

    /// Filters and searches transactions in memory, returning newest-first JSON matches.
    pub fn search_transactions(&self, filter_json: &str) -> Result<String, JsValue> {
        self.search_transactions_inner(filter_json).map_err(js_err)
    }
}

impl WasmBudgetEngine {
    fn load_budget_inner(&mut self, snapshot_json: &str) -> Result<(), String> {
        let dto: BudgetSnapshotDto =
            serde_json::from_str(snapshot_json).map_err(|e| format!("invalid budget JSON: {e}"))?;
        self.budget = Budget::try_from(dto)?;
        Ok(())
    }

    fn export_budget_inner(&self) -> Result<String, String> {
        let dto = BudgetSnapshotDto::from(&self.budget);
        serde_json::to_string(&dto).map_err(|e| format!("failed to serialize budget: {e}"))
    }

    fn add_account_inner(&mut self, account_json: &str) -> Result<(), String> {
        let dto: AccountDto =
            serde_json::from_str(account_json).map_err(|e| format!("invalid account JSON: {e}"))?;
        self.budget.add_account(Account::from(dto));
        Ok(())
    }

    fn add_category_group_inner(&mut self, group_json: &str) -> Result<(), String> {
        let dto: CategoryGroupDto = serde_json::from_str(group_json)
            .map_err(|e| format!("invalid category group JSON: {e}"))?;
        self.budget.add_category_group(CategoryGroup::from(dto));
        Ok(())
    }

    fn add_category_inner(&mut self, category_json: &str) -> Result<(), String> {
        let dto: CategoryDto = serde_json::from_str(category_json)
            .map_err(|e| format!("invalid category JSON: {e}"))?;
        self.budget.add_category(Category::from(dto));
        Ok(())
    }

    fn set_assigned_inner(
        &mut self,
        month: &str,
        category_id: f64,
        amount_cents: f64,
    ) -> Result<(), String> {
        let ym = parse_year_month(month)?;
        let cat_id = CategoryId(js_to_u64(category_id, "categoryId")?);
        let amount = js_to_i64(amount_cents, "amountCents")?;
        self.budget.set_assigned(ym, cat_id, amount);
        Ok(())
    }

    fn set_credit_card_assigned_inner(
        &mut self,
        month: &str,
        account_id: f64,
        amount_cents: f64,
    ) -> Result<(), String> {
        let ym = parse_year_month(month)?;
        let acc_id = AccountId(js_to_u64(account_id, "accountId")?);
        let amount = js_to_i64(amount_cents, "amountCents")?;
        self.budget.set_credit_card_assigned(ym, acc_id, amount);
        Ok(())
    }

    fn add_transaction_inner(&mut self, tx_json: &str) -> Result<(), String> {
        let dto: TransactionDto = serde_json::from_str(tx_json)
            .map_err(|e| format!("invalid transaction JSON: {e}"))?;
        let tx = Transaction::try_from(dto)?;
        self.budget
            .add_transaction(tx)
            .map_err(|e| e.to_string())
    }

    fn upsert_transaction_inner(&mut self, tx_json: &str) -> Result<(), String> {
        let dto: TransactionDto = serde_json::from_str(tx_json)
            .map_err(|e| format!("invalid transaction JSON: {e}"))?;
        let tx = Transaction::try_from(dto)?;
        if let Some(existing) = self
            .budget
            .transactions
            .iter_mut()
            .find(|item| item.id == tx.id)
        {
            *existing = tx;
        } else {
            self.budget.transactions.push(tx);
        }
        Ok(())
    }

    fn delete_transaction_inner(&mut self, tx_id: f64) -> Result<bool, String> {
        let id = TransactionId(js_to_u64(tx_id, "txId")?);
        let before = self.budget.transactions.len();
        self.budget.transactions.retain(|tx| tx.id != id);
        Ok(self.budget.transactions.len() < before)
    }

    fn calculate_month_inner(&self, month: &str) -> Result<String, String> {
        let ym = parse_year_month(month)?;
        let summary = self.budget.calculate_month(ym);
        let dto = MonthSummaryDto::from(&summary);
        serde_json::to_string(&dto).map_err(|e| format!("failed to serialize summary: {e}"))
    }

    fn calculate_months_inner(&self, from_month: &str, to_month: &str) -> Result<String, String> {
        let from = parse_year_month(from_month)?;
        let to = parse_year_month(to_month)?;
        let summaries: Vec<MonthSummaryDto> = self
            .budget
            .calculate_months(from, to)
            .iter()
            .map(MonthSummaryDto::from)
            .collect();
        serde_json::to_string(&summaries).map_err(|e| format!("failed to serialize summaries: {e}"))
    }

    fn account_balance_inner(&self, account_id: f64) -> Result<f64, String> {
        let id = AccountId(js_to_u64(account_id, "accountId")?);
        Ok(self.budget.account_balance(id) as f64)
    }

    fn account_balance_through_inner(&self, account_id: f64, month: &str) -> Result<f64, String> {
        let id = AccountId(js_to_u64(account_id, "accountId")?);
        let ym = parse_year_month(month)?;
        Ok(self.budget.account_balance_through(id, ym) as f64)
    }

    fn account_balances_inner(&self) -> Result<String, String> {
        let balances: Vec<AccountBalanceDto> = self
            .budget
            .accounts
            .values()
            .map(|acc| AccountBalanceDto {
                account_id: acc.id.0,
                name: acc.name.clone(),
                account_type: acc.account_type.into(),
                closed: acc.closed,
                balance: self.budget.account_balance(acc.id),
            })
            .collect();
        serde_json::to_string(&balances).map_err(|e| format!("failed to serialize balances: {e}"))
    }

    fn search_transactions_inner(&self, filter_json: &str) -> Result<String, String> {
        let filter: TransactionFilterDto = serde_json::from_str(filter_json)
            .map_err(|e| format!("invalid filter JSON: {e}"))?;
        let needle = filter
            .query
            .as_deref()
            .map(str::trim)
            .filter(|q| !q.is_empty())
            .map(str::to_lowercase);

        let mut matches: Vec<&Transaction> = self
            .budget
            .transactions
            .iter()
            .filter(|tx| matches_filter(tx, &filter, needle.as_deref()))
            .collect();

        matches.sort_by(|a, b| b.date.cmp(&a.date).then_with(|| b.id.cmp(&a.id)));

        if let Some(limit) = filter.limit {
            matches.truncate(limit);
        }

        let dtos: Vec<TransactionDto> = matches.into_iter().map(TransactionDto::from).collect();
        serde_json::to_string(&dtos).map_err(|e| format!("failed to serialize transactions: {e}"))
    }
}

fn matches_filter(
    tx: &Transaction,
    filter: &TransactionFilterDto,
    needle: Option<&str>,
) -> bool {
    if let Some(acc_id) = filter.account_id {
        let matches_source = tx.account_id.0 == acc_id;
        let matches_dest = matches!(
            tx.kind,
            TransactionKind::Transfer { to_account_id } if to_account_id.0 == acc_id
        );
        if !matches_source && !matches_dest {
            return false;
        }
    }

    if let Some(cat_id) = filter.category_id {
        let target = TransactionCategory::Category(CategoryId(cat_id));
        let matches_cat = match &tx.kind {
            TransactionKind::Standard { category } => *category == target,
            TransactionKind::Split(lines) => lines.iter().any(|l| l.category == target),
            TransactionKind::Transfer { .. } => false,
        };
        if !matches_cat {
            return false;
        }
    }

    if let Some(q) = needle {
        let payee_match = tx.payee.to_lowercase().contains(q);
        let memo_match = tx
            .memo
            .as_deref()
            .is_some_and(|m| m.to_lowercase().contains(q));
        if !payee_match && !memo_match {
            return false;
        }
    }

    true
}

fn js_to_u64(value: f64, label: &str) -> Result<u64, String> {
    if !value.is_finite() || value.fract() != 0.0 || value < 0.0 || value > MAX_SAFE_INTEGER {
        return Err(format!("{label} must be a non-negative safe integer"));
    }
    Ok(value as u64)
}

fn js_to_i64(value: f64, label: &str) -> Result<Cents, String> {
    if !value.is_finite() || value.fract() != 0.0 || value.abs() > MAX_SAFE_INTEGER {
        return Err(format!("{label} must be a safe integer"));
    }
    Ok(value as i64)
}

fn js_err(message: String) -> JsValue {
    JsValue::from_str(&message)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_snapshot_json() -> &'static str {
        r#"{
            "accounts": [
                { "id": 1, "name": "Checking", "accountType": "checking", "closed": false },
                { "id": 2, "name": "Visa", "accountType": "creditCard", "closed": false }
            ],
            "categoryGroups": [
                { "id": 1, "name": "Essentials", "sortOrder": 0 }
            ],
            "categories": [
                { "id": 1, "groupId": 1, "name": "Groceries", "sortOrder": 0, "hidden": false },
                { "id": 2, "groupId": 1, "name": "Rent", "sortOrder": 1, "hidden": false }
            ],
            "monthlyBudgets": [
                { "month": "2027-01", "assigned": { "1": 50000, "2": 150000 }, "creditCardAssigned": {} }
            ],
            "transactions": [
                {
                    "id": 1,
                    "accountId": 1,
                    "date": "2027-01-01",
                    "amount": 300000,
                    "payee": "Employer",
                    "memo": "January paycheck",
                    "cleared": true,
                    "kind": { "type": "standard", "category": { "type": "readyToAssign" } }
                }
            ]
        }"#
    }

    #[test]
    fn load_mutate_and_calculate_round_trip() {
        let mut engine = WasmBudgetEngine::new();
        engine.load_budget_inner(sample_snapshot_json()).unwrap();

        engine
            .add_transaction_inner(
                r#"{
                    "id": 2,
                    "accountId": 2,
                    "date": "2027-01-05",
                    "amount": -8550,
                    "payee": "Trader Joe's",
                    "memo": "Weekly groceries",
                    "cleared": false,
                    "kind": { "type": "standard", "category": { "type": "category", "categoryId": 1 } }
                }"#,
            )
            .unwrap();

        let summary_json = engine.calculate_month_inner("2027-01").unwrap();
        let summary: MonthSummaryDto = serde_json::from_str(&summary_json).unwrap();
        assert_eq!(summary.ready_to_assign, 100_000);
        assert_eq!(summary.total_activity, -8_550);

        let groceries = summary
            .categories
            .iter()
            .find(|c| c.category_id == 1)
            .unwrap();
        assert_eq!(groceries.available, 41_450);

        let visa = summary
            .credit_card_payments
            .iter()
            .find(|c| c.account_id == 2)
            .unwrap();
        assert_eq!(visa.budgeted_spending, 8_550);
        assert_eq!(visa.available, 8_550);

        let balances_json = engine.account_balances_inner().unwrap();
        let balances: Vec<AccountBalanceDto> = serde_json::from_str(&balances_json).unwrap();
        assert_eq!(balances.len(), 2);
        assert_eq!(balances[0].balance, 300_000);
        assert_eq!(balances[1].balance, -8_550);

        // Export and reload into a fresh engine to verify full snapshot fidelity.
        let exported = engine.export_budget_inner().unwrap();
        let mut reloaded = WasmBudgetEngine::new();
        reloaded.load_budget_inner(&exported).unwrap();
        assert_eq!(
            reloaded.calculate_month_inner("2027-01").unwrap(),
            summary_json
        );
    }

    #[test]
    fn search_upsert_and_delete_transactions() {
        let mut engine = WasmBudgetEngine::new();
        engine.load_budget_inner(sample_snapshot_json()).unwrap();

        engine
            .add_transaction_inner(
                r#"{
                    "id": 2,
                    "accountId": 1,
                    "date": "2027-01-10",
                    "amount": -4200,
                    "payee": "Corner Coffee",
                    "memo": "Beans",
                    "cleared": false,
                    "kind": { "type": "standard", "category": { "type": "category", "categoryId": 1 } }
                }"#,
            )
            .unwrap();

        let search_json = engine
            .search_transactions_inner(r#"{"query": "coffee", "accountId": 1}"#)
            .unwrap();
        let results: Vec<TransactionDto> = serde_json::from_str(&search_json).unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].id, 2);

        engine
            .upsert_transaction_inner(
                r#"{
                    "id": 2,
                    "accountId": 1,
                    "date": "2027-01-10",
                    "amount": -5000,
                    "payee": "Corner Coffee",
                    "memo": "Beans + mug",
                    "cleared": true,
                    "kind": { "type": "standard", "category": { "type": "category", "categoryId": 1 } }
                }"#,
            )
            .unwrap();
        assert_eq!(engine.account_balance_inner(1.0).unwrap(), 295_000.0);

        assert!(engine.delete_transaction_inner(2.0).unwrap());
        assert!(!engine.delete_transaction_inner(2.0).unwrap());
        assert_eq!(engine.account_balance_inner(1.0).unwrap(), 300_000.0);
    }

    #[test]
    fn rejects_invalid_inputs_cleanly() {
        let mut engine = WasmBudgetEngine::new();
        assert!(engine.calculate_month_inner("2027-13").is_err());
        assert!(engine.set_assigned_inner("2027-01", -1.0, 100.0).is_err());
        assert!(engine.set_assigned_inner("2027-01", 1.5, 100.0).is_err());

        // Self-transfer should be rejected by budget-core validation.
        let bad_transfer = r#"{
            "id": 9,
            "accountId": 1,
            "date": "2027-01-12",
            "amount": -1000,
            "payee": "",
            "kind": { "type": "transfer", "toAccountId": 1 }
        }"#;
        assert!(engine.add_transaction_inner(bad_transfer).is_err());
    }
}
