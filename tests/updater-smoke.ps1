$ErrorActionPreference = 'Stop'
$root = Join-Path ([IO.Path]::GetTempPath()) ('nzn-update-smoke-' + [guid]::NewGuid())
$null = New-Item -ItemType Directory -Path $root
$hostExe = Join-Path $env:SystemRoot 'System32\WindowsPowerShell\v1.0\powershell.exe'
$updater = Get-Content -Raw -LiteralPath (Join-Path (Split-Path $PSScriptRoot) 'src/update.ps1')

$mockRelease = @'
function Invoke-RestMethod {
    $base = 'https://github.com/Ntdpz/NZN-TRIM/releases/download/v2.0.0'
    @{
        tag_name = 'v2.0.0'
        draft = $false
        prerelease = $false
        assets = @(
            @{
                name = 'NZN-TRIM.exe'
                state = 'uploaded'
                digest = 'sha256:' + ('1' * 64)
                browser_download_url = "$base/NZN-TRIM.exe"
            },
            @{
                name = 'NZN-TRIM-Setup.exe'
                state = 'uploaded'
                digest = 'sha256:' + ('2' * 64)
                browser_download_url = "$base/NZN-TRIM-Setup.exe"
            }
        )
    }
}
function Get-ItemProperty {
    [CmdletBinding()]
    param([string]$LiteralPath)
    @{ InstallLocation = $env:NZN_UPDATE_TEST_INSTALL_LOCATION }
}
'@
$check = $mockRelease + [Environment]::NewLine + $updater
$env:NZN_UPDATE_TEST_INSTALL_LOCATION = Join-Path $root 'installed'
$env:NZN_UPDATE_ACTION = 'check'
$env:NZN_UPDATE_VERSION = '1.2.0'
$cases = @(
    @{ Target = (Join-Path $root 'portable\NZN-TRIM.exe'); Name = 'NZN-TRIM.exe'; Hash = '1' * 64 },
    @{ Target = (Join-Path $env:NZN_UPDATE_TEST_INSTALL_LOCATION 'NZN-TRIM.exe'); Name = 'NZN-TRIM-Setup.exe'; Hash = '2' * 64 }
)
foreach ($case in $cases) {
    $env:NZN_UPDATE_TARGET = $case.Target
    $json = & $hostExe -NoProfile -NonInteractive -Command $check
    if ($LASTEXITCODE) { throw "Update check failed for $($case.Target)." }
    $release = $json | ConvertFrom-Json
    if ($release.tag -cne 'v2.0.0' -or $release.name -cne $case.Name -or $release.hash -cne $case.Hash) {
        throw "Expected the release asset $($case.Name) for $($case.Target)."
    }
    "$($case.Name) selected for $($case.Target)."
}
Remove-Item Env:NZN_UPDATE_TEST_INSTALL_LOCATION

$work = New-Item -ItemType Directory -Path (Join-Path $root 'work')
$env:NZN_UPDATE_ACTION = 'apply'
$env:NZN_UPDATE_TARGET = Join-Path $root 'แอป Test.exe'
$env:NZN_UPDATE_ASSET = Join-Path $work 'update.exe'
$env:NZN_UPDATE_WORK = $work.FullName
$env:NZN_UPDATE_NAME = 'NZN-TRIM.exe'
$env:NZN_UPDATE_PID = '2147483647'
$source = Join-Path $root 'fixture.rs'
$old = Join-Path $root 'old.exe'
$new = Join-Path $root 'new.exe'

'fn main() {}' | Set-Content -LiteralPath $source
rustc --crate-name fixture $source -o $old
if ($LASTEXITCODE) { throw 'Old fixture compilation failed.' }
'fn main() { if let Some(path) = std::env::var_os("NZN_UPDATE_READY") { std::fs::write(path, b"").unwrap(); } }' | Set-Content -LiteralPath $source
rustc --crate-name fixture $source -o $new
if ($LASTEXITCODE) { throw 'New fixture compilation failed.' }

$script = $updater.Replace(
    "[void][Windows.Forms.MessageBox]::Show(" + '$_.Exception.Message' + ", 'NZN-TRIM update')",
    '[Console]::Error.WriteLine($_.Exception.Message)'
)
Copy-Item -LiteralPath $old -Destination $env:NZN_UPDATE_TARGET
Copy-Item -LiteralPath $new -Destination $env:NZN_UPDATE_ASSET
$env:NZN_UPDATE_HASH = (Get-FileHash -LiteralPath $new).Hash
& $hostExe -NoProfile -NonInteractive -Command $script
if ($LASTEXITCODE -or (Get-FileHash -LiteralPath $env:NZN_UPDATE_TARGET).Hash -ne $env:NZN_UPDATE_HASH) {
    throw 'Portable replacement failed.'
}
if (Test-Path -LiteralPath $work) { throw 'Staging folder was retained.' }
'Portable replacement and restart passed.'

$null = New-Item -ItemType Directory -Path $work
Copy-Item -LiteralPath $old -Destination $env:NZN_UPDATE_ASSET
$before = (Get-FileHash -LiteralPath $env:NZN_UPDATE_TARGET).Hash
$env:NZN_UPDATE_HASH = (Get-FileHash -LiteralPath $old).Hash
& $hostExe -NoProfile -NonInteractive -Command $script
if ($LASTEXITCODE -ne 1 -or (Get-FileHash -LiteralPath $env:NZN_UPDATE_TARGET).Hash -ne $before) {
    throw 'Rollback failed.'
}
if (Test-Path -LiteralPath $work) { throw 'Staging folder was retained.' }
'Portable rollback passed.'
Start-Sleep -Milliseconds 750

$null = New-Item -ItemType Directory -Path $work
Copy-Item -LiteralPath $old -Destination $env:NZN_UPDATE_ASSET
$env:NZN_UPDATE_HASH = '0' * 64
& $hostExe -NoProfile -NonInteractive -Command $script
if ($LASTEXITCODE -ne 1 -or (Get-FileHash -LiteralPath $env:NZN_UPDATE_TARGET).Hash -ne $before) {
    throw 'An invalid download changed the current executable.'
}
if (Test-Path -LiteralPath $work) { throw 'Staging folder was retained.' }
'Invalid digest rejection passed.'

foreach ($path in @($source, $old, $new, $env:NZN_UPDATE_TARGET, (Join-Path $root 'old.pdb'), (Join-Path $root 'new.pdb'))) {
    [IO.File]::Delete($path)
}
[IO.Directory]::Delete($root)
