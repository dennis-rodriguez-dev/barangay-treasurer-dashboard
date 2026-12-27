// Generated from crates/storage/src/commands/types.rs by a test. Do not edit.
// To update: BTD_UPDATE_TYPESCRIPT=1 cargo test -p treasurer-storage --lib typescript

export type LoginRequest = { 
/**
 * The username (not case-sensitive).
 */
username: string, 
/**
 * The password.
 */
password: string, };

export type ChangePasswordRequest = { 
/**
 * The current password.
 */
currentPassword: string, 
/**
 * The new password.
 */
newPassword: string, };

export type RecoveryResetRequest = { 
/**
 * The Administrator's username.
 */
username: string, 
/**
 * The printed recovery code.
 */
recoveryCode: string, 
/**
 * The new password.
 */
newPassword: string, };

export type RecoveryResetResponse = { 
/**
 * The new code as printed, `XXXXX-XXXXX-XXXXX-XXXXX`.
 */
newRecoveryCode: string, };

export type CompleteSetupRequest = { 
/**
 * The barangay's name (required).
 */
barangayName: string, 
/**
 * City or municipality (required).
 */
municipality: string, 
/**
 * Province (required).
 */
province: string, 
/**
 * Region (required, free text).
 */
region: string, 
/**
 * Address (optional).
 */
address: string, 
/**
 * Telephone, mobile or email (optional).
 */
contact: string, 
/**
 * The Administrator's login name.
 */
username: string, 
/**
 * The Administrator's full name.
 */
fullName: string, 
/**
 * The Administrator's password, chosen by them.
 */
password: string, };

export type SetupResponse = { 
/**
 * The signed-in Administrator.
 */
session: SessionInfo, 
/**
 * The recovery code as printed, `XXXXX-XXXXX-XXXXX-XXXXX`.
 */
recoveryCode: string, };

export type SetFeatureEnabledRequest = { 
/**
 * The feature key, `module.feature`.
 */
featureKey: string, 
/**
 * `true` to turn it on.
 */
enabled: boolean, };

export type SaveBarangayProfileRequest = { 
/**
 * The barangay's name (required).
 */
barangayName: string, 
/**
 * City or municipality (required).
 */
municipality: string, 
/**
 * Province (required).
 */
province: string, 
/**
 * Region (required, free text).
 */
region: string, 
/**
 * Address (optional).
 */
address: string, 
/**
 * Telephone, mobile or email (optional).
 */
contact: string, };

export type SaveSignatoriesRequest = { 
/**
 * The Punong Barangay's full name.
 */
punongBarangayName: string, 
/**
 * The Barangay Treasurer's full name.
 */
treasurerName: string, };

export type SaveNumberingRequest = { 
/**
 * Pattern of report of collections and deposits numbers.
 */
rcdPattern: string, 
/**
 * Digits in the RCD serial, 3 to 6.
 */
rcdSerialDigits: string, 
/**
 * Pattern of disbursement voucher numbers.
 */
dvPattern: string, 
/**
 * Digits in the DV serial, 3 to 6.
 */
dvSerialDigits: string, };

export type SaveDisplayRequest = { 
/**
 * `normal` or `larger`.
 */
textSize: string, };

export type SaveSecuritySettingsRequest = { 
/**
 * Minutes of inactivity before the auto-lock, 1 to 60.
 */
autoLockMinutes: string, };

export type CreateFiscalYearRequest = { 
/**
 * The year, for example 2027.
 */
year: number, };

export type BarangayProfileInfo = { 
/**
 * The barangay's name.
 */
barangayName: string, 
/**
 * City or municipality.
 */
municipality: string, 
/**
 * Province.
 */
province: string, 
/**
 * Region.
 */
region: string, 
/**
 * Address.
 */
address: string, 
/**
 * Telephone, mobile or email.
 */
contact: string, };

export type SignatoriesInfo = { 
/**
 * The Punong Barangay's full name.
 */
punongBarangayName: string, 
/**
 * The Barangay Treasurer's full name.
 */
treasurerName: string, };

export type NumberPatternInfo = { 
/**
 * The pattern, for example `{YYYY}-{MM}-{SERIAL}`.
 */
pattern: string, 
/**
 * Digits in the serial.
 */
serialDigits: number, 
/**
 * An example number, for example `2027-03-0045`.
 */
preview: string, };

export type SettingsInfo = { 
/**
 * The profile, or `null` until it is first saved.
 */
profile: BarangayProfileInfo | null, 
/**
 * The signatories.
 */
signatories: SignatoriesInfo, 
/**
 * Report of collections and deposits numbers (provisional).
 */
rcdNumbering: NumberPatternInfo, 
/**
 * Disbursement voucher numbers (provisional).
 */
dvNumbering: NumberPatternInfo, 
/**
 * `normal` or `larger`.
 */
textSize: string, };

export type SecuritySettingsInfo = { 
/**
 * Minutes of inactivity before the auto-lock.
 */
autoLockMinutes: number, 
/**
 * The shortest auto-lock time accepted.
 */
minAutoLockMinutes: number, 
/**
 * The longest auto-lock time accepted.
 */
maxAutoLockMinutes: number, 
/**
 * Failed attempts that lock an account (a fixed rule).
 */
lockoutAttempts: number, 
/**
 * Minutes an account stays locked (a fixed rule).
 */
lockoutMinutes: number, };

export type PeriodInfo = { 
/**
 * The month, 1 to 12.
 */
month: number, 
/**
 * The period's name, for example `January 2027`.
 */
label: string, 
/**
 * First day, `YYYY-MM-DD`.
 */
startDate: string, 
/**
 * Last day, `YYYY-MM-DD`.
 */
endDate: string, 
/**
 * `Open` or `Closed`.
 */
status: string, };

export type FiscalYearInfo = { 
/**
 * The year, for example 2027.
 */
year: number, 
/**
 * First day, `YYYY-MM-DD`.
 */
startDate: string, 
/**
 * Last day, `YYYY-MM-DD`.
 */
endDate: string, 
/**
 * `Open` or `Closed`.
 */
status: string, 
/**
 * The 12 periods, January first.
 */
periods: Array<PeriodInfo>, };

export type FiscalYearsInfo = { 
/**
 * Every fiscal year, newest first.
 */
years: Array<FiscalYearInfo>, 
/**
 * The earliest year that can be created.
 */
firstYear: number, 
/**
 * The latest year that can be created (next year, Philippine time).
 */
lastYear: number, };

export type CreateFundRequest = { 
/**
 * The code, for example `DF`.
 */
code: string, 
/**
 * The name.
 */
name: string, 
/**
 * The set-aside percentage as typed, for example `20` or `12.5`.
 */
setAside: string, };

export type UpdateFundRequest = { 
/**
 * The fund's id.
 */
id: number, 
/**
 * The code. It can change only while the fund is unused.
 */
code: string, 
/**
 * The name.
 */
name: string, 
/**
 * The set-aside percentage as typed.
 */
setAside: string, };

export type SetActiveRequest = { 
/**
 * The record's id.
 */
id: number, 
/**
 * `false` to deactivate, `true` to reactivate.
 */
active: boolean, };

export type FundInfo = { 
/**
 * The fund's id.
 */
id: number, 
/**
 * The code.
 */
code: string, 
/**
 * The name.
 */
name: string, 
/**
 * The set-aside percentage, for example `20.00%`. Never enforced.
 */
setAside: string, 
/**
 * The percentage as the form shows it, for example `20.00`.
 */
setAsideInput: string, 
/**
 * What the percentage is taken from, for template funds (text only).
 */
calculationBase: string, 
/**
 * The kind of rule in the manual, for template funds (text only).
 */
kind: string, 
/**
 * The legal reference, for template funds (text only).
 */
legalReference: string, 
/**
 * `false` once deactivated.
 */
active: boolean, 
/**
 * `Active` or `Inactive`.
 */
status: string, 
/**
 * `true` if other records refer to it, so its code is fixed.
 */
used: boolean, };

export type FundsInfo = { 
/**
 * Every fund, in menu order.
 */
funds: Array<FundInfo>, 
/**
 * How many standard template funds are not there yet.
 */
templateMissing: number, };

export type FundTemplateResult = { 
/**
 * Funds added (0 if every template code already exists).
 */
added: number, 
/**
 * The updated list.
 */
funds: FundsInfo, };

export type ListAccountsRequest = { 
/**
 * Part of a code or title; empty lists every account.
 */
query: string, };

export type CreateAccountRequest = { 
/**
 * The code, for example `5-02-030`.
 */
code: string, 
/**
 * The title.
 */
title: string, 
/**
 * `income` or `expense`.
 */
accountClass: string, };

export type UpdateAccountRequest = { 
/**
 * The account's id.
 */
id: number, 
/**
 * The code. It can change only while the account is unused.
 */
code: string, 
/**
 * The title.
 */
title: string, 
/**
 * `income` or `expense`. It can change only while the account is unused.
 */
accountClass: string, };

export type AccountClassOption = { 
/**
 * `income` or `expense`.
 */
key: string, 
/**
 * `Income` or `Expense`.
 */
label: string, };

export type AccountInfo = { 
/**
 * The account's id.
 */
id: number, 
/**
 * The code.
 */
code: string, 
/**
 * The title.
 */
title: string, 
/**
 * `income` or `expense`.
 */
accountClass: string, 
/**
 * `Income` or `Expense`.
 */
classLabel: string, 
/**
 * `false` once deactivated.
 */
active: boolean, 
/**
 * `Active` or `Inactive`.
 */
status: string, 
/**
 * `true` if other records refer to it, so its code and class are fixed.
 */
used: boolean, };

export type AccountsInfo = { 
/**
 * The accounts that match the search, ordered by code.
 */
accounts: Array<AccountInfo>, 
/**
 * How many accounts exist in all.
 */
total: number, 
/**
 * How many accounts of the bundled standard list are not there yet.
 */
seedMissing: number, 
/**
 * The classes the form offers.
 */
classes: Array<AccountClassOption>, };

export type AccountSeedResult = { 
/**
 * Accounts added (0 if every code of the list already exists).
 */
added: number, };

export type CreateUserRequest = { 
/**
 * The login name.
 */
username: string, 
/**
 * The person's full name.
 */
fullName: string, 
/**
 * The role key: `administrator` or `treasurer`.
 */
role: string, };

export type ChangeUserRoleRequest = { 
/**
 * The account's id.
 */
id: number, 
/**
 * The role key: `administrator` or `treasurer`.
 */
role: string, };

export type UserIdRequest = { 
/**
 * The account's id.
 */
id: number, };

export type RoleOption = { 
/**
 * The key, for example `treasurer`.
 */
key: string, 
/**
 * The name, for example `Treasurer`.
 */
name: string, };

export type UserInfo = { 
/**
 * The id.
 */
id: number, 
/**
 * The username.
 */
username: string, 
/**
 * The full name.
 */
fullName: string, 
/**
 * The role key.
 */
role: string, 
/**
 * The role's name.
 */
roleName: string, 
/**
 * `Active`, `Must change password` or `Deactivated`.
 */
status: string, 
/**
 * `true` for the signed-in Administrator's own account.
 */
isYou: boolean, 
/**
 * `true` if the Administrator may reset this account's password.
 */
canResetPassword: boolean, 
/**
 * `true` if the Administrator may change this account's role.
 */
canChangeRole: boolean, 
/**
 * `true` if the Administrator may deactivate this account.
 */
canDeactivate: boolean, };

export type UsersInfo = { 
/**
 * Every account, active ones first.
 */
users: Array<UserInfo>, 
/**
 * The roles an account can be given: Administrator and Treasurer.
 */
roles: Array<RoleOption>, };

export type UserChangeResult = { 
/**
 * The updated list.
 */
users: UsersInfo, 
/**
 * The account's username.
 */
username: string, 
/**
 * A new temporary password, after creating an account or resetting
 * its password.
 */
temporaryPassword: string | null, 
/**
 * A new recovery code to print, `XXXXX-XXXXX-XXXXX-XXXXX`, when the
 * account is or becomes an Administrator.
 */
recoveryCode: string | null, };

export type CreateBookletRequest = { 
/**
 * The series letters, or empty.
 */
series: string, 
/**
 * The first number, as printed.
 */
first: string, 
/**
 * The last number, as printed.
 */
last: string, 
/**
 * The next unused number, or empty for a new booklet.
 */
next: string, 
/**
 * The date received, `YYYY-MM-DD`.
 */
receivedOn: string, };

export type UpdateBookletRequest = { 
/**
 * The booklet's id.
 */
id: number, 
/**
 * The series letters, or empty.
 */
series: string, 
/**
 * The first number, as printed.
 */
first: string, 
/**
 * The last number, as printed.
 */
last: string, 
/**
 * The next unused number, or empty for a new booklet.
 */
next: string, 
/**
 * The date received, `YYYY-MM-DD`.
 */
receivedOn: string, };

export type BookletInfo = { 
/**
 * The booklet's id.
 */
id: number, 
/**
 * The whole range, for example `0000051 to 0000100`.
 */
range: string, 
/**
 * The next number, or empty once the last is used.
 */
nextNumber: string, 
/**
 * Skipped numbers with no record yet, or empty.
 */
missing: string, 
/**
 * How many numbers have no record yet.
 */
remaining: string, 
/**
 * The date received, `YYYY-MM-DD`.
 */
receivedOn: string, 
/**
 * `true` once a receipt was recorded or a posted RCD lists it, so the
 * booklet is fixed.
 */
used: boolean, 
/**
 * `Unused`, `In use` or `Finished`.
 */
status: string, 
/**
 * The series letters, for the form.
 */
series: string, 
/**
 * The first number, for the form.
 */
first: string, 
/**
 * The last number, for the form.
 */
last: string, 
/**
 * The first number the app records, for the form.
 */
start: string, };

export type BookletsInfo = { 
/**
 * Every booklet, oldest first.
 */
booklets: Array<BookletInfo>, 
/**
 * Today's Philippine date, `YYYY-MM-DD`, for a new booklet.
 */
today: string, };

export type ReceiptOption = { 
/**
 * The id to send back.
 */
id: number, 
/**
 * The text to show.
 */
label: string, };

export type ReceiptBookletOption = { 
/**
 * The booklet's id.
 */
id: number, 
/**
 * The range, and the skipped numbers if any.
 */
label: string, 
/**
 * The number to offer, digits only, or empty.
 */
next: string, };

export type ReceiptFormInfo = { 
/**
 * Today's Philippine date, `YYYY-MM-DD`.
 */
today: string, 
/**
 * Booklets with numbers left, those in use first.
 */
booklets: Array<ReceiptBookletOption>, 
/**
 * Active income accounts.
 */
accounts: Array<ReceiptOption>, 
/**
 * Active funds, in menu order.
 */
funds: Array<ReceiptOption>, 
/**
 * The General Fund, or the first active fund.
 */
defaultFundId: number | null, 
/**
 * Most lines on one receipt.
 */
maxLines: number, 
/**
 * What to set up first, or empty when receipts can be recorded.
 */
notReady: string, };

export type ReceiptLineRequest = { 
/**
 * The income account's id.
 */
accountId: number, 
/**
 * The fund's id.
 */
fundId: number, 
/**
 * The amount as typed.
 */
amount: string, };

export type ReceiptRequest = { 
/**
 * The booklet's id.
 */
bookletId: number, 
/**
 * The number, digits only.
 */
number: string, 
/**
 * The date, `YYYY-MM-DD`.
 */
date: string, 
/**
 * Who paid.
 */
payor: string, 
/**
 * `cash` or `check`.
 */
paymentMode: string, 
/**
 * The check's bank; ignored for cash.
 */
checkBank: string, 
/**
 * The check's number; ignored for cash.
 */
checkNumber: string, 
/**
 * The check's date; ignored for cash.
 */
checkDate: string, 
/**
 * What was collected, 1 to 10 lines.
 */
lines: Array<ReceiptLineRequest>, };

export type PreviewReceiptRequest = { 
/**
 * The receipt.
 */
receipt: ReceiptRequest, 
/**
 * The entry it would correct, if any.
 */
replaces: number | null, };

export type ReceiptPreviewLine = { 
/**
 * The account and fund.
 */
label: string, 
/**
 * The amount.
 */
amount: string, };

export type ReceiptPreviewInfo = { 
/**
 * The number as printed.
 */
number: string, 
/**
 * The date in words.
 */
date: string, 
/**
 * Who paid.
 */
payor: string, 
/**
 * How it was paid.
 */
payment: string, 
/**
 * Each line.
 */
lines: Array<ReceiptPreviewLine>, 
/**
 * The total.
 */
total: string, 
/**
 * Numbers it would skip, or empty.
 */
skipped: string, };

export type PostReceiptRequest = { 
/**
 * The receipt.
 */
receipt: ReceiptRequest, 
/**
 * Confirms the skipped numbers shown in the preview.
 */
allowSkipped: boolean, };

export type CancelReceiptRequest = { 
/**
 * The receipt's id.
 */
id: number, 
/**
 * Why.
 */
reason: string, };

export type CancelUnusedReceiptRequest = { 
/**
 * The booklet's id.
 */
bookletId: number, 
/**
 * The number, digits only.
 */
number: string, 
/**
 * The date, `YYYY-MM-DD`.
 */
date: string, 
/**
 * Why.
 */
reason: string, 
/**
 * Confirms that numbers it skips will be recorded later.
 */
allowSkipped: boolean, };

export type CorrectReceiptRequest = { 
/**
 * The wrong entry's id.
 */
id: number, 
/**
 * The receipt as it should be.
 */
receipt: ReceiptRequest, 
/**
 * Why.
 */
reason: string, 
/**
 * Confirms the skipped numbers shown in the preview.
 */
allowSkipped: boolean, };

export type ListReceiptsRequest = { 
/**
 * Part of a number or payor, or empty.
 */
query: string, 
/**
 * The first date, `YYYY-MM-DD`, or empty.
 */
from: string, 
/**
 * The last date, `YYYY-MM-DD`, or empty.
 */
to: string, 
/**
 * The page, from 1.
 */
page: number, };

export type ReceiptLineInfo = { 
/**
 * The account, code and title.
 */
account: string, 
/**
 * The fund code.
 */
fund: string, 
/**
 * The amount.
 */
amount: string, };

export type ReceiptInfo = { 
/**
 * The entry's id.
 */
id: number, 
/**
 * The number as printed.
 */
number: string, 
/**
 * The date, `YYYY-MM-DD`.
 */
date: string, 
/**
 * Who paid, or empty.
 */
payor: string, 
/**
 * How it was paid, or empty.
 */
payment: string, 
/**
 * What it counts for: zero once cancelled or replaced.
 */
total: string, 
/**
 * `Posted`, `Cancelled` or `Replaced`.
 */
status: string, 
/**
 * Why it was cancelled or replaced, or empty.
 */
reason: string, 
/**
 * The posted RCD that reports it, or empty.
 */
rcd: string, 
/**
 * `true` while it is in effect and not in a posted RCD, so it can be
 * cancelled or corrected.
 */
canChange: boolean, 
/**
 * What was collected, as recorded.
 */
lines: Array<ReceiptLineInfo>, 
/**
 * The entry as the form would send it, for a correction.
 */
form: ReceiptRequest, };

export type ReceiptsInfo = { 
/**
 * The entries, newest date first.
 */
receipts: Array<ReceiptInfo>, 
/**
 * The page shown, from 1.
 */
page: number, 
/**
 * Pages in the filtered list.
 */
pages: number, 
/**
 * Entries in the filtered list.
 */
total: number, };

export type RcdRequest = { 
/**
 * Report every unreported receipt up to this date, `YYYY-MM-DD`.
 */
to: string, };

export type ListRcdsRequest = { 
/**
 * The page, from 1.
 */
page: number, };

export type RcdIdRequest = { 
/**
 * The RCD's id.
 */
id: number, };

export type CancelRcdRequest = { 
/**
 * The RCD's id.
 */
id: number, 
/**
 * Why.
 */
reason: string, };

export type RcdFormInfo = { 
/**
 * What is waiting, for example `12 unreported receipts, the oldest
 * from March 2, 2027.`
 */
waiting: string, 
/**
 * `true` if there is a receipt to report.
 */
ready: boolean, 
/**
 * The earliest "up to" date, `YYYY-MM-DD`, or empty.
 */
earliest: string, 
/**
 * The latest "up to" date, `YYYY-MM-DD`, or empty.
 */
latest: string, };

export type RcdInfo = { 
/**
 * The RCD's id.
 */
id: number, 
/**
 * The number.
 */
number: string, 
/**
 * The first date, `YYYY-MM-DD`.
 */
from: string, 
/**
 * The last date, `YYYY-MM-DD`.
 */
to: string, 
/**
 * How many receipts it holds.
 */
receipts: string, 
/**
 * What was collected.
 */
total: string, 
/**
 * `Posted` or `Cancelled`.
 */
status: string, 
/**
 * Why it was cancelled, or empty.
 */
reason: string, 
/**
 * `true` for the newest posted RCD, the only one that can be
 * cancelled.
 */
canCancel: boolean, };

export type RcdsInfo = { 
/**
 * The RCDs, newest first.
 */
rcds: Array<RcdInfo>, 
/**
 * The page shown, from 1.
 */
page: number, 
/**
 * Pages in the list.
 */
pages: number, 
/**
 * RCDs in the list.
 */
total: number, };

export type RcdReceiptInfo = { 
/**
 * The receipt entry's id.
 */
id: number, 
/**
 * The date, `YYYY-MM-DD`.
 */
date: string, 
/**
 * The number as printed.
 */
number: string, 
/**
 * Who paid, or empty.
 */
payor: string, 
/**
 * What was collected, or `Cancelled`.
 */
nature: string, 
/**
 * How it was paid, or empty.
 */
payment: string, 
/**
 * What it counts for.
 */
amount: string, };

export type RcdTotalInfo = { 
/**
 * The code.
 */
code: string, 
/**
 * The name or title.
 */
name: string, 
/**
 * The amount.
 */
amount: string, };

export type RcdQuantityInfo = { 
/**
 * How many.
 */
quantity: string, 
/**
 * Which numbers, as printed.
 */
numbers: string, };

export type RcdBookletInfo = { 
/**
 * The booklet's id.
 */
id: number, 
/**
 * On hand before the RCD.
 */
beginning: RcdQuantityInfo, 
/**
 * Received in it.
 */
received: RcdQuantityInfo, 
/**
 * Issued in it, cancelled receipts included.
 */
issued: RcdQuantityInfo, 
/**
 * Left at the end.
 */
ending: RcdQuantityInfo, };

export type RcdReportInfo = { 
/**
 * The dates it covers, for example `March 2, 2027 to March 5, 2027`.
 */
period: string, 
/**
 * The barangay's name.
 */
barangayName: string, 
/**
 * City or municipality.
 */
municipality: string, 
/**
 * Province.
 */
province: string, 
/**
 * The Treasurer who certifies it.
 */
treasurerName: string, 
/**
 * The receipts, by date and number.
 */
receipts: Array<RcdReceiptInfo>, 
/**
 * Collected in cash.
 */
cash: string, 
/**
 * Collected by check.
 */
check: string, 
/**
 * Everything collected.
 */
total: string, 
/**
 * By fund.
 */
funds: Array<RcdTotalInfo>, 
/**
 * By income account.
 */
accounts: Array<RcdTotalInfo>, 
/**
 * Accountability for official receipts.
 */
booklets: Array<RcdBookletInfo>, };

export type RcdPreviewInfo = { 
/**
 * The RCD.
 */
report: RcdReportInfo, 
/**
 * What to put right before it can be posted. Empty when it can.
 */
blocked: Array<string>, };

export type RcdDetailInfo = { 
/**
 * Its number and status.
 */
rcd: RcdInfo, 
/**
 * What it reports.
 */
report: RcdReportInfo, 
/**
 * The posted deposits of it recorded so far, oldest first (M3-04).
 */
deposits: Array<RcdDepositInfo>, 
/**
 * Today in the Philippines, for the printout, for example
 * `March 5, 2027`. The deposits are the ones recorded by then.
 */
printedOn: string, };

export type CreateBankAccountRequest = { 
/**
 * The bank.
 */
bankName: string, 
/**
 * The branch, or empty.
 */
branch: string, 
/**
 * The name on the account.
 */
accountName: string, 
/**
 * The account number.
 */
accountNumber: string, };

export type UpdateBankAccountRequest = { 
/**
 * The account's id.
 */
id: number, 
/**
 * The bank.
 */
bankName: string, 
/**
 * The branch, or empty.
 */
branch: string, 
/**
 * The name on the account.
 */
accountName: string, 
/**
 * The account number.
 */
accountNumber: string, };

export type BankAccountInfo = { 
/**
 * The account's id.
 */
id: number, 
/**
 * The bank.
 */
bankName: string, 
/**
 * The branch, or empty.
 */
branch: string, 
/**
 * The name on the account.
 */
accountName: string, 
/**
 * The account number.
 */
accountNumber: string, 
/**
 * `false` once deactivated.
 */
active: boolean, 
/**
 * `Active` or `Inactive`.
 */
status: string, 
/**
 * `true` once its bank and number are fixed.
 */
used: boolean, };

export type BankAccountsInfo = { 
/**
 * The accounts.
 */
accounts: Array<BankAccountInfo>, };

export type OpeningLineInfo = { 
/**
 * What it is.
 */
description: string, 
/**
 * `cash` or `check`.
 */
form: string, 
/**
 * The amount, without the peso sign.
 */
amount: string, };

export type OpeningAccountInfo = { 
/**
 * The account's id.
 */
id: number, 
/**
 * The balance, without the peso sign.
 */
amount: string, };

export type OpeningBalancesRequest = { 
/**
 * The start month, one of the `months` offered.
 */
startMonthId: number, 
/**
 * The undeposited money on hand.
 */
lines: Array<OpeningLineInfo>, 
/**
 * The balance of every bank account.
 */
accounts: Array<OpeningAccountInfo>, };

export type OpeningBalancesInfo = { 
/**
 * `true` once saved.
 */
saved: boolean, 
/**
 * What to set up first, or empty.
 */
notReady: string, 
/**
 * Why they can no longer be corrected, or empty.
 */
locked: string, 
/**
 * The months that can be the start month.
 */
months: Array<ReceiptOption>, 
/**
 * The saved start month, the only choice, or 0.
 */
startMonthId: number, 
/**
 * The saved start month in words, or empty.
 */
startMonth: string, 
/**
 * The undeposited money on hand.
 */
lines: Array<OpeningLineInfo>, 
/**
 * The balance of every bank account.
 */
accounts: Array<OpeningAccountInfo>, 
/**
 * The bank accounts, in the same order.
 */
accountLabels: Array<ReceiptOption>, 
/**
 * The most lines of money on hand.
 */
maxLines: number, };

export type LabelledAmount = { 
/**
 * What it is.
 */
label: string, 
/**
 * The amount.
 */
amount: string, };

export type OpeningPreviewInfo = { 
/**
 * The start month in words.
 */
startMonth: string, 
/**
 * Cash on hand.
 */
cash: string, 
/**
 * Checks on hand.
 */
check: string, 
/**
 * Each bank account and its balance.
 */
accounts: Array<LabelledAmount>, };

export type DepositItemInfo = { 
/**
 * The key to send back when it is ticked.
 */
key: string, 
/**
 * The RCD's number, or the opening line.
 */
description: string, 
/**
 * The last day it covers, `YYYY-MM-DD`.
 */
date: string, 
/**
 * `Cash` or `Checks`.
 */
form: string, 
/**
 * The amount.
 */
amount: string, };

export type DepositFormInfo = { 
/**
 * What to set up first, or empty.
 */
notReady: string, 
/**
 * Today, `YYYY-MM-DD`, the latest date allowed.
 */
today: string, 
/**
 * The first day of the start month, or empty.
 */
earliest: string, 
/**
 * The active bank accounts.
 */
accounts: Array<ReceiptOption>, 
/**
 * Everything undeposited, oldest first.
 */
items: Array<DepositItemInfo>, };

export type DepositRequest = { 
/**
 * The date on the slip, `YYYY-MM-DD`.
 */
date: string, 
/**
 * The bank account.
 */
bankAccountId: number, 
/**
 * The slip's reference.
 */
reference: string, 
/**
 * The keys of what was ticked.
 */
items: Array<string>, };

export type DepositPreviewInfo = { 
/**
 * The date in words.
 */
date: string, 
/**
 * The bank and account number.
 */
account: string, 
/**
 * The slip's reference.
 */
reference: string, 
/**
 * What it covers.
 */
items: Array<DepositItemInfo>, 
/**
 * The amount.
 */
total: string, };

export type ListDepositsRequest = { 
/**
 * The page, from 1.
 */
page: number, };

export type DepositIdRequest = { 
/**
 * The deposit's id.
 */
id: number, };

export type CancelDepositRequest = { 
/**
 * The deposit's id.
 */
id: number, 
/**
 * Why.
 */
reason: string, };

export type DepositInfo = { 
/**
 * The deposit's id.
 */
id: number, 
/**
 * The date, `YYYY-MM-DD`.
 */
date: string, 
/**
 * The bank and account number.
 */
account: string, 
/**
 * The slip's reference.
 */
reference: string, 
/**
 * The amount.
 */
total: string, 
/**
 * `Posted` or `Cancelled`.
 */
status: string, 
/**
 * Why it was cancelled, or empty.
 */
reason: string, 
/**
 * `true` while it is posted and its month is open.
 */
canCancel: boolean, };

export type DepositsInfo = { 
/**
 * The deposits, newest first.
 */
deposits: Array<DepositInfo>, 
/**
 * The page shown, from 1.
 */
page: number, 
/**
 * Pages in the list.
 */
pages: number, 
/**
 * Deposits in the list.
 */
total: number, };

export type DepositDetailInfo = { 
/**
 * The deposit.
 */
deposit: DepositInfo, 
/**
 * What it covers.
 */
items: Array<DepositItemInfo>, };

export type RcdDepositInfo = { 
/**
 * The deposit's id.
 */
id: number, 
/**
 * The bank and account number.
 */
account: string, 
/**
 * The slip's reference.
 */
reference: string, 
/**
 * The date, `YYYY-MM-DD`.
 */
date: string, 
/**
 * How much of this RCD it covers.
 */
amount: string, };

export type BankCreditFormInfo = { 
/**
 * What to set up first, or empty.
 */
notReady: string, 
/**
 * Today, `YYYY-MM-DD`, the latest date allowed.
 */
today: string, 
/**
 * The first day of the start month, or empty.
 */
earliest: string, 
/**
 * The active bank accounts.
 */
bankAccounts: Array<ReceiptOption>, 
/**
 * Active income accounts.
 */
accounts: Array<ReceiptOption>, 
/**
 * Active funds, in menu order.
 */
funds: Array<ReceiptOption>, 
/**
 * The General Fund, or the first active fund.
 */
defaultFundId: number | null, 
/**
 * Most lines on one credit.
 */
maxLines: number, };

export type BankCreditRequest = { 
/**
 * The date the bank credited it, `YYYY-MM-DD`.
 */
date: string, 
/**
 * The bank account.
 */
bankAccountId: number, 
/**
 * The bank's reference.
 */
reference: string, 
/**
 * Who or what it is from.
 */
source: string, 
/**
 * What it is for.
 */
lines: Array<ReceiptLineRequest>, };

export type BankCreditPreviewInfo = { 
/**
 * The date in words.
 */
date: string, 
/**
 * The bank and account number.
 */
account: string, 
/**
 * The bank's reference.
 */
reference: string, 
/**
 * Who or what it is from.
 */
source: string, 
/**
 * What it is for.
 */
lines: Array<LabelledAmount>, 
/**
 * The amount.
 */
total: string, };

export type ListBankCreditsRequest = { 
/**
 * The page, from 1.
 */
page: number, };

export type BankCreditIdRequest = { 
/**
 * The credit's id.
 */
id: number, };

export type CancelBankCreditRequest = { 
/**
 * The credit's id.
 */
id: number, 
/**
 * Why.
 */
reason: string, };

export type BankCreditInfo = { 
/**
 * The credit's id.
 */
id: number, 
/**
 * The date, `YYYY-MM-DD`.
 */
date: string, 
/**
 * The bank and account number.
 */
account: string, 
/**
 * The bank's reference.
 */
reference: string, 
/**
 * Who or what it is from.
 */
source: string, 
/**
 * The amount.
 */
total: string, 
/**
 * `Posted` or `Cancelled`.
 */
status: string, 
/**
 * Why it was cancelled, or empty.
 */
reason: string, 
/**
 * `true` while it is posted and its month is open.
 */
canCancel: boolean, };

export type BankCreditsInfo = { 
/**
 * The credits, newest first.
 */
credits: Array<BankCreditInfo>, 
/**
 * The page shown, from 1.
 */
page: number, 
/**
 * Pages in the list.
 */
pages: number, 
/**
 * Credits in the list.
 */
total: number, };

export type BankCreditDetailInfo = { 
/**
 * The credit.
 */
credit: BankCreditInfo, 
/**
 * What it is for.
 */
lines: Array<LabelledAmount>, };

export type CashbookFormInfo = { 
/**
 * What to set up first, or empty.
 */
notReady: string, 
/**
 * The months, newest first.
 */
months: Array<ReceiptOption>, 
/**
 * Every bank account, active ones first.
 */
accounts: Array<ReceiptOption>, };

export type CashbookRequest = { 
/**
 * One of the `months` offered.
 */
monthId: number, 
/**
 * The bank account, or nothing for cash in treasury.
 */
bankAccountId: number | null, };

export type CashbookLineInfo = { 
/**
 * The date, `YYYY-MM-DD`.
 */
date: string, 
/**
 * What it is.
 */
particulars: string, 
/**
 * The number of the RCD, slip or credit memo.
 */
reference: string, 
/**
 * What came in, or empty.
 */
received: string, 
/**
 * What went out, or empty.
 */
paid: string, 
/**
 * The balance after it.
 */
balance: string, };

export type CashbookInfo = { 
/**
 * The month in words.
 */
month: string, 
/**
 * The balance before the first entry.
 */
opening: string, 
/**
 * The entries in order.
 */
lines: Array<CashbookLineInfo>, 
/**
 * Everything that came in.
 */
totalIn: string, 
/**
 * Everything that went out.
 */
totalOut: string, 
/**
 * The balance after the last entry.
 */
closing: string, 
/**
 * The receipts that are not in an RCD yet, so not in this book, or
 * empty.
 */
unreported: string, 
/**
 * For the printout: the barangay's name.
 */
barangayName: string, 
/**
 * City or municipality.
 */
municipality: string, 
/**
 * Province.
 */
province: string, 
/**
 * The Treasurer who certifies it.
 */
treasurerName: string, 
/**
 * The bank and branch, or empty for cash in treasury.
 */
bank: string, 
/**
 * The name the bank account is under, or empty.
 */
accountName: string, 
/**
 * The bank account's number, or empty.
 */
accountNumber: string, 
/**
 * The date the month was closed, in words, or empty while it is open.
 */
closedOn: string, 
/**
 * Today, in words.
 */
printedOn: string, };

export type MonthInfo = { 
/**
 * The accounting period's id.
 */
id: number, 
/**
 * The month in words.
 */
label: string, 
/**
 * `Open` or `Closed`.
 */
status: string, 
/**
 * Who closed or reopened it last, when and why, or empty.
 */
note: string, 
/**
 * `true` if this user can close it next.
 */
canClose: boolean, 
/**
 * `true` if this user can reopen it.
 */
canReopen: boolean, };

export type MonthsInfo = { 
/**
 * The months, newest first. Empty before the opening balances.
 */
months: Array<MonthInfo>, };

export type MonthIdRequest = { 
/**
 * The accounting period's id.
 */
id: number, };

export type ClosePreviewInfo = { 
/**
 * The month in words.
 */
month: string, 
/**
 * What must be put right first. Empty when it can be closed.
 */
blocked: Array<string>, 
/**
 * What to check. It does not stop the closing.
 */
warnings: Array<string>, 
/**
 * The closing balance of each cashbook.
 */
balances: Array<LabelledAmount>, 
/**
 * The Treasurer's name its printout will show.
 */
treasurerName: string, };

export type ReopenMonthRequest = { 
/**
 * The accounting period's id.
 */
id: number, 
/**
 * Why.
 */
reason: string, };

export type BudgetFormInfo = { 
/**
 * What to set up first, or empty.
 */
notReady: string, 
/**
 * The fiscal years, newest first.
 */
years: Array<ReceiptOption>, 
/**
 * The year to show first: the current one, or the newest.
 */
yearId: number, 
/**
 * Today, `YYYY-MM-DD`, the latest ordinance date allowed.
 */
today: string, 
/**
 * Active expense accounts, for a user who may change budgets.
 */
accounts: Array<ReceiptOption>, 
/**
 * Active funds, in menu order, for a user who may change budgets.
 */
funds: Array<ReceiptOption>, 
/**
 * The General Fund, or the first active fund.
 */
defaultFundId: number | null, 
/**
 * The expense classes, in the order of the statement.
 */
classes: Array<AccountClassOption>, 
/**
 * Where the money of a supplemental budget can come from.
 */
sources: Array<AccountClassOption>, };

export type BudgetRequest = { 
/**
 * The fiscal year.
 */
fiscalYearId: number, };

export type BudgetIdRequest = { 
/**
 * The budget.
 */
id: number, };

export type SaveBudgetOrdinanceRequest = { 
/**
 * The draft.
 */
id: number, 
/**
 * Its number, or empty for now.
 */
ordinanceNumber: string, 
/**
 * Its date, `YYYY-MM-DD`, or empty for now.
 */
ordinanceDate: string, 
/**
 * The key of a supplemental budget's source of funds, or empty.
 */
fundingSource: string, };

export type SaveBudgetItemRequest = { 
/**
 * The draft.
 */
id: number, 
/**
 * The item to replace, or `null` to add one.
 */
itemId: number | null, 
/**
 * The expense account.
 */
accountId: number, 
/**
 * The fund.
 */
fundId: number, 
/**
 * The key of the expense class.
 */
expenseClass: string, 
/**
 * The amount as typed, without a sign.
 */
amount: string, 
/**
 * `true` if a supplemental budget takes the amount out of the item.
 */
reduces: boolean, };

export type RemoveBudgetItemRequest = { 
/**
 * The draft.
 */
id: number, 
/**
 * The item.
 */
itemId: number, };

export type CancelBudgetRequest = { 
/**
 * The budget.
 */
id: number, 
/**
 * Why it is cancelled.
 */
reason: string, };

export type BudgetItemInfo = { 
/**
 * The item.
 */
id: number, 
/**
 * The expense account.
 */
accountId: number, 
/**
 * The fund.
 */
fundId: number, 
/**
 * The key of the expense class.
 */
expenseClass: string, 
/**
 * The name of the expense class.
 */
classLabel: string, 
/**
 * The account's code and title.
 */
account: string, 
/**
 * The fund's code.
 */
fund: string, 
/**
 * The amount, for example `₱1,234.50`.
 */
amount: string, 
/**
 * `true` if a supplemental budget takes the amount out of the item.
 */
reduces: boolean, 
/**
 * `true` if what is left at year end continues into the next year.
 */
continuing: boolean, };

export type BudgetTotalsInfo = { 
/**
 * Each expense class that has items.
 */
classes: Array<LabelledAmount>, 
/**
 * Each fund that has items.
 */
funds: Array<LabelledAmount>, 
/**
 * Everything.
 */
total: string, 
/**
 * What is added.
 */
added: string, 
/**
 * What is taken out, without a sign.
 */
reduced: string, };

export type BudgetEntryInfo = { 
/**
 * The budget.
 */
id: number, 
/**
 * Its fiscal year.
 */
year: number, 
/**
 * `true` for a supplemental budget, `false` for an annual one.
 */
supplemental: boolean, 
/**
 * The key of a supplemental budget's source of funds, or empty.
 */
fundingSource: string, 
/**
 * The name of that source, or empty.
 */
fundingLabel: string, 
/**
 * The ordinance number. A draft may still lack it.
 */
ordinanceNumber: string, 
/**
 * The ordinance date, `YYYY-MM-DD`. A draft may still lack it.
 */
ordinanceDate: string, 
/**
 * How many items it has.
 */
itemCount: number, 
/**
 * The sum of its items.
 */
total: string, 
/**
 * `Draft`, `Posted` or `Cancelled`.
 */
status: string, 
/**
 * Why it was cancelled, or empty.
 */
reason: string, 
/**
 * `true` for a draft, if this user may change it.
 */
canEdit: boolean, 
/**
 * `true` for a posted budget, if this user may cancel it.
 */
canCancel: boolean, 
/**
 * `true` for a cancelled budget, if this user may start a draft from it now.
 */
canCopy: boolean, };

export type BudgetInfo = { 
/**
 * Each posted budget item, by class, fund and account.
 */
items: Array<BudgetItemInfo>, 
/**
 * The items added up.
 */
totals: BudgetTotalsInfo, 
/**
 * The year's annual budgets, newest first.
 */
entries: Array<BudgetEntryInfo>, 
/**
 * `true` if this user may start the annual budget now.
 */
canStart: boolean, 
/**
 * The year's supplemental budgets, newest first.
 */
supplementals: Array<BudgetEntryInfo>, 
/**
 * `true` if this user may start a supplemental budget now.
 */
canStartSupplemental: boolean, 
/**
 * `true` if this user may mark a posted item as continuing.
 */
canMark: boolean, 
/**
 * What continues into this year from earlier ones. Not part of `totals`.
 */
continuing: Array<ContinuingItemInfo>, 
/**
 * The sum of `continuing`.
 */
continuingTotal: string, };

export type ContinuingItemInfo = { 
/**
 * The fiscal year it was appropriated in.
 */
year: number, 
/**
 * The item, with what is left of it.
 */
item: BudgetItemInfo, };

export type SetContinuingRequest = { 
/**
 * The posted budget item.
 */
id: number, 
/**
 * `true` to mark it, `false` to take the mark away.
 */
continuing: boolean, };

export type BudgetDetailInfo = { 
/**
 * The budget.
 */
entry: BudgetEntryInfo, 
/**
 * Its items, by class, fund and account.
 */
items: Array<BudgetItemInfo>, 
/**
 * The items added up.
 */
totals: BudgetTotalsInfo, };

export type SaobRequest = { 
/**
 * The fiscal year.
 */
fiscalYearId: number, 
/**
 * The last month it covers, 1 to 12, or 0 for the current one. A past
 * year then ends in December and a later one in January.
 */
month: number, };

export type SaobAmountsInfo = { 
/**
 * From the annual budget.
 */
original: string, 
/**
 * The net change by supplemental budgets.
 */
supplemental: string, 
/**
 * Both together.
 */
total: string, 
/**
 * What posted disbursement vouchers obligate.
 */
obligations: string, 
/**
 * What is left.
 */
balance: string, };

export type SaobItemInfo = { 
/**
 * The fiscal year it was appropriated in.
 */
year: number, 
/**
 * The account's code and title.
 */
account: string, 
/**
 * The fund's short code.
 */
fund: string, 
/**
 * Its amounts.
 */
amounts: SaobAmountsInfo, };

export type SaobClassInfo = { 
/**
 * The class in words.
 */
label: string, 
/**
 * Its items.
 */
items: Array<SaobItemInfo>, 
/**
 * Their sum.
 */
subtotal: SaobAmountsInfo, };

export type SaobPartInfo = { 
/**
 * Each class that has items.
 */
classes: Array<SaobClassInfo>, 
/**
 * The sum of the classes.
 */
total: SaobAmountsInfo, };

export type SaobInfo = { 
/**
 * The fiscal year.
 */
year: number, 
/**
 * The last month it covers, 1 to 12.
 */
month: number, 
/**
 * The months to choose from.
 */
months: Array<ReceiptOption>, 
/**
 * Its last day, in words.
 */
asOf: string, 
/**
 * That the month has not ended yet, or empty.
 */
state: string, 
/**
 * Why the obligations are zero.
 */
obligationsNote: string, 
/**
 * That the layout is provisional.
 */
layoutNote: string, 
/**
 * The year's own appropriations.
 */
current: SaobPartInfo, 
/**
 * What continues from earlier years.
 */
continuing: SaobPartInfo, 
/**
 * Both parts together.
 */
total: SaobAmountsInfo, 
/**
 * For the printout: the barangay's name.
 */
barangayName: string, 
/**
 * City or municipality.
 */
municipality: string, 
/**
 * Province.
 */
province: string, 
/**
 * The Punong Barangay who notes it.
 */
punongBarangayName: string, 
/**
 * Today, in words.
 */
printedOn: string, };

export type ListSuppliersRequest = { 
/**
 * Part of a name or TIN; empty lists every supplier.
 */
query: string, };

export type CreateSupplierRequest = { 
/**
 * The name. The only field that is required.
 */
name: string, 
/**
 * The address, or empty.
 */
address: string, 
/**
 * The Taxpayer Identification Number, or empty.
 */
tin: string, 
/**
 * The contact number, or empty.
 */
contactNumber: string, };

export type UpdateSupplierRequest = { 
/**
 * The supplier's id.
 */
id: number, 
/**
 * The name.
 */
name: string, 
/**
 * The address, or empty.
 */
address: string, 
/**
 * The Taxpayer Identification Number, or empty.
 */
tin: string, 
/**
 * The contact number, or empty.
 */
contactNumber: string, };

export type SupplierInfo = { 
/**
 * The supplier's id.
 */
id: number, 
/**
 * The name.
 */
name: string, 
/**
 * The address, or empty.
 */
address: string, 
/**
 * The Taxpayer Identification Number, or empty.
 */
tin: string, 
/**
 * The contact number, or empty.
 */
contactNumber: string, 
/**
 * `false` once deactivated.
 */
active: boolean, 
/**
 * `Active` or `Inactive`.
 */
status: string, };

export type SuppliersInfo = { 
/**
 * The suppliers that match the search, active ones first, by name.
 */
suppliers: Array<SupplierInfo>, 
/**
 * How many suppliers exist in all.
 */
total: number, };

export type VoucherFormRequest = { 
/**
 * The voucher's date, `YYYY-MM-DD`, or empty for today.
 */
date: string, };

export type VoucherFormInfo = { 
/**
 * What to set up first, or empty.
 */
notReady: string, 
/**
 * Today, `YYYY-MM-DD`, the latest date allowed.
 */
today: string, 
/**
 * The first day of the start month, or empty.
 */
earliest: string, 
/**
 * The active bank accounts.
 */
bankAccounts: Array<ReceiptOption>, 
/**
 * The active suppliers.
 */
suppliers: Array<ReceiptOption>, 
/**
 * The budget items of the date, each with what is left to obligate.
 */
items: Array<ReceiptOption>, 
/**
 * Why there are no budget items, or empty.
 */
itemsNote: string, 
/**
 * Most budget items on one voucher.
 */
maxLines: number, };

export type VoucherLineRequest = { 
/**
 * The budget item.
 */
itemId: number, 
/**
 * The amount as typed.
 */
amount: string, };

export type VoucherRequest = { 
/**
 * The date of the voucher and its check, `YYYY-MM-DD`.
 */
date: string, 
/**
 * The supplier paid, or `null` for a typed payee.
 */
supplierId: number | null, 
/**
 * A typed payee's name.
 */
payeeName: string, 
/**
 * A typed payee's address, or empty.
 */
payeeAddress: string, 
/**
 * A typed payee's TIN, or empty.
 */
payeeTin: string, 
/**
 * What it is for.
 */
particulars: string, 
/**
 * The bank account.
 */
bankAccountId: number, 
/**
 * The number printed on the check.
 */
checkNumber: string, 
/**
 * What it is charged to.
 */
lines: Array<VoucherLineRequest>, };

export type VoucherPreviewInfo = { 
/**
 * The date in words.
 */
date: string, 
/**
 * Who is paid.
 */
payee: string, 
/**
 * The payee's address, or empty.
 */
address: string, 
/**
 * The payee's TIN, or empty.
 */
tin: string, 
/**
 * What it is for.
 */
particulars: string, 
/**
 * The bank and account number.
 */
account: string, 
/**
 * The check number.
 */
checkNumber: string, 
/**
 * What it is charged to.
 */
lines: Array<LabelledAmount>, 
/**
 * The amount of the check.
 */
total: string, 
/**
 * A warning if the check is more than the bank book balance, or empty.
 */
warning: string, };

export type ListVouchersRequest = { 
/**
 * Part of a number, payee, particulars or check number; empty lists all.
 */
query: string, 
/**
 * The page, from 1.
 */
page: number, };

export type VoucherIdRequest = { 
/**
 * The voucher's id.
 */
id: number, };

export type CancelVoucherRequest = { 
/**
 * The voucher's id.
 */
id: number, 
/**
 * Why.
 */
reason: string, };

export type ReplaceCheckRequest = { 
/**
 * The voucher's id.
 */
id: number, 
/**
 * The number of the new check.
 */
checkNumber: string, 
/**
 * What happened to the old one.
 */
reason: string, };

export type VoucherInfo = { 
/**
 * The voucher's id.
 */
id: number, 
/**
 * The voucher number.
 */
number: string, 
/**
 * The date, `YYYY-MM-DD`.
 */
date: string, 
/**
 * Who is paid.
 */
payee: string, 
/**
 * What it is for.
 */
particulars: string, 
/**
 * The bank and account number.
 */
account: string, 
/**
 * Its check, or the last one if it is cancelled.
 */
checkNumber: string, 
/**
 * The amount.
 */
total: string, 
/**
 * `Posted` or `Cancelled`.
 */
status: string, 
/**
 * Why it was cancelled, or empty.
 */
reason: string, };

export type VouchersInfo = { 
/**
 * The vouchers, newest first.
 */
vouchers: Array<VoucherInfo>, 
/**
 * The page shown, from 1.
 */
page: number, 
/**
 * Pages in the list.
 */
pages: number, 
/**
 * Vouchers that match the search.
 */
total: number, 
/**
 * `true` if the user may post a voucher.
 */
canPost: boolean, };

export type VoucherDetailInfo = { 
/**
 * The voucher.
 */
voucher: VoucherInfo, 
/**
 * The payee's address, or empty.
 */
address: string, 
/**
 * The payee's TIN, or empty.
 */
tin: string, 
/**
 * What it is charged to.
 */
lines: Array<LabelledAmount>, 
/**
 * Its checks, the first one first.
 */
checks: Array<CheckInfo>, 
/**
 * `true` if the user may cancel it now.
 */
canCancel: boolean, 
/**
 * `true` if the user may replace its check now.
 */
canReplaceCheck: boolean, };

export type ListChecksRequest = { 
/**
 * Only this bank account, or `null` for all.
 */
bankAccountId: number | null, 
/**
 * Only this month, or `null` for all.
 */
monthId: number | null, 
/**
 * The page, from 1.
 */
page: number, };

export type CheckInfo = { 
/**
 * The check's id.
 */
id: number, 
/**
 * The date, `YYYY-MM-DD`.
 */
date: string, 
/**
 * The number as printed.
 */
number: string, 
/**
 * The bank and account number.
 */
account: string, 
/**
 * The number of its voucher.
 */
voucher: string, 
/**
 * Who it pays.
 */
payee: string, 
/**
 * The amount written on it.
 */
amount: string, 
/**
 * `Issued` or `Cancelled`.
 */
status: string, 
/**
 * Why it was cancelled, or empty.
 */
reason: string, };

export type CheckRegisterInfo = { 
/**
 * The bank accounts to choose from.
 */
accounts: Array<ReceiptOption>, 
/**
 * The months to choose from, newest first.
 */
months: Array<ReceiptOption>, 
/**
 * The checks, newest first.
 */
checks: Array<CheckInfo>, 
/**
 * The page shown, from 1.
 */
page: number, 
/**
 * Pages in the list.
 */
pages: number, 
/**
 * Issued checks on all pages.
 */
issued: number, 
/**
 * Cancelled checks on all pages.
 */
cancelled: number, 
/**
 * What the issued checks on all pages add up to.
 */
issuedTotal: string, };

export type ListAuditLogRequest = { 
/**
 * The first date, `YYYY-MM-DD`, or empty for no limit.
 */
from: string, 
/**
 * The last date, `YYYY-MM-DD`, or empty for no limit.
 */
to: string, 
/**
 * The page, from 1.
 */
page: number, };

export type AuditFieldInfo = { 
/**
 * The field name.
 */
name: string, 
/**
 * The value before, empty if the field was not there.
 */
before: string, 
/**
 * The value after, empty if the field was not there.
 */
after: string, };

export type AuditEntryInfo = { 
/**
 * Position in the chain.
 */
id: number, 
/**
 * Philippine date and time, `YYYY-MM-DD HH:MM:SS`.
 */
when: string, 
/**
 * The username, or `System` for events with no signed-in user.
 */
user: string, 
/**
 * What was done, `module.verb`.
 */
action: string, 
/**
 * The record affected, for example `fund 3`.
 */
record: string, 
/**
 * Each field before and after.
 */
fields: Array<AuditFieldInfo>, };

export type AuditLogInfo = { 
/**
 * The entries, newest first.
 */
entries: Array<AuditEntryInfo>, 
/**
 * The page shown, from 1.
 */
page: number, 
/**
 * Pages in the filtered list.
 */
pages: number, 
/**
 * Entries in the filtered list.
 */
total: number, 
/**
 * `true` if the audit chain passed its tamper check at startup.
 */
chainIntact: boolean, 
/**
 * The tamper check's result in plain language.
 */
chainStatus: string, };

export type AboutInfo = { 
/**
 * The product name.
 */
appName: string, 
/**
 * The app version.
 */
version: string, 
/**
 * The license note.
 */
license: string, 
/**
 * How the app works offline.
 */
offline: string, };

export type UserSummary = { 
/**
 * The user's id.
 */
id: number, 
/**
 * The username.
 */
username: string, 
/**
 * The full name.
 */
fullName: string, 
/**
 * The role key, for example `treasurer`.
 */
role: string, 
/**
 * The role's name, for example `Treasurer`.
 */
roleName: string, };

export type FeatureSummary = { 
/**
 * The key, `module.feature`.
 */
key: string, 
/**
 * The requirement's name.
 */
name: string, 
/**
 * `true` if it can be switched off locally.
 */
switchable: boolean, };

export type MenuEntry = { 
/**
 * The page's route key, for example `dashboard`.
 */
key: string, 
/**
 * The label shown in the sidebar.
 */
label: string, };

export type SessionInfo = { 
/**
 * Who is signed in.
 */
user: UserSummary, 
/**
 * The role's permission keys, `module.action`.
 */
permissions: Array<string>, 
/**
 * The features that are on.
 */
features: Array<FeatureSummary>, 
/**
 * `true` while the audit log failed its tamper check: records can be
 * viewed, nothing can be changed.
 */
readOnly: boolean, 
/**
 * `true` if the password must be changed before anything else.
 */
mustChangePassword: boolean, 
/**
 * Minutes of inactivity before the auto-lock.
 */
autoLockMinutes: number, 
/**
 * The barangay's name for the header, or `null` until the barangay
 * profile is set up.
 */
barangayName: string | null, 
/**
 * The pages this user may open, in sidebar order.
 */
menu: Array<MenuEntry>, 
/**
 * The app's text size, `normal` or `larger` (Display settings).
 */
textSize: string, };

export type WidgetEntry = { 
/**
 * The widget's key, which picks its component in the UI.
 */
key: string, 
/**
 * The title shown above the widget.
 */
title: string, };

export type DashboardInfo = { 
/**
 * Today's date in the Philippines, `YYYY-MM-DD`.
 */
today: string, 
/**
 * Today's date in words, for example `Friday, 18 December 2026`.
 */
todayLabel: string, 
/**
 * The last backup's date and time in words, or `Never` (M4-03). `null`
 * for a user who cannot make backups.
 */
lastBackup: string | null, 
/**
 * The widgets this user sees, in dashboard order. Empty until later
 * milestones add widgets.
 */
widgets: Array<WidgetEntry>, };

export type BackupInfo = { 
/**
 * The last backup's date and time in words, or `Never`.
 */
lastBackup: string, 
/**
 * The folder picked for backups since the app started, if any.
 */
folder: string | null, 
/**
 * Fewest characters in a backup password.
 */
minPasswordChars: number, };

export type CreateBackupRequest = { 
/**
 * The backup password. It is not saved anywhere.
 */
password: string, };

export type BackupResult = { 
/**
 * The new file's name.
 */
fileName: string, 
/**
 * The Backup page after it.
 */
info: BackupInfo, };

export type RestoreFileInfo = { 
/**
 * The file picked, if any.
 */
file: string | null, };

export type CheckRestoreRequest = { 
/**
 * The backup password. It is not saved anywhere.
 */
password: string, };

export type RestorePreview = { 
/**
 * The backup file's name.
 */
fileName: string, 
/**
 * The barangay the records belong to, or that its profile is not set up.
 */
barangayName: string, 
/**
 * Its city or municipality, and province, if known.
 */
place: string | null, 
/**
 * Date and time of the newest entry in its audit log, in words.
 */
newestRecord: string, 
/**
 * `true` if it came from an older version and was upgraded.
 */
upgraded: boolean, 
/**
 * The folder where the records now on this computer will be kept, or
 * `None` if there are none.
 */
keptIn: string | null, };

export type RestoreRequest = { 
/**
 * Must be `true`: the user has seen the preview and confirmed.
 */
confirmed: boolean, };

export type RestoreResult = { 
/**
 * Where the replaced records are kept, if there were any.
 */
kept: string | null, };

export type CommandErrorKind = "databaseUnavailable" | "notSignedIn" | "sessionEnded" | "passwordChangeRequired" | "featureUnavailable" | "permissionDenied" | "readOnly" | "failed";

export type CommandError = { 
/**
 * Why.
 */
kind: CommandErrorKind, 
/**
 * What to tell the user.
 */
message: string, };
