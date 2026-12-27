//! The suppliers commands (M6-02, decision 0021) through the command guard,
//! exactly as the Tauri shell calls them: session, then feature, then
//! permission, then the service. Synthetic data, temporary folders and an
//! in-memory key.

#![allow(clippy::unwrap_used, clippy::panic)]

use tempfile::TempDir;
use treasurer_core::auth::{CredentialHasher, HashCost, Moment};
use treasurer_core::{Edition, Entitlements, Feature, Permission, Role};
use treasurer_storage::commands::{
    self, CommandContext, CommandError, CommandErrorKind, CreateSupplierRequest,
    ListSuppliersRequest, LoginRequest, Secret, SetActiveRequest, SuppliersInfo,
    UpdateSupplierRequest, table,
};
use treasurer_storage::users::{create_first_administrator, create_user};
use treasurer_storage::{
    Actor, Authenticator, DATABASE_FILE_NAME, Database, MemoryKeyProvider, Migrator, NewUser,
    SAFETY_COPY_FOLDER,
};

const HASHER: CredentialHasher = CredentialHasher::with_cost(HashCost::FAST_FOR_TESTS);
const PASSWORD: &str = "synthetic-password";

struct Setup {
    _dir: TempDir,
    context: CommandContext,
}

/// One active user per role, none of whom must change the password.
fn setup(licensed: Entitlements) -> Setup {
    let dir = TempDir::new().unwrap();
    let keys = MemoryKeyProvider::new();
    let mut db = Database::open_or_create(&dir.path().join(DATABASE_FILE_NAME), &keys)
        .unwrap()
        .database;
    Migrator::shipped()
        .run(&mut db, &dir.path().join(SAFETY_COPY_FOLDER))
        .unwrap();
    db.verify_audit_chain().unwrap();
    let admin = Actor {
        user_id: create_first_administrator(&mut db, &HASHER, "admin", "Ana Admin", PASSWORD)
            .unwrap()
            .user
            .id,
        role: Role::Administrator,
    };
    for role in [Role::Treasurer, Role::Encoder, Role::Viewer] {
        let id = create_user(
            &mut db,
            &HASHER,
            &admin,
            &NewUser {
                username: role.key(),
                full_name: "Synthetic Person",
                role: Role::Treasurer,
                password: PASSWORD,
            },
        )
        .unwrap()
        .user
        .id;
        // An Encoder or Viewer can no longer be created (decision 0011), so
        // this makes one like an account from before that decision.
        db.connection()
            .execute(
                "UPDATE users SET must_change_password = 0, \
                 role_id = (SELECT id FROM roles WHERE key = ?1) WHERE id = ?2",
                (role.key(), id),
            )
            .unwrap();
    }
    Setup {
        _dir: dir,
        context: CommandContext::new(Some(db), Authenticator::new(HASHER), licensed),
    }
}

fn standard() -> Entitlements {
    Entitlements::for_edition(Edition::Standard)
}

fn login(s: &mut Setup, username: &str, now: Moment) {
    let request = LoginRequest {
        username: username.to_owned(),
        password: Secret::new(PASSWORD),
    };
    commands::login(&mut s.context, request, now).unwrap();
}

fn count(s: &mut Setup, table: &str) -> i64 {
    s.context
        .database_mut()
        .unwrap()
        .connection()
        .query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
        .unwrap()
}

fn create(s: &mut Setup, name: &str, now: Moment) -> Result<(), CommandError> {
    let request = CreateSupplierRequest {
        name: name.into(),
        address: "Poblacion".into(),
        tin: "111-222-333".into(),
        contact_number: "0917".into(),
    };
    commands::create_supplier(&mut s.context, request, now)
}

fn list(s: &mut Setup, query: &str, now: Moment) -> Result<SuppliersInfo, CommandError> {
    let request = ListSuppliersRequest {
        query: query.into(),
    };
    commands::list_suppliers(&mut s.context, request, now)
}

fn update(s: &mut Setup, name: &str, now: Moment) -> Result<(), CommandError> {
    let request = UpdateSupplierRequest {
        id: 1,
        name: name.into(),
        address: String::new(),
        tin: String::new(),
        contact_number: String::new(),
    };
    commands::update_supplier(&mut s.context, request, now)
}

fn set_active(s: &mut Setup, active: bool, now: Moment) -> Result<(), CommandError> {
    commands::set_supplier_active(&mut s.context, SetActiveRequest { id: 1, active }, now)
}

/// Calls every suppliers command once: the error kind, or `None`.
fn every_command(s: &mut Setup, now: Moment) -> [Option<CommandErrorKind>; 4] {
    [
        create(s, "Synthetic Store", now).err(),
        list(s, "", now).err(),
        update(s, "Renamed Store", now).err(),
        set_active(s, false, now).err(),
    ]
    .map(|error| error.map(|error| error.kind))
}

#[test]
fn the_commands_need_the_suppliers_feature_and_permission() {
    let suppliers: Vec<_> = table::COMMANDS
        .iter()
        .filter(|spec| spec.name.contains("supplier"))
        .collect();
    assert_eq!(suppliers.len(), 4);
    for spec in suppliers {
        let commands::Access::Permitted {
            feature,
            permission,
        } = spec.access
        else {
            panic!("{} is {:?}", spec.name, spec.access);
        };
        assert_eq!(feature, Feature::SuppliersDirectory, "{}", spec.name);
        assert_eq!(permission, Permission::SuppliersManage, "{}", spec.name);
        assert_eq!(spec.counts_as_activity, spec.name != "list_suppliers");
    }
}

#[test]
fn only_a_signed_in_treasurer_reaches_the_directory_with_the_ui_bypassed() {
    for entitlements in [standard(), standard().with_all_switched_on()] {
        let mut s = setup(entitlements);
        let now = Moment::now();
        let refused = |kind| [Some(kind); 4];
        let audit = count(&mut s, "audit_log");
        assert_eq!(
            every_command(&mut s, now),
            refused(CommandErrorKind::NotSignedIn)
        );
        assert_eq!(count(&mut s, "audit_log"), audit);
        // The Encoder holds suppliers.manage in the matrix, but no account
        // can be given that role (decision 0011).
        assert!(Role::Encoder.allows(Permission::SuppliersManage));
        for username in ["admin", "viewer"] {
            login(&mut s, username, now);
            assert_eq!(
                every_command(&mut s, now),
                refused(CommandErrorKind::PermissionDenied),
                "{username}"
            );
            commands::logout(&mut s.context, now).unwrap();
        }
        assert_eq!(count(&mut s, "suppliers"), 0);
        login(&mut s, "treasurer", now);
        assert_eq!(every_command(&mut s, now), [None; 4]);
        assert_eq!(count(&mut s, "suppliers"), 1);
    }
}

#[test]
fn a_license_without_the_directory_blocks_every_command() {
    for entitlements in [
        Entitlements::platform_only(),
        Entitlements::licensed([Feature::FundsMonitoring]).with_all_switched_on(),
    ] {
        let mut s = setup(entitlements);
        let now = Moment::now();
        for username in ["treasurer", "admin"] {
            login(&mut s, username, now);
            assert_eq!(
                every_command(&mut s, now),
                [Some(CommandErrorKind::FeatureUnavailable); 4],
                "{username}"
            );
            commands::logout(&mut s.context, now).unwrap();
        }
        assert_eq!(count(&mut s, "suppliers"), 0);
    }
}

#[test]
fn a_read_only_session_still_reads_but_saves_nothing() {
    let mut s = setup(standard());
    let now = Moment::now();
    login(&mut s, "treasurer", now);
    create(&mut s, "Another Shop", now).unwrap();
    let db = s.context.database_mut().unwrap();
    db.connection()
        .execute(
            "UPDATE settings SET value = '1:0000' WHERE key = 'audit.chain_head'",
            [],
        )
        .unwrap();
    assert!(!db.verify_audit_chain().unwrap().status().is_intact());
    let read_only = Some(CommandErrorKind::ReadOnly);
    assert_eq!(
        every_command(&mut s, now),
        [read_only, None, read_only, read_only]
    );
    let info = list(&mut s, "", now).unwrap();
    assert_eq!(info.suppliers.len(), 1);
    assert_eq!(info.suppliers[0].name, "Another Shop");
}

#[test]
fn the_treasurer_sees_formatted_suppliers_and_plain_refusals() {
    let mut s = setup(standard());
    let now = Moment::now();
    login(&mut s, "treasurer", now);
    create(&mut s, "Synthetic Store", now).unwrap();
    create(&mut s, "Another Shop", now).unwrap();
    let error = create(&mut s, "synthetic store", now).unwrap_err();
    assert_eq!(
        error.message,
        "A supplier with this name is already in the directory. Nothing was changed."
    );
    let error = create(&mut s, " ", now).unwrap_err();
    assert_eq!(
        error.message,
        "The supplier name is not valid: it is required. Nothing was changed."
    );
    set_active(&mut s, false, now).unwrap();
    let info = list(&mut s, "", now).unwrap();
    let shown: Vec<_> = info
        .suppliers
        .iter()
        .map(|supplier| (supplier.name.as_str(), supplier.status.as_str()))
        .collect();
    assert_eq!(
        shown,
        [("Another Shop", "Active"), ("Synthetic Store", "Inactive")]
    );
    let info = list(&mut s, "shop", now).unwrap();
    assert_eq!((info.suppliers.len(), info.total), (1, 2));
}

#[test]
fn the_menu_shows_suppliers_to_who_can_manage_them() {
    let mut s = setup(standard());
    let now = Moment::now();
    for username in ["admin", "treasurer", "encoder", "viewer"] {
        login(&mut s, username, now);
        let menu = commands::get_session(&mut s.context, now).unwrap().menu;
        assert_eq!(
            menu.iter().any(|entry| entry.key == "suppliers"),
            matches!(username, "treasurer" | "encoder"),
            "{username}"
        );
        commands::logout(&mut s.context, now).unwrap();
    }
}
