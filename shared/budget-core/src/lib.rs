//! Pure zero-based budgeting core logic shared between the server and WASM client.

pub mod engine;
pub mod types;

pub use engine::{CategoryMonthSummary, CreditCardPaymentSummary, MonthSummary};
pub use types::{
    Account, AccountId, AccountType, Budget, Category, CategoryGroup, CategoryGroupId, CategoryId,
    Cents, Date, MonthlyBudget, SplitLine, Transaction, TransactionCategory, TransactionError,
    TransactionId, TransactionKind, YearMonth,
};

/// Returns a simple status message to verify the shared crate is wired up.
pub fn status_message() -> &'static str {
    "budget-core ready"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn returns_status_message() {
        assert_eq!(status_message(), "budget-core ready");
    }
}
