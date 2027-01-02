//! Core zero-based budgeting calculation engine.

use std::collections::{BTreeMap, BTreeSet};

use crate::types::{
    AccountId, Budget, CategoryId, Cents, TransactionCategory, TransactionKind, YearMonth,
};

/// Calculated monthly figures for a single spending category.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CategoryMonthSummary {
    pub category_id: CategoryId,
    /// Positive balance rolled over from the previous month.
    pub carryover: Cents,
    /// Money assigned (or unassigned, if negative) to this category during this month.
    pub assigned: Cents,
    /// Net transaction activity in this category during this month (spending is negative).
    pub activity: Cents,
    /// Ending available balance: `carryover + assigned + activity`.
    pub available: Cents,
}

/// Calculated monthly summary for the entire budget.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonthSummary {
    pub month: YearMonth,
    /// Unassigned cash available to distribute across categories in this month.
    ///
    /// Accounts for cumulative Ready to Assign inflows, assignments through this month,
    /// and any future-month assignments so the same dollars cannot be assigned twice.
    pub ready_to_assign: Cents,
    /// Cash inflows categorized to Ready to Assign during this month.
    pub inflow_ready_to_assign: Cents,
    /// Total amount assigned across all categories during this month.
    pub total_assigned: Cents,
    /// Total net spending/refund activity across all spending categories during this month.
    pub total_activity: Cents,
    /// Sum of ending available balances across all spending categories in this month.
    pub total_available: Cents,
    /// Per-category breakdown for this month.
    pub categories: BTreeMap<CategoryId, CategoryMonthSummary>,
}

impl MonthSummary {
    /// Returns the calculated summary for a specific category, if present.
    pub fn category(&self, category_id: CategoryId) -> Option<&CategoryMonthSummary> {
        self.categories.get(&category_id)
    }
}

impl Budget {
    /// Computes the current balance of `account_id` across all transactions.
    pub fn account_balance(&self, account_id: AccountId) -> Cents {
        self.account_balance_filtered(account_id, |_| true)
    }

    /// Computes the balance of `account_id` including all transactions through the end of `month`.
    pub fn account_balance_through(&self, account_id: AccountId, month: YearMonth) -> Cents {
        self.account_balance_filtered(account_id, |tx_month| tx_month <= month)
    }

    fn account_balance_filtered(
        &self,
        account_id: AccountId,
        include_month: impl Fn(YearMonth) -> bool,
    ) -> Cents {
        let mut balance: Cents = 0;
        for tx in &self.transactions {
            if !include_month(tx.date.year_month()) {
                continue;
            }
            if tx.account_id == account_id {
                balance += tx.amount;
            }
            if let TransactionKind::Transfer { to_account_id } = tx.kind
                && to_account_id == account_id
            {
                balance -= tx.amount;
            }
        }
        balance
    }

    /// Calculates the monthly budget summary for `target_month`.
    pub fn calculate_month(&self, target_month: YearMonth) -> MonthSummary {
        let summaries = self.calculate_timeline(target_month, target_month);
        summaries
            .into_iter()
            .find(|summary| summary.month == target_month)
            .expect("target_month is always included in calculated timeline")
    }

    /// Calculates monthly budget summaries for every month in the inclusive range `from..=to`.
    ///
    /// Returns an empty `Vec` if `from > to`.
    pub fn calculate_months(&self, from: YearMonth, to: YearMonth) -> Vec<MonthSummary> {
        if from > to {
            return Vec::new();
        }
        self.calculate_timeline(from, to)
            .into_iter()
            .filter(|summary| summary.month >= from && summary.month <= to)
            .collect()
    }

    fn calculate_timeline(
        &self,
        requested_from: YearMonth,
        requested_to: YearMonth,
    ) -> Vec<MonthSummary> {
        let mut earliest = requested_from;
        let mut latest = requested_to;

        for &month in self.monthly_budgets.keys() {
            if month < earliest {
                earliest = month;
            }
            if month > latest {
                latest = month;
            }
        }
        for tx in &self.transactions {
            let month = tx.date.year_month();
            if month < earliest {
                earliest = month;
            }
            if month > latest {
                latest = month;
            }
        }

        // Collect every known spending category ID so summaries are complete and deterministic.
        let mut category_ids: BTreeSet<CategoryId> = self.categories.keys().copied().collect();
        for mb in self.monthly_budgets.values() {
            category_ids.extend(mb.assigned.keys().copied());
        }

        // Aggregate per-month Ready to Assign inflows and per-category activity.
        let mut inflows_by_month: BTreeMap<YearMonth, Cents> = BTreeMap::new();
        let mut activity_by_month: BTreeMap<YearMonth, BTreeMap<CategoryId, Cents>> =
            BTreeMap::new();

        for tx in &self.transactions {
            let month = tx.date.year_month();
            let is_cash_account = self
                .accounts
                .get(&tx.account_id)
                .map(|acc| acc.account_type.is_cash_account())
                .unwrap_or(true);

            match &tx.kind {
                TransactionKind::Standard { category } => {
                    record_category_item(
                        month,
                        *category,
                        tx.amount,
                        is_cash_account,
                        &mut category_ids,
                        &mut inflows_by_month,
                        &mut activity_by_month,
                    );
                }
                TransactionKind::Split(lines) => {
                    for line in lines {
                        record_category_item(
                            month,
                            line.category,
                            line.amount,
                            is_cash_account,
                            &mut category_ids,
                            &mut inflows_by_month,
                            &mut activity_by_month,
                        );
                    }
                }
                TransactionKind::Transfer { .. } => {
                    // Transfers between on-budget accounts do not change category activity
                    // or Ready to Assign.
                }
            }
        }

        let mut summaries = Vec::new();
        let mut raw_rta_by_month = Vec::new();
        let mut prev_available: BTreeMap<CategoryId, Cents> = BTreeMap::new();
        let mut running_rta: Cents = 0;

        let mut current = earliest;
        loop {
            let inflow_rta = inflows_by_month.get(&current).copied().unwrap_or(0);
            let monthly_budget = self.monthly_budgets.get(&current);
            let month_activity = activity_by_month.get(&current);

            let mut categories = BTreeMap::new();
            let mut total_assigned: Cents = 0;
            let mut total_activity: Cents = 0;
            let mut total_available: Cents = 0;

            for &cat_id in &category_ids {
                let carryover = prev_available.get(&cat_id).copied().unwrap_or(0).max(0);
                let assigned = monthly_budget
                    .map(|mb| mb.assigned_for(cat_id))
                    .unwrap_or(0);
                let activity = month_activity
                    .and_then(|map| map.get(&cat_id).copied())
                    .unwrap_or(0);
                let available = carryover + assigned + activity;

                total_assigned += assigned;
                total_activity += activity;
                total_available += available;

                prev_available.insert(cat_id, available);
                categories.insert(
                    cat_id,
                    CategoryMonthSummary {
                        category_id: cat_id,
                        carryover,
                        assigned,
                        activity,
                        available,
                    },
                );
            }

            if let Some(mb) = monthly_budget {
                let cc_assigned: Cents = mb.credit_card_assigned.values().copied().sum();
                total_assigned += cc_assigned;
            }

            running_rta += inflow_rta - total_assigned;
            raw_rta_by_month.push(running_rta);

            summaries.push(MonthSummary {
                month: current,
                ready_to_assign: running_rta,
                inflow_ready_to_assign: inflow_rta,
                total_assigned,
                total_activity,
                total_available,
                categories,
            });

            if current == latest {
                break;
            }
            current = current.next();
        }

        // Apply future-month assignment cap: Ready to Assign in month M cannot exceed
        // the lowest raw Ready to Assign in any month >= M.
        let mut suffix_min = Cents::MAX;
        for (summary, &raw_rta) in summaries.iter_mut().rev().zip(raw_rta_by_month.iter().rev()) {
            if raw_rta < suffix_min {
                suffix_min = raw_rta;
            }
            summary.ready_to_assign = suffix_min;
        }

        summaries
    }
}

fn record_category_item(
    month: YearMonth,
    category: TransactionCategory,
    amount: Cents,
    is_cash_account: bool,
    category_ids: &mut BTreeSet<CategoryId>,
    inflows_by_month: &mut BTreeMap<YearMonth, Cents>,
    activity_by_month: &mut BTreeMap<YearMonth, BTreeMap<CategoryId, Cents>>,
) {
    match category {
        TransactionCategory::ReadyToAssign => {
            if is_cash_account {
                *inflows_by_month.entry(month).or_insert(0) += amount;
            }
        }
        TransactionCategory::Category(cat_id) => {
            category_ids.insert(cat_id);
            *activity_by_month
                .entry(month)
                .or_default()
                .entry(cat_id)
                .or_insert(0) += amount;
        }
    }
}

#[cfg(test)]
#[allow(clippy::inconsistent_digit_grouping)]
mod tests {
    use super::*;
    use crate::types::{Account, AccountType, Category, CategoryGroup, CategoryGroupId, Date, Transaction, TransactionId};

    fn sample_budget() -> (Budget, AccountId, CategoryId, CategoryId) {
        let mut budget = Budget::new();
        let checking = AccountId(1);
        let group = CategoryGroupId(1);
        let groceries = CategoryId(1);
        let rent = CategoryId(2);

        budget.add_account(Account::new(checking, "Checking", AccountType::Checking));
        budget.add_category_group(CategoryGroup::new(group, "Essentials", 0));
        budget.add_category(Category::new(groceries, group, "Groceries", 0));
        budget.add_category(Category::new(rent, group, "Rent", 1));

        (budget, checking, groceries, rent)
    }

    #[test]
    fn ready_to_assign_and_category_spending() {
        let (mut budget, checking, groceries, rent) = sample_budget();
        let jan = YearMonth::new(2027, 1).unwrap();

        budget
            .add_transaction(Transaction::standard(
                TransactionId(1),
                checking,
                Date::new(2027, 1, 1).unwrap(),
                3000_00,
                "Employer",
                TransactionCategory::ReadyToAssign,
            ))
            .unwrap();

        budget.set_assigned(jan, rent, 1500_00);
        budget.set_assigned(jan, groceries, 500_00);

        budget
            .add_transaction(Transaction::standard(
                TransactionId(2),
                checking,
                Date::new(2027, 1, 5).unwrap(),
                -125_50,
                "Market",
                TransactionCategory::Category(groceries),
            ))
            .unwrap();

        let summary = budget.calculate_month(jan);
        assert_eq!(summary.inflow_ready_to_assign, 3000_00);
        assert_eq!(summary.total_assigned, 2000_00);
        assert_eq!(summary.ready_to_assign, 1000_00);
        assert_eq!(summary.total_activity, -125_50);
        assert_eq!(summary.total_available, 1874_50);

        let g = summary.category(groceries).unwrap();
        assert_eq!(g.carryover, 0);
        assert_eq!(g.assigned, 500_00);
        assert_eq!(g.activity, -125_50);
        assert_eq!(g.available, 374_50);

        let r = summary.category(rent).unwrap();
        assert_eq!(r.available, 1500_00);
        assert_eq!(budget.account_balance(checking), 2874_50);
    }

    #[test]
    fn positive_balance_rolls_over_to_next_month() {
        let (mut budget, checking, groceries, _rent) = sample_budget();
        let jan = YearMonth::new(2027, 1).unwrap();
        let feb = jan.next();

        budget
            .add_transaction(Transaction::standard(
                TransactionId(1),
                checking,
                Date::new(2027, 1, 1).unwrap(),
                1000_00,
                "Paycheck",
                TransactionCategory::ReadyToAssign,
            ))
            .unwrap();
        budget.set_assigned(jan, groceries, 400_00);
        budget
            .add_transaction(Transaction::standard(
                TransactionId(2),
                checking,
                Date::new(2027, 1, 15).unwrap(),
                -150_00,
                "Market",
                TransactionCategory::Category(groceries),
            ))
            .unwrap();

        budget.set_assigned(feb, groceries, 200_00);
        budget
            .add_transaction(Transaction::standard(
                TransactionId(3),
                checking,
                Date::new(2027, 2, 3).unwrap(),
                -50_00,
                "Market",
                TransactionCategory::Category(groceries),
            ))
            .unwrap();

        let jan_summary = budget.calculate_month(jan);
        // Feb assigned $200 from Jan's leftover $600, so Jan RTA is $400.
        assert_eq!(jan_summary.ready_to_assign, 400_00);
        assert_eq!(jan_summary.category(groceries).unwrap().available, 250_00);

        let feb_summary = budget.calculate_month(feb);
        assert_eq!(feb_summary.ready_to_assign, 400_00);
        let feb_groceries = feb_summary.category(groceries).unwrap();
        assert_eq!(feb_groceries.carryover, 250_00);
        assert_eq!(feb_groceries.assigned, 200_00);
        assert_eq!(feb_groceries.activity, -50_00);
        assert_eq!(feb_groceries.available, 400_00);
    }
}
