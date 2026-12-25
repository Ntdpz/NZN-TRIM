param(
    [Parameter(Mandatory)]
    [string]$Exe,
    [string]$BaselineExe,
    [ValidateRange(1, 20)]
    [int]$Runs = 5,
    [switch]$MeasureGraphics,
    [switch]$ReportOnly
)

$ErrorActionPreference = 'Stop'
$benchmark = Join-Path (Split-Path $PSScriptRoot) 'docs/benchmark.ps1'
$targetBytes = 80000000
$targetStartupMs = 2000
$builds = [ordered]@{}
if ($BaselineExe) { $builds['Baseline'] = (Resolve-Path -LiteralPath $BaselineExe).Path }
$builds['Candidate'] = (Resolve-Path -LiteralPath $Exe).Path

$benchmarkOptions = @{ Runs = 1 }
if ($MeasureGraphics) {
    if (-not ('NznTrim.WorkingSetSampler' -as [type])) {
        Add-Type -TypeDefinition @'
using System;
using System.ComponentModel;
using System.Runtime.InteropServices;

namespace NznTrim {
    public static class WorkingSetSampler {
        [StructLayout(LayoutKind.Sequential)]
        private struct Page {
            public IntPtr Address;
            public UIntPtr Flags;
        }

        [DllImport("psapi.dll", SetLastError = true)]
        [return: MarshalAs(UnmanagedType.Bool)]
        private static extern bool QueryWorkingSetEx(IntPtr process, [In, Out] Page[] pages, uint size);

        public static long ResidentImageBytes(IntPtr process, IntPtr start, int imageSize) {
            int pageSize = Environment.SystemPageSize;
            var pages = new Page[(imageSize + pageSize - 1) / pageSize];
            for (int i = 0; i < pages.Length; i++) {
                pages[i].Address = IntPtr.Add(start, i * pageSize);
            }
            uint size = checked((uint)(pages.Length * Marshal.SizeOf(typeof(Page))));
            if (!QueryWorkingSetEx(process, pages, size)) {
                throw new Win32Exception(Marshal.GetLastWin32Error());
            }
            long resident = 0;
            foreach (Page page in pages) {
                if ((page.Flags.ToUInt64() & 1) != 0) {
                    resident += pageSize;
                }
            }
            return resident;
        }
    }
}
'@
    }
    $benchmarkOptions.InspectIdleProcess = {
        param($Process)
        $graphicsNames = '^(opengl32|glu32|libEGL|libGLESv\d+|nvoglv\w*|ig\w*icd\w*|atio[6g]\w*|atiogl\w*|d3d\d+\w*|dxgi|dxcore)\.dll$'
        foreach ($module in $Process.Modules) {
            if ($module.ModuleName -match $graphicsNames) {
                $bytes = [NznTrim.WorkingSetSampler]::ResidentImageBytes(
                    $Process.Handle, $module.BaseAddress, $module.ModuleMemorySize
                )
                [pscustomobject]@{
                    Module = $module.ModuleName
                    ResidentMiB = [math]::Round($bytes / 1MB, 2)
                    ResidentBytes = $bytes
                }
            }
        }
    }
}

foreach ($name in $builds.Keys) {
    $digest = (Get-FileHash -Algorithm SHA256 -LiteralPath $builds[$name]).Hash
    Write-Host "$name executable: $($builds[$name])"
    Write-Host "SHA-256: $digest"
}

$samples = foreach ($run in 1..$Runs) {
    $order = @($builds.Keys)
    if ($run % 2 -eq 0) { [array]::Reverse($order) }
    foreach ($name in $order) {
        $sample = & $benchmark -Exe $builds[$name] @benchmarkOptions
        [pscustomobject]@{
            Build = $name
            Run = $run
            StartupMs = $sample.StartupMs
            WorkingSetMiB = $sample.WorkingSetMiB
            PrivateMiB = $sample.PrivateMiB
            WorkingSetBytes = $sample.WorkingSetBytes
            IdleDetails = $sample.IdleDetails
        }
    }
}

$samples | Format-Table Build, Run, StartupMs, WorkingSetMiB, PrivateMiB | Out-Host
$summary = foreach ($name in $builds.Keys) {
    $rows = @($samples | Where-Object Build -eq $name)
    $ram = $rows | Measure-Object WorkingSetBytes -Average -Maximum
    $startup = $rows | Measure-Object StartupMs -Maximum
    [pscustomobject]@{
        Build = $name
        AverageRamMiB = [math]::Round($ram.Average / 1MB, 2)
        PeakRamMiB = [math]::Round($ram.Maximum / 1MB, 2)
        MaxStartupMs = $startup.Maximum
        RamPass = $ram.Maximum -lt $targetBytes
        StartupPass = $startup.Maximum -lt $targetStartupMs
    }
    if ($MeasureGraphics) {
        $images = @($rows[-1].IdleDetails)
        $graphics = ($images | Measure-Object ResidentBytes -Sum).Sum
        Write-Host "$name graphics images in the final sample: $([math]::Round($graphics / 1MB, 2)) MiB"
        $images | Sort-Object ResidentBytes -Descending | Format-Table Module, ResidentMiB | Out-Host
    }
}

Write-Host 'Targets: working set under 80,000,000 bytes and startup under 2,000 ms on every run.'
$summary | Format-Table | Out-Host
if ($MeasureGraphics) {
    Write-Host 'Graphics figures count resident pages of matched DLL images. Driver heap and GPU memory are outside this measurement.'
}
if (-not $ReportOnly -and @($summary | Where-Object { $_.Build -eq 'Candidate' -and (!$_.RamPass -or !$_.StartupPass) }).Count) {
    throw 'The candidate exceeded the idle memory or startup budget.'
}
