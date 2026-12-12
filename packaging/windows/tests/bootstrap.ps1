# Test of site/install.ps1, the one-command install (irm https://imransargusingh.github.io/AIQ/install.ps1 | iex),
# against a local stand-in for github.com, api.github.com and GitHub Pages.
# Run on Windows, as administrator (CI runners are):
#   powershell -ExecutionPolicy Bypass -File packaging\windows\tests\bootstrap.ps1 site\install.ps1
#   ... -ReleaseZip dist\aiq-<v>-windows-x64.zip -ReleaseSums dist\SHA256SUMS    also install the real release once
#
# Fixture runs use a stand-in installer that records its arguments and exits with a set code, so nothing is installed.
# Each runs under Windows PowerShell 5.1 and, when present, PowerShell 7, from a working folder whose path has spaces,
# with TEMP pointed at a folder whose path has spaces, so leftovers are counted:
#   ok, api          the zip and SHA256SUMS come from one release (redirect, then the API fallback); the installer runs
#                    with -NoLaunch forwarded; exit 0; the temp folder is gone
#   fails            the installer exits 7: the bootstrap exits 7, never says it installed, the temp folder is gone
#   partial          the installer exits 3 (installed, a tool didn't connect): exit 3, said as installed, not stopped
#   mismatch, nosums, malformed, ambiguous, otherline, nozip, noinstaller, norelease
#                    the bootstrap stops with a non-zero code and the installer never runs
# Then the documented pipeline itself, irm | iex, with the script served as text/plain and as
# application/octet-stream: as administrator it must refuse with code 2 before changing anything, and leave the
# calling session open. And -File: the code is the process exit code.
param(
    [Parameter(Mandatory = $true)][string]$Bootstrap,
    [string]$ReleaseZip,
    [string]$ReleaseSums
)
$ErrorActionPreference = 'Stop'

$Bootstrap = (Resolve-Path $Bootstrap).Path
$root = Join-Path ([IO.Path]::GetTempPath()) ("aiq-boot " + [Guid]::NewGuid().ToString('N'))
$files = Join-Path $root 'files'
$tempDir = Join-Path $root 'temp with spaces'
$cwd = Join-Path $root 'working folder with spaces'
$marker = Join-Path $root 'installer-ran.txt'
New-Item -ItemType Directory -Force $files, $tempDir, $cwd | Out-Null
$zipName = 'aiq-99.0.0-windows-x64.zip'

# A release zip whose install.ps1 records its arguments to $env:AIQ_TEST_MARKER and exits with $rc.
function New-Zip([string]$scenario, [int]$rc, [bool]$withInstaller = $true) {
    $src = Join-Path $root "src-$scenario"
    $dir = Join-Path $files $scenario
    New-Item -ItemType Directory -Force $src, $dir | Out-Null
    Set-Content -Path (Join-Path $src 'aiq.exe') -Value 'stand-in'
    if ($withInstaller) {
        Set-Content -Path (Join-Path $src 'install.ps1') -Value "Set-Content -Path `$env:AIQ_TEST_MARKER -Value (`$args -join ' '); Write-Host 'stand-in installer ran'; exit $rc"
    }
    Compress-Archive -Path "$src\*" -DestinationPath (Join-Path $dir $zipName)
    (Get-FileHash (Join-Path $dir $zipName) -Algorithm SHA256).Hash.ToLower()
}
function Sums([string]$scenario, [string[]]$lines) { Set-Content -Encoding ascii -Path (Join-Path $files "$scenario\SHA256SUMS") -Value $lines }

foreach ($s in 'ok', 'api') { $h = New-Zip $s 0; Sums $s "$h  $zipName" }
$h = New-Zip 'fails' 7; Sums 'fails' "$h  $zipName"
$h = New-Zip 'partial' 3; Sums 'partial' "$h  $zipName"
$h = New-Zip 'mismatch' 0; Sums 'mismatch' "$('0' * 64)  $zipName"
$null = New-Zip 'nosums' 0
$h = New-Zip 'malformed' 0; Sums 'malformed' "$($h.Substring(0, 60))  $zipName"
$h = New-Zip 'ambiguous' 0; Sums 'ambiguous' @("$h  $zipName", "$h *$zipName")
$h = New-Zip 'otherline' 0; Sums 'otherline' "$h  aiq-99.0.0-windows-arm64.zip"
New-Item -ItemType Directory -Force (Join-Path $files 'nozip') | Out-Null; Sums 'nozip' "$h  $zipName"
$h = New-Zip 'noinstaller' 0 $false; Sums 'noinstaller' "$h  $zipName"
$realName = $null
if ($ReleaseZip) {
    $realName = Split-Path -Leaf $ReleaseZip
    New-Item -ItemType Directory -Force (Join-Path $files 'real') | Out-Null
    Copy-Item $ReleaseZip, $ReleaseSums (Join-Path $files 'real')
}

$l = [Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback, 0)
$l.Start(); $port = $l.LocalEndpoint.Port; $l.Stop()
$base = "http://localhost:$port"
$hits = Join-Path $root 'hits.txt'

$server = Start-Job -ArgumentList $base, $files, $hits, $Bootstrap, $realName -ScriptBlock {
    param($base, $files, $hits, $bootstrap, $realName)
    $http = [Net.HttpListener]::new()
    $http.Prefixes.Add("$base/")
    $http.Start()
    while ($true) {
        $c = $http.GetContext()
        $p = $c.Request.Url.AbsolutePath
        Add-Content -Path $hits -Value "$($c.Request.HttpMethod) $p"
        $r = $c.Response
        $body = $null
        switch -Regex ($p) {
            '^/stop$' { $r.StatusCode = 200; $r.Close(); $http.Stop(); return }
            # GitHub Pages: the script byte for byte, under two content types.
            '^/(text|octet)/install\.ps1$' {
                $r.ContentType = if ($Matches[1] -eq 'text') { 'text/plain; charset=utf-8' } else { 'application/octet-stream' }
                $body = [IO.File]::ReadAllBytes($bootstrap)
            }
            '^/o/real/releases/latest$' { $r.StatusCode = 302; $r.RedirectLocation = "$base/o/real/releases/tag/v$(($realName -replace '^aiq-', '') -replace '-windows-x64\.zip$', '')"; break }
            '^/o/(api|norelease)/releases/latest$' { $r.StatusCode = 302; $r.RedirectLocation = "$base/o/$($Matches[1])/releases"; break }
            '^/o/(\w+)/releases/latest$' { $r.StatusCode = 302; $r.RedirectLocation = "$base/o/$($Matches[1])/releases/tag/v99.0.0"; break }
            '^/o/(\w+)/releases/download/[^/]+/(.+)$' {
                $f = Join-Path $files "$($Matches[1])\$($Matches[2])"
                if (Test-Path $f) { $body = [IO.File]::ReadAllBytes($f) } else { $r.StatusCode = 404 }
            }
            '^/api/repos/o/api/releases/latest$' {
                $body = [Text.Encoding]::UTF8.GetBytes((@{ tag_name = 'v99.0.0'; draft = $false; prerelease = $false; assets = @(
                    @{ name = 'aiq-99.0.0-windows-x64.zip'; browser_download_url = "$base/o/api/releases/download/v99.0.0/aiq-99.0.0-windows-x64.zip" },
                    @{ name = 'SHA256SUMS'; browser_download_url = "$base/o/api/releases/download/v99.0.0/SHA256SUMS" }) } | ConvertTo-Json -Depth 4))
            }
            default { $r.StatusCode = 404 }
        }
        if ($body) { $r.OutputStream.Write($body, 0, $body.Length) }
        $r.Close()
    }
}

$failed = $false
function Fail([string]$m) { Write-Host "FAIL: $m"; $script:failed = $true }

# Run one command line in a fresh host, from $cwd, with TEMP and TMP at $tempDir; returns exit code and output.
function In-Host([string]$exe, [string[]]$hostArgs) {
    Remove-Item -Force $marker, $hits -ErrorAction SilentlyContinue
    $saved = @{ TEMP = $env:TEMP; TMP = $env:TMP; AIQ_TEST_MARKER = $env:AIQ_TEST_MARKER }
    $env:TEMP = $tempDir; $env:TMP = $tempDir; $env:AIQ_TEST_MARKER = $marker
    Push-Location $cwd
    # A child's stderr line must not end this test (Windows PowerShell 5.1 turns 2>&1 lines into errors).
    $ErrorActionPreference = 'Continue'
    try { $out = & $exe @hostArgs 2>&1 | Out-String; $code = $LASTEXITCODE }
    finally { Pop-Location; foreach ($k in $saved.Keys) { Set-Item "env:$k" $saved[$k] } }
    @{
        code = $code
        out = $out
        ran = (Test-Path $marker)
        args = $(if (Test-Path $marker) { Get-Content -Raw $marker } else { '' })
        left = @(Get-ChildItem -Directory $tempDir -Filter 'aiq-install-*' -ErrorAction SilentlyContinue)
        hits = @(if (Test-Path $hits) { Get-Content $hits })
    }
}
# The documented form with options: & ([scriptblock]::Create((irm <url>))) <options>; exit $LASTEXITCODE
function Run-Scenario([string]$exe, [string]$scenario, [string]$extra = '-NoLaunch -AllowElevated') {
    $cmd = "& ([scriptblock]::Create((Invoke-RestMethod -UseBasicParsing '$base/text/install.ps1'))) -Repo 'o/$scenario' -Site '$base' -Api '$base/api' $extra; exit `$LASTEXITCODE"
    In-Host $exe @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-Command', $cmd)
}
function Common([string]$tag, $r) {
    if ($r.left.Count) { Fail "${tag}: temp folder left behind: $($r.left.Name -join ', ')" }
    if ($r.out -match 'AIQ is installed' -and $r.code -notin 0, 3) { Fail "${tag}: said installed after failing (code $($r.code))" }
}

try {
    $up = $false
    foreach ($i in 1..50) {
        try { Invoke-WebRequest -UseBasicParsing "$base/ping" | Out-Null } catch { if ($_.Exception.Response) { $up = $true; break } }
        Start-Sleep -Milliseconds 200
    }
    if (-not $up) { throw "stand-in server did not start: $(Receive-Job $server 2>&1)" }

    $hosts = @('powershell.exe')
    # On CI PowerShell 7 is on every runner, so a missing pwsh.exe is a broken runner, never a pass (review R8-5).
    if (Get-Command pwsh.exe -ErrorAction SilentlyContinue) { $hosts += 'pwsh.exe' }
    elseif ($env:GITHUB_ACTIONS -eq 'true') { Fail 'pwsh.exe not found on CI: the PowerShell 7 runs cannot be skipped there.' }
    else { Write-Host 'pwsh.exe not found: PowerShell 7 runs skipped.' }
    foreach ($exe in $hosts) {
        foreach ($s in 'ok', 'api') {
            $r = Run-Scenario $exe $s
            $t = "$exe $s"
            if ($r.code -ne 0) { Fail "${t}: exit $($r.code)`n$($r.out)" }
            if (-not $r.ran) { Fail "${t}: installer did not run" }
            if ($r.args -notmatch '-NoLaunch' -or $r.args -notmatch '-AllowElevated') { Fail "${t}: installer got '$($r.args)', want -NoLaunch -AllowElevated" }
            if ($r.out -notmatch 'AIQ is installed') { Fail "${t}: no success line" }
            if (-not ($r.hits -contains "GET /o/$s/releases/download/v99.0.0/$zipName") -or -not ($r.hits -contains "GET /o/$s/releases/download/v99.0.0/SHA256SUMS")) { Fail "${t}: zip and SHA256SUMS not both from v99.0.0: $($r.hits -join '; ')" }
            if ($s -eq 'ok' -and ($r.hits -match '/api/')) { Fail "${t}: asked the API although the redirect named the tag" }
            if ($s -eq 'api' -and -not ($r.hits -contains 'GET /api/repos/o/api/releases/latest')) { Fail "${t}: API fallback not asked" }
            Common $t $r
        }
        $r = Run-Scenario $exe 'ok' '-AllowElevated'
        if ($r.code -ne 0 -or $r.args -match '-NoLaunch') { Fail "$exe without -NoLaunch: exit $($r.code), installer got '$($r.args)'" }

        $r = Run-Scenario $exe 'fails'
        if ($r.code -ne 7) { Fail "$exe fails: exit $($r.code), want 7`n$($r.out)" }
        if (-not $r.ran) { Fail "$exe fails: installer did not run" }
        if ($r.out -match 'AIQ is installed') { Fail "$exe fails: printed success" }
        Common "$exe fails" $r

        # Code 3 from install.ps1: installed, one tool didn't connect. Said as installed, never as a stopped install.
        $r = Run-Scenario $exe 'partial'
        if ($r.code -ne 3) { Fail "$exe partial: exit $($r.code), want 3`n$($r.out)" }
        if ($r.out -notmatch 'AIQ is installed\. One of your AI tools did not connect' -or $r.out -match 'install stopped') { Fail "$exe partial: wrong words`n$($r.out)" }
        Common "$exe partial" $r

        $why = @{
            mismatch = 'SHA256SUMS says'; nosums = 'could not download SHA256SUMS'; malformed = 'malformed'
            ambiguous = 'exactly one'; otherline = 'no line for'; nozip = "could not download $zipName"
            noinstaller = 'has no install.ps1'; norelease = 'could not find the latest AIQ release'
        }
        foreach ($s in $why.Keys) {
            $r = Run-Scenario $exe $s
            $t = "$exe $s"
            if ($r.code -eq 0) { Fail "${t}: exit 0" }
            if ($r.ran) { Fail "${t}: the installer ran" }
            if ($r.out -notmatch [Regex]::Escape($why[$s])) { Fail "${t}: output does not say '$($why[$s])':`n$($r.out)" }
            Common $t $r
        }

        # The documented pipeline, no options. As administrator it refuses before downloading or creating anything.
        foreach ($ct in 'text', 'octet') {
            $r = In-Host $exe @('-NoProfile', '-Command', "Invoke-RestMethod -UseBasicParsing '$base/$ct/install.ps1' | Invoke-Expression; Write-Host ""session-still-open code=`$LASTEXITCODE""; exit `$LASTEXITCODE")
            $t = "$exe irm | iex ($ct)"
            if ($r.code -ne 2) { Fail "${t}: exit $($r.code), want 2 (administrator refused)`n$($r.out)" }
            if ($r.out -notmatch 'session-still-open code=2') { Fail "${t}: the calling session did not continue:`n$($r.out)" }
            if ($r.out -notmatch 'normal PowerShell window') { Fail "${t}: no retry advice" }
            if ($r.hits -match '/releases/') { Fail "${t}: contacted GitHub before refusing: $($r.hits -join '; ')" }
            if ($r.left.Count) { Fail "${t}: made a temp folder" }
        }

        # -File: the code is the process exit code.
        foreach ($s in @(@{ n = 'ok'; want = 0 }, @{ n = 'fails'; want = 7 })) {
            $r = In-Host $exe @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $Bootstrap, '-Repo', "o/$($s.n)", '-Site', $base, '-Api', "$base/api", '-NoLaunch', '-AllowElevated')
            if ($r.code -ne $s.want) { Fail "$exe -File $($s.n): exit $($r.code), want $($s.want)`n$($r.out)" }
        }
    }

    if ($ReleaseZip) {
        # The real release, installed over the one an earlier step put here: a repeat install keeps data and settings.
        $bin = Join-Path $env:USERPROFILE '.aiq\bin'
        $aiqExe = Join-Path $bin 'aiq.exe'
        & $aiqExe config set analysis-daily-tasks 123 | Out-Host
        $sentinel = Join-Path $env:USERPROFILE '.aiq\bootstrap-test-keep.txt'
        Set-Content $sentinel 'keep'
        $r = Run-Scenario 'powershell.exe' 'real'
        if ($r.code -ne 0) { Fail "real: exit $($r.code)`n$($r.out)" } else { Write-Host $r.out }
        foreach ($f in 'aiq.exe', 'aiq-home.exe', 'aiq-statusline.exe', 'upgrade.ps1', 'aiq.vsix') { if (-not (Test-Path (Join-Path $bin $f))) { Fail "real: missing $f" } }
        if (-not ([Environment]::GetEnvironmentVariable('Path', 'User') -split ';' -contains $bin)) { Fail 'real: user PATH not set' }
        if (-not (Test-Path (Join-Path ([Environment]::GetFolderPath('Programs')) 'AIQ.lnk'))) { Fail 'real: no Start menu shortcut' }
        if (-not (Test-Path (Join-Path $env:USERPROFILE '.copilot\hooks\aiq.json'))) { Fail 'real: Copilot not connected' }
        if ($r.out -notmatch 'Analysis is already on \(up to 123 tasks a day\)') { Fail 'real: the repeat install did not keep the analysis setting' }
        if (-not (Test-Path $sentinel)) { Fail 'real: a file in .aiq was removed' }
        Remove-Item -Force $sentinel -ErrorAction SilentlyContinue
        Common 'real' $r
    }
} finally {
    try { Invoke-WebRequest -UseBasicParsing "$base/stop" | Out-Null } catch { }
    Stop-Job $server -ErrorAction SilentlyContinue
    Remove-Job -Force $server -ErrorAction SilentlyContinue
    Remove-Item -Recurse -Force $root -ErrorAction SilentlyContinue
}
if ($failed) { exit 1 }
Write-Host 'site/install.ps1: release selection, checksum refusals, installer exit codes, cleanup, irm | iex and -File all as expected.'
