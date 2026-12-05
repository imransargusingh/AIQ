# Release test: update from the last published release to this build, over a store with real rows in it.
# Run on a clean Windows runner (it installs into the real %USERPROFILE%\.aiq):
#   powershell -ExecutionPolicy Bypass -File packaging\windows\tests\upgrade-from-published.ps1 `
#     -OldZip <published zip> -NewZip <this build's zip> -NewSums <its SHA256SUMS> -NewVersion <x.y.z> -SchemaVersion <n>
#
# Why (review finding U, 2026-12-01): the other release steps install this build over itself under a made-up higher
# number, on a nearly empty store. A store-format change, or a core that cannot start on real data, was first seen on
# people's computers. This test walks the path a person's laptop takes:
#   1. install the published release with its own install.ps1, as a person did;
#   2. seed its store: past Claude Code and Copilot sessions read by that release's `aiq import`, live prompts sent
#      through its hooks to its running core, and setting changes;
#   3. update the way AIQ updates itself: that release's upgrade.ps1 -Check -Apply, with a folder standing in for
#      GitHub that offers this build under its real version (the old script hands off to this build's upgrade.ps1);
#   4. then prove: this build's core is running and answers, the store moved to this build's format, every table
#      kept at least the rows it had, the seeded prompt text is still there, and a new prompt is stored.
param(
    [Parameter(Mandatory = $true)][string]$OldZip,
    [Parameter(Mandatory = $true)][string]$NewZip,
    [Parameter(Mandatory = $true)][string]$NewSums,
    [Parameter(Mandatory = $true)][string]$NewVersion,
    [Parameter(Mandatory = $true)][int]$SchemaVersion
)
$ErrorActionPreference = 'Stop'

$aiq = Join-Path $env:USERPROFILE '.aiq'
$bin = Join-Path $aiq 'bin'
$exe = Join-Path $bin 'aiq.exe'
$db = Join-Path $aiq 'aiq.db'
$ulog = Join-Path $aiq 'upgrade-log.txt'
$work = Join-Path ([IO.Path]::GetTempPath()) ('aiq-upfrom-' + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force $work | Out-Null

function Fail([string]$m) {
    Write-Host "FAIL: $m"
    if (Test-Path $exe) { Write-Host '--- aiq status'; & $exe status }
    foreach ($f in $ulog, (Join-Path $aiq 'core-error'), (Join-Path $aiq 'update.json'), (Join-Path $aiq 'hook-timings.log'), (Join-Path $aiq 'aiq.log')) {
        if (Test-Path $f) { Write-Host "--- $f"; Get-Content $f -Tail 25 }
    }
    exit 1
}
function Ver([string]$text) { if ($text -match '(\d+\.\d+\.\d+)') { $Matches[1] } else { '' } }
function UserVersion {
    # The store's format number, read without writing (python ships on the hosted runner).
    $v = python -c "import pathlib,sqlite3,sys; print(sqlite3.connect(pathlib.Path(sys.argv[1]).as_uri()+'?mode=ro', uri=True).execute('pragma user_version').fetchone()[0])" $db
    if ($LASTEXITCODE -ne 0) { Fail 'could not read the store format number' }
    [int]"$v".Trim()
}
# Rows per table, read through AIQ's own export (one jsonl file per table, one line per row).
function Export-Counts([string]$name) {
    $dir = Join-Path $work $name
    $out = & $exe export $dir | Out-String
    if ($LASTEXITCODE -ne 0) { Fail "aiq export ($name) failed: $out" }
    $counts = @{}
    foreach ($f in Get-ChildItem $dir -Filter *.jsonl) {
        $counts[$f.BaseName] = @(Get-Content $f.FullName | Where-Object { $_ }).Count
    }
    @{ dir = $dir; counts = $counts }
}
function Status { & $exe status | Out-String }
function Wait-Until([scriptblock]$ok, [int]$seconds) {
    $deadline = (Get-Date).AddSeconds($seconds)
    while ((Get-Date) -lt $deadline) { if (& $ok) { return $true }; Start-Sleep -Milliseconds 500 }
    return [bool](& $ok)
}
# The payload goes in as a file's bytes (UTF-8, no BOM), as Claude Code sends it: Windows PowerShell's pipe into a
# native program reached the hook as unparseable input on the runner (AIQ-HOOK-PARSE, PR #327's first run).
function Hook([string]$hookEvent, [hashtable]$payload) {
    $in = Join-Path $work ('hook-' + [Guid]::NewGuid().ToString('N') + '.json')
    [IO.File]::WriteAllText($in, ($payload | ConvertTo-Json -Compress), (New-Object Text.UTF8Encoding $false))
    Start-Process -FilePath $exe -ArgumentList 'hook', 'claude-code', $hookEvent -RedirectStandardInput $in -NoNewWindow -Wait `
        -RedirectStandardOutput (Join-Path $work 'hook-out.txt')
    $last = (Get-Content (Join-Path $aiq 'hook-timings.log') -Tail 1)
    if ($last -notmatch "^$hookEvent \d+ " -or $last -match "^$hookEvent \d+ (parse|internal|panic|automated|unknown-host)") { Fail "the $hookEvent hook did not take the event: $last" }
}
function Write-Lines([string]$path, [object[]]$rows) {
    New-Item -ItemType Directory -Force (Split-Path $path) | Out-Null
    $text = ($rows | ForEach-Object { $_ | ConvertTo-Json -Compress -Depth 8 }) -join "`n"
    [IO.File]::WriteAllText($path, $text + "`n", (New-Object Text.UTF8Encoding $false))
}

# ---------------------------------------------------------------- 1. the published release, installed as a person did
$oldDir = Join-Path $work 'old'
Expand-Archive $OldZip $oldDir
New-Item -ItemType Directory -Force (Join-Path $env:USERPROFILE '.copilot') | Out-Null
$env:AIQ_NO_PAUSE = '1'
powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $oldDir 'install.ps1') -NoLaunch -AllowElevated
if ($LASTEXITCODE -ne 0) { Fail "the published release's install.ps1 exit $LASTEXITCODE" }
$oldVersion = Ver (& $exe version | Out-String)
if (-not $oldVersion) { Fail 'the published aiq.exe did not say its version' }
if ([version]$oldVersion -ge [version]$NewVersion) { Fail "published $oldVersion is not older than this build $NewVersion" }
# Its own hourly check must not reach the real GitHub while this runs.
$off = & $exe config set update off | Out-String
if ($LASTEXITCODE -ne 0 -or $off -notmatch 'Updates: off\.') { Fail "config set update off did not take: exit $LASTEXITCODE, '$off'" }

# ---------------------------------------------------------------- 2. seed the store
# Past sessions, spread over the last ten days, a few minutes between prompts (a person's pace, not a burst).
$claudeHome = Join-Path $env:USERPROFILE '.claude'
$copilotHome = Join-Path $env:USERPROFILE '.copilot'
$now = (Get-Date).ToUniversalTime()
$markers = @()
$n = 0
foreach ($s in 1..4) {
    $folder = "C:\seed\claude-$s"
    $rows = @()
    foreach ($p in 1..3) {
        $n++
        $marker = "aiq-upgrade-seed-$n"
        $markers += $marker
        $ts = $now.AddDays(-(2 * $s)).AddMinutes(7 * $p).ToString('yyyy-MM-ddTHH:mm:ssZ')
        $rows += @{ type = 'user'; entrypoint = 'cli'; cwd = $folder; timestamp = $ts; message = @{ content = "Fix the failing parser test in module $s step $p, then run the tests ($marker)" } }
        $rows += @{ type = 'assistant'; timestamp = $ts; message = @{ content = @(@{ type = 'tool_use'; id = "t$n"; name = 'Edit'; input = @{ file_path = "src/m$s.rs" } }) } }
        $rows += @{ type = 'user'; timestamp = $ts; message = @{ content = @(@{ type = 'tool_result'; tool_use_id = "t$n"; content = 'ok' }) } }
    }
    Write-Lines (Join-Path $claudeHome "projects\C--seed-claude-$s\seed-claude-$s.jsonl") $rows
}
foreach ($s in 1..3) {
    $start = $now.AddDays(-(2 * $s + 1)).ToString('yyyy-MM-ddTHH:mm:ssZ')
    $rows = @(@{ type = 'session.start'; timestamp = $start; data = @{ startTime = $start; context = @{ cwd = "C:\seed\copilot-$s" } } })
    foreach ($p in 1..3) {
        $n++
        $marker = "aiq-upgrade-seed-$n"
        $markers += $marker
        $ts = $now.AddDays(-(2 * $s + 1)).AddMinutes(6 * $p).ToString('yyyy-MM-ddTHH:mm:ssZ')
        $rows += @{ type = 'user.message'; timestamp = $ts; data = @{ content = "Write a short design note for feature $s part $p and list open questions ($marker)"; delivery = 'idle' } }
        $rows += @{ type = 'tool.execution_start'; timestamp = $ts; data = @{ toolName = 'edit'; arguments = '{"path": "notes.md"}' } }
        $rows += @{ type = 'assistant.turn_end'; timestamp = $ts; data = @{} }
    }
    Write-Lines (Join-Path $copilotHome "session-state\seed-copilot-$s\events.jsonl") $rows
}
$imp = & $exe import | Out-String
if ($LASTEXITCODE -ne 0) { Fail "the published release's aiq import failed: $imp" }
Write-Host $imp

# Live prompts through the hooks to a running core, as on a laptop.
Start-Process -WindowStyle Hidden -FilePath $exe -ArgumentList 'core'
if (-not (Wait-Until { (Status) -notmatch 'AIQ is not running' } 20)) { Fail "the published core did not answer: $(Status)" }
$live = 'C:\seed\live'
foreach ($p in 1..3) {
    $n++
    $marker = "aiq-upgrade-seed-$n"
    $markers += $marker
    Hook 'UserPromptSubmit' @{ session_id = 'seed-live'; hook_event_name = 'UserPromptSubmit'; prompt = "Add input checks to the export command, case $p ($marker)"; cwd = $live }
    Hook 'Stop' @{ session_id = 'seed-live'; hook_event_name = 'Stop'; cwd = $live }
    Start-Sleep -Seconds 1
}
& $exe config set daily-cap 3 | Out-Null
& $exe config set tip-highlight off | Out-Null
Start-Sleep -Seconds 3

$before = Export-Counts 'before'
$schemaBefore = UserVersion
foreach ($t in 'content', 'event', 'import_session', 'import_event', 'setting_change') {
    if (-not $before.counts[$t]) { Fail "seeding left table $t empty, so this test would prove nothing: $($before.counts | ConvertTo-Json -Compress)" }
}

# ---------------------------------------------------------------- 3. update the way AIQ updates itself
$feed = Join-Path $work 'feed'
New-Item -ItemType Directory -Force $feed | Out-Null
$zipName = Split-Path -Leaf $NewZip
Copy-Item $NewZip, $NewSums $feed
@{ tag_name = "v$NewVersion"; zip = $zipName } | ConvertTo-Json | Set-Content (Join-Path $feed 'latest.json')
powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $bin 'upgrade.ps1') -Check -Apply -Feed $feed
if ($LASTEXITCODE -ne 0) { Fail "the published upgrade.ps1 -Check -Apply exit $LASTEXITCODE" }
$st = Get-Content -Raw (Join-Path $aiq 'update.json') | ConvertFrom-Json
if ($st.state -ne 'applied' -or $st.installed -ne $NewVersion) { Fail "update.json after the update: $($st | ConvertTo-Json -Compress)" }

# ---------------------------------------------------------------- 4. the new build works on the old store
$nowVersion = Ver (& $exe version | Out-String)
if ($nowVersion -ne $NewVersion) { Fail "aiq.exe says $nowVersion after the update, want $NewVersion" }
# A running core, started by the update, that answers. AIQ-UPDATE-CORE says it started it.
if (-not (Wait-Until { Get-Process -Name 'aiq' -ErrorAction SilentlyContinue | Where-Object { $_.Path -and $_.Path.StartsWith($bin, [StringComparison]::OrdinalIgnoreCase) } } 30)) {
    Fail 'no AIQ core running after the update'
}
if (-not (Wait-Until { (Status) -match 'AIQ is running|No activity yet' } 30)) { Fail "the updated core does not answer: $(Status)" }
if (Test-Path (Join-Path $aiq 'core-error')) { Fail "the updated core wrote core-error: $(Get-Content (Join-Path $aiq 'core-error'))" }
$schemaAfter = UserVersion
if ($schemaAfter -ne $SchemaVersion) { Fail "store format $schemaAfter after the update, want this build's $SchemaVersion (was $schemaBefore)" }

$after = Export-Counts 'after'
$lost = @()
# sync_outbox is a queue that drains by design; every other table is a record that only grows.
foreach ($t in $before.counts.Keys | Where-Object { $_ -ne 'sync_outbox' }) {
    $b = $before.counts[$t]; $a = [int]$after.counts[$t]
    if ($a -lt $b) { $lost += "$t $b -> $a" }
}
# A migration that drops rows on purpose must change this test in the same PR, so the loss is a decision, not a surprise.
if ($lost) { Fail "rows lost in the update: $($lost -join '; ')" }
# Every seeded prompt the published release stored (live text in content, imported text in import_event) is still there.
function All-Text([string]$dir) { (Get-ChildItem $dir -Filter *.jsonl | ForEach-Object { Get-Content -Raw $_.FullName }) -join "`n" }
$textBefore = All-Text $before.dir
$textAfter = All-Text $after.dir
$kept = @($markers | Where-Object { $textBefore.Contains("($_)") })
if (-not $kept) { Fail 'no seeded prompt text in the store before the update' }
$missing = @($kept | Where-Object { -not $textAfter.Contains("($_)") })
if ($missing) { Fail "prompt text lost in the update: $($missing -join ', ')" }

# A new prompt reaches the updated core and is stored.
$eventsBefore = [int]$after.counts['event']
$n++
Hook 'UserPromptSubmit' @{ session_id = 'seed-live'; hook_event_name = 'UserPromptSubmit'; prompt = "After the update: tidy the export tests (aiq-upgrade-seed-$n)"; cwd = $live }
Hook 'Stop' @{ session_id = 'seed-live'; hook_event_name = 'Stop'; cwd = $live }
$stored = Wait-Until {
    $d = Join-Path $work ('probe-' + [Guid]::NewGuid().ToString('N'))
    & $exe export $d | Out-Null
    $f = Join-Path $d 'event.jsonl'
    (Test-Path $f) -and @(Get-Content $f | Where-Object { $_ }).Count -gt $eventsBefore
} 30
if (-not $stored) { Fail "a prompt sent after the update was not stored (event rows stay $eventsBefore)" }

Write-Host "Updated AIQ $oldVersion -> $NewVersion over a seeded store: format $schemaBefore -> $schemaAfter, core running."
Write-Host ('{0,-20} {1,8} {2,8}' -f 'table', 'before', 'after')
foreach ($t in ($after.counts.Keys | Sort-Object)) { Write-Host ('{0,-20} {1,8} {2,8}' -f $t, [int]$before.counts[$t], $after.counts[$t]) }
Select-String -Path $ulog -Pattern 'AIQ-UPDATE-(HANDOFF|CORE)|updated itself' | Select-Object -Last 4 | ForEach-Object { $_.Line }
exit 0
