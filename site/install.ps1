# AIQ one-command install for Windows. In a normal (not administrator) PowerShell window:
#
#   irm https://imransargusingh.github.io/AIQ/install.ps1 | iex
#
# irm (Invoke-RestMethod) downloads this script and iex (Invoke-Expression) runs it. Read it first if you like:
# it is short, and it only does what the steps below say.
#
#   1. Stops, before changing anything, in an administrator window, outside Windows, or on 32-bit Windows.
#   2. Finds the newest published release of github.com/imransargusingh/AIQ and, from that one release, the
#      file aiq-<version>-windows-x64.zip and its SHA256SUMS.
#   3. Downloads both over HTTPS into a new temporary folder.
#   4. Stops unless SHA256SUMS has exactly one well-formed line for that zip and the zip's SHA-256 matches it.
#      The checksum shows the download arrived intact; it does not prove who published it.
#   5. Unzips it and runs the install.ps1 inside, the same installer as double-clicking install.cmd: per-user, no
#      admin rights, connects your AI tools, adds your past sessions and opens AIQ home. Running it again over an
#      installed AIQ keeps your data and settings, as install.cmd does.
#   6. Deletes the temporary folder it made, whether the install worked or not.
#
# Nothing here changes your execution policy, asks for administrator rights or turns off a security control. The
# installer runs in a child powershell.exe with "-ExecutionPolicy Bypass" for that one process only, as install.cmd
# does; a company policy that requires signed scripts still wins. AIQ is not signed, so Windows may warn about it.
#
# Options (pass them like this):  & ([scriptblock]::Create((irm https://imransargusingh.github.io/AIQ/install.ps1))) -NoLaunch
#   -NoLaunch   install, but don't start the import of past sessions or open AIQ home
# The other parameters exist only for tests: -AllowElevated (CI runners run as administrator), and stand-ins for
# github.com, api.github.com and the repository.
param(
    [switch]$NoLaunch,
    [switch]$AllowElevated,
    [string]$Repo = 'imransargusingh/AIQ',
    [string]$Site = 'https://github.com',
    [string]$Api = 'https://api.github.com'
)

# Everything runs in its own scope: under iex this script runs in the caller's session, which must not keep this
# script's variables or preferences.
$aiqInstallCode = & {
    param([bool]$NoLaunch, [bool]$AllowElevated, [string]$Repo, [string]$Site, [string]$Api)
    $ErrorActionPreference = 'Stop'
    # Windows PowerShell 5.1 draws a progress bar per downloaded block, which makes a download many times slower.
    $ProgressPreference = 'SilentlyContinue'

    function Say([string]$m) { Write-Host "AIQ install: $m" }
    function Stop-With([int]$code, [string]$m) { Write-Host "AIQ install stopped: $m" -ForegroundColor Yellow; return $code }

    # 1. Where this can run. Each check happens before anything is downloaded or changed.
    if ($ExecutionContext.SessionState.LanguageMode -ne 'FullLanguage') {
        return (Stop-With 1 "this PowerShell window runs in $($ExecutionContext.SessionState.LanguageMode) mode, set by your organization. Install from the zip instead: https://github.com/$Repo/releases/latest")
    }
    if ($PSVersionTable.PSVersion.Major -lt 5) {
        return (Stop-With 1 "AIQ needs Windows PowerShell 5.1 or PowerShell 7; this is PowerShell $($PSVersionTable.PSVersion).")
    }
    if ($PSVersionTable.PSEdition -eq 'Core' -and -not $IsWindows) {
        return (Stop-With 1 'AIQ is built for Windows x64 only.')
    }
    if (-not [Environment]::Is64BitOperatingSystem) {
        return (Stop-With 1 'AIQ is built for 64-bit Windows (x64); this Windows is 32-bit.')
    }
    $arch = if ($env:PROCESSOR_ARCHITEW6432) { $env:PROCESSOR_ARCHITEW6432 } else { $env:PROCESSOR_ARCHITECTURE }
    if ($arch -ne 'AMD64') {
        # assume: Windows on ARM runs the x64 build through its x64 emulation, as it would from the zip (which has no
        # check either). Confirm: an install on an ARM64 PC. If false, this line should stop instead of warn.
        Say "AIQ is built for x64; this PC is $arch, so Windows runs AIQ through its x64 emulation."
    }
    $principal = New-Object Security.Principal.WindowsPrincipal([Security.Principal.WindowsIdentity]::GetCurrent())
    if (-not $AllowElevated -and $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
        Write-Host 'AIQ installs for you only. This PowerShell window runs as administrator, so nothing was changed.'
        Write-Host 'Open a normal PowerShell window (Start menu, PowerShell, not "Run as administrator") and run:'
        Write-Host '  irm https://imransargusingh.github.io/AIQ/install.ps1 | iex'
        return 2
    }

    # Windows PowerShell 5.1 may not offer TLS 1.2 by default; GitHub requires it. Added, never replacing others.
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

    # 2. The newest published release. First github.com/<repo>/releases/latest, which answers 302 to
    # .../releases/tag/<tag> and costs no API call (a shared office address used up the 60-an-hour API limit on
    # 2026-11-04, measured). The release workflow names the assets aiq-<version>-windows-x64.zip and SHA256SUMS, so
    # both URLs come from that one tag. If the redirect names no tag, the API is asked, and both assets are taken
    # from the one release it returns. Either way "latest" is resolved once and is never a draft or a prerelease.
    function Tag-From-Redirect {
        $req = [Net.HttpWebRequest]::Create("$Site/$Repo/releases/latest")
        $req.Method = 'HEAD'
        $req.AllowAutoRedirect = $false
        $req.UserAgent = 'aiq-install'
        $req.Timeout = 30000
        # A 3xx with redirects off may return or throw, depending on the .NET version; either way read its headers.
        try { $resp = $req.GetResponse() } catch {
            $e = $_.Exception
            while ($e -and -not ($e -is [Net.WebException])) { $e = $e.InnerException }
            if (-not $e -or -not $e.Response) { throw }
            $resp = $e.Response
        }
        try { $code = [int]$resp.StatusCode; $loc = "$($resp.Headers['Location'])" } finally { $resp.Close() }
        if ($loc -match '/releases/tag/([^/?#]+)$') { return [Uri]::UnescapeDataString($Matches[1]) }
        throw "github.com answered $code without a release tag"
    }
    function Latest-Release {
        try {
            $tag = Tag-From-Redirect
            $zipName = "aiq-$($tag -replace '^v', '')-windows-x64.zip"
            $base = "$Site/$Repo/releases/download/$([Uri]::EscapeDataString($tag))"
            return @{ tag = $tag; zipName = $zipName; zip = "$base/$zipName"; sums = "$base/SHA256SUMS" }
        } catch {
            Say "github.com did not name the latest release ($($_.Exception.Message)); asking api.github.com."
        }
        $rel = Invoke-RestMethod -UseBasicParsing -Headers @{ 'User-Agent' = 'aiq-install' } "$Api/repos/$Repo/releases/latest"
        if ($rel.draft -or $rel.prerelease) { throw "the release api.github.com returned ($($rel.tag_name)) is a draft or a prerelease" }
        $za = @($rel.assets | Where-Object { $_.name -match '^aiq-.+-windows-x64\.zip$' })
        $sa = @($rel.assets | Where-Object { $_.name -eq 'SHA256SUMS' })
        if ($za.Count -ne 1 -or $sa.Count -ne 1) {
            throw "release $($rel.tag_name) has $($za.Count) Windows x64 zips and $($sa.Count) SHA256SUMS files; it needs exactly one of each"
        }
        return @{ tag = $rel.tag_name; zipName = $za[0].name; zip = $za[0].browser_download_url; sums = $sa[0].browser_download_url }
    }

    # 4. Exactly one well-formed line for this zip ("<64 hex>  <name>" or "<64 hex> *<name>"), else $null and why.
    function Expected-Hash([string]$sumsPath, [string]$zipName) {
        $found = @()
        $malformed = 0
        foreach ($line in @(Get-Content -LiteralPath $sumsPath)) {
            if ($line -match '^([0-9A-Fa-f]{64}) [ *](.+?)\s*$') {
                if ($Matches[2] -ceq $zipName) { $found += $Matches[1].ToLowerInvariant() }
            } elseif ($line.Contains($zipName)) {
                $malformed++
            }
        }
        if ($malformed -gt 0) { return @{ hash = $null; why = "SHA256SUMS has $malformed malformed line(s) for $zipName" } }
        if ($found.Count -eq 0) { return @{ hash = $null; why = "SHA256SUMS has no line for $zipName" } }
        if ($found.Count -gt 1) { return @{ hash = $null; why = "SHA256SUMS has $($found.Count) lines for $zipName; it needs exactly one" } }
        return @{ hash = $found[0]; why = '' }
    }

    $tmp = Join-Path ([IO.Path]::GetTempPath()) ('aiq-install-' + [Guid]::NewGuid().ToString('N'))
    try {
        $null = New-Item -ItemType Directory -Path $tmp
        try { $rel = Latest-Release } catch {
            return (Stop-With 1 "could not find the latest AIQ release: $($_.Exception.Message)")
        }
        Say "latest release is $($rel.tag)."

        # 3. Download both from that release.
        $zipPath = Join-Path $tmp $rel.zipName
        $sumsPath = Join-Path $tmp 'SHA256SUMS'
        foreach ($d in @(@{ url = $rel.zip; to = $zipPath; name = $rel.zipName }, @{ url = $rel.sums; to = $sumsPath; name = 'SHA256SUMS' })) {
            if ($d.url -notmatch '^https://' -and $Site -match '^https://') { return (Stop-With 1 "refusing a download that is not HTTPS: $($d.url)") }
            try { Invoke-WebRequest -UseBasicParsing -Headers @{ 'User-Agent' = 'aiq-install' } -Uri $d.url -OutFile $d.to -TimeoutSec 300 } catch {
                return (Stop-With 1 "could not download $($d.name) from $($d.url): $($_.Exception.Message)")
            }
        }
        Say "downloaded $($rel.zipName) and SHA256SUMS."

        # 4. Verify before anything from the zip is unpacked or run.
        $want = Expected-Hash $sumsPath $rel.zipName
        if (-not $want.hash) { return (Stop-With 1 "$($want.why). Nothing was installed.") }
        $got = (Get-FileHash -LiteralPath $zipPath -Algorithm SHA256).Hash.ToLowerInvariant()
        if ($got -ne $want.hash) {
            return (Stop-With 1 "$($rel.zipName) has SHA-256 $got, but SHA256SUMS says $($want.hash). Nothing was installed.")
        }
        Say 'checksum matches.'

        # 5. Unzip and run the release's own installer.
        $unzipped = Join-Path $tmp 'release'
        try { Expand-Archive -LiteralPath $zipPath -DestinationPath $unzipped } catch {
            return (Stop-With 1 "could not unzip $($rel.zipName): $($_.Exception.Message)")
        }
        $installer = Join-Path $unzipped 'install.ps1'
        if (-not (Test-Path -LiteralPath $installer -PathType Leaf)) {
            return (Stop-With 1 "$($rel.zipName) has no install.ps1. Nothing was installed.")
        }
        $ps = Join-Path $env:SystemRoot 'System32\WindowsPowerShell\v1.0\powershell.exe'
        if (-not (Test-Path -LiteralPath $ps)) { $ps = 'powershell.exe' }
        $argv = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $installer)
        if ($NoLaunch) { $argv += '-NoLaunch' }
        if ($AllowElevated) { $argv += '-AllowElevated' }
        Say "running the installer from $($rel.tag)."
        & $ps @argv | Out-Host
        $code = $LASTEXITCODE
        if ($code -eq 3) {
            # install.ps1: installed, but a tool didn't connect (review M). Not a stopped install.
            Write-Host 'AIQ is installed. One of your AI tools did not connect: the lines above say which. Open AIQ home, Setup, to connect it.' -ForegroundColor Yellow
            return 3
        }
        if ($code -ne 0) { return (Stop-With $code "the installer ended with code $code. The lines above say why.") }
        Write-Host 'AIQ is installed.' -ForegroundColor Green
        # Before anything shows it: what a Windows Security message about AIQ means (design windows-security-note).
        Write-Host "AIQ isn't code-signed. If Windows Security says `"Risky action blocked`", AIQ home explains it and your choices." -ForegroundColor Cyan
        Write-Host "More: https://imransargusingh.github.io/AIQ/#windows-security" -ForegroundColor Cyan
        return 0
    } catch {
        return (Stop-With 1 "$($_.Exception.Message)")
    } finally {
        # 6. Only the folder this run made.
        if (Test-Path -LiteralPath $tmp) { Remove-Item -LiteralPath $tmp -Recurse -Force -ErrorAction SilentlyContinue }
        if (Test-Path -LiteralPath $tmp) { Write-Host "AIQ install: could not delete $tmp; delete it yourself when you like." }
    }
} $NoLaunch.IsPresent $AllowElevated.IsPresent $Repo $Site $Api

# Run as a file (powershell -File install.ps1), the code is the process exit code. Through iex, exit would close the
# person's window, so the code goes to $LASTEXITCODE instead.
$global:LASTEXITCODE = [int]$aiqInstallCode
if ($MyInvocation.MyCommand.CommandType -eq 'ExternalScript') { exit $global:LASTEXITCODE }
