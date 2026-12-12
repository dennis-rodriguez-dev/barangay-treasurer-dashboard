# Windows app smoke test, run by .github/workflows/windows-app.yml on a fresh
# GitHub-hosted Windows runner. It must never run on a developer PC: it
# creates the app's real database and key for the runner's user.
#
# It checks, with the app's own network access blocked by the firewall:
#   1. A release build starts, creates an encrypted database in the normal
#      app data folder and saves its key in Credential Manager, and it
#      IGNORES BTD_DEV_PROFILE (the disposable profile is debug-only).
#   2. The release build starts again and reopens the same database.
#   3. A debug build with BTD_DEV_PROFILE uses only the disposable folder and
#      key, and leaves the real database byte-for-byte unchanged.
#   4. A debug build with an invalid profile name opens no database at all
#      and leaves the real database unchanged.
#
# Usage (CI only): pwsh scripts/ci/windows-smoke.ps1 -ReleaseExe <path> -DebugExe <path>

param(
    [Parameter(Mandatory)] [string] $ReleaseExe,
    [Parameter(Mandatory)] [string] $DebugExe,
    [int] $Seconds = 25
)

$ErrorActionPreference = 'Stop'

if ($env:GITHUB_ACTIONS -ne 'true') {
    throw 'This script runs only on a GitHub Actions runner. On your PC, use scripts/windows-check.ps1.'
}

$identifier = 'ph.dennisrodriguez.barangaytreasurer'
$realDir = Join-Path $env:LOCALAPPDATA $identifier
$realDb = Join-Path $realDir 'treasurer.db'
$realKey = "$identifier/database-key"
$profilesDir = Join-Path ([IO.Path]::GetTempPath()) 'btd-dev-profiles'
$logDir = Join-Path $env:RUNNER_TEMP 'btd-smoke-logs'
New-Item -ItemType Directory -Force $logDir | Out-Null

if (Test-Path $realDb) { throw "Refusing to run: $realDb already exists." }

$failures = [System.Collections.Generic.List[string]]::new()
function Check([bool] $ok, [string] $what) {
    if ($ok) { Write-Host "PASS  $what" } else { Write-Host "FAIL  $what"; $failures.Add($what) }
}

function Test-Credential([string] $target) {
    [bool](cmdkey /list | Select-String -SimpleMatch $target)
}

function Get-RealHashes {
    if (-not (Test-Path $realDir)) { return '' }
    (Get-ChildItem $realDir -Filter 'treasurer.db*' -File | Sort-Object Name |
        ForEach-Object { "$($_.Name)=$((Get-FileHash $_.FullName).Hash)" }) -join ';'
}

function Test-Encrypted([string] $path) {
    $bytes = [IO.File]::ReadAllBytes($path)
    $header = [Text.Encoding]::ASCII.GetString($bytes, 0, [Math]::Min(15, $bytes.Length))
    ($bytes.Length -gt 0) -and ($header -ne 'SQLite format 3')
}

# Starts the app with its outbound network blocked, checks it is still
# running after $Seconds, then closes its window. Returns its console output.
function Invoke-App([string] $exe, [string] $profileName, [string] $label) {
    $rule = "btd-smoke-$label"
    New-NetFirewallRule -DisplayName $rule -Direction Outbound -Program $exe -Action Block | Out-Null
    try {
        if ($profileName) { $env:BTD_DEV_PROFILE = $profileName } else { Remove-Item Env:BTD_DEV_PROFILE -ErrorAction SilentlyContinue }
        $out = Join-Path $logDir "$label.out.txt"
        $err = Join-Path $logDir "$label.err.txt"
        $process = Start-Process -FilePath $exe -PassThru -RedirectStandardOutput $out -RedirectStandardError $err
        Start-Sleep -Seconds $Seconds
        Check (-not $process.HasExited) "$label - app is still running after $Seconds s (network blocked)"
        if (-not $process.HasExited) {
            $null = $process.CloseMainWindow()
            if (-not $process.WaitForExit(20000)) { Stop-Process -Id $process.Id -Force }
        }
        Start-Sleep -Seconds 2
        return ((Get-Content $out -Raw -ErrorAction SilentlyContinue) + (Get-Content $err -Raw -ErrorAction SilentlyContinue))
    }
    finally {
        Remove-Item Env:BTD_DEV_PROFILE -ErrorAction SilentlyContinue
        Remove-NetFirewallRule -DisplayName $rule -ErrorAction SilentlyContinue
    }
}

Write-Host "== 1. Release build, first start (BTD_DEV_PROFILE set, must be ignored)"
$null = Invoke-App $ReleaseExe 'ci-ignored' 'release-first'
Check (Test-Path $realDb) 'release - database created in the normal app data folder'
Check ((Test-Path $realDb) -and (Test-Encrypted $realDb)) 'release - database file is encrypted (no plain SQLite header)'
Check (Test-Credential $realKey) 'release - key saved in Credential Manager under the real name'
Check (-not (Test-Path (Join-Path $profilesDir 'ci-ignored'))) 'release - no development profile folder created'
Check (-not (Test-Credential "$identifier/dev-profile-ci-ignored")) 'release - no development profile key created'

Write-Host "== 2. Release build, second start (reopen)"
$before = Get-RealHashes
$null = Invoke-App $ReleaseExe $null 'release-reopen'
Check (Test-Path $realDb) 'release - database still present after reopening'
Check (Test-Credential $realKey) 'release - same key still present after reopening'
Check ($before -ne '') 'release - database files were found to fingerprint'

Write-Host "== 3. Debug build with a disposable profile"
$before = Get-RealHashes
$output = Invoke-App $DebugExe 'ci-smoke' 'debug-profile'
$profileDb = Join-Path (Join-Path $profilesDir 'ci-smoke') 'treasurer.db'
Check (Test-Path $profileDb) 'debug profile - database created in the profile folder'
Check ((Test-Path $profileDb) -and (Test-Encrypted $profileDb)) 'debug profile - profile database is encrypted'
Check (Test-Credential "$identifier/dev-profile-ci-smoke") 'debug profile - key saved under the profile credential name'
Check ($output -match 'database ready: dev_profile=Some\("ci-smoke"\)') 'debug profile - app reported the database ready in the profile'
Check ((Get-RealHashes) -eq $before) 'debug profile - real database files unchanged (SHA-256)'
Check (Test-Credential $realKey) 'debug profile - real key still present'

Write-Host "== 4. Debug build with an invalid profile name"
$before = Get-RealHashes
$output = Invoke-App $DebugExe '../escape' 'debug-invalid'
Check ($output -match 'database not opened: The development profile name') 'invalid profile - refused with a clear message'
Check ($output -notmatch 'database ready') 'invalid profile - no database was opened'
Check ((Get-RealHashes) -eq $before) 'invalid profile - real database files unchanged (SHA-256)'

# Clean up the disposable profile (the runner is discarded anyway).
cmdkey /delete:"$identifier/dev-profile-ci-smoke" | Out-Null
Remove-Item -Recurse -Force (Join-Path $profilesDir 'ci-smoke') -ErrorAction SilentlyContinue

Write-Host ''
if ($failures.Count -gt 0) {
    Write-Host "Console output of each start is in $logDir"
    Get-ChildItem $logDir | ForEach-Object { Write-Host "--- $($_.Name)"; Get-Content $_.FullName -Tail 40 }
    throw "$($failures.Count) smoke check(s) failed."
}
Write-Host 'All smoke checks passed.'
