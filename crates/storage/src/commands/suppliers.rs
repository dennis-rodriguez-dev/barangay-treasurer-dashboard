//! The suppliers directory commands (M6-02, decision 0021). Each runs
//! through the guard like every other command.

use treasurer_core::auth::Moment;
use treasurer_core::disbursements::SupplierDetails;

use super::guard::CommandContext;
use super::table;
use super::types::{
    CommandError, CreateSupplierRequest, ListSuppliersRequest, SetActiveRequest, SupplierInfo,
    SuppliersInfo, UpdateSupplierRequest,
};
use crate::suppliers::{self, Supplier};

/// `list_suppliers`: the suppliers whose name or TIN contains the query.
pub fn list_suppliers(
    context: &mut CommandContext,
    request: ListSuppliersRequest,
    now: Moment,
) -> Result<SuppliersInfo, CommandError> {
    context.run(&table::LIST_SUPPLIERS, now, |guarded| {
        let connection = guarded.database.connection();
        Ok(SuppliersInfo {
            suppliers: suppliers::search_suppliers(connection, &request.query)?
                .into_iter()
                .map(supplier_info)
                .collect(),
            total: u32::try_from(suppliers::supplier_count(connection)?).unwrap_or(u32::MAX),
        })
    })
}

/// `create_supplier`: adds a supplier.
pub fn create_supplier(
    context: &mut CommandContext,
    request: CreateSupplierRequest,
    now: Moment,
) -> Result<(), CommandError> {
    context.run(&table::CREATE_SUPPLIER, now, |guarded| {
        let details = SupplierDetails {
            name: request.name,
            address: request.address,
            tin: request.tin,
            contact_number: request.contact_number,
        };
        suppliers::create_supplier(guarded.database, &guarded.actor, &details, now.utc)?;
        Ok(())
    })
}

/// `update_supplier`: saves a supplier. Posted vouchers do not change.
pub fn update_supplier(
    context: &mut CommandContext,
    request: UpdateSupplierRequest,
    now: Moment,
) -> Result<(), CommandError> {
    context.run(&table::UPDATE_SUPPLIER, now, |guarded| {
        let details = SupplierDetails {
            name: request.name,
            address: request.address,
            tin: request.tin,
            contact_number: request.contact_number,
        };
        suppliers::update_supplier(
            guarded.database,
            &guarded.actor,
            request.id,
            &details,
            now.utc,
        )?;
        Ok(())
    })
}

/// `set_supplier_active`: deactivates or reactivates a supplier.
pub fn set_supplier_active(
    context: &mut CommandContext,
    request: SetActiveRequest,
    now: Moment,
) -> Result<(), CommandError> {
    context.run(&table::SET_SUPPLIER_ACTIVE, now, |guarded| {
        suppliers::set_supplier_active(
            guarded.database,
            &guarded.actor,
            request.id,
            request.active,
            now.utc,
        )?;
        Ok(())
    })
}

fn supplier_info(supplier: Supplier) -> SupplierInfo {
    SupplierInfo {
        id: supplier.id,
        name: supplier.details.name,
        address: supplier.details.address,
        tin: supplier.details.tin,
        contact_number: supplier.details.contact_number,
        active: supplier.is_active,
        status: if supplier.is_active {
            "Active"
        } else {
            "Inactive"
        }
        .to_owned(),
    }
}
