mod commands;
mod database;
mod folder_window;

use tauri::{Manager, RunEvent};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }
            // Open the encrypted database before the UI asks for anything.
            // Failures become a status for the UI; the app still starts.
            let state = database::open_at_startup(app.handle());
            app.manage(state);
            Ok(())
        })
        // Every command here must be in treasurer_storage::commands::table
        // (a test checks it) and goes through the command guard.
        .invoke_handler(tauri::generate_handler![
            commands::get_database_status,
            commands::login,
            commands::reset_password_with_recovery_code,
            commands::complete_first_run_setup,
            commands::get_session,
            commands::logout,
            commands::lock,
            commands::change_password,
            commands::record_activity,
            commands::get_dashboard,
            commands::set_feature_enabled,
            commands::get_settings,
            commands::save_barangay_profile,
            commands::save_signatories,
            commands::save_numbering,
            commands::save_display,
            commands::get_security_settings,
            commands::save_security_settings,
            commands::list_fiscal_years,
            commands::create_fiscal_year,
            commands::list_funds,
            commands::create_fund,
            commands::update_fund,
            commands::set_fund_active,
            commands::load_fund_template,
            commands::list_accounts,
            commands::create_account,
            commands::update_account,
            commands::set_account_active,
            commands::load_account_seed,
            commands::list_or_booklets,
            commands::create_or_booklet,
            commands::update_or_booklet,
            commands::get_receipt_form,
            commands::list_receipts,
            commands::preview_receipt,
            commands::post_receipt,
            commands::cancel_receipt,
            commands::cancel_unused_receipt,
            commands::correct_receipt,
            commands::get_rcd_form,
            commands::list_rcds,
            commands::preview_rcd,
            commands::get_rcd,
            commands::post_rcd,
            commands::cancel_rcd,
            commands::list_bank_accounts,
            commands::create_bank_account,
            commands::update_bank_account,
            commands::set_bank_account_active,
            commands::get_opening_balances,
            commands::preview_opening_balances,
            commands::save_opening_balances,
            commands::get_deposit_form,
            commands::list_deposits,
            commands::preview_deposit,
            commands::get_deposit,
            commands::post_deposit,
            commands::cancel_deposit,
            commands::get_bank_credit_form,
            commands::list_bank_credits,
            commands::preview_bank_credit,
            commands::get_bank_credit,
            commands::post_bank_credit,
            commands::cancel_bank_credit,
            commands::get_cashbook_form,
            commands::get_cashbook,
            commands::list_months,
            commands::preview_close_month,
            commands::close_month,
            commands::reopen_month,
            commands::get_budget_form,
            commands::get_budget,
            commands::get_saob,
            commands::get_budget_entry,
            commands::start_annual_budget,
            commands::start_supplemental_budget,
            commands::set_budget_item_continuing,
            commands::copy_cancelled_budget,
            commands::save_budget_ordinance,
            commands::save_budget_item,
            commands::remove_budget_item,
            commands::discard_budget_draft,
            commands::preview_budget,
            commands::post_budget,
            commands::cancel_budget,
            commands::list_suppliers,
            commands::create_supplier,
            commands::update_supplier,
            commands::set_supplier_active,
            commands::get_voucher_form,
            commands::list_vouchers,
            commands::preview_voucher,
            commands::get_voucher,
            commands::post_voucher,
            commands::cancel_voucher,
            commands::list_checks,
            commands::replace_check,
            commands::list_users,
            commands::create_user,
            commands::change_user_role,
            commands::reset_user_password,
            commands::deactivate_user,
            commands::list_audit_log,
            commands::get_backup_info,
            commands::choose_backup_folder,
            commands::create_backup,
            commands::choose_restore_file,
            commands::check_restore_file,
            commands::restore_backup,
            commands::choose_recovery_file,
            commands::check_recovery_file,
            commands::restore_recovery_file,
            commands::get_about,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| {
            if let RunEvent::Exit = event {
                database::close_on_exit(app);
            }
        });
}
