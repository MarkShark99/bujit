//! Core domain data types for zero-based budgeting.
//!
//! All monetary amounts are stored as whole cents ([`Cents`], an `i64`) to avoid
//! floating-point rounding errors.

use std::collections::BTreeMap;
use std::fmt;

/// Monetary amount stored in whole cents (e.g., `1250` = $12.50, `-500` = -$5.00).
pub type Cents = i64;

/// Unique identifier for an [`Account`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AccountId(pub u64);

/// Unique identifier for a [`CategoryGroup`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CategoryGroupId(pub u64);

/// Unique identifier for a [`Category`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CategoryId(pub u64);

/// Unique identifier for a [`Transaction`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TransactionId(pub u64);

/// A calendar month (year + month `1..=12`), ordered chronologically.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct YearMonth {
    pub year: i32,
    pub month: u8,
}

impl YearMonth {
    /// Creates a new `YearMonth` if `month` is in `1..=12`.
    pub const fn new(year: i32, month: u8) -> Option<Self> {
        if month >= 1 && month <= 12 {
            Some(Self { year, month })
        } else {
            None
        }
    }

    /// Returns the immediately following calendar month.
    pub const fn next(self) -> Self {
        if self.month == 12 {
            Self {
                year: self.year + 1,
                month: 1,
            }
        } else {
            Self {
                year: self.year,
                month: self.month + 1,
            }
        }
    }

    /// Returns the immediately preceding calendar month.
    pub const fn prev(self) -> Self {
        if self.month == 1 {
            Self {
                year: self.year - 1,
                month: 12,
            }
        } else {
            Self {
                year: self.year,
                month: self.month - 1,
            }
        }
    }
}

impl fmt::Display for YearMonth {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}", self.year, self.month)
    }
}

/// A calendar date (year, month `1..=12`, day `1..=31`), ordered chronologically.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Date {
    pub year: i32,
    pub month: u8,
    pub day: u8,
}

impl Date {
    /// Creates a new `Date` if the year, month, and day form a valid Gregorian date.
    pub const fn new(year: i32, month: u8, day: u8) -> Option<Self> {
        if month < 1 || month > 12 || day < 1 {
            return None;
        }
        if day > days_in_month(year, month) {
            return None;
        }
        Some(Self { year, month, day })
    }

    /// Returns the [`YearMonth`] containing this date.
    pub const fn year_month(self) -> YearMonth {
        YearMonth {
            year: self.year,
            month: self.month,
        }
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

const fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

const fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

/// The kind of financial account tracked in the budget.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AccountType {
    Checking,
    Savings,
    CreditCard,
    Cash,
}

impl AccountType {
    /// Returns `true` if this account is a credit card account.
    pub const fn is_credit_card(self) -> bool {
        matches!(self, Self::CreditCard)
    }

    /// Returns `true` if this account holds cash on hand (checking, savings, or cash).
    pub const fn is_cash_account(self) -> bool {
        matches!(self, Self::Checking | Self::Savings | Self::Cash)
    }
}

/// A financial account included in the budget.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub id: AccountId,
    pub name: String,
    pub account_type: AccountType,
    pub closed: bool,
}

impl Account {
    /// Creates an open account with the given id, name, and type.
    pub fn new(id: AccountId, name: impl Into<String>, account_type: AccountType) -> Self {
        Self {
            id,
            name: name.into(),
            account_type,
            closed: false,
        }
    }
}

/// A logical grouping of budget categories (e.g., "Housing", "Everyday Expenses").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategoryGroup {
    pub id: CategoryGroupId,
    pub name: String,
    pub sort_order: i32,
}

impl CategoryGroup {
    /// Creates a new category group.
    pub fn new(id: CategoryGroupId, name: impl Into<String>, sort_order: i32) -> Self {
        Self {
            id,
            name: name.into(),
            sort_order,
        }
    }
}

/// A budget category where money is assigned and spending is tracked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Category {
    pub id: CategoryId,
    pub group_id: CategoryGroupId,
    pub name: String,
    pub sort_order: i32,
    pub hidden: bool,
}

impl Category {
    /// Creates a visible category belonging to `group_id`.
    pub fn new(
        id: CategoryId,
        group_id: CategoryGroupId,
        name: impl Into<String>,
        sort_order: i32,
    ) -> Self {
        Self {
            id,
            group_id,
            name: name.into(),
            sort_order,
            hidden: false,
        }
    }
}

/// Money assigned to categories and credit card payment buckets for a single month.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonthlyBudget {
    pub month: YearMonth,
    /// Amount assigned (positive) or unassigned (negative) to each spending category.
    pub assigned: BTreeMap<CategoryId, Cents>,
    /// Amount directly assigned (or unassigned) to each credit card's payment category
    /// (for example, to pay down pre-existing credit card debt).
    pub credit_card_assigned: BTreeMap<AccountId, Cents>,
}

impl MonthlyBudget {
    /// Creates an empty monthly budget for `month`.
    pub fn new(month: YearMonth) -> Self {
        Self {
            month,
            assigned: BTreeMap::new(),
            credit_card_assigned: BTreeMap::new(),
        }
    }

    /// Sets the assigned amount for a spending category in this month.
    pub fn set_assigned(&mut self, category_id: CategoryId, amount: Cents) {
        if amount == 0 {
            self.assigned.remove(&category_id);
        } else {
            self.assigned.insert(category_id, amount);
        }
    }

    /// Returns the assigned amount for a spending category in this month.
    pub fn assigned_for(&self, category_id: CategoryId) -> Cents {
        self.assigned.get(&category_id).copied().unwrap_or(0)
    }

    /// Sets the directly assigned amount for a credit card payment category in this month.
    pub fn set_credit_card_assigned(&mut self, account_id: AccountId, amount: Cents) {
        if amount == 0 {
            self.credit_card_assigned.remove(&account_id);
        } else {
            self.credit_card_assigned.insert(account_id, amount);
        }
    }

    /// Returns the directly assigned amount for a credit card payment category in this month.
    pub fn credit_card_assigned_for(&self, account_id: AccountId) -> Cents {
        self.credit_card_assigned
            .get(&account_id)
            .copied()
            .unwrap_or(0)
    }
}

/// Where a transaction (or split line) is categorized.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TransactionCategory {
    /// Income or inflow that goes into the Ready to Assign pool.
    ReadyToAssign,
    /// Spending or refund assigned to a specific budget category.
    Category(CategoryId),
}

/// One line item inside a split transaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitLine {
    pub category: TransactionCategory,
    /// Signed amount in cents (positive = inflow, negative = outflow).
    pub amount: Cents,
    pub memo: Option<String>,
}

impl SplitLine {
    /// Creates a new split line without a memo.
    pub fn new(category: TransactionCategory, amount: Cents) -> Self {
        Self {
            category,
            amount,
            memo: None,
        }
    }
}

/// Distinguishes regular categorized transactions, split transactions, and account transfers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransactionKind {
    /// A single-category transaction.
    Standard { category: TransactionCategory },
    /// A transaction divided across multiple categories whose line amounts sum to the
    /// parent transaction's `amount`.
    Split(Vec<SplitLine>),
    /// A transfer between two budget accounts.
    ///
    /// `Transaction::amount` is applied to `Transaction::account_id`, and `-amount` is
    /// applied to `to_account_id`. For example, transferring $50.00 from Checking to Savings
    /// has `account_id: checking`, `amount: -5000`, `to_account_id: savings`.
    Transfer { to_account_id: AccountId },
}

/// Validation errors for a [`Transaction`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransactionError {
    /// A split transaction had no split lines.
    EmptySplit,
    /// The sum of split line amounts did not equal the transaction's total amount.
    SplitAmountMismatch { expected: Cents, actual: Cents },
    /// A transfer's source and destination accounts were identical.
    SelfTransfer { account_id: AccountId },
}

impl fmt::Display for TransactionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptySplit => write!(f, "split transaction must contain at least one line"),
            Self::SplitAmountMismatch { expected, actual } => {
                write!(
                    f,
                    "split line amounts sum to {actual} cents, expected {expected} cents"
                )
            }
            Self::SelfTransfer { account_id } => {
                write!(f, "cannot transfer from account {} to itself", account_id.0)
            }
        }
    }
}

impl std::error::Error for TransactionError {}

/// A financial transaction recorded on an account.
///
/// Positive `amount` values represent inflows to `account_id`; negative `amount` values
/// represent outflows from `account_id`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transaction {
    pub id: TransactionId,
    pub account_id: AccountId,
    pub date: Date,
    pub amount: Cents,
    pub payee: String,
    pub memo: Option<String>,
    pub cleared: bool,
    pub kind: TransactionKind,
}

impl Transaction {
    /// Creates a standard single-category transaction.
    pub fn standard(
        id: TransactionId,
        account_id: AccountId,
        date: Date,
        amount: Cents,
        payee: impl Into<String>,
        category: TransactionCategory,
    ) -> Self {
        Self {
            id,
            account_id,
            date,
            amount,
            payee: payee.into(),
            memo: None,
            cleared: false,
            kind: TransactionKind::Standard { category },
        }
    }

    /// Creates a split transaction whose total amount is the sum of `lines`.
    pub fn split(
        id: TransactionId,
        account_id: AccountId,
        date: Date,
        payee: impl Into<String>,
        lines: Vec<SplitLine>,
    ) -> Self {
        let amount = lines.iter().map(|line| line.amount).sum();
        Self {
            id,
            account_id,
            date,
            amount,
            payee: payee.into(),
            memo: None,
            cleared: false,
            kind: TransactionKind::Split(lines),
        }
    }

    /// Creates a transfer moving `amount` cents from `from_account_id` to `to_account_id`.
    ///
    /// Pass a positive `amount` for a transfer out of `from_account_id` into `to_account_id`
    /// (stored as `-amount` on `from_account_id`).
    pub fn transfer(
        id: TransactionId,
        from_account_id: AccountId,
        to_account_id: AccountId,
        date: Date,
        amount: Cents,
    ) -> Self {
        Self {
            id,
            account_id: from_account_id,
            date,
            amount: -amount,
            payee: String::new(),
            memo: None,
            cleared: false,
            kind: TransactionKind::Transfer { to_account_id },
        }
    }

    /// Validates internal invariants of this transaction.
    pub fn validate(&self) -> Result<(), TransactionError> {
        match &self.kind {
            TransactionKind::Standard { .. } => Ok(()),
            TransactionKind::Split(lines) => {
                if lines.is_empty() {
                    return Err(TransactionError::EmptySplit);
                }
                let actual: Cents = lines.iter().map(|line| line.amount).sum();
                if actual != self.amount {
                    return Err(TransactionError::SplitAmountMismatch {
                        expected: self.amount,
                        actual,
                    });
                }
                Ok(())
            }
            TransactionKind::Transfer { to_account_id } => {
                if *to_account_id == self.account_id {
                    return Err(TransactionError::SelfTransfer {
                        account_id: self.account_id,
                    });
                }
                Ok(())
            }
        }
    }
}

/// Complete in-memory state of a personal zero-based budget.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Budget {
    pub accounts: BTreeMap<AccountId, Account>,
    pub category_groups: BTreeMap<CategoryGroupId, CategoryGroup>,
    pub categories: BTreeMap<CategoryId, Category>,
    pub monthly_budgets: BTreeMap<YearMonth, MonthlyBudget>,
    pub transactions: Vec<Transaction>,
}

impl Budget {
    /// Creates an empty budget.
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts or replaces an account in the budget.
    pub fn add_account(&mut self, account: Account) {
        self.accounts.insert(account.id, account);
    }

    /// Inserts or replaces a category group in the budget.
    pub fn add_category_group(&mut self, group: CategoryGroup) {
        self.category_groups.insert(group.id, group);
    }

    /// Inserts or replaces a category in the budget.
    pub fn add_category(&mut self, category: Category) {
        self.categories.insert(category.id, category);
    }

    /// Sets the assigned amount for `category_id` in `month`.
    pub fn set_assigned(&mut self, month: YearMonth, category_id: CategoryId, amount: Cents) {
        self.monthly_budgets
            .entry(month)
            .or_insert_with(|| MonthlyBudget::new(month))
            .set_assigned(category_id, amount);
    }

    /// Sets the directly assigned amount for a credit card payment category in `month`.
    pub fn set_credit_card_assigned(
        &mut self,
        month: YearMonth,
        account_id: AccountId,
        amount: Cents,
    ) {
        self.monthly_budgets
            .entry(month)
            .or_insert_with(|| MonthlyBudget::new(month))
            .set_credit_card_assigned(account_id, amount);
    }

    /// Validates and appends a transaction to the budget.
    pub fn add_transaction(&mut self, transaction: Transaction) -> Result<(), TransactionError> {
        transaction.validate()?;
        self.transactions.push(transaction);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn year_month_validation_and_stepping() {
        assert!(YearMonth::new(2027, 0).is_none());
        assert!(YearMonth::new(2027, 13).is_none());

        let dec = YearMonth::new(2026, 12).unwrap();
        let jan = dec.next();
        assert_eq!(jan, YearMonth::new(2027, 1).unwrap());
        assert_eq!(jan.prev(), dec);
        assert_eq!(jan.to_string(), "2027-01");
    }

    #[test]
    fn date_validation_handles_leap_years() {
        assert!(Date::new(2024, 2, 29).is_some());
        assert!(Date::new(2025, 2, 29).is_none());
        assert!(Date::new(2000, 2, 29).is_some());
        assert!(Date::new(1900, 2, 29).is_none());
        assert!(Date::new(2027, 4, 31).is_none());

        let d = Date::new(2027, 3, 15).unwrap();
        assert_eq!(d.year_month(), YearMonth::new(2027, 3).unwrap());
        assert_eq!(d.to_string(), "2027-03-15");
    }

    #[test]
    fn account_type_helpers() {
        assert!(AccountType::Checking.is_cash_account());
        assert!(AccountType::Savings.is_cash_account());
        assert!(AccountType::Cash.is_cash_account());
        assert!(!AccountType::CreditCard.is_cash_account());
        assert!(AccountType::CreditCard.is_credit_card());
    }

    #[test]
    fn transaction_validation() {
        let date = Date::new(2027, 1, 10).unwrap();

        let split_ok = Transaction::split(
            TransactionId(1),
            AccountId(1),
            date,
            "Supermarket",
            vec![
                SplitLine::new(TransactionCategory::Category(CategoryId(1)), -35_00),
                SplitLine::new(TransactionCategory::Category(CategoryId(2)), -15_00),
            ],
        );
        assert_eq!(split_ok.amount, -50_00);
        assert!(split_ok.validate().is_ok());

        let mut split_bad = split_ok.clone();
        split_bad.amount = -40_00;
        assert_eq!(
            split_bad.validate(),
            Err(TransactionError::SplitAmountMismatch {
                expected: -40_00,
                actual: -50_00,
            })
        );

        let empty_split = Transaction::split(
            TransactionId(2),
            AccountId(1),
            date,
            "Empty",
            Vec::new(),
        );
        assert_eq!(empty_split.validate(), Err(TransactionError::EmptySplit));

        let self_transfer = Transaction::transfer(
            TransactionId(3),
            AccountId(1),
            AccountId(1),
            date,
            10_00,
        );
        assert_eq!(
            self_transfer.validate(),
            Err(TransactionError::SelfTransfer {
                account_id: AccountId(1),
            })
        );
    }
}
