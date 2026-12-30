#Requires -Version 7.3
# Collect validated release binaries into the project's releases directory.

[CmdletBinding()]
param(
    [switch]$Clean
)

$ErrorActionPreference = 'Stop'

. (Join-Path $PSScriptRoot 'tools/bootstrap.ps1')

function Add-ReleaseBinary {
    param(
        [string]$Source,
        [string]$Name,
        [string]$ExpectedHash
    )

    if (-not (Test-Path -LiteralPath $Source -PathType Leaf)) {
        throw "Missing binary: $Source"
    }

    $bytes = [System.IO.File]::ReadAllBytes($Source)
    $hash = Get-TraktSha256 $bytes

    if ($hash -cne $ExpectedHash) {
        throw "SHA256 mismatch: $Source"
    }

    $script:ReleaseFiles.Add([pscustomobject]@{
        Name = $Name
        Bytes = $bytes
        Hash = $hash
    })
}

Push-Location -LiteralPath $PSScriptRoot

$lock = $null

try {
    $lock = Enter-TraktBuildLock

    $identity = Get-TraktVersionText (Read-TraktVersion)
    $version = $identity.Version
    $toolchain = Get-TraktToolchain
    $fingerprint = Get-TraktBuildFingerprint $toolchain

    $destination = Join-Path $PSScriptRoot 'releases'
    $artifacts = Join-Path $PSScriptRoot 'target/artifacts'

    $script:ReleaseFiles = [System.Collections.Generic.List[object]]::new()
    $skipped = [System.Collections.Generic.List[string]]::new()

    Write-Host ''
    Write-Host "TRAKT $version | $($identity.Label)" -ForegroundColor Cyan
    Write-Host 'Collecting release binaries...'
    Write-Host ''

    # Ordinary release images, including optional variants when available.
    foreach ($variant in Get-TraktVariantNames) {
        $paths = Get-TraktArtifactPaths -Profile release -Variant $variant

        if (-not (Test-Path -LiteralPath $paths.Report -PathType Leaf)) {
            $skipped.Add("$variant : not built")
            continue
        }

        $report = [System.IO.File]::ReadAllText($paths.Report) |
            ConvertFrom-Json

        if ($report.Firmware.Version -cne $version -or
            $report.Firmware.Label -cne $identity.Label -or
            $report.InputSha256 -cne $fingerprint) {
            $skipped.Add("$variant : stale")
            continue
        }

        $inspection = Invoke-TraktInspect -Profile release -Variant $variant

        if ($inspection.ExitCode -ne 0) {
            throw "$variant : $($inspection.Output -join '; ')"
        }

        Add-ReleaseBinary `
            -Source $paths.Bin `
            -Name "trakt-$version-$variant.bin" `
            -ExpectedHash $report.BinSha256
    }

    # SPI editions must always be collected as matching installer/runtime pairs.
    foreach ($bank in @('A', 'B')) {
        $variant = "cw-spi-$bank"
        $directory = Join-Path $artifacts "$variant/release"
        $manifest = Join-Path $directory 'pair.json'

        if (-not (Test-Path -LiteralPath $manifest -PathType Leaf)) {
            $skipped.Add("$variant : not built")
            continue
        }

        $pair = [System.IO.File]::ReadAllText($manifest) |
            ConvertFrom-Json

        if ($pair.Firmware.Version -cne $version -or
            $pair.Firmware.Label -cne $identity.Label -or
            $pair.InputSha256 -cne $fingerprint) {
            $skipped.Add("$variant : stale")
            continue
        }

        if ($pair.Schema -ne 1 -or
            $pair.Bank -cne $bank -or
            $pair.Variant -cne $variant) {
            throw "Invalid SPI pair manifest: $variant"
        }

        Add-ReleaseBinary `
            -Source (Join-Path $directory '01-installer.bin') `
            -Name "trakt-$version-$variant-01-installer.bin" `
            -ExpectedHash $pair.InstallerSha256

        Add-ReleaseBinary `
            -Source (Join-Path $directory '02-trakt.bin') `
            -Name "trakt-$version-$variant-02-runtime.bin" `
            -ExpectedHash $pair.ResidentSha256
    }

    if ($script:ReleaseFiles.Count -eq 0) {
        throw 'No current release binaries found. Run CI or build a release first.'
    }

    if ((Get-TraktBuildFingerprint $toolchain) -cne $fingerprint) {
        throw 'Build inputs changed during collection.'
    }

    # All input artifacts have passed validation before modifying the output.
    $null = New-Item -ItemType Directory -Path $destination -Force

    if ($Clean) {
        Get-ChildItem -LiteralPath $destination -File |
            Where-Object {
                $_.Name -cmatch '^trakt-\d+\.\d+\.\d+-[A-Za-z0-9-]+\.bin$' -or
                $_.Name -cmatch '^SHA256SUMS-\d+\.\d+\.\d+\.txt$'
            } |
            Remove-Item -Force
    }

    $checksums = [System.Collections.Generic.List[string]]::new()
    $total = 0L

    foreach ($file in $script:ReleaseFiles | Sort-Object Name) {
        $path = Join-Path $destination $file.Name

        [System.IO.File]::WriteAllBytes($path, $file.Bytes)

        $actual = Get-TraktSha256 (
            [System.IO.File]::ReadAllBytes($path)
        )

        if ($actual -cne $file.Hash) {
            throw "Output verification failed: $($file.Name)"
        }

        $checksums.Add("$($file.Hash)  $($file.Name)")
        $total += $file.Bytes.Length

        Write-Host (
            '  [OK] {0,-46} {1,8} B' -f
            $file.Name, $file.Bytes.Length
        ) -ForegroundColor Green
    }

    $checksumPath = Join-Path $destination "SHA256SUMS-$version.txt"

    [System.IO.File]::WriteAllText(
        $checksumPath,
        ($checksums -join "`n") + "`n",
        [System.Text.Encoding]::ASCII
    )

    if ($skipped.Count -gt 0) {
        Write-Host ''

        foreach ($item in $skipped) {
            Write-Host "  [SKIP] $item" -ForegroundColor DarkGray
        }
    }

    Write-Host ''
    Write-Host (
        'Collected: {0} binaries, {1:N0} bytes' -f
        $script:ReleaseFiles.Count, $total
    ) -ForegroundColor Cyan

    Write-Host "Directory: $destination"
    Write-Host "Checksums: $checksumPath"
    Write-Host ''
}
finally {
    if ($null -ne $lock) {
        $lock.Dispose()
    }

    Pop-Location
}