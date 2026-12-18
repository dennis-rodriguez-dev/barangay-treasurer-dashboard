//! The feature registry, editions and entitlements (M1-07, decision 0007).
//!
//! Every feature the app has is a [`Feature`], fixed in code like
//! [`Permission`](crate::Permission), so a typo cannot compile. The 18
//! approved version 1.0 requirements are the registry. All of them are in
//! the **Standard** edition, and none of them can be switched off locally.
//!
//! - **Platform** features (100% Offline App Support, Local Password
//!   Security, License Key Activation) are not something a user opens. They
//!   are always on, even if the license cannot be read, so the app never
//!   leaves the user at a dead screen.
//! - **Core** features are on whenever the license includes them.
//! - **Optional** features are on only if the license includes them *and*
//!   the local switch (`feature_config`) turns them on. A switch can never
//!   turn on a feature the license lacks. Version 1.0 has no optional
//!   feature; debug builds and tests have one test feature,
//!   [`Feature::TestSampleFeature`], which release builds do not contain.

use std::collections::BTreeSet;
use std::fmt;

/// What kind of feature it is, which decides how it is turned on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeatureKind {
    /// Always on: part of how the app runs, not something a user opens.
    Platform,
    /// On whenever the license includes it. Cannot be switched off locally.
    Core,
    /// On only if the license includes it and the local switch is on.
    Optional,
}

/// A feature key, `module.feature`. One per approved version 1.0
/// requirement, plus a test feature in debug builds only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Feature {
    /// Real-Time Dashboard Overview.
    DashboardOverview,
    /// Collections and Official Receipt Recording.
    CollectionsReceipts,
    /// Automatic Cashbook Computation.
    CashbookComputation,
    /// Disbursement Monitoring.
    DisbursementsMonitoring,
    /// Bank Records and Reconciliation.
    BankReconciliation,
    /// Budget Monitoring.
    BudgetMonitoring,
    /// Financial Reports.
    FinancialReports,
    /// Dynamic Fund Monitoring.
    FundsMonitoring,
    /// Inventory and Property Management.
    PropertyInventory,
    /// Suppliers Directory.
    SuppliersDirectory,
    /// 100% Offline App Support.
    OfflineSupport,
    /// Backup and Restore.
    BackupRestore,
    /// Excel Export (.xlsx).
    ExcelExport,
    /// Guided User Tour.
    GuidedUserTour,
    /// Built-in User Manual.
    UserManual,
    /// License Key Activation.
    LicenseActivation,
    /// Local Password Security.
    LocalPasswordSecurity,
    /// Smart Update System.
    SmartUpdate,
    /// A switchable feature used only to test the local switch and the
    /// command guard. Compiled into debug builds and tests only, so a
    /// release build never contains it.
    #[cfg(debug_assertions)]
    TestSampleFeature,
}

/// The 18 approved version 1.0 requirements, in the order of the README.
pub const VERSION_1_FEATURES: [Feature; 18] = [
    Feature::DashboardOverview,
    Feature::CollectionsReceipts,
    Feature::CashbookComputation,
    Feature::DisbursementsMonitoring,
    Feature::BankReconciliation,
    Feature::BudgetMonitoring,
    Feature::FinancialReports,
    Feature::FundsMonitoring,
    Feature::PropertyInventory,
    Feature::SuppliersDirectory,
    Feature::OfflineSupport,
    Feature::BackupRestore,
    Feature::ExcelExport,
    Feature::GuidedUserTour,
    Feature::UserManual,
    Feature::LicenseActivation,
    Feature::LocalPasswordSecurity,
    Feature::SmartUpdate,
];

impl Feature {
    /// Every feature in this build, in display order. Release builds hold
    /// the 18 version 1.0 features only.
    pub const ALL: &'static [Feature] = &[
        Feature::DashboardOverview,
        Feature::CollectionsReceipts,
        Feature::CashbookComputation,
        Feature::DisbursementsMonitoring,
        Feature::BankReconciliation,
        Feature::BudgetMonitoring,
        Feature::FinancialReports,
        Feature::FundsMonitoring,
        Feature::PropertyInventory,
        Feature::SuppliersDirectory,
        Feature::OfflineSupport,
        Feature::BackupRestore,
        Feature::ExcelExport,
        Feature::GuidedUserTour,
        Feature::UserManual,
        Feature::LicenseActivation,
        Feature::LocalPasswordSecurity,
        Feature::SmartUpdate,
        #[cfg(debug_assertions)]
        Feature::TestSampleFeature,
    ];

    /// The key, `module.feature`, as stored in `feature_config`.
    pub const fn key(self) -> &'static str {
        match self {
            Feature::DashboardOverview => "dashboard.overview",
            Feature::CollectionsReceipts => "collections.receipts",
            Feature::CashbookComputation => "cashbook.computation",
            Feature::DisbursementsMonitoring => "disbursements.monitoring",
            Feature::BankReconciliation => "bank.reconciliation",
            Feature::BudgetMonitoring => "budget.monitoring",
            Feature::FinancialReports => "reports.financial",
            Feature::FundsMonitoring => "funds.monitoring",
            Feature::PropertyInventory => "property.inventory",
            Feature::SuppliersDirectory => "suppliers.directory",
            Feature::OfflineSupport => "offline.support",
            Feature::BackupRestore => "backup.restore",
            Feature::ExcelExport => "export.excel",
            Feature::GuidedUserTour => "help.user_tour",
            Feature::UserManual => "help.user_manual",
            Feature::LicenseActivation => "license.activation",
            Feature::LocalPasswordSecurity => "security.local_password",
            Feature::SmartUpdate => "updates.smart_update",
            #[cfg(debug_assertions)]
            Feature::TestSampleFeature => "test.sample_feature",
        }
    }

    /// The name shown to users: the requirement's approved name.
    pub const fn name(self) -> &'static str {
        match self {
            Feature::DashboardOverview => "Real-Time Dashboard Overview",
            Feature::CollectionsReceipts => "Collections and Official Receipt Recording",
            Feature::CashbookComputation => "Automatic Cashbook Computation",
            Feature::DisbursementsMonitoring => "Disbursement Monitoring",
            Feature::BankReconciliation => "Bank Records and Reconciliation",
            Feature::BudgetMonitoring => "Budget Monitoring",
            Feature::FinancialReports => "Financial Reports",
            Feature::FundsMonitoring => "Dynamic Fund Monitoring",
            Feature::PropertyInventory => "Inventory and Property Management",
            Feature::SuppliersDirectory => "Suppliers Directory",
            Feature::OfflineSupport => "100% Offline App Support",
            Feature::BackupRestore => "Backup and Restore",
            Feature::ExcelExport => "Excel Export (.xlsx)",
            Feature::GuidedUserTour => "Guided User Tour",
            Feature::UserManual => "Built-in User Manual",
            Feature::LicenseActivation => "License Key Activation",
            Feature::LocalPasswordSecurity => "Local Password Security",
            Feature::SmartUpdate => "Smart Update System",
            #[cfg(debug_assertions)]
            Feature::TestSampleFeature => "Test feature (development builds only)",
        }
    }

    /// Platform, core or optional.
    pub const fn kind(self) -> FeatureKind {
        match self {
            Feature::OfflineSupport
            | Feature::LicenseActivation
            | Feature::LocalPasswordSecurity => FeatureKind::Platform,
            #[cfg(debug_assertions)]
            Feature::TestSampleFeature => FeatureKind::Optional,
            _ => FeatureKind::Core,
        }
    }

    /// `true` if the local switch can turn this feature on or off.
    pub const fn is_switchable(self) -> bool {
        matches!(self.kind(), FeatureKind::Optional)
    }

    /// The feature with this key, if this build has it.
    pub fn from_key(key: &str) -> Option<Feature> {
        Feature::ALL
            .iter()
            .copied()
            .find(|feature| feature.key() == key)
    }
}

impl fmt::Display for Feature {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.key())
    }
}

/// A product edition: the set of features a license grants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Edition {
    /// The version 1.0 product: every feature in this build.
    Standard,
}

impl Edition {
    /// Every edition.
    pub const ALL: [Edition; 1] = [Edition::Standard];

    /// The key written in a license.
    pub const fn key(self) -> &'static str {
        match self {
            Edition::Standard => "standard",
        }
    }

    /// The name shown to users.
    pub const fn name(self) -> &'static str {
        match self {
            Edition::Standard => "Standard",
        }
    }

    /// The edition with this key, if any.
    pub fn from_key(key: &str) -> Option<Edition> {
        Edition::ALL
            .into_iter()
            .find(|edition| edition.key() == key)
    }

    /// The features this edition grants.
    pub fn features(self) -> BTreeSet<Feature> {
        match self {
            Edition::Standard => Feature::ALL.iter().copied().collect(),
        }
    }
}

/// Which features are on: what the license grants, then the local switches
/// for optional features. The command guard asks [`Entitlements::is_enabled`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entitlements {
    licensed: BTreeSet<Feature>,
    switched_on: BTreeSet<Feature>,
}

impl Entitlements {
    /// No license: only the platform features are on.
    pub fn platform_only() -> Self {
        Self::licensed(std::iter::empty())
    }

    /// What `edition` grants, with every optional feature switched off
    /// (the default until someone turns it on).
    pub fn for_edition(edition: Edition) -> Self {
        Self::licensed(edition.features())
    }

    /// A license that grants exactly `features`, with optional features
    /// switched off. Used for licenses that grant less than an edition, and
    /// by tests.
    pub fn licensed(features: impl IntoIterator<Item = Feature>) -> Self {
        Self {
            licensed: features.into_iter().collect(),
            switched_on: BTreeSet::new(),
        }
    }

    /// Applies a local switch. Ignored unless the feature is optional and
    /// licensed: a switch can never turn on what the license lacks, and core
    /// and platform features cannot be switched.
    pub fn switch(&mut self, feature: Feature, on: bool) {
        if !feature.is_switchable() || !self.licensed.contains(&feature) {
            return;
        }
        if on {
            self.switched_on.insert(feature);
        } else {
            self.switched_on.remove(&feature);
        }
    }

    /// The same entitlements with every licensed optional feature switched
    /// on ("all features on").
    pub fn with_all_switched_on(mut self) -> Self {
        let optional: Vec<Feature> = self
            .licensed
            .iter()
            .copied()
            .filter(|feature| feature.is_switchable())
            .collect();
        for feature in optional {
            self.switch(feature, true);
        }
        self
    }

    /// `true` if the license grants `feature` (platform features always).
    pub fn is_licensed(&self, feature: Feature) -> bool {
        feature.kind() == FeatureKind::Platform || self.licensed.contains(&feature)
    }

    /// `true` if `feature` is on.
    pub fn is_enabled(&self, feature: Feature) -> bool {
        match feature.kind() {
            FeatureKind::Platform => true,
            FeatureKind::Core => self.licensed.contains(&feature),
            FeatureKind::Optional => {
                self.licensed.contains(&feature) && self.switched_on.contains(&feature)
            }
        }
    }

    /// Every feature that is on, in display order.
    pub fn enabled(&self) -> Vec<Feature> {
        Feature::ALL
            .iter()
            .copied()
            .filter(|feature| self.is_enabled(*feature))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_module_feature_and_unique() {
        let mut keys: Vec<&str> = Feature::ALL.iter().map(|f| f.key()).collect();
        for key in &keys {
            let (module, feature) = key.split_once('.').unwrap_or_default();
            let word = |text: &str| {
                !text.is_empty() && text.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
            };
            assert!(word(module) && word(feature), "{key}");
        }
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), Feature::ALL.len());
    }

    #[test]
    fn keys_round_trip() {
        for feature in Feature::ALL {
            assert_eq!(Feature::from_key(feature.key()), Some(*feature));
        }
        assert_eq!(Feature::from_key("collections.everything"), None);
        for edition in Edition::ALL {
            assert_eq!(Edition::from_key(edition.key()), Some(edition));
        }
        assert_eq!(Edition::from_key("enterprise"), None);
    }

    #[test]
    fn the_registry_is_the_18_requirements_plus_the_debug_test_feature() {
        let mut expected: Vec<Feature> = VERSION_1_FEATURES.to_vec();
        if cfg!(debug_assertions) {
            expected.extend(
                Feature::ALL
                    .iter()
                    .filter(|feature| !VERSION_1_FEATURES.contains(feature)),
            );
            assert_eq!(expected.len(), 19);
        }
        assert_eq!(Feature::ALL, expected.as_slice());
    }

    #[test]
    fn every_requirement_is_core_or_platform_and_in_standard() {
        let standard = Edition::Standard.features();
        for feature in VERSION_1_FEATURES {
            assert_ne!(feature.kind(), FeatureKind::Optional, "{feature}");
            assert!(!feature.is_switchable(), "{feature}");
            assert!(standard.contains(&feature), "{feature}");
        }
        let platform: Vec<Feature> = VERSION_1_FEATURES
            .into_iter()
            .filter(|f| f.kind() == FeatureKind::Platform)
            .collect();
        assert_eq!(
            platform,
            [
                Feature::OfflineSupport,
                Feature::LicenseActivation,
                Feature::LocalPasswordSecurity
            ]
        );
    }

    #[test]
    fn the_only_switchable_feature_is_the_debug_test_feature() {
        let switchable: Vec<&str> = Feature::ALL
            .iter()
            .filter(|f| f.is_switchable())
            .map(|f| f.key())
            .collect();
        if cfg!(debug_assertions) {
            assert_eq!(switchable, ["test.sample_feature"]);
        } else {
            assert!(switchable.is_empty());
        }
    }

    #[test]
    fn standard_enables_every_requirement_by_default() {
        let entitlements = Entitlements::for_edition(Edition::Standard);
        assert_eq!(entitlements.enabled(), VERSION_1_FEATURES);
    }

    #[test]
    fn without_a_license_only_platform_features_are_on() {
        let entitlements = Entitlements::platform_only();
        assert_eq!(
            entitlements.enabled(),
            [
                Feature::OfflineSupport,
                Feature::LicenseActivation,
                Feature::LocalPasswordSecurity
            ]
        );
    }

    #[test]
    fn core_features_cannot_be_switched_off() {
        let mut entitlements = Entitlements::for_edition(Edition::Standard);
        entitlements.switch(Feature::CollectionsReceipts, false);
        entitlements.switch(Feature::LocalPasswordSecurity, false);
        assert!(entitlements.is_enabled(Feature::CollectionsReceipts));
        assert!(entitlements.is_enabled(Feature::LocalPasswordSecurity));
    }

    #[test]
    fn a_core_feature_the_license_lacks_is_off() {
        let entitlements = Entitlements::licensed([Feature::DashboardOverview]);
        assert!(entitlements.is_enabled(Feature::DashboardOverview));
        assert!(!entitlements.is_enabled(Feature::CollectionsReceipts));
        assert!(!entitlements.is_licensed(Feature::CollectionsReceipts));
        assert!(entitlements.is_licensed(Feature::OfflineSupport));
    }

    #[cfg(debug_assertions)]
    #[test]
    fn the_test_feature_is_off_by_default_and_follows_its_switch() {
        let mut entitlements = Entitlements::for_edition(Edition::Standard);
        assert!(!entitlements.is_enabled(Feature::TestSampleFeature));
        entitlements.switch(Feature::TestSampleFeature, true);
        assert!(entitlements.is_enabled(Feature::TestSampleFeature));
        entitlements.switch(Feature::TestSampleFeature, false);
        assert!(!entitlements.is_enabled(Feature::TestSampleFeature));
        let all = Entitlements::for_edition(Edition::Standard).with_all_switched_on();
        assert_eq!(all.enabled(), Feature::ALL);
    }

    #[cfg(debug_assertions)]
    #[test]
    fn a_switch_cannot_turn_on_what_the_license_lacks() {
        let mut entitlements = Entitlements::licensed(VERSION_1_FEATURES);
        entitlements.switch(Feature::TestSampleFeature, true);
        assert!(!entitlements.is_enabled(Feature::TestSampleFeature));
        let all = Entitlements::licensed(VERSION_1_FEATURES).with_all_switched_on();
        assert!(!all.is_enabled(Feature::TestSampleFeature));
    }
}
