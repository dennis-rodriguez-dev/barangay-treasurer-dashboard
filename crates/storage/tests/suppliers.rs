//! The suppliers directory (M6-02, decision 0021). Synthetic data, temporary
//! folders, in-memory key.

#![allow(clippy::unwrap_used)]

mod books;

use books::{Setup, setup};
use treasurer_core::disbursements::SupplierDetails;
use treasurer_storage::suppliers::{
    create_supplier, search_suppliers, set_supplier_active, supplier_count, update_supplier,
};
use treasurer_storage::{StorageError, StorageResult};

fn details(name: &str, tin: &str) -> SupplierDetails {
    SupplierDetails {
        name: name.into(),
        tin: tin.into(),
        ..SupplierDetails::default()
    }
}

fn add(s: &mut Setup, name: &str, tin: &str) -> StorageResult<i64> {
    create_supplier(&mut s.db, &s.treasurer, &details(name, tin), s.now)
}

fn names(s: &Setup, query: &str) -> Vec<String> {
    search_suppliers(s.db.connection(), query)
        .unwrap()
        .into_iter()
        .map(|supplier| supplier.details.name)
        .collect()
}

#[test]
fn suppliers_are_added_found_edited_and_deactivated() {
    let mut s = setup();
    let store = add(&mut s, " Synthetic Store ", "111-222-333").unwrap();
    assert_eq!(s.last_audit().0, "suppliers.create");
    add(&mut s, "100% Hardware", "").unwrap();
    add(&mut s, "Another Shop", "").unwrap();
    assert_eq!(
        names(&s, ""),
        ["100% Hardware", "Another Shop", "Synthetic Store"]
    );
    assert_eq!(names(&s, "STORE"), ["Synthetic Store"]);
    assert_eq!(names(&s, "222-333"), ["Synthetic Store"], "by TIN");
    assert_eq!(names(&s, "%"), ["100% Hardware"], "% is not a wildcard");
    assert!(names(&s, "no such").is_empty());

    let changed = details("Synthetic Store and Supply", "111-222-333");
    assert!(update_supplier(&mut s.db, &s.treasurer, store, &changed, s.now).unwrap());
    let (action, values) = s.last_audit();
    assert_eq!(action, "suppliers.update");
    assert!(values.contains("Synthetic Store and Supply"), "{values}");
    let entries = s.count("SELECT count(*) FROM audit_log");
    assert!(!update_supplier(&mut s.db, &s.treasurer, store, &changed, s.now).unwrap());
    assert_eq!(s.count("SELECT count(*) FROM audit_log"), entries);

    assert!(set_supplier_active(&mut s.db, &s.treasurer, store, false, s.now).unwrap());
    assert_eq!(s.last_audit().0, "suppliers.deactivate");
    assert_eq!(names(&s, "").last().unwrap(), "Synthetic Store and Supply");
    assert!(!set_supplier_active(&mut s.db, &s.treasurer, store, false, s.now).unwrap());
    assert!(set_supplier_active(&mut s.db, &s.treasurer, store, true, s.now).unwrap());
    assert_eq!(s.last_audit().0, "suppliers.reactivate");
    assert_eq!(supplier_count(s.db.connection()).unwrap(), 3);
    assert!(s.chain_is_intact());
}

#[test]
fn a_repeated_name_a_missing_supplier_and_the_administrator_are_refused() {
    let mut s = setup();
    let store = add(&mut s, "Synthetic Store", "").unwrap();
    let shop = add(&mut s, "Another Shop", "").unwrap();
    let entries = s.count("SELECT count(*) FROM audit_log");
    let error = add(&mut s, "SYNTHETIC store", "").unwrap_err();
    assert!(matches!(error, StorageError::SupplierTaken), "{error:?}");
    let same = details("synthetic store", "");
    let error = update_supplier(&mut s.db, &s.treasurer, shop, &same, s.now).unwrap_err();
    assert!(matches!(error, StorageError::SupplierTaken), "{error:?}");
    assert!(matches!(
        update_supplier(&mut s.db, &s.treasurer, 99, &same, s.now),
        Err(StorageError::RecordNotFound { .. })
    ));
    assert!(matches!(add(&mut s, " ", ""), Err(StorageError::Rule(_))));

    let admin = s.admin;
    assert!(matches!(
        create_supplier(&mut s.db, &admin, &details("X", ""), s.now),
        Err(StorageError::PermissionDenied)
    ));
    assert!(matches!(
        update_supplier(&mut s.db, &admin, store, &details("X", ""), s.now),
        Err(StorageError::PermissionDenied)
    ));
    assert!(matches!(
        set_supplier_active(&mut s.db, &admin, store, false, s.now),
        Err(StorageError::PermissionDenied)
    ));
    s.sqlite_refuses("DELETE FROM suppliers", "cannot be deleted");
    assert_eq!(s.count("SELECT count(*) FROM audit_log"), entries);
}
