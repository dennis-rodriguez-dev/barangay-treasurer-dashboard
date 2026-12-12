//! The stored copy of the role permission matrix (M1-06, decision 0006).
//!
//! Migration 0002 fills `role_permissions` from the matrix compiled into
//! `treasurer_core::permissions`. Decisions always use the compiled matrix;
//! the table is a copy for display. [`role_matrix_differences`] compares the
//! two, so the app can warn at startup if the table was edited outside it.

use std::collections::BTreeSet;

use rusqlite::Connection;
use treasurer_core::{Permission, Role};

use crate::error::StorageResult;

/// One way the `role_permissions` table differs from the compiled matrix.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum RoleMatrixDifference {
    /// The table grants something the compiled matrix does not. It has no
    /// effect, because only the compiled matrix is used.
    Extra {
        /// Role key as stored.
        role: String,
        /// Permission key as stored.
        permission: String,
    },
    /// The table lacks something the compiled matrix grants.
    Missing {
        /// The role.
        role: Role,
        /// The permission.
        permission: Permission,
    },
}

impl RoleMatrixDifference {
    /// A plain-language description, safe for the technical log.
    pub fn description(&self) -> String {
        match self {
            Self::Extra { role, permission } => {
                format!("the table gives {role} the extra permission {permission}")
            }
            Self::Missing { role, permission } => {
                format!("the table is missing {permission} for {}", role.key())
            }
        }
    }
}

/// Compares `role_permissions` with the compiled matrix. Empty means they
/// match. Reads only.
pub fn role_matrix_differences(
    connection: &Connection,
) -> StorageResult<Vec<RoleMatrixDifference>> {
    let mut statement = connection.prepare(
        "SELECT roles.key, role_permissions.permission_key \
         FROM role_permissions JOIN roles ON roles.id = role_permissions.role_id",
    )?;
    let stored: BTreeSet<(String, String)> = statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let expected: BTreeSet<(String, String)> = Role::ALL
        .into_iter()
        .flat_map(|role| {
            role.permissions()
                .into_iter()
                .map(move |p| (role.key().to_string(), p.key().to_string()))
        })
        .collect();

    let mut differences: Vec<RoleMatrixDifference> = stored
        .difference(&expected)
        .map(|(role, permission)| RoleMatrixDifference::Extra {
            role: role.clone(),
            permission: permission.clone(),
        })
        .collect();
    for role in Role::ALL {
        for permission in role.permissions() {
            if !stored.contains(&(role.key().to_string(), permission.key().to_string())) {
                differences.push(RoleMatrixDifference::Missing { role, permission });
            }
        }
    }
    Ok(differences)
}
