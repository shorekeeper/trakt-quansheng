#Requires -Version 7.3
# Build a matching resident CW image and external editor installer.

function New-TraktEditorPair {
    param(
        [object]$Bound,
        [byte[]]$Package,
        [ValidateSet('A','B')][string]$Bank,
        [object]$Identity,
        [string]$Fingerprint,
        [object]$Toolchain
    )

    $address = if ($Bank -ceq 'A') { 0x012000 } else { 0x015000 }
    $capacity = 12288

    Assert-TraktSpan $address $capacity 0x012000 0x6000 'editor bank'

    $work = Join-Path $global:TraktRoot "target/editor-install-$Bank"
    $null = New-Item -ItemType Directory -Path $work -Force

    if ($Package.Length -le 128 -or $Package.Length -gt $capacity -or
        (Get-TraktSha256 $Package) -cne $Bound.PackageHash -or
        (Get-TraktSha256 $Bound.Elf.Image) -cne $Bound.Hash) {
        throw 'Resident image and editor package failed identity checks.'
    }

    $residentHash = [System.Convert]::FromHexString($Bound.Hash)

    for ($index = 0; $index -lt 32; $index++) {
        if ($Package[16 + $index] -ne $residentHash[$index]) {
            throw 'Package belongs to another resident firmware.'
        }
    }

    # The embedded source has a deterministic FF tail. Its independent
    # CRC protects the complete bank, including the directory and padding.
    [byte[]]$bankBytes = [byte[]]::new($capacity)
    [System.Array]::Fill[byte]($bankBytes, 255)
    $Package.CopyTo($bankBytes, 0)

    $crc = Get-TraktCrc32 $bankBytes

    [byte[]]$source = [byte[]]::new($capacity + 4)
    $bankBytes.CopyTo($source, 0)
    [System.BitConverter]::GetBytes([uint32]$crc).CopyTo($source, $capacity)

    $hash = Get-TraktSha256 $source
    $sourcePath = Join-Path $work ("bank-$hash.dat")

    [System.IO.File]::WriteAllBytes($sourcePath, $source)

    $features = if ($Bank -ceq 'A') {
        'editor-install'
    } else {
        'editor-install,editor-bank-b'
    }

    # The ordinary application is unreachable in this composition.
    # Keep mandatory image-inspection records at their normal locations.
    $required = @(
        'TRAKT_TICKS',
        'TRAKT_FRAME',
        'TRAKT_CALIBRATION',
        'TRAKT_CHANNELS',
        'TRAKT_JOURNAL_WORK',
        'TRAKT_TX_LIMIT',
        'TRAKT_STACK',
        'TRAKT_LAST_FAULT',
        'TRAKT_CLEAN_SETTINGS',
        'TRAKT_TX_METER',
        'TRAKT_DATA_CHECK',
        'TRAKT_BSS_CHECK',
        'TRAKT_FAULT'
    )

    $arguments = @(
        'rustc', '--offline', '--locked',
        '--manifest-path', (Join-Path $global:TraktRoot 'Cargo.toml'),
        '--target', 'thumbv6m-none-eabi',
        '--target-dir', $work,
        '--bin', 'trakt',
        '--profile', 'release',
        '--message-format=json',
        '--no-default-features',
        '--features', $features,
        '--'
    )

    foreach ($name in $required) {
        $arguments += @('-C', "link-arg=--undefined=$name")
    }

    Write-Host "Building installer: bank $Bank" -ForegroundColor DarkGray

    $run = ConvertFrom-TraktCargo (
        Invoke-TraktCargo -Arguments $arguments -Environment @{
            TRAKT_EDITOR_INSTALL_IMAGE = $sourcePath
        }
    )

    if ($run.ExitCode -ne 0) {
        throw ($run.Output -join "`n")
    }

    if ($run.Artifacts.Count -ne 1) {
        throw 'Expected exactly one installer executable.'
    }

    [byte[]]$installerBytes = [System.IO.File]::ReadAllBytes(
        $run.Artifacts[0]
    )

    $installer = Read-TraktElf -Bytes $installerBytes
    Assert-TraktStartupImage -Elf $installer -Variant standalone

    # Confirm that the compiler retained the exact source bank rather than
    # another cached installation package.
    $imageText = [System.Text.Encoding]::Latin1.GetString($installer.Image)
    $sourceText = [System.Text.Encoding]::Latin1.GetString($source)

    $at = $imageText.IndexOf(
        $sourceText, [System.StringComparison]::Ordinal
    )

    if ($at -lt 0 -or
        $imageText.IndexOf(
            $sourceText, $at + 1, [System.StringComparison]::Ordinal
        ) -ge 0) {
        throw 'Installer does not contain exactly one matching editor bank.'
    }

    if ((Get-TraktBuildFingerprint $Toolchain) -cne $Fingerprint) {
        throw 'Source inputs changed while building the installer.'
    }

    if ((Get-TraktSha256 (
        [System.IO.File]::ReadAllBytes($sourcePath)
    )) -cne $hash) {
        throw 'Embedded editor input changed during compilation.'
    }

    $directory = Join-Path $global:TraktRoot (
        "target/artifacts/cw-spi-$Bank/release"
    )

    $null = New-Item -ItemType Directory -Path $directory -Force

    $installerPath = Join-Path $directory '01-installer.bin'
    $runtimePath = Join-Path $directory '02-trakt.bin'
    $runtimeElf = Join-Path $directory '02-trakt.elf'
    $packagePath = Join-Path $directory 'editors.tkov'
    $reportPath = Join-Path $directory 'pair.json'

    $installerHash = Get-TraktSha256 $installer.Image

    [System.IO.File]::WriteAllBytes($installerPath, $installer.Image)
    [System.IO.File]::WriteAllBytes($runtimePath, $Bound.Elf.Image)
    [System.IO.File]::WriteAllBytes($runtimeElf, $Bound.ElfBytes)
    [System.IO.File]::WriteAllBytes($packagePath, $Package)

    foreach ($entry in @(
        @{ Path = $installerPath; Hash = $installerHash },
        @{ Path = $runtimePath; Hash = $Bound.Hash },
        @{ Path = $packagePath; Hash = $Bound.PackageHash }
    )) {
        $actual = Get-TraktSha256 (
            [System.IO.File]::ReadAllBytes($entry.Path)
        )

        if ($actual -cne $entry.Hash) {
            throw "Exported artifact mismatch: $($entry.Path)"
        }
    }

    $readback = Read-TraktElf -Bytes (
        [System.IO.File]::ReadAllBytes($runtimeElf)
    )

    Assert-TraktStartupImage -Elf $readback -Variant cw-local

    if ((Get-TraktSha256 $readback.Image) -cne $Bound.Hash) {
        throw 'Exported resident ELF does not reproduce the paired BIN.'
    }

    $report = [ordered]@{
        Schema = 1
        Variant = "cw-spi-$Bank"
        Firmware = $Identity
        Bank = $Bank
        Address = $address
        Capacity = $capacity
        PackageBytes = $Package.Length
        PackageSha256 = $Bound.PackageHash
        BankCrc32 = $crc
        InputSha256 = $Fingerprint
        InstallerSha256 = $installerHash
        InstallerBytes = $installer.Memory.BinBytes
        ResidentSha256 = $Bound.Hash
        ResidentBytes = $Bound.Elf.Memory.BinBytes
        StaticRamBytes = $Bound.Elf.Memory.StaticRamBytes
        WindowBytes = 2624
        WindowAddress = 0x20001580
        RamOutsideWindow = $Bound.Elf.Memory.RamHeadroomBytes - 2624
        HardwareVerified = $false
        EraseSupported = $false
    }

    Write-TraktAtomicText -Path $reportPath -Text (
        (ConvertTo-Json -InputObject $report -Depth 6) + "`n"
    )

    return [pscustomobject]@{
        Address = $address
        Installer = $installerPath
        Runtime = $runtimePath
        InstallerBytes = $installer.Memory.BinBytes
    }
}

function Invoke-TraktEditorPairBuild {
    param([string[]]$Arguments)

    if ($Arguments.Count -lt 1 -or $Arguments.Count -gt 2 -or
        $Arguments[0] -cnotin 'A','B' -or
        ($Arguments.Count -eq 2 -and
            $Arguments[1] -cne '--ignore-increment')) {
        return (New-TraktResult -ExitCode 2 -Output @(
            'Usage: build overlay-local A|B [--ignore-increment]'
        ))
    }

    $bank = $Arguments[0]
    $lock = $null

    try {
        $audit = Invoke-TraktAudit
        if ($audit.ExitCode -ne 0) { return $audit }

        Assert-TraktBuildEnvironment

        $doctor = Invoke-TraktDoctor
        if ($doctor.ExitCode -ne 0) { return $doctor }

        $lock = Enter-TraktBuildLock

        $identity = Prepare-TraktVersion `
            -IgnoreIncrement:($Arguments -ccontains '--ignore-increment')

        Write-Host (
            "$($identity.Version) | $($identity.Label)"
        ) -ForegroundColor DarkGray

        $directory = Join-Path $global:TraktRoot (
            "target/artifacts/cw-spi-$bank/release"
        )

        foreach ($name in @(
            '01-installer.bin', '02-trakt.bin',
            '02-trakt.elf', 'editors.tkov', 'pair.json'
        )) {
            $path = Join-Path $directory $name

            if (Test-Path -LiteralPath $path -PathType Leaf) {
                Remove-Item -LiteralPath $path -Force
            }
        }

        return (Invoke-TraktOverlayProbe -Bank $bank)
    } catch {
        return (New-TraktResult -ExitCode 1 -Failed 1 `
            -Output @($_.Exception.Message))
    } finally {
        if ($null -ne $lock) {
            $lock.Dispose()
        }
    }
}