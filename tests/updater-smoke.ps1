$ErrorActionPreference = 'Stop'
$root = Join-Path ([IO.Path]::GetTempPath()) ('nzn-update-smoke-' + [guid]::NewGuid())
$null = New-Item -ItemType Directory -Path $root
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

$script = (Get-Content -Raw src/update.ps1).Replace(
    "[void][Windows.Forms.MessageBox]::Show(" + '$_.Exception.Message' + ", 'NZN-TRIM update')",
    '[Console]::Error.WriteLine($_.Exception.Message)'
)
$hostExe = Join-Path $env:SystemRoot 'System32\WindowsPowerShell\v1.0\powershell.exe'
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
