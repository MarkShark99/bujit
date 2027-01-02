//! JSON-serializable data transfer objects bridging `budget-core` and TypeScript.

use std::collections::BTreeMap;

use budget_core::{
    Account, AccountId, AccountType, Budget, Category, CategoryGroup, CategoryGroupId, CategoryId,
    CategoryMonthSummary, Cents, CreditCardPaymentSummary, Date, MonthSummary, MonthlyBudget,
    SplitLine, Transaction, TransactionCategory, TransactionId, TransactionKind, YearMonth,
};
use serde::{Deserialize, Serialize};

/// Parses a `"YYYY-MM"` string into a validated [`YearMonth`].
pub fn parse_year_month(value: &str) -> Result<YearMonth, String> {
    let mut parts = value.split('-');
    let year_str = parts
        .next()
        .ok_or_else(|| format!("invalid month '{value}': expected YYYY-MM"))?;
    let month_str = parts
        .next()
        .ok_or_else(|| format!("invalid month '{value}': expected YYYY-MM"))?;
    if parts.next().is_some() {
        return Err(format!("invalid month '{value}': expected YYYY-MM"));
    }

    let year: i32 = year_str
        .parse()
        .map_err(|_| format!("invalid year in month '{value}'"))?;
    let month: u8 = month_str
        .parse()
        .map_err(|_| format!("invalid month number in '{value}'"))?;

    YearMonth::new(year, month)
        .ok_or_else(|| format!("month out of range in '{value}': expected 01..=12"))
}

/// Parses a `"YYYY-MM-DD"` string into a validated [`Date`].
pub fn parse_date(value: &str) -> Result<Date, String> {
    let mut parts = value.split('-');
    let year_str = parts
        .next()
        .ok_or_else(|| format!("invalid date '{value}': expected YYYY-MM-DD"))?;
    let month_str = parts
        .next()
        .ok_or_else(|| format!("invalid date '{value}': expected YYYY-MM-DD"))?;
    let day_str = parts
        .next()
        .ok_or_else(|| format!("invalid date '{value}': expected YYYY-MM-DD"))?;
    if parts.next().is_some() {
        return Err(format!("invalid date '{value}': expected YYYY-MM-DD"));
    }

    let year: i32 = year_str
        .parse()
        .map_err(|_| format!("invalid year in date '{value}'"))?;
    let month: u8 = month_str
        .parse()
        .map_err(|_| format!("invalid month in date '{value}'"))?;
    let day: u8 = day_str
        .parse()
        .map_err(|_| format!("invalid day in date '{value}'"))?;

    Date::new(year, month, day).ok_or_else(|| format!("calendar date out of range: '{value}'"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AccountTypeDto {
    Checking,
    Savings,
    CreditCard,
    Cash,
}

impl From<AccountType> for AccountTypeDto {
    fn from(value: AccountType) -> Self {
        match value {
            AccountType::Checking => Self::Checking,
            AccountType::Savings => Self::Savings,
            AccountType::CreditCard => Self::CreditCard,
            AccountType::Cash => Self::Cash,
        }
    }
}

impl From<AccountTypeDto> for AccountType {
    fn from(value: AccountTypeDto) -> Self {
        match value {
            AccountTypeDto::Checking => Self::Checking,
            AccountTypeDto::Savings => Self::Savings,
            AccountTypeDto::CreditCard => Self::CreditCard,
            AccountTypeDto::Cash => Self::Cash,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountDto {
    pub id: u64,
    pub name: String,
    pub account_type: AccountTypeDto,
    #[serde(default)]
    pub closed: bool,
}

impl From<&Account> for AccountDto {
    fn from(acc: &Account) -> Self {
        Self {
            id: acc.id.0,
            name: acc.name.clone(),
            account_type: acc.account_type.into(),
            closed: acc.closed,
        }
    }
}

impl From<AccountDto> for Account {
    fn from(dto: AccountDto) -> Self {
        Self {
            id: AccountId(dto.id),
            name: dto.name,
            account_type: dto.account_type.into(),
            closed: dto.closed,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryGroupDto {
    pub id: u64,
    pub name: String,
    #[serde(default)]
    pub sort_order: i32,
}

impl From<&CategoryGroup> for CategoryGroupDto {
    fn from(group: &CategoryGroup) -> Self {
        Self {
            id: group.id.0,
            name: group.name.clone(),
            sort_order: group.sort_order,
        }
    }
}

impl From<CategoryGroupDto> for CategoryGroup {
    fn from(dto: CategoryGroupDto) -> Self {
        Self {
            id: CategoryGroupId(dto.id),
            name: dto.name,
            sort_order: dto.sort_order,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryDto {
    pub id: u64,
    pub group_id: u64,
    pub name: String,
    #[serde(default)]
    pub sort_order: i32,
    #[serde(default)]
    pub hidden: bool,
}

impl From<&Category> for CategoryDto {
    fn from(cat: &Category) -> Self {
        Self {
            id: cat.id.0,
            group_id: cat.group_id.0,
            name: cat.name.clone(),
            sort_order: cat.sort_order,
            hidden: cat.hidden,
        }
    }
}

impl From<CategoryDto> for Category {
    fn from(dto: CategoryDto) -> Self {
        Self {
            id: CategoryId(dto.id),
            group_id: CategoryGroupId(dto.group_id),
            name: dto.name,
            sort_order: dto.sort_order,
            hidden: dto.hidden,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonthlyBudgetDto {
    pub month: String,
    #[serde(default)]
    pub assigned: BTreeMap<String, Cents>,
    #[serde(default)]
    pub credit_card_assigned: BTreeMap<String, Cents>,
}

impl From<&MonthlyBudget> for MonthlyBudgetDto {
    fn from(mb: &MonthlyBudget) -> Self {
        Self {
            month: mb.month.to_string(),
            assigned: mb
                .assigned
                .iter()
                .map(|(id, &amount)| (id.0.to_string(), amount))
                .collect(),
            credit_card_assigned: mb
                .credit_card_assigned
                .iter()
                .map(|(id, &amount)| (id.0.to_string(), amount))
                .collect(),
        }
    }
}

impl TryFrom<MonthlyBudgetDto> for MonthlyBudget {
    type Error = String;

    fn try_from(dto: MonthlyBudgetDto) -> Result<Self, Self::Error> {
        let month = parse_year_month(&dto.month)?;
        let mut mb = MonthlyBudget::new(month);

        for (id_str, amount) in dto.assigned {
            let id: u64 = id_str
                .parse()
                .map_err(|_| format!("invalid category id '{id_str}' in monthly budget"))?;
            mb.set_assigned(CategoryId(id), amount);
        }

        for (id_str, amount) in dto.credit_card_assigned {
            let id: u64 = id_str
                .parse()
                .map_err(|_| format!("invalid account id '{id_str}' in monthly budget"))?;
            mb.set_credit_card_assigned(AccountId(id), amount);
        }

        Ok(mb)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum TransactionCategoryDto {
    ReadyToAssign,
    #[serde(rename_all = "camelCase")]
    Category {
        category_id: u64,
    },
}

impl From<TransactionCategory> for TransactionCategoryDto {
    fn from(cat: TransactionCategory) -> Self {
        match cat {
            TransactionCategory::ReadyToAssign => Self::ReadyToAssign,
            TransactionCategory::Category(id) => Self::Category { category_id: id.0 },
        }
    }
}

impl From<TransactionCategoryDto> for TransactionCategory {
    fn from(dto: TransactionCategoryDto) -> Self {
        match dto {
            TransactionCategoryDto::ReadyToAssign => Self::ReadyToAssign,
            TransactionCategoryDto::Category { category_id } => {
                Self::Category(CategoryId(category_id))
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SplitLineDto {
    pub category: TransactionCategoryDto,
    pub amount: Cents,
    #[serde(default)]
    pub memo: Option<String>,
}

impl From<&SplitLine> for SplitLineDto {
    fn from(line: &SplitLine) -> Self {
        Self {
            category: line.category.into(),
            amount: line.amount,
            memo: line.memo.clone(),
        }
    }
}

impl From<SplitLineDto> for SplitLine {
    fn from(dto: SplitLineDto) -> Self {
        Self {
            category: dto.category.into(),
            amount: dto.amount,
            memo: dto.memo,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum TransactionKindDto {
    Standard {
        category: TransactionCategoryDto,
    },
    Split {
        lines: Vec<SplitLineDto>,
    },
    #[serde(rename_all = "camelCase")]
    Transfer {
        to_account_id: u64,
    },
}

impl From<&TransactionKind> for TransactionKindDto {
    fn from(kind: &TransactionKind) -> Self {
        match kind {
            TransactionKind::Standard { category } => Self::Standard {
                category: (*category).into(),
            },
            TransactionKind::Split(lines) => Self::Split {
                lines: lines.iter().map(SplitLineDto::from).collect(),
            },
            TransactionKind::Transfer { to_account_id } => Self::Transfer {
                to_account_id: to_account_id.0,
            },
        }
    }
}

impl From<TransactionKindDto> for TransactionKind {
    fn from(dto: TransactionKindDto) -> Self {
        match dto {
            TransactionKindDto::Standard { category } => Self::Standard {
                category: category.into(),
            },
            TransactionKindDto::Split { lines } => {
                Self::Split(lines.into_iter().map(SplitLine::from).collect())
            }
            TransactionKindDto::Transfer { to_account_id } => Self::Transfer {
                to_account_id: AccountId(to_account_id),
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransactionDto {
    pub id: u64,
    pub account_id: u64,
    pub date: String,
    pub amount: Cents,
    #[serde(default)]
    pub payee: String,
    #[serde(default)]
    pub memo: Option<String>,
    #[serde(default)]
    pub cleared: bool,
    pub kind: TransactionKindDto,
}

impl From<&Transaction> for TransactionDto {
    fn from(tx: &Transaction) -> Self {
        Self {
            id: tx.id.0,
            account_id: tx.account_id.0,
            date: tx.date.to_string(),
            amount: tx.amount,
            payee: tx.payee.clone(),
            memo: tx.memo.clone(),
            cleared: tx.cleared,
            kind: (&tx.kind).into(),
        }
    }
}

impl TryFrom<TransactionDto> for Transaction {
    type Error = String;

    fn try_from(dto: TransactionDto) -> Result<Self, Self::Error> {
        let date = parse_date(&dto.date)?;
        let tx = Self {
            id: TransactionId(dto.id),
            account_id: AccountId(dto.account_id),
            date,
            amount: dto.amount,
            payee: dto.payee,
            memo: dto.memo,
            cleared: dto.cleared,
            kind: dto.kind.into(),
        };
        tx.validate().map_err(|err| err.to_string())?;
        Ok(tx)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BudgetSnapshotDto {
    #[serde(default)]
    pub accounts: Vec<AccountDto>,
    #[serde(default)]
    pub category_groups: Vec<CategoryGroupDto>,
    #[serde(default)]
    pub categories: Vec<CategoryDto>,
    #[serde(default)]
    pub monthly_budgets: Vec<MonthlyBudgetDto>,
    #[serde(default)]
    pub transactions: Vec<TransactionDto>,
}

impl From<&Budget> for BudgetSnapshotDto {
    fn from(budget: &Budget) -> Self {
        Self {
            accounts: budget.accounts.values().map(AccountDto::from).collect(),
            category_groups: budget
                .category_groups
                .values()
                .map(CategoryGroupDto::from)
                .collect(),
            categories: budget.categories.values().map(CategoryDto::from).collect(),
            monthly_budgets: budget
                .monthly_budgets
                .values()
                .map(MonthlyBudgetDto::from)
                .collect(),
            transactions: budget.transactions.iter().map(TransactionDto::from).collect(),
        }
    }
}

impl TryFrom<BudgetSnapshotDto> for Budget {
    type Error = String;

    fn try_from(dto: BudgetSnapshotDto) -> Result<Self, Self::Error> {
        let mut budget = Budget::new();
        for account in dto.accounts {
            budget.add_account(account.into());
        }
        for group in dto.category_groups {
            budget.add_category_group(group.into());
        }
        for category in dto.categories {
            budget.add_category(category.into());
        }
        for mb_dto in dto.monthly_budgets {
            let mb = MonthlyBudget::try_from(mb_dto)?;
            budget.monthly_budgets.insert(mb.month, mb);
        }
        for tx_dto in dto.transactions {
            let tx = Transaction::try_from(tx_dto)?;
            budget.add_transaction(tx).map_err(|err| err.to_string())?;
        }
        Ok(budget)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryMonthSummaryDto {
    pub category_id: u64,
    pub carryover: Cents,
    pub assigned: Cents,
    pub activity: Cents,
    pub available: Cents,
    pub cash_overspending: Cents,
    pub credit_card_overspending: Cents,
}

impl From<&CategoryMonthSummary> for CategoryMonthSummaryDto {
    fn from(s: &CategoryMonthSummary) -> Self {
        Self {
            category_id: s.category_id.0,
            carryover: s.carryover,
            assigned: s.assigned,
            activity: s.activity,
            available: s.available,
            cash_overspending: s.cash_overspending,
            credit_card_overspending: s.credit_card_overspending,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreditCardPaymentSummaryDto {
    pub account_id: u64,
    pub carryover: Cents,
    pub assigned: Cents,
    pub budgeted_spending: Cents,
    pub payments: Cents,
    pub available: Cents,
}

impl From<&CreditCardPaymentSummary> for CreditCardPaymentSummaryDto {
    fn from(s: &CreditCardPaymentSummary) -> Self {
        Self {
            account_id: s.account_id.0,
            carryover: s.carryover,
            assigned: s.assigned,
            budgeted_spending: s.budgeted_spending,
            payments: s.payments,
            available: s.available,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonthSummaryDto {
    pub month: String,
    pub ready_to_assign: Cents,
    pub inflow_ready_to_assign: Cents,
    pub prev_month_cash_overspending: Cents,
    pub total_assigned: Cents,
    pub total_activity: Cents,
    pub total_available: Cents,
    pub total_cash_overspending: Cents,
    pub total_credit_card_overspending: Cents,
    pub categories: Vec<CategoryMonthSummaryDto>,
    pub credit_card_payments: Vec<CreditCardPaymentSummaryDto>,
}

impl From<&MonthSummary> for MonthSummaryDto {
    fn from(s: &MonthSummary) -> Self {
        Self {
            month: s.month.to_string(),
            ready_to_assign: s.ready_to_assign,
            inflow_ready_to_assign: s.inflow_ready_to_assign,
            prev_month_cash_overspending: s.prev_month_cash_overspending,
            total_assigned: s.total_assigned,
            total_activity: s.total_activity,
            total_available: s.total_available,
            total_cash_overspending: s.total_cash_overspending,
            total_credit_card_overspending: s.total_credit_card_overspending,
            categories: s
                .categories
                .values()
                .map(CategoryMonthSummaryDto::from)
                .collect(),
            credit_card_payments: s
                .credit_card_payments
                .values()
                .map(CreditCardPaymentSummaryDto::from)
                .collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountBalanceDto {
    pub account_id: u64,
    pub name: String,
    pub account_type: AccountTypeDto,
    pub closed: bool,
    pub balance: Cents,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransactionFilterDto {
    #[serde(default)]
    pub query: Option<String>,
    #[serde(default)]
    pub account_id: Option<u64>,
    #[serde(default)]
    pub category_id: Option<u64>,
    #[serde(default)]
    pub limit: Option<usize>,
}
