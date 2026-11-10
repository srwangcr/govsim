//! Núcleo agnóstico de país. No conoce IRPF, CCSS, IVA ni ninguna figura
//! legal concreta: solo interpreta estructuras declarativas versionadas.

pub mod country;
pub mod error;
pub mod expr;
pub mod hash;
pub mod macro_state;
pub mod money;
pub mod policy;
pub mod tax;
pub mod validate;

pub use country::{
    CanonicalIndicator, CountryIdentity, CountryProfile, DataTransform, FiscalAnchors, Frequency,
    IndicatorBinding, StructuralParameters, Unit,
};
pub use error::{DomainError, DomainResult};
pub use expr::{EvalContext, Expr};
pub use hash::{config_fingerprint, fnv1a64};
pub use macro_state::{
    DataProvenance, EmploymentStatus, ExternalState, HouseholdCohort, LaborState, MacroState,
    OutputState, Period, PopulationState, PriceState, PublicFinanceState, SectorState,
};
pub use money::{Money, Rate, RoundingMode};
pub use policy::{
    FiscalRule, HiringSubsidy, LaborPolicy, PolicyAxis, PolicyMetadata, PolicyPackage,
    SpendingLine, TransferAmount, TransferComputation, TransferProgram, UnemploymentBenefit,
};
pub use tax::{
    progressive_tax, Bracket, ConsumptionTaxRate, ContributionComponent, ContributionComputation,
    ContributionScheme, Credit, CreditRule, Deduction, DeductionRule, TaxBaseDefinition,
    TaxComputation, TaxContext, TaxKind, TaxSchedule, TaxSystem,
};
pub use validate::Validate;

pub const SCHEMA_VERSION: &str = "1.0.0";
