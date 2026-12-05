# The default first install, as a person runs it (review gap R8-1, DC-182): install.cmd from the release zip on a
# profile with no AIQ, WITHOUT -NoLaunch. Every other install in CI passes -NoLaunch, so the path a new person takes
# (install.ps1 asks Explorer to run `aiq-home.exe --first-import`, which starts the core, connects the tools, starts
# the import and opens AIQ home) was asserted nowhere: "AIQ is installed" could print with nothing running.
#
# Checks, each within a bound: install.cmd says installed and exits 0; home.log records the first run's three steps
# as done (connect exit 0, import started, AIQ home opened); a core from .aiq\bin runs and `aiq status` answers; AIQ
# home stays open 10 s; Copilot is connected and setup is marked done; a prompt sent through a hook is stored; no
# core-error file. Run on a fresh runner (release.yml job first-install): it needs a profile AIQ never touched.
param(
    [Parameter(Mandatory)][string]$Zip
)
$ErrorActionPreference = 'Stop'
$aiq = Join-Path $env:USERPROFILE '.aiq'
$bin = Join-Path $aiq 'bin'
$exe = Join-Path $bin 'aiq.exe'
$work = Join-Path $env:RUNNER_TEMP 'first-install'

function Show([string]$path, [int]$tail = 30) {
    if (Test-Path $path) { "---- $(Split-Path -Leaf $path)"; Get-Content $path -Tail $tail }
}
function Fail([string]$m) {
    Write-Host "FAIL: $m"
    Show (Join-Path $aiq 'home.log')
    Show (Join-Path $aiq 'upgrade-log.txt')
    Show (Join-Path $aiq 'aiq.log') 40
    Show (Join-Path $aiq 'core-error')
    Get-CimInstance Win32_Process -Filter "Name='aiq.exe' OR Name='aiq-home.exe'" | ForEach-Object { "$($_.ProcessId) $($_.ExecutablePath) $($_.CommandLine)" }
    exit 1
}
function Wait-Until([scriptblock]$ok, [int]$seconds) {
    $deadline = (Get-Date).AddSeconds($seconds)
    while ((Get-Date) -lt $deadline) { if (& $ok) { return $true }; Start-Sleep -Milliseconds 500 }
    return [bool](& $ok)
}
function HomeLog { if (Test-Path (Join-Path $aiq 'home.log')) { Get-Content -Raw (Join-Path $aiq 'home.log') } else { '' } }
function Procs([string]$name) {
    @(Get-CimInstance Win32_Process -Filter "Name='$name'" | Where-Object { $_.ExecutablePath -and $_.ExecutablePath.StartsWith($bin, [StringComparison]::OrdinalIgnoreCase) })
}

if (Test-Path $aiq) { Fail "this check needs a profile with no AIQ, and $aiq exists" }
New-Item -ItemType Directory -Force $work | Out-Null
# Copilot is on the computer (the folder is what AIQ looks for), as for most people AIQ is for.
New-Item -ItemType Directory -Force (Join-Path $env:USERPROFILE '.copilot') | Out-Null

# ---------------------------------------------------------------- 1. install as a person does
$un = Join-Path $work 'unzipped'
Expand-Archive $Zip $un
# Downloaded files: Mark-of-the-Web on each, and RemoteSigned for this user, as on a typical laptop.
Get-ChildItem $un | ForEach-Object { Set-Content -Path $_.FullName -Stream Zone.Identifier -Value "[ZoneTransfer]`r`nZoneId=3" }
# This script runs under -ExecutionPolicy Bypass, which sets the process scope: Set-ExecutionPolicy writes the user
# scope, then throws that override as an error whatever -ErrorAction says, so the next line checks what it wrote.
# Then drop the process scope, so install.cmd starts as a person's would.
try { Set-ExecutionPolicy RemoteSigned -Scope CurrentUser -Force } catch { "Set-ExecutionPolicy: $($_.Exception.Message)" }
if ((Get-ExecutionPolicy -Scope CurrentUser) -ne 'RemoteSigned') { Fail "the user's execution policy is $(Get-ExecutionPolicy -Scope CurrentUser), want RemoteSigned" }
Remove-Item Env:PSExecutionPolicyPreference -ErrorAction SilentlyContinue
$env:AIQ_NO_PAUSE = '1'
$started = Get-Date
$out = cmd /c (Join-Path $un 'install.cmd') -AllowElevated 2>&1 | Out-String
$code = $LASTEXITCODE
$out
if ($code -ne 0) { Fail "install.cmd exit $code" }
if ($out -notmatch 'AIQ is installed') { Fail 'install.cmd did not say it installed' }
if ($out -notmatch 'AIQ connects the AI tools it finds next') { Fail 'install.ps1 did not take the first-install path (it should leave connecting to the first run)' }

# ---------------------------------------------------------------- 2. the first run finishes by itself
# AIQ home's --first-import, started through Explorer, writes one home.log line per step.
$steps = [ordered]@{ first_connect = 'cmd=first_connect ms=\d+ exit=Some\(0\)'; first_import = 'cmd=first_import ms=\d+ ok'; first_open = 'cmd=first_open ms=\d+ ok' }
foreach ($s in $steps.Keys) {
    if (-not (Wait-Until { (HomeLog) -match $steps[$s] } 120)) { Fail "home.log has no finished $s step within 120 s of install.cmd" }
}
"First run done $([int]((Get-Date) - $started).TotalSeconds) s after install.cmd started."
(HomeLog) -split "`n" | Where-Object { $_ -match 'cmd=(start_core|first_)' }

# ---------------------------------------------------------------- 3. what is running and connected
if (-not (Wait-Until { @(Procs 'aiq.exe' | Where-Object { $_.CommandLine -match '\score(\s|$)' }).Count -eq 1 } 30)) { Fail "want one AIQ core from .aiq\bin running, found $(@(Procs 'aiq.exe' | Where-Object { $_.CommandLine -match '\score(\s|$)' }).Count) of $(@(Procs 'aiq.exe').Count) aiq.exe from there" }
if (-not (Wait-Until { (& $exe status | Out-String) -match 'AIQ is running|No activity yet' } 30)) { Fail "the core does not answer: $(& $exe status | Out-String)" }
if (-not (Wait-Until { @(Procs 'aiq-home.exe').Count -ge 1 } 30)) { Fail 'AIQ home did not open' }
Start-Sleep -Seconds 10
if (@(Procs 'aiq-home.exe').Count -lt 1) { Fail 'AIQ home opened and closed within 10 s' }
if (-not (Test-Path (Join-Path $env:USERPROFILE '.copilot\hooks\aiq.json'))) { Fail 'Copilot is not connected after the first run' }
if (-not (Test-Path (Join-Path $aiq 'setup-done'))) { Fail 'setup is not marked done after the first run' }
if (Test-Path (Join-Path $aiq 'core-error')) { Fail "the core wrote core-error: $(Get-Content (Join-Path $aiq 'core-error'))" }

# ---------------------------------------------------------------- 4. a prompt reaches the store
# The payload goes in as a file's bytes (UTF-8, no BOM), as Claude Code sends it (upgrade-from-published.ps1).
function Hook([string]$hookEvent, [hashtable]$payload) {
    $in = Join-Path $work ('hook-' + [Guid]::NewGuid().ToString('N') + '.json')
    [IO.File]::WriteAllText($in, ($payload | ConvertTo-Json -Compress), (New-Object Text.UTF8Encoding $false))
    Start-Process -FilePath $exe -ArgumentList 'hook', 'claude-code', $hookEvent -RedirectStandardInput $in -NoNewWindow -Wait `
        -RedirectStandardOutput (Join-Path $work 'hook-out.txt')
}
$folder = Join-Path $work 'project'
New-Item -ItemType Directory -Force $folder | Out-Null
$marker = 'aiq-first-install-' + [Guid]::NewGuid().ToString('N').Substring(0, 8)
Hook 'UserPromptSubmit' @{ session_id = 'first-install'; hook_event_name = 'UserPromptSubmit'; prompt = "Write the release notes for the export fix ($marker)"; cwd = $folder }
Hook 'Stop' @{ session_id = 'first-install'; hook_event_name = 'Stop'; cwd = $folder }
$stored = Wait-Until {
    $dir = Join-Path $work ('export-' + [Guid]::NewGuid().ToString('N'))
    & $exe export $dir | Out-Null
    if ($LASTEXITCODE -ne 0) { return $false }
    $text = (Get-ChildItem $dir -Filter *.jsonl | ForEach-Object { Get-Content -Raw $_.FullName }) -join "`n"
    $text.Contains($marker)
} 20
if (-not $stored) { Show (Join-Path $aiq 'hook-timings.log'); Fail 'a prompt sent through the hook after the first run was not stored' }
"Default first install: installed, first run finished, core answers, AIQ home open, Copilot connected, a prompt stored."
