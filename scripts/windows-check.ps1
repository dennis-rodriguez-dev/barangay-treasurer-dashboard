# Manual Windows check, for the few things CI cannot test (screens, real
# desktop behaviour). Run it from the repository folder in PowerShell, with
# the app closed:
#
#     powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\windows-check.ps1
#
# What it does:
#   1. Records SHA-256 fingerprints of your real development database files and
#      confirms your real key is in Credential Manager.
#   2. Starts the app (npx tauri dev) in a DISPOSABLE development profile:
#      a throwaway database in %TEMP%\btd-dev-profiles\<name> and a throwaway
#      key named ph.dennisrodriguez.barangaytreasurer/dev-profile-<name>.
#      You look at the screens the pull request asks you to check, then close
#      the app with its window's close button.
#   3. Confirms the profile was used, and that your real database files and
#      key are exactly as before.
#   4. Deletes the throwaway database and key (unless -Keep), and prints a
#      PASS / FAIL summary to paste into the pull request.
#
# It never reads, changes or deletes your real database or key.
#
# Options:
#   -ProfileName <name>  Profile name (default: check). Lowercase letters,
#                        digits and hyphens, up to 32 characters.
#   -Keep                Keep the throwaway database and key for another run.
#   -NoApp               Skip starting the app (only fingerprints and cleanup).
#   -WithAccounts        Before starting the app, create synthetic accounts
#                        (admin, treasurer, encoder, viewer) in the profile and
#                        print their random passwords and the Administrator's
#                        recovery code. Disposable profile only.

param(
    [string] $ProfileName = 'check',
    [switch] $Keep,
    [switch] $NoApp,
    [switch] $WithAccounts
)

$ErrorActionPreference = 'Stop'

$identifier = 'ph.dennisrodriguez.barangaytreasurer'
$realDir = Join-Path $env:LOCALAPPDATA $identifier
$realKey = "$identifier/database-key"
$profileKey = "$identifier/dev-profile-$ProfileName"
$profileDir = Join-Path (Join-Path ([IO.Path]::GetTempPath()) 'btd-dev-profiles') $ProfileName

if ($ProfileName -notmatch '^[a-z0-9](?:[a-z0-9-]{0,30}[a-z0-9])?$') {
    throw 'Profile name: use 1 to 32 lowercase letters, digits or hyphens, not starting or ending with a hyphen.'
}
if (-not (Test-Path 'src-tauri/tauri.conf.json')) {
    throw 'Run this from the repository folder (the one that contains src-tauri).'
}
if (Get-Process -Name 'app', 'Barangay Treasurer Dashboard' -ErrorAction SilentlyContinue) {
    throw 'The app is running. Close it first, so your real database is not in use.'
}

$results = [System.Collections.Generic.List[string]]::new()
$failed = 0
function Check([bool] $ok, [string] $what) {
    $line = if ($ok) { "PASS  $what" } else { "FAIL  $what" }
    if (-not $ok) { $script:failed++ }
    $results.Add($line)
    Write-Host $line -ForegroundColor ($(if ($ok) { 'Green' } else { 'Red' }))
}
function Test-Credential([string] $target) {
    [bool](cmdkey /list | Select-String -SimpleMatch $target)
}
function Get-RealFingerprint {
    if (-not (Test-Path $realDir)) { return '(no real database folder)' }
    $files = Get-ChildItem $realDir -Filter 'treasurer.db*' -File | Sort-Object Name
    if (-not $files) { return '(no real database files)' }
    ($files | ForEach-Object { "$($_.Name)=$((Get-FileHash $_.FullName).Hash)" }) -join "`n"
}
function Remove-Profile {
    if (Test-Credential $profileKey) { cmdkey /delete:$profileKey | Out-Null }
    if (Test-Path $profileDir) { Remove-Item -Recurse -Force $profileDir }
}

Write-Host "== Step 1: fingerprint your real database and key" -ForegroundColor Cyan
$realBefore = Get-RealFingerprint
$keyBefore = Test-Credential $realKey
Write-Host $realBefore
Write-Host "Real key present: $keyBefore"

if (-not $Keep) {
    # Start from an empty profile, so the check sees a genuine first run.
    Remove-Profile
}

if ($WithAccounts -and -not $NoApp) {
    Write-Host ''
    Write-Host "== Step 2a: create synthetic accounts in the disposable profile '$ProfileName'" -ForegroundColor Cyan
    cargo run -q -p treasurer-storage --example dev_profile_accounts -- $ProfileName
    Check ($LASTEXITCODE -eq 0) 'Synthetic accounts created in the disposable profile'
    if ($LASTEXITCODE -ne 0) {
        throw 'The synthetic accounts could not be created. If the profile was kept with -Keep, run again without it.'
    }
    Write-Host 'Keep this window open: you need the passwords and the recovery code above.' -ForegroundColor Yellow
}

if (-not $NoApp) {
    Write-Host ''
    Write-Host "== Step 2: start the app in the disposable profile '$ProfileName'" -ForegroundColor Cyan
    Write-Host 'The app window should show a blue line: "Development profile ... a disposable test database and key."'
    Write-Host 'Do the checks listed in the pull request, then close the app with its window close button (not Ctrl+C).'
    $env:BTD_DEV_PROFILE = $ProfileName
    try {
        npx tauri dev
    }
    finally {
        Remove-Item Env:BTD_DEV_PROFILE -ErrorAction SilentlyContinue
    }

    Write-Host ''
    Write-Host '== Step 3: check what the app used' -ForegroundColor Cyan
    Check (Test-Path (Join-Path $profileDir 'treasurer.db')) "Throwaway database created in $profileDir"
    Check (Test-Credential $profileKey) "Throwaway key saved as $profileKey"
}

Check ((Get-RealFingerprint) -eq $realBefore) 'Real database files unchanged (SHA-256)'
Check ((Test-Credential $realKey) -eq $keyBefore) 'Real key unchanged in Credential Manager'

if (-not $Keep) {
    Write-Host ''
    Write-Host '== Step 4: remove the throwaway database and key' -ForegroundColor Cyan
    Remove-Profile
    Check (-not (Test-Path $profileDir) -and -not (Test-Credential $profileKey)) 'Throwaway database and key removed'
}

Write-Host ''
Write-Host '== Summary (paste this into the pull request) ==' -ForegroundColor Cyan
$results | ForEach-Object { Write-Host $_ }
if ($failed -gt 0) {
    Write-Host "$failed check(s) FAILED." -ForegroundColor Red
    exit 1
}
Write-Host 'All checks passed.' -ForegroundColor Green
