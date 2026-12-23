param(
    [Parameter(Mandatory)]
    [string]$Exe,
    [ValidateRange(1, 20)]
    [int]$Runs = 3
)

$ErrorActionPreference = 'Stop'
$exePath = (Resolve-Path -LiteralPath $Exe).Path
for ($run = 1; $run -le $Runs; $run++) {
    $watch = [Diagnostics.Stopwatch]::StartNew()
    $process = Start-Process -FilePath $exePath -PassThru
    try {
        do {
            if ($process.HasExited) { throw "The app closed before opening a window." }
            $process.Refresh()
            $window = $process.MainWindowHandle
            if ($window -eq [IntPtr]::Zero) { Start-Sleep -Milliseconds 15 }
        } until ($window -ne [IntPtr]::Zero -or $watch.Elapsed.TotalSeconds -ge 10)
        if ($window -eq [IntPtr]::Zero) { throw "No app window was detected." }
        $watch.Stop()
        Start-Sleep -Seconds 3
        $process.Refresh()
        [pscustomobject]@{
            Run = $run
            StartupMs = $watch.ElapsedMilliseconds
            WorkingSetMiB = [math]::Round($process.WorkingSet64 / 1MB, 2)
            PrivateMiB = [math]::Round($process.PrivateMemorySize64 / 1MB, 2)
            ExeBytes = (Get-Item -LiteralPath $exePath).Length
        }
    } finally {
        if (!$process.HasExited) {
            $null = $process.CloseMainWindow()
            if (!$process.WaitForExit(3000)) { Stop-Process -Id $process.Id }
        }
    }
}
