//! Future seam: `qualia-econ` (`financial_modeling` + `computational_economics`).

pub mod accounting_and_forensic;
pub mod asset_pricing_and_derivatives;
#[cfg(not(target_arch = "wasm32"))]
mod black_scholes;
pub mod econometrics_and_time_series;
#[cfg(not(target_arch = "wasm32"))]
mod finance_ext;
pub mod game_theory_and_mechanism;
#[cfg(not(target_arch = "wasm32"))]
mod gbm_var;
pub mod macro_and_public_finance;
#[cfg(not(target_arch = "wasm32"))]
mod portfolio;
pub mod welfare_labor_and_environmental;

pub use accounting_and_forensic::*;
pub use asset_pricing_and_derivatives::*;
#[cfg(not(target_arch = "wasm32"))]
pub use black_scholes::price as black_scholes;
pub use econometrics_and_time_series::*;
#[cfg(not(target_arch = "wasm32"))]
pub use finance_ext::{convert_currency, ledger_balance, multisig_check};
pub use game_theory_and_mechanism::*;
#[cfg(not(target_arch = "wasm32"))]
pub use gbm_var::simulate as gbm_var;
pub use macro_and_public_finance::*;
#[cfg(not(target_arch = "wasm32"))]
pub use portfolio::risk as portfolio_risk;
pub use welfare_labor_and_environmental::*;

/// Re-export namespace preserving `econ::computational_economics::*` and `econ::econ::*` callers.
pub mod computational_economics {
    pub use super::accounting_and_forensic::*;
    pub use super::asset_pricing_and_derivatives::*;
    pub use super::econometrics_and_time_series::*;
    pub use super::game_theory_and_mechanism::*;
    pub use super::macro_and_public_finance::*;
    pub use super::welfare_labor_and_environmental::*;
}

pub use computational_economics as econ;

#[cfg(target_arch = "wasm32")]
/// VibeScript seam: Black-Scholes.
pub fn black_scholes(
    _args: &vibe::Value,
    span: vibe::Span,
) -> Result<vibe::Value, vibe::Diagnostic> {
    Err(super::args::need_scientific(span, "FinancialModeling"))
}

#[cfg(target_arch = "wasm32")]
/// VibeScript seam: portfolio risk.
pub fn portfolio_risk(
    args: &vibe::Value,
    span: vibe::Span,
) -> Result<vibe::Value, vibe::Diagnostic> {
    black_scholes(args, span)
}

#[cfg(target_arch = "wasm32")]
/// VibeScript seam: GBM VaR.
pub fn gbm_var(args: &vibe::Value, span: vibe::Span) -> Result<vibe::Value, vibe::Diagnostic> {
    black_scholes(args, span)
}

#[cfg(target_arch = "wasm32")]
/// VibeScript seam: currency conversion.
pub fn convert_currency(
    _args: &vibe::Value,
    span: vibe::Span,
) -> Result<vibe::Value, vibe::Diagnostic> {
    Err(super::args::need_scientific(
        span,
        "Finance.convert_currency",
    ))
}

#[cfg(target_arch = "wasm32")]
/// VibeScript seam: multisig check.
pub fn multisig_check(
    _args: &vibe::Value,
    span: vibe::Span,
) -> Result<vibe::Value, vibe::Diagnostic> {
    Err(super::args::need_scientific(span, "Finance.multisig_check"))
}

#[cfg(target_arch = "wasm32")]
/// VibeScript seam: ledger balance.
pub fn ledger_balance(
    _args: &vibe::Value,
    span: vibe::Span,
) -> Result<vibe::Value, vibe::Diagnostic> {
    Err(super::args::need_scientific(span, "Finance.ledger_balance"))
}
