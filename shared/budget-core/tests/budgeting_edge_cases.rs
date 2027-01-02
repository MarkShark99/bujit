//! Unit tests covering zero-based budgeting edge cases in `budget-core`.

#![allow(clippy::inconsistent_digit_grouping)]

use budget_core::{
    Account, AccountId, AccountType, Budget, Category, CategoryGroup, CategoryGroupId, CategoryId,
    Cents, Date, SplitLine, Transaction, TransactionCategory, TransactionError, TransactionId,
    TransactionKind, YearMonth,
};

struct TestFixture {
    budget: Budget,
    checking: AccountId,
    savings: AccountId,
    cash: AccountId,
    visa: AccountId,
    amex: AccountId,
    groceries: CategoryId,
    dining: CategoryId,
    utilities: CategoryId,
}

impl TestFixture {
    fn new() -> Self {
        let mut budget = Budget::new();
        let checking = AccountId(1);
        let savings = AccountId(2);
        let cash = AccountId(3);
        let visa = AccountId(4);
        let amex = AccountId(5);

        budget.add_account(Account::new(checking, "Checking", AccountType::Checking));
        budget.add_account(Account::new(savings, "Savings", AccountType::Savings));
        budget.add_account(Account::new(cash, "Wallet", AccountType::Cash));
        budget.add_account(Account::new(visa, "Visa", AccountType::CreditCard));
        budget.add_account(Account::new(amex, "Amex", AccountType::CreditCard));

        let group = CategoryGroupId(1);
        let groceries = CategoryId(1);
        let dining = CategoryId(2);
        let utilities = CategoryId(3);

        budget.add_category_group(CategoryGroup::new(group, "Everyday", 0));
        budget.add_category(Category::new(groceries, group, "Groceries", 0));
        budget.add_category(Category::new(dining, group, "Dining", 1));
        budget.add_category(Category::new(utilities, group, "Utilities", 2));

        Self {
            budget,
            checking,
            savings,
            cash,
            visa,
            amex,
            groceries,
            dining,
            utilities,
        }
    }

    fn total_cash_balance(&self) -> Cents {
        self.budget.account_balance(self.checking)
            + self.budget.account_balance(self.savings)
            + self.budget.account_balance(self.cash)
    }
}

fn d(year: i32, month: u8, day: u8) -> Date {
    Date::new(year, month, day).expect("valid test date")
}

fn ym(year: i32, month: u8) -> YearMonth {
    YearMonth::new(year, month).expect("valid test year-month")
}

#[test]
fn backdated_cash_and_credit_transactions_recalculate_later_months() {
    let mut fx = TestFixture::new();
    let jan = ym(2027, 1);
    let feb = ym(2027, 2);
    let mar = ym(2027, 3);

    // Initial setup across Jan -> Mar.
    fx.budget
        .add_transaction(Transaction::standard(
            TransactionId(1),
            fx.checking,
            d(2027, 1, 1),
            1000_00,
            "Paycheck",
            TransactionCategory::ReadyToAssign,
        ))
        .unwrap();
    fx.budget.set_assigned(jan, fx.groceries, 300_00);
    fx.budget.set_assigned(feb, fx.groceries, 200_00);
    fx.budget
        .add_transaction(Transaction::standard(
            TransactionId(2),
            fx.checking,
            d(2027, 2, 10),
            -100_00,
            "Market",
            TransactionCategory::Category(fx.groceries),
        ))
        .unwrap();

    // Before backdated transactions:
    // Jan groceries available = 300, Feb groceries available = 300 + 200 - 100 = 400, Mar RTA = 500.
    assert_eq!(fx.budget.calculate_month(mar).ready_to_assign, 500_00);
    assert_eq!(
        fx.budget
            .calculate_month(feb)
            .category(fx.groceries)
            .unwrap()
            .available,
        400_00
    );

    // Insert a backdated Jan cash expense that overspends Groceries by $50.
    fx.budget
        .add_transaction(Transaction::standard(
            TransactionId(3),
            fx.checking,
            d(2027, 1, 25),
            -350_00,
            "Big Grocery Run",
            TransactionCategory::Category(fx.groceries),
        ))
        .unwrap();

    // Insert a backdated Jan credit card expense in Dining (unfunded -> CC overspending).
    fx.budget
        .add_transaction(Transaction::standard(
            TransactionId(4),
            fx.visa,
            d(2027, 1, 28),
            -40_00,
            "Cafe",
            TransactionCategory::Category(fx.dining),
        ))
        .unwrap();

    let jan_s = fx.budget.calculate_month(jan);
    let feb_s = fx.budget.calculate_month(feb);
    let mar_s = fx.budget.calculate_month(mar);

    assert_eq!(jan_s.category(fx.groceries).unwrap().available, -50_00);
    assert_eq!(jan_s.category(fx.groceries).unwrap().cash_overspending, 50_00);
    assert_eq!(
        jan_s.category(fx.dining).unwrap().credit_card_overspending,
        40_00
    );

    // Feb Groceries no longer gets $300 carryover (reset to 0): 0 + 200 - 100 = 100.
    assert_eq!(feb_s.category(fx.groceries).unwrap().carryover, 0);
    assert_eq!(feb_s.category(fx.groceries).unwrap().available, 100_00);
    // Feb Ready to Assign loses Jan's $50 cash overspending (500 - 50 = 450), not the $40 CC debt.
    assert_eq!(feb_s.prev_month_cash_overspending, 50_00);
    assert_eq!(feb_s.ready_to_assign, 450_00);
    assert_eq!(mar_s.ready_to_assign, 450_00);

    // Adding a backdated Jan paycheck restores Ready to Assign across all months.
    fx.budget
        .add_transaction(Transaction::standard(
            TransactionId(5),
            fx.checking,
            d(2027, 1, 15),
            200_00,
            "Bonus",
            TransactionCategory::ReadyToAssign,
        ))
        .unwrap();
    assert_eq!(fx.budget.calculate_month(mar).ready_to_assign, 650_00);
}

#[test]
fn split_transactions_for_cash_and_credit_card_partial_funding() {
    let mut fx = TestFixture::new();
    let jan = ym(2027, 1);

    // Paycheck split: $1000 into Ready to Assign, plus $50 reimbursement directly to Utilities.
    fx.budget
        .add_transaction(Transaction::split(
            TransactionId(1),
            fx.checking,
            d(2027, 1, 1),
            "Employer",
            vec![
                SplitLine::new(TransactionCategory::ReadyToAssign, 1000_00),
                SplitLine::new(TransactionCategory::Category(fx.utilities), 50_00),
            ],
        ))
        .unwrap();

    fx.budget.set_assigned(jan, fx.groceries, 100_00);
    fx.budget.set_assigned(jan, fx.dining, 25_00);

    // Credit card split transaction: -$80 Groceries (fully funded) and -$40 Dining ($25 funded, $15 CC overspent).
    fx.budget
        .add_transaction(Transaction::split(
            TransactionId(2),
            fx.visa,
            d(2027, 1, 12),
            "Target",
            vec![
                SplitLine::new(TransactionCategory::Category(fx.groceries), -80_00),
                SplitLine::new(TransactionCategory::Category(fx.dining), -40_00),
            ],
        ))
        .unwrap();

    let s = fx.budget.calculate_month(jan);
    assert_eq!(s.inflow_ready_to_assign, 1000_00);
    assert_eq!(s.ready_to_assign, 875_00);
    assert_eq!(s.category(fx.utilities).unwrap().available, 50_00);
    assert_eq!(s.category(fx.groceries).unwrap().available, 20_00);
    assert_eq!(s.category(fx.dining).unwrap().available, -15_00);
    assert_eq!(s.category(fx.dining).unwrap().credit_card_overspending, 15_00);

    // Visa payment bucket gets $80 (Groceries) + $25 (funded Dining) = $105.
    assert_eq!(s.credit_card_payment(fx.visa).unwrap().available, 105_00);
    assert_eq!(fx.budget.account_balance(fx.checking), 1050_00);
    assert_eq!(fx.budget.account_balance(fx.visa), -120_00);
}

#[test]
fn transfers_between_cash_accounts_and_credit_cards() {
    let mut fx = TestFixture::new();
    let jan = ym(2027, 1);
    let feb = ym(2027, 2);

    fx.budget
        .add_transaction(Transaction::standard(
            TransactionId(1),
            fx.checking,
            d(2027, 1, 1),
            1000_00,
            "Paycheck",
            TransactionCategory::ReadyToAssign,
        ))
        .unwrap();
    fx.budget.set_assigned(jan, fx.groceries, 300_00);

    // Checking -> Savings transfer ($400) and Checking -> Cash ATM withdrawal ($100).
    fx.budget
        .add_transaction(Transaction::transfer(
            TransactionId(2),
            fx.checking,
            fx.savings,
            d(2027, 1, 2),
            400_00,
        ))
        .unwrap();
    fx.budget
        .add_transaction(Transaction::transfer(
            TransactionId(3),
            fx.checking,
            fx.cash,
            d(2027, 1, 3),
            100_00,
        ))
        .unwrap();

    // Spend $200 on Visa in Groceries.
    fx.budget
        .add_transaction(Transaction::standard(
            TransactionId(4),
            fx.visa,
            d(2027, 1, 10),
            -200_00,
            "Market",
            TransactionCategory::Category(fx.groceries),
        ))
        .unwrap();

    // Pay $120 from Checking -> Visa (recorded from Checking side).
    fx.budget
        .add_transaction(Transaction::transfer(
            TransactionId(5),
            fx.checking,
            fx.visa,
            d(2027, 1, 20),
            120_00,
        ))
        .unwrap();

    // Pay remaining $80 recorded from Visa side (+80 on Visa, to_account_id: Checking) in Feb.
    fx.budget
        .add_transaction(Transaction {
            id: TransactionId(6),
            account_id: fx.visa,
            date: d(2027, 2, 5),
            amount: 80_00,
            payee: "Payment from Checking".to_string(),
            memo: None,
            cleared: true,
            kind: TransactionKind::Transfer {
                to_account_id: fx.checking,
            },
        })
        .unwrap();

    // Balance transfer between two credit cards ($50 from Amex to Visa) in Feb.
    fx.budget
        .add_transaction(Transaction::transfer(
            TransactionId(7),
            fx.amex,
            fx.visa,
            d(2027, 2, 10),
            50_00,
        ))
        .unwrap();

    // Verify self-transfer is rejected.
    assert_eq!(
        fx.budget.add_transaction(Transaction::transfer(
            TransactionId(8),
            fx.checking,
            fx.checking,
            d(2027, 2, 11),
            10_00,
        )),
        Err(TransactionError::SelfTransfer {
            account_id: fx.checking,
        })
    );

    // Check historical balances through Jan vs final balances.
    assert_eq!(fx.budget.account_balance_through(fx.checking, jan), 380_00);
    assert_eq!(fx.budget.account_balance_through(fx.savings, jan), 400_00);
    assert_eq!(fx.budget.account_balance_through(fx.cash, jan), 100_00);
    assert_eq!(fx.budget.account_balance_through(fx.visa, jan), -80_00);

    assert_eq!(fx.budget.account_balance(fx.checking), 300_00);
    assert_eq!(fx.budget.account_balance(fx.visa), 50_00);
    assert_eq!(fx.budget.account_balance(fx.amex), -50_00);

    let jan_s = fx.budget.calculate_month(jan);
    let feb_s = fx.budget.calculate_month(feb);

    // Cash transfers did not affect RTA ($1000 - $300 = $700).
    assert_eq!(jan_s.ready_to_assign, 700_00);
    assert_eq!(feb_s.ready_to_assign, 700_00);

    // Visa payment bucket: Jan had +200 budgeted - 120 paid = 80; Feb paid remaining 80 -> 0.
    // Amex <-> Visa balance transfer did not change either CC payment bucket.
    assert_eq!(jan_s.credit_card_payment(fx.visa).unwrap().available, 80_00);
    assert_eq!(feb_s.credit_card_payment(fx.visa).unwrap().available, 0);
    assert_eq!(feb_s.credit_card_payment(fx.amex).unwrap().available, 0);
}

#[test]
fn mixed_overspending_with_both_cash_and_credit_shortfalls() {
    let mut fx = TestFixture::new();
    let jan = ym(2027, 1);
    let feb = ym(2027, 2);

    fx.budget
        .add_transaction(Transaction::standard(
            TransactionId(1),
            fx.checking,
            d(2027, 1, 1),
            500_00,
            "Paycheck",
            TransactionCategory::ReadyToAssign,
        ))
        .unwrap();
    fx.budget.set_assigned(jan, fx.groceries, 100_00);

    // Spend $120 cash AND $30 credit card against $100 assigned -> -$50 available:
    // $20 cash overspending + $30 credit card overspending, $0 moved to Visa payment.
    fx.budget
        .add_transaction(Transaction::standard(
            TransactionId(2),
            fx.checking,
            d(2027, 1, 5),
            -120_00,
            "Market",
            TransactionCategory::Category(fx.groceries),
        ))
        .unwrap();
    fx.budget
        .add_transaction(Transaction::standard(
            TransactionId(3),
            fx.visa,
            d(2027, 1, 8),
            -30_00,
            "Bakery",
            TransactionCategory::Category(fx.groceries),
        ))
        .unwrap();

    let jan_s = fx.budget.calculate_month(jan);
    let jan_g = jan_s.category(fx.groceries).unwrap();
    assert_eq!(jan_g.available, -50_00);
    assert_eq!(jan_g.cash_overspending, 20_00);
    assert_eq!(jan_g.credit_card_overspending, 30_00);
    assert_eq!(jan_s.credit_card_payment(fx.visa).unwrap().available, 0);

    let feb_s = fx.budget.calculate_month(feb);
    // Only the $20 cash overspending is deducted from Feb Ready to Assign ($400 - $20 = $380).
    assert_eq!(feb_s.prev_month_cash_overspending, 20_00);
    assert_eq!(feb_s.ready_to_assign, 380_00);
    assert_eq!(feb_s.category(fx.groceries).unwrap().carryover, 0);
}

#[test]
fn multiple_credit_cards_in_same_category_allocate_funding_chronologically() {
    let mut fx = TestFixture::new();
    let jan = ym(2027, 1);

    fx.budget
        .add_transaction(Transaction::standard(
            TransactionId(1),
            fx.checking,
            d(2027, 1, 1),
            500_00,
            "Paycheck",
            TransactionCategory::ReadyToAssign,
        ))
        .unwrap();
    fx.budget.set_assigned(jan, fx.dining, 50_00);

    // Earlier charge on Visa ($40) is fully funded; later charge on Amex ($40) is $10 funded, $30 unfunded.
    fx.budget
        .add_transaction(Transaction::standard(
            TransactionId(2),
            fx.visa,
            d(2027, 1, 5),
            -40_00,
            "Lunch",
            TransactionCategory::Category(fx.dining),
        ))
        .unwrap();
    fx.budget
        .add_transaction(Transaction::standard(
            TransactionId(3),
            fx.amex,
            d(2027, 1, 10),
            -40_00,
            "Dinner",
            TransactionCategory::Category(fx.dining),
        ))
        .unwrap();

    let s = fx.budget.calculate_month(jan);
    assert_eq!(s.category(fx.dining).unwrap().available, -30_00);
    assert_eq!(
        s.category(fx.dining).unwrap().credit_card_overspending,
        30_00
    );
    assert_eq!(s.credit_card_payment(fx.visa).unwrap().available, 40_00);
    assert_eq!(s.credit_card_payment(fx.amex).unwrap().available, 10_00);
}

#[test]
fn credit_card_refund_reduces_payment_bucket_and_restores_category() {
    let mut fx = TestFixture::new();
    let jan = ym(2027, 1);

    fx.budget
        .add_transaction(Transaction::standard(
            TransactionId(1),
            fx.checking,
            d(2027, 1, 1),
            500_00,
            "Paycheck",
            TransactionCategory::ReadyToAssign,
        ))
        .unwrap();
    fx.budget.set_assigned(jan, fx.groceries, 100_00);

    fx.budget
        .add_transaction(Transaction::standard(
            TransactionId(2),
            fx.visa,
            d(2027, 1, 5),
            -60_00,
            "Store",
            TransactionCategory::Category(fx.groceries),
        ))
        .unwrap();
    fx.budget
        .add_transaction(Transaction::standard(
            TransactionId(3),
            fx.visa,
            d(2027, 1, 7),
            20_00,
            "Store Refund",
            TransactionCategory::Category(fx.groceries),
        ))
        .unwrap();

    let s = fx.budget.calculate_month(jan);
    assert_eq!(s.category(fx.groceries).unwrap().activity, -40_00);
    assert_eq!(s.category(fx.groceries).unwrap().available, 60_00);
    assert_eq!(s.credit_card_payment(fx.visa).unwrap().available, 40_00);
}

#[test]
fn moving_across_year_boundaries_empty_months_and_future_assignments() {
    let mut fx = TestFixture::new();
    let nov = ym(2026, 11);
    let dec = ym(2026, 12);
    let jan = ym(2027, 1);
    let feb = ym(2027, 2);
    let mar = ym(2027, 3);

    fx.budget
        .add_transaction(Transaction::standard(
            TransactionId(1),
            fx.checking,
            d(2026, 12, 1),
            1000_00,
            "Dec Paycheck",
            TransactionCategory::ReadyToAssign,
        ))
        .unwrap();
    fx.budget.set_assigned(dec, fx.groceries, 400_00);
    fx.budget
        .add_transaction(Transaction::standard(
            TransactionId(2),
            fx.checking,
            d(2026, 12, 15),
            -150_00,
            "Market",
            TransactionCategory::Category(fx.groceries),
        ))
        .unwrap();

    // Skip Jan completely (empty gap month), then assign in Feb and unassign in Mar.
    fx.budget.set_assigned(feb, fx.groceries, 200_00);
    // Unassign $100 from Groceries in Mar (moves $100 from carryover back to Ready to Assign).
    fx.budget.set_assigned(mar, fx.groceries, -100_00);

    // Querying a reversed range returns empty.
    assert!(fx.budget.calculate_months(mar, dec).is_empty());

    let summaries = fx.budget.calculate_months(nov, mar);
    assert_eq!(summaries.len(), 5);

    // Nov (before first transaction): RTA is 0, category available is 0.
    assert_eq!(summaries[0].month, nov);
    assert_eq!(summaries[0].ready_to_assign, 0);
    assert_eq!(summaries[0].category(fx.groceries).unwrap().available, 0);

    // Dec: raw RTA = 600, Feb assigns 200 (raw RTA = 400), Mar unassigns 100 (raw RTA = 500).
    // Suffix-min caps Dec and Jan RTA at 400 so Feb's assignment isn't double-counted.
    assert_eq!(summaries[1].month, dec);
    assert_eq!(summaries[1].ready_to_assign, 400_00);
    assert_eq!(
        summaries[1].category(fx.groceries).unwrap().available,
        250_00
    );

    // Jan (empty gap month): carryover of 250 flows through untouched.
    assert_eq!(summaries[2].month, jan);
    assert_eq!(summaries[2].ready_to_assign, 400_00);
    assert_eq!(
        summaries[2].category(fx.groceries).unwrap().carryover,
        250_00
    );
    assert_eq!(
        summaries[2].category(fx.groceries).unwrap().available,
        250_00
    );

    // Feb: 250 carryover + 200 assigned = 450 available, RTA = 400.
    assert_eq!(summaries[3].month, feb);
    assert_eq!(summaries[3].ready_to_assign, 400_00);
    assert_eq!(
        summaries[3].category(fx.groceries).unwrap().available,
        450_00
    );

    // Mar: 450 carryover - 100 unassigned = 350 available, RTA = 500.
    assert_eq!(summaries[4].month, mar);
    assert_eq!(summaries[4].ready_to_assign, 500_00);
    assert_eq!(
        summaries[4].category(fx.groceries).unwrap().available,
        350_00
    );
}

#[test]
fn accounting_invariant_holds_across_complex_multi_month_budget() {
    let mut fx = TestFixture::new();
    let jan = ym(2027, 1);
    let feb = ym(2027, 2);
    let mar = ym(2027, 3);

    // Month 1: Income, transfers, funded CC spending, cash overspending, CC overspending.
    fx.budget
        .add_transaction(Transaction::standard(
            TransactionId(1),
            fx.checking,
            d(2027, 1, 1),
            2500_00,
            "Paycheck",
            TransactionCategory::ReadyToAssign,
        ))
        .unwrap();
    fx.budget
        .add_transaction(Transaction::transfer(
            TransactionId(2),
            fx.checking,
            fx.savings,
            d(2027, 1, 3),
            500_00,
        ))
        .unwrap();
    fx.budget.set_assigned(jan, fx.groceries, 400_00);
    fx.budget.set_assigned(jan, fx.dining, 100_00);
    fx.budget.set_assigned(jan, fx.utilities, 200_00);

    // Cash overspending in Utilities (-$235 vs $200 assigned).
    fx.budget
        .add_transaction(Transaction::standard(
            TransactionId(3),
            fx.checking,
            d(2027, 1, 10),
            -235_00,
            "Electric Co",
            TransactionCategory::Category(fx.utilities),
        ))
        .unwrap();
    // Mixed cash + CC in Groceries ($150 cash, $300 Visa -> $50 CC overspending).
    fx.budget
        .add_transaction(Transaction::standard(
            TransactionId(4),
            fx.cash,
            d(2027, 1, 12),
            -150_00,
            "Farmers Market",
            TransactionCategory::Category(fx.groceries),
        ))
        .unwrap();
    fx.budget
        .add_transaction(Transaction::standard(
            TransactionId(5),
            fx.visa,
            d(2027, 1, 14),
            -300_00,
            "Supermarket",
            TransactionCategory::Category(fx.groceries),
        ))
        .unwrap();
    // Split on Amex.
    fx.budget
        .add_transaction(Transaction::split(
            TransactionId(6),
            fx.amex,
            d(2027, 1, 20),
            "Cafe & Shop",
            vec![
                SplitLine::new(TransactionCategory::Category(fx.dining), -60_00),
                SplitLine::new(TransactionCategory::Category(fx.groceries), -20_00),
            ],
        ))
        .unwrap();

    // Month 2: Pay Visa (overpaying slightly), assign to cover debt, refund on Amex.
    fx.budget
        .add_transaction(Transaction::transfer(
            TransactionId(7),
            fx.checking,
            fx.visa,
            d(2027, 2, 5),
            300_00,
        ))
        .unwrap();
    fx.budget.set_credit_card_assigned(feb, fx.visa, 50_00);
    fx.budget
        .add_transaction(Transaction::standard(
            TransactionId(8),
            fx.amex,
            d(2027, 2, 10),
            15_00,
            "Cafe Refund",
            TransactionCategory::Category(fx.dining),
        ))
        .unwrap();

    // Month 3: New income, unassign some Dining, pay Amex.
    fx.budget
        .add_transaction(Transaction::standard(
            TransactionId(9),
            fx.checking,
            d(2027, 3, 1),
            1200_00,
            "Paycheck",
            TransactionCategory::ReadyToAssign,
        ))
        .unwrap();
    fx.budget.set_assigned(mar, fx.dining, -20_00);
    fx.budget
        .add_transaction(Transaction::transfer(
            TransactionId(10),
            fx.checking,
            fx.amex,
            d(2027, 3, 15),
            45_00,
        ))
        .unwrap();

    // Verify the fundamental zero-based budgeting invariant at the end of the timeline:
    // Total Cash Account Balances
    //   == Ready to Assign
    //    + sum(max(0, category.available))
    //    + sum(cc_payment.available)
    //    - total_cash_overspending
    let mar_s = fx.budget.calculate_month(mar);
    let positive_cat_available: Cents = mar_s
        .categories
        .values()
        .map(|c| c.available.max(0))
        .sum();
    let cc_payment_available: Cents = mar_s
        .credit_card_payments
        .values()
        .map(|cc| cc.available)
        .sum();

    assert_eq!(
        fx.total_cash_balance(),
        mar_s.ready_to_assign
            + positive_cat_available
            + cc_payment_available
            - mar_s.total_cash_overspending
    );
}
