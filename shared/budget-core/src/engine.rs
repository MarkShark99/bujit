//! Core zero-based budgeting calculation engine.

use std::collections::{BTreeMap, BTreeSet};

use crate::types::{
    AccountId, Budget, CategoryId, Cents, Date, TransactionCategory, TransactionId,
    TransactionKind, YearMonth,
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
    /// Portion of negative `available` caused by cash-account spending (`>= 0`).
    /// Deducted from next month's Ready to Assign.
    pub cash_overspending: Cents,
    /// Portion of negative `available` caused by credit card spending (`>= 0`).
    /// Becomes unfunded credit card debt at month rollover rather than reducing Ready to Assign.
    pub credit_card_overspending: Cents,
}

/// Calculated monthly payment bucket for a single credit card account.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CreditCardPaymentSummary {
    pub account_id: AccountId,
    /// Payment balance carried over from the previous month.
    pub carryover: Cents,
    /// Money directly assigned (or unassigned) to this credit card payment category this month.
    pub assigned: Cents,
    /// Money automatically set aside from funded credit card spending in budget categories
    /// (minus credit card refunds to categories) during this month.
    pub budgeted_spending: Cents,
    /// Net transfers between cash accounts and this credit card during this month
    /// (payments to the card are negative, reducing the available payment balance).
    pub payments: Cents,
    /// Total cash currently set aside to pay this credit card:
    /// `carryover + assigned + budgeted_spending + payments`.
    pub available: Cents,
}

/// Calculated monthly summary for the entire budget.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonthSummary {
    pub month: YearMonth,
    /// Unassigned cash available to distribute across categories in this month.
    ///
    /// Accounts for cumulative Ready to Assign inflows, assignments through this month,
    /// prior-month cash overspending deductions, and any future-month assignments so the
    /// same dollars cannot be assigned twice.
    pub ready_to_assign: Cents,
    /// Cash inflows categorized to Ready to Assign during this month.
    pub inflow_ready_to_assign: Cents,
    /// Cash overspending from the previous month deducted from this month's Ready to Assign.
    pub prev_month_cash_overspending: Cents,
    /// Total amount assigned across all spending categories and credit card payment buckets
    /// during this month.
    pub total_assigned: Cents,
    /// Total net spending/refund activity across all spending categories during this month.
    pub total_activity: Cents,
    /// Sum of ending available balances across all spending categories in this month.
    pub total_available: Cents,
    /// Total cash overspending across all spending categories in this month (`>= 0`).
    pub total_cash_overspending: Cents,
    /// Total credit card overspending across all spending categories in this month (`>= 0`).
    pub total_credit_card_overspending: Cents,
    /// Per-category breakdown for this month.
    pub categories: BTreeMap<CategoryId, CategoryMonthSummary>,
    /// Per-credit-card payment tracking for this month.
    pub credit_card_payments: BTreeMap<AccountId, CreditCardPaymentSummary>,
}

impl MonthSummary {
    /// Returns the calculated summary for a specific category, if present.
    pub fn category(&self, category_id: CategoryId) -> Option<&CategoryMonthSummary> {
        self.categories.get(&category_id)
    }

    /// Returns the calculated credit card payment summary for a specific card, if present.
    pub fn credit_card_payment(
        &self,
        account_id: AccountId,
    ) -> Option<&CreditCardPaymentSummary> {
        self.credit_card_payments.get(&account_id)
    }
}

#[derive(Debug, Clone, Copy)]
struct CreditCardActivityEntry {
    date: Date,
    tx_id: TransactionId,
    account_id: AccountId,
    amount: Cents,
}

#[derive(Debug, Default)]
struct CategoryMonthActivity {
    cash_activity: Cents,
    cc_entries: Vec<CreditCardActivityEntry>,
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

        // Collect all known spending categories and credit card accounts.
        let mut category_ids: BTreeSet<CategoryId> = self.categories.keys().copied().collect();
        let mut credit_card_ids: BTreeSet<AccountId> = self
            .accounts
            .values()
            .filter(|acc| acc.account_type.is_credit_card())
            .map(|acc| acc.id)
            .collect();

        for mb in self.monthly_budgets.values() {
            category_ids.extend(mb.assigned.keys().copied());
            credit_card_ids.extend(mb.credit_card_assigned.keys().copied());
        }

        // Aggregate per-month Ready to Assign inflows, category activity (split by cash vs CC),
        // and credit card payment transfers.
        let mut inflows_by_month: BTreeMap<YearMonth, Cents> = BTreeMap::new();
        let mut activity_by_month: BTreeMap<YearMonth, BTreeMap<CategoryId, CategoryMonthActivity>> =
            BTreeMap::new();
        let mut cc_transfers_by_month: BTreeMap<YearMonth, BTreeMap<AccountId, Cents>> =
            BTreeMap::new();

        for tx in &self.transactions {
            let month = tx.date.year_month();
            let is_credit_card = self
                .accounts
                .get(&tx.account_id)
                .map(|acc| acc.account_type.is_credit_card())
                .unwrap_or(false);

            match &tx.kind {
                TransactionKind::Standard { category } => {
                    record_category_item(
                        month,
                        tx.date,
                        tx.id,
                        tx.account_id,
                        *category,
                        tx.amount,
                        is_credit_card,
                        &mut category_ids,
                        &mut inflows_by_month,
                        &mut activity_by_month,
                    );
                }
                TransactionKind::Split(lines) => {
                    for line in lines {
                        record_category_item(
                            month,
                            tx.date,
                            tx.id,
                            tx.account_id,
                            line.category,
                            line.amount,
                            is_credit_card,
                            &mut category_ids,
                            &mut inflows_by_month,
                            &mut activity_by_month,
                        );
                    }
                }
                TransactionKind::Transfer { to_account_id } => {
                    let to_is_credit_card = self
                        .accounts
                        .get(to_account_id)
                        .map(|acc| acc.account_type.is_credit_card())
                        .unwrap_or(false);

                    // Transfers between a cash account and a credit card adjust the card's
                    // payment bucket. Transfers between two cash accounts or two credit cards
                    // do not change any payment bucket.
                    if !is_credit_card && to_is_credit_card {
                        *cc_transfers_by_month
                            .entry(month)
                            .or_default()
                            .entry(*to_account_id)
                            .or_insert(0) += tx.amount;
                    } else if is_credit_card && !to_is_credit_card {
                        *cc_transfers_by_month
                            .entry(month)
                            .or_default()
                            .entry(tx.account_id)
                            .or_insert(0) -= tx.amount;
                    }
                }
            }
        }

        let mut summaries = Vec::new();
        let mut raw_rta_by_month = Vec::new();
        let mut prev_available: BTreeMap<CategoryId, Cents> = BTreeMap::new();
        let mut prev_cc_available: BTreeMap<AccountId, Cents> = BTreeMap::new();
        let mut prev_month_cash_overspending: Cents = 0;
        let mut running_rta: Cents = 0;

        let mut current = earliest;
        loop {
            let inflow_rta = inflows_by_month.get(&current).copied().unwrap_or(0);
            let monthly_budget = self.monthly_budgets.get(&current);
            let month_activity = activity_by_month.get(&current);
            let month_cc_transfers = cc_transfers_by_month.get(&current);

            let mut categories = BTreeMap::new();
            let mut cc_budgeted_spending: BTreeMap<AccountId, Cents> = BTreeMap::new();
            let mut total_assigned: Cents = 0;
            let mut total_activity: Cents = 0;
            let mut total_available: Cents = 0;
            let mut total_cash_overspending: Cents = 0;
            let mut total_credit_card_overspending: Cents = 0;

            for &cat_id in &category_ids {
                let carryover = prev_available.get(&cat_id).copied().unwrap_or(0).max(0);
                let assigned = monthly_budget
                    .map(|mb| mb.assigned_for(cat_id))
                    .unwrap_or(0);

                let cat_activity = month_activity.and_then(|map| map.get(&cat_id));
                let cash_activity = cat_activity.map(|a| a.cash_activity).unwrap_or(0);
                let cc_activity: Cents = cat_activity
                    .map(|a| a.cc_entries.iter().map(|e| e.amount).sum())
                    .unwrap_or(0);

                let activity = cash_activity + cc_activity;
                let funded_pool = carryover + assigned;
                let available = funded_pool + activity;

                let (cash_overspending, credit_card_overspending) = if available < 0 {
                    let total_overspending = -available;
                    let cash_shortfall = (-(funded_pool + cash_activity)).max(0);
                    let cash_over = total_overspending.min(cash_shortfall);
                    let cc_over = total_overspending - cash_over;
                    (cash_over, cc_over)
                } else {
                    (0, 0)
                };

                if let Some(cat_act) = cat_activity
                    && !cat_act.cc_entries.is_empty()
                {
                    allocate_cc_budgeted_spending(
                        &cat_act.cc_entries,
                        credit_card_overspending,
                        &mut cc_budgeted_spending,
                    );
                }

                total_assigned += assigned;
                total_activity += activity;
                total_available += available;
                total_cash_overspending += cash_overspending;
                total_credit_card_overspending += credit_card_overspending;

                prev_available.insert(cat_id, available);
                categories.insert(
                    cat_id,
                    CategoryMonthSummary {
                        category_id: cat_id,
                        carryover,
                        assigned,
                        activity,
                        available,
                        cash_overspending,
                        credit_card_overspending,
                    },
                );
            }

            let mut credit_card_payments = BTreeMap::new();
            for &cc_id in &credit_card_ids {
                let carryover = prev_cc_available.get(&cc_id).copied().unwrap_or(0);
                let assigned = monthly_budget
                    .map(|mb| mb.credit_card_assigned_for(cc_id))
                    .unwrap_or(0);
                let budgeted_spending = cc_budgeted_spending.get(&cc_id).copied().unwrap_or(0);
                let payments = month_cc_transfers
                    .and_then(|map| map.get(&cc_id).copied())
                    .unwrap_or(0);
                let available = carryover + assigned + budgeted_spending + payments;

                total_assigned += assigned;
                prev_cc_available.insert(cc_id, available);
                credit_card_payments.insert(
                    cc_id,
                    CreditCardPaymentSummary {
                        account_id: cc_id,
                        carryover,
                        assigned,
                        budgeted_spending,
                        payments,
                        available,
                    },
                );
            }

            running_rta += inflow_rta - total_assigned - prev_month_cash_overspending;
            raw_rta_by_month.push(running_rta);

            summaries.push(MonthSummary {
                month: current,
                ready_to_assign: running_rta,
                inflow_ready_to_assign: inflow_rta,
                prev_month_cash_overspending,
                total_assigned,
                total_activity,
                total_available,
                total_cash_overspending,
                total_credit_card_overspending,
                categories,
                credit_card_payments,
            });

            prev_month_cash_overspending = total_cash_overspending;

            if current == latest {
                break;
            }
            current = current.next();
        }

        // Apply future-month cap: Ready to Assign in month M cannot exceed the lowest
        // raw Ready to Assign in any month >= M.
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

/// Allocates funded credit card spending in a single category to each credit card's
/// payment bucket.
///
/// Spending entries (`amount < 0`) move positive money to the card's payment bucket;
/// refunds (`amount > 0`) move negative money (reducing the payment bucket). When a
/// category has `credit_card_overspending > 0`, that unfunded amount is withheld from
/// the most recent credit card spending entries first so earlier purchases are funded
/// in chronological order and the total moved across all cards equals
/// `(-sum(entries)) - credit_card_overspending`.
fn allocate_cc_budgeted_spending(
    entries: &[CreditCardActivityEntry],
    credit_card_overspending: Cents,
    cc_budgeted_spending: &mut BTreeMap<AccountId, Cents>,
) {
    if credit_card_overspending == 0 {
        for entry in entries {
            *cc_budgeted_spending.entry(entry.account_id).or_insert(0) += -entry.amount;
        }
        return;
    }

    let mut ordered: Vec<CreditCardActivityEntry> = entries.to_vec();
    ordered.sort_by_key(|e| (e.date, e.tx_id, e.account_id));

    // Apply all entries first (spending adds positive payment, refunds subtract),
    // then withhold `credit_card_overspending` starting from the latest spending entries.
    for entry in &ordered {
        *cc_budgeted_spending.entry(entry.account_id).or_insert(0) += -entry.amount;
    }

    let mut remaining_unfunded = credit_card_overspending;
    for entry in ordered.iter().rev() {
        if remaining_unfunded == 0 {
            break;
        }
        if entry.amount < 0 {
            let spend = -entry.amount;
            let withheld = spend.min(remaining_unfunded);
            *cc_budgeted_spending.entry(entry.account_id).or_insert(0) -= withheld;
            remaining_unfunded -= withheld;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn record_category_item(
    month: YearMonth,
    date: Date,
    tx_id: TransactionId,
    account_id: AccountId,
    category: TransactionCategory,
    amount: Cents,
    is_credit_card: bool,
    category_ids: &mut BTreeSet<CategoryId>,
    inflows_by_month: &mut BTreeMap<YearMonth, Cents>,
    activity_by_month: &mut BTreeMap<YearMonth, BTreeMap<CategoryId, CategoryMonthActivity>>,
) {
    match category {
        TransactionCategory::ReadyToAssign => {
            if !is_credit_card {
                *inflows_by_month.entry(month).or_insert(0) += amount;
            }
        }
        TransactionCategory::Category(cat_id) => {
            category_ids.insert(cat_id);
            let entry = activity_by_month
                .entry(month)
                .or_default()
                .entry(cat_id)
                .or_default();
            if is_credit_card {
                entry.cc_entries.push(CreditCardActivityEntry {
                    date,
                    tx_id,
                    account_id,
                    amount,
                });
            } else {
                entry.cash_activity += amount;
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::inconsistent_digit_grouping)]
mod tests {
    use super::*;
    use crate::types::{
        Account, AccountType, Category, CategoryGroup, CategoryGroupId, Date, Transaction,
        TransactionId,
    };

    fn sample_budget() -> (Budget, AccountId, AccountId, CategoryId, CategoryId) {
        let mut budget = Budget::new();
        let checking = AccountId(1);
        let card = AccountId(2);
        let group = CategoryGroupId(1);
        let groceries = CategoryId(1);
        let rent = CategoryId(2);

        budget.add_account(Account::new(checking, "Checking", AccountType::Checking));
        budget.add_account(Account::new(card, "Visa", AccountType::CreditCard));
        budget.add_category_group(CategoryGroup::new(group, "Essentials", 0));
        budget.add_category(Category::new(groceries, group, "Groceries", 0));
        budget.add_category(Category::new(rent, group, "Rent", 1));

        (budget, checking, card, groceries, rent)
    }

    #[test]
    fn ready_to_assign_and_category_spending() {
        let (mut budget, checking, _card, groceries, rent) = sample_budget();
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
        assert_eq!(g.cash_overspending, 0);
        assert_eq!(g.credit_card_overspending, 0);

        let r = summary.category(rent).unwrap();
        assert_eq!(r.available, 1500_00);
        assert_eq!(budget.account_balance(checking), 2874_50);
    }

    #[test]
    fn positive_balance_rolls_over_to_next_month() {
        let (mut budget, checking, _card, groceries, _rent) = sample_budget();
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

    #[test]
    fn cash_overspending_deducts_from_next_month_ready_to_assign() {
        let (mut budget, checking, _card, groceries, _rent) = sample_budget();
        let jan = YearMonth::new(2027, 1).unwrap();
        let feb = jan.next();

        budget
            .add_transaction(Transaction::standard(
                TransactionId(1),
                checking,
                Date::new(2027, 1, 1).unwrap(),
                500_00,
                "Paycheck",
                TransactionCategory::ReadyToAssign,
            ))
            .unwrap();
        budget.set_assigned(jan, groceries, 100_00);
        budget
            .add_transaction(Transaction::standard(
                TransactionId(2),
                checking,
                Date::new(2027, 1, 10).unwrap(),
                -140_00,
                "Market",
                TransactionCategory::Category(groceries),
            ))
            .unwrap();

        let jan_summary = budget.calculate_month(jan);
        let jan_g = jan_summary.category(groceries).unwrap();
        assert_eq!(jan_g.available, -40_00);
        assert_eq!(jan_g.cash_overspending, 40_00);
        assert_eq!(jan_g.credit_card_overspending, 0);
        assert_eq!(jan_summary.total_cash_overspending, 40_00);

        let feb_summary = budget.calculate_month(feb);
        assert_eq!(feb_summary.prev_month_cash_overspending, 40_00);
        // $500 income - $100 assigned - $40 cash overspending = $360
        assert_eq!(feb_summary.ready_to_assign, 360_00);
        let feb_g = feb_summary.category(groceries).unwrap();
        assert_eq!(feb_g.carryover, 0);
        assert_eq!(feb_g.available, 0);
    }

    #[test]
    fn funded_credit_card_spending_sets_aside_payment_and_tracks_payoff() {
        let (mut budget, checking, card, groceries, _rent) = sample_budget();
        let jan = YearMonth::new(2027, 1).unwrap();

        budget
            .add_transaction(Transaction::standard(
                TransactionId(1),
                checking,
                Date::new(2027, 1, 1).unwrap(),
                500_00,
                "Paycheck",
                TransactionCategory::ReadyToAssign,
            ))
            .unwrap();
        budget.set_assigned(jan, groceries, 200_00);

        // Spend $75 on credit card in Groceries.
        budget
            .add_transaction(Transaction::standard(
                TransactionId(2),
                card,
                Date::new(2027, 1, 8).unwrap(),
                -75_00,
                "Market",
                TransactionCategory::Category(groceries),
            ))
            .unwrap();

        let before_payment = budget.calculate_month(jan);
        assert_eq!(before_payment.ready_to_assign, 300_00);
        assert_eq!(before_payment.category(groceries).unwrap().available, 125_00);
        let cc = before_payment.credit_card_payment(card).unwrap();
        assert_eq!(cc.budgeted_spending, 75_00);
        assert_eq!(cc.payments, 0);
        assert_eq!(cc.available, 75_00);

        // Pay $75 from Checking to Credit Card.
        budget
            .add_transaction(Transaction::transfer(
                TransactionId(3),
                checking,
                card,
                Date::new(2027, 1, 20).unwrap(),
                75_00,
            ))
            .unwrap();

        let after_payment = budget.calculate_month(jan);
        let cc_after = after_payment.credit_card_payment(card).unwrap();
        assert_eq!(cc_after.budgeted_spending, 75_00);
        assert_eq!(cc_after.payments, -75_00);
        assert_eq!(cc_after.available, 0);
        assert_eq!(budget.account_balance(checking), 425_00);
        assert_eq!(budget.account_balance(card), 0);
    }

    #[test]
    fn credit_card_overspending_creates_debt_without_reducing_ready_to_assign() {
        let (mut budget, checking, card, groceries, _rent) = sample_budget();
        let jan = YearMonth::new(2027, 1).unwrap();
        let feb = jan.next();

        budget
            .add_transaction(Transaction::standard(
                TransactionId(1),
                checking,
                Date::new(2027, 1, 1).unwrap(),
                500_00,
                "Paycheck",
                TransactionCategory::ReadyToAssign,
            ))
            .unwrap();
        budget.set_assigned(jan, groceries, 100_00);

        // Spend $130 on credit card ($100 funded, $30 unfunded CC overspending).
        budget
            .add_transaction(Transaction::standard(
                TransactionId(2),
                card,
                Date::new(2027, 1, 12).unwrap(),
                -130_00,
                "Market",
                TransactionCategory::Category(groceries),
            ))
            .unwrap();

        let jan_summary = budget.calculate_month(jan);
        let jan_g = jan_summary.category(groceries).unwrap();
        assert_eq!(jan_g.available, -30_00);
        assert_eq!(jan_g.cash_overspending, 0);
        assert_eq!(jan_g.credit_card_overspending, 30_00);
        // Only the funded $100 moves to the credit card payment bucket.
        assert_eq!(
            jan_summary.credit_card_payment(card).unwrap().available,
            100_00
        );

        let feb_summary = budget.calculate_month(feb);
        // Ready to Assign stays $400 (not reduced by CC overspending).
        assert_eq!(feb_summary.ready_to_assign, 400_00);
        assert_eq!(feb_summary.prev_month_cash_overspending, 0);
        assert_eq!(feb_summary.category(groceries).unwrap().carryover, 0);
        assert_eq!(
            feb_summary.credit_card_payment(card).unwrap().carryover,
            100_00
        );

        // Directly assigning $30 to the credit card payment bucket in Feb covers the debt.
        budget.set_credit_card_assigned(feb, card, 30_00);
        let feb_after = budget.calculate_month(feb);
        assert_eq!(feb_after.ready_to_assign, 370_00);
        assert_eq!(
            feb_after.credit_card_payment(card).unwrap().available,
            130_00
        );
    }

    #[test]
    fn mixed_cash_and_credit_card_overspending_prioritizes_cash_first() {
        let (mut budget, checking, card, groceries, _rent) = sample_budget();
        let jan = YearMonth::new(2027, 1).unwrap();
        let feb = jan.next();

        budget
            .add_transaction(Transaction::standard(
                TransactionId(1),
                checking,
                Date::new(2027, 1, 1).unwrap(),
                500_00,
                "Paycheck",
                TransactionCategory::ReadyToAssign,
            ))
            .unwrap();
        budget.set_assigned(jan, groceries, 100_00);

        // $60 cash + $70 CC = $130 spent against $100 assigned.
        // Cash ($60) is fully covered first, leaving $40 to fund CC spending and $30 CC overspending.
        budget
            .add_transaction(Transaction::standard(
                TransactionId(2),
                checking,
                Date::new(2027, 1, 5).unwrap(),
                -60_00,
                "Corner Store",
                TransactionCategory::Category(groceries),
            ))
            .unwrap();
        budget
            .add_transaction(Transaction::standard(
                TransactionId(3),
                card,
                Date::new(2027, 1, 10).unwrap(),
                -70_00,
                "Supermarket",
                TransactionCategory::Category(groceries),
            ))
            .unwrap();

        let jan_summary = budget.calculate_month(jan);
        let jan_g = jan_summary.category(groceries).unwrap();
        assert_eq!(jan_g.available, -30_00);
        assert_eq!(jan_g.cash_overspending, 0);
        assert_eq!(jan_g.credit_card_overspending, 30_00);
        assert_eq!(
            jan_summary.credit_card_payment(card).unwrap().available,
            40_00
        );

        let feb_summary = budget.calculate_month(feb);
        assert_eq!(feb_summary.ready_to_assign, 400_00);
    }
}
