//! The dashboard widget registry (M1-15, decision 0009).
//!
//! Every widget the dashboard can show is a [`Widget`], fixed in code like
//! [`crate::Page`], with the feature that must be on and, if any, the
//! permission the role must hold. [`widgets_for`] decides which widgets a
//! user sees from the compiled matrix ([`Role::allows`]) and the
//! entitlements, so the UI never decides it.
//!
//! A widget is added by the milestone that records its data, with its
//! feature, its permission and a test. Release builds have no widgets yet:
//! the dashboard shows only its welcome card. Debug builds have one sample
//! widget, behind the debug-only test feature, so the widget host can be
//! tested with a widget present.

use crate::features::{Entitlements, Feature};
use crate::permissions::{Permission, Role};

/// A widget the dashboard can show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Widget {
    /// A sample widget with no data. Compiled into debug builds only,
    /// behind the debug-only test feature, so a release build never
    /// contains it.
    #[cfg(debug_assertions)]
    DevelopmentSample,
}

impl Widget {
    /// Every widget in this build, in dashboard order.
    pub const ALL: &'static [Widget] = &[
        #[cfg(debug_assertions)]
        Widget::DevelopmentSample,
    ];

    /// The key the UI uses to pick the widget's component, lowercase words
    /// joined by `-`.
    pub const fn key(self) -> &'static str {
        match self {
            #[cfg(debug_assertions)]
            Widget::DevelopmentSample => "development-sample",
        }
    }

    /// The title shown above the widget.
    pub const fn title(self) -> &'static str {
        match self {
            #[cfg(debug_assertions)]
            Widget::DevelopmentSample => "Sample widget (development)",
        }
    }

    /// The feature that must be on.
    pub const fn feature(self) -> Feature {
        match self {
            #[cfg(debug_assertions)]
            Widget::DevelopmentSample => Feature::TestSampleFeature,
        }
    }

    /// The permission the role must hold, if any, on top of
    /// `dashboard.view`, which every widget needs because it is on the
    /// dashboard.
    pub const fn permission(self) -> Option<Permission> {
        match self {
            #[cfg(debug_assertions)]
            Widget::DevelopmentSample => None,
        }
    }

    /// `true` if `role` may see this widget with these entitlements.
    pub fn is_visible(self, role: Role, entitlements: &Entitlements) -> bool {
        entitlements.is_enabled(self.feature())
            && self
                .permission()
                .is_none_or(|permission| role.allows(permission))
    }

    /// The widget with this key, if this build has it.
    pub fn from_key(key: &str) -> Option<Widget> {
        Widget::ALL
            .iter()
            .copied()
            .find(|widget| widget.key() == key)
    }
}

/// The widgets `role` sees with `entitlements`, in dashboard order.
pub fn widgets_for(role: Role, entitlements: &Entitlements) -> Vec<Widget> {
    Widget::ALL
        .iter()
        .copied()
        .filter(|widget| widget.is_visible(role, entitlements))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::Edition;

    fn configurations() -> [Entitlements; 3] {
        [
            Entitlements::platform_only(),
            Entitlements::for_edition(Edition::Standard),
            Entitlements::for_edition(Edition::Standard).with_all_switched_on(),
        ]
    }

    #[test]
    fn keys_are_unique_and_round_trip() {
        let mut keys: Vec<&str> = Widget::ALL.iter().map(|widget| widget.key()).collect();
        for key in &keys {
            assert!(
                !key.is_empty()
                    && key
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'),
                "{key}"
            );
        }
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), Widget::ALL.len());
        for widget in Widget::ALL {
            assert_eq!(Widget::from_key(widget.key()), Some(*widget));
            assert!(!widget.title().is_empty());
        }
        assert_eq!(Widget::from_key("collections-today"), None);
    }

    #[test]
    fn every_role_sees_exactly_what_the_matrix_and_features_allow() {
        for entitlements in configurations() {
            for role in Role::ALL {
                let widgets = widgets_for(role, &entitlements);
                for widget in Widget::ALL {
                    let expected = entitlements.is_enabled(widget.feature())
                        && widget.permission().is_none_or(|p| role.allows(p));
                    assert_eq!(widgets.contains(widget), expected, "{role:?} {widget:?}");
                }
            }
        }
    }

    #[test]
    fn the_standard_edition_has_no_widgets_yet() {
        let standard = Entitlements::for_edition(Edition::Standard);
        for role in Role::ALL {
            assert!(widgets_for(role, &standard).is_empty(), "{role:?}");
        }
    }

    #[cfg(debug_assertions)]
    #[test]
    fn the_sample_widget_follows_the_test_feature_switch() {
        let off = Entitlements::for_edition(Edition::Standard);
        let on = off.clone().with_all_switched_on();
        for role in Role::ALL {
            assert!(!widgets_for(role, &off).contains(&Widget::DevelopmentSample));
            assert_eq!(widgets_for(role, &on), vec![Widget::DevelopmentSample]);
        }
    }

    #[test]
    fn widget_order_follows_the_registry() {
        let all_on = Entitlements::for_edition(Edition::Standard).with_all_switched_on();
        let widgets = widgets_for(Role::Administrator, &all_on);
        let positions: Vec<usize> = widgets
            .iter()
            .filter_map(|widget| Widget::ALL.iter().position(|w| w == widget))
            .collect();
        assert!(positions.windows(2).all(|pair| pair[0] < pair[1]));
    }
}
