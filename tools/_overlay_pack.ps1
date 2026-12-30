#Requires -Version 7.3
# Fill only explicitly reserved resident objects after joint linking.

function Get-TraktOverlayObject {
    param(
        [object]$Elf,
        [string]$Name,
        [int]$Size
    )

    $objects = @($Elf.Symbols | Where-Object {
        $_.Name -ceq $Name
    })

    if ($objects.Count -ne 1 -or
        $objects[0].Kind -cne 'object' -or
        $objects[0].Section -cne '.rodata' -or
        $objects[0].Size -ne $Size -or
        ($objects[0].Address -band 3) -ne 0) {
        throw "Invalid resident overlay object: $Name"
    }

    $section = @($Elf.Sections | Where-Object {
        $_.Name -ceq '.rodata'
    })

    if ($section.Count -ne 1) {
        throw 'Expected exactly one resident read-only section.'
    }

    $symbol = $objects[0]

    Assert-TraktSpan $symbol.Address $Size `
        $section[0].Address $section[0].Size $Name

    $offset = $section[0].Offset + $symbol.Address - $section[0].Address

    return [pscustomobject]@{
        Name = $Name
        Offset = [int]$offset
        Size = $Size
        Address = $symbol.Address
    }
}

function Set-TraktOverlayObject {
    param(
        [byte[]]$ElfBytes,
        [object]$Object,
        [byte[]]$Value
    )

    if ($Object.Size -ne $Value.Length) {
        throw "Object replacement length differs: $($Object.Name)"
    }

    Assert-TraktSpan $Object.Offset $Object.Size 0 `
        $ElfBytes.Length $Object.Name

    # An unexpected initializer is evidence of a different build contract.
    for ($index = 0; $index -lt $Object.Size; $index++) {
        if ($ElfBytes[$Object.Offset + $index] -ne 0xA5) {
            throw "Unexpected placeholder contents: $($Object.Name)"
        }
    }

    [System.Array]::Copy(
        $Value, 0, $ElfBytes, $Object.Offset, $Value.Length
    )
}

function Complete-TraktOverlayImage {
    param(
        [object[]]$Modules,
        [byte[]]$Package,
        [switch]$Bench,
        [switch]$Local
    )

    if ($Modules.Count -ne 5 -or
        $Package.Length -lt 128 -or $Package.Length -gt 12288) {
        throw 'Invalid joint editor package.'
    }

    $names = @(Get-TraktOverlayNames)
    $reference = $Modules[0]

    [byte[]]$resident = $reference.ResidentElf.Clone()
    $elf = Read-TraktElf -Bytes $resident
    $layout = Get-TraktLayout

    if ((Get-TraktSha256 $elf.Image) -cne $reference.ResidentHash) {
        throw 'Resident image changed before descriptor binding.'
    }

    if ([System.Text.Encoding]::ASCII.GetString($Package, 0, 4) -cne 'TKOV' -or
        (Get-TraktU32 $Package 4) -ne 1 -or
        (Get-TraktU32 $Package 8) -ne 5 -or
        (Get-TraktU32 $Package 12) -ne $Package.Length) {
        throw 'Invalid package header.'
    }

    $indexObject = Get-TraktOverlayObject `
        -Elf $elf -Name 'TRAKT_OV_INDEX' -Size 80

    [byte[]]$directory = [byte[]]::new(80)
    [System.Array]::Copy($Package, 48, $directory, 0, 80)

    $expectedOffset = 128
    $largest = 0

    for ($index = 0; $index -lt 5; $index++) {
        $at = $index * 16
        $offset = Get-TraktU32 $directory $at
        $length = Get-TraktU32 $directory ($at + 4)
        $crc = Get-TraktU32 $directory ($at + 8)
        $key = Get-TraktU16 $directory ($at + 12)
        $draw = Get-TraktU16 $directory ($at + 14)

        $module = $Modules[$index]
        $name = $names[$index]
        $entry = $module.Entries[$name]

        if ($module.Name -cne $name -or
            $offset -ne $expectedOffset -or
            ($offset -band 3) -ne 0 -or
            $length -le 0 -or $length -gt 2624 -or
            ($length -band 3) -ne 0 -or
            $length -ne $module.Payload.Length -or
            $crc -ne $module.Crc32 -or
            $key -ne $entry.Key -or
            $draw -ne $entry.Render -or
            ($key -band 1) -ne 1 -or
            ($draw -band 1) -ne 1 -or
            $key -ge $length -or $draw -ge $length -or
            $key -eq $draw) {
            throw "Invalid descriptor for $name."
        }

        Assert-TraktSpan $offset $length 128 `
            ($Package.Length - 128) 'editor body'

        [byte[]]$body = [byte[]]::new([int]$length)
        [System.Array]::Copy(
            $Package, [int]$offset, $body, 0, [int]$length
        )

        if ((Get-TraktCrc32 $body) -ne $crc -or
            (Get-TraktSha256 $body) -cne (Get-TraktSha256 $module.Payload)) {
            throw "Packed editor differs from linked body: $name"
        }

        $expectedOffset += $length
        $largest = [math]::Max([int]$largest, [int]$length)
    }

    if ($expectedOffset -ne $Package.Length) {
        throw 'Unassigned bytes follow the editor package.'
    }

    $objects = [System.Collections.Generic.List[object]]::new()
    $objects.Add($indexObject)

    if ($Bench) {
        $bodyObject = Get-TraktOverlayObject `
            -Elf $elf -Name 'TRAKT_OV_BENCH' -Size 8704

        $objects.Add($bodyObject)

        if ($Package.Length - 128 -gt $bodyObject.Size) {
            throw 'Editor bodies exceed the internal bench reservation.'
        }
    } else {
        $unexpected = @($elf.Symbols | Where-Object {
            $_.Name -ceq 'TRAKT_OV_BENCH'
        })

        if ($unexpected.Count -ne 0) {
            throw 'Internal editor bodies leaked into the external composition.'
        }
    }

    $ranges = @(
        foreach ($object in $objects) {
            @{
                Start = $object.Offset
                Size = $object.Size
            }
        }
    )

    Assert-TraktDisjoint -Ranges $ranges -Name 'resident overlay objects'

    Set-TraktOverlayObject -ElfBytes $resident `
        -Object $indexObject -Value $directory

    if ($Bench) {
        [byte[]]$embedded = [byte[]]::new(8704)
        [System.Array]::Fill[byte]($embedded, 255)

        [System.Array]::Copy(
            $Package, 128, $embedded, 0, ($Package.Length - 128)
        )

        Set-TraktOverlayObject -ElfBytes $resident `
            -Object $bodyObject -Value $embedded
    }

    # Reconstruct and validate the final load image independently after
    # replacing the reserved read-only objects. No application address,
    # executable instruction, vector, or RAM initializer may change.
    $final = Read-TraktElf -Bytes $resident
    $storageVariant = if ($Bench -or $Local) { 'cw-local' } else { 'cw' }

    Assert-TraktStartupImage -Elf $final -Variant $storageVariant

    if ($final.Image.Length -ne $elf.Image.Length -or
        $final.Entry -ne $elf.Entry -or
        $final.Memory.RamHeadroomBytes -lt 2624 -or
        $final.Memory.BinBytes -gt $layout.FlashSize) {
        throw 'Final resident memory layout changed.'
    }

    $allowed = [System.Collections.BitArray]::new($final.Image.Length)

    foreach ($object in $objects) {
        $start = [int]($object.Address - $layout.FlashOrigin)

        Assert-TraktSpan $start $object.Size 0 `
            $final.Image.Length 'resident replacement'

        for ($at = $start; $at -lt $start + $object.Size; $at++) {
            $allowed[$at] = $true
        }
    }

    for ($at = 0; $at -lt $final.Image.Length; $at++) {
        if (-not $allowed[$at] -and $final.Image[$at] -ne $elf.Image[$at]) {
            throw ('Unexpected resident byte change at 0x{0:X8}.' -f
                ($layout.FlashOrigin + $at))
        }
    }

    $directoryAt = [int]($indexObject.Address - $layout.FlashOrigin)

    for ($at = 0; $at -lt 80; $at++) {
        if ($final.Image[$directoryAt + $at] -ne $directory[$at]) {
            throw 'Resident directory readback failed.'
        }
    }

    if ($Bench) {
        $bodyAt = [int]($bodyObject.Address - $layout.FlashOrigin)

        for ($at = 128; $at -lt $Package.Length; $at++) {
            if ($final.Image[$bodyAt + $at - 128] -ne $Package[$at]) {
                throw 'Embedded editor readback failed.'
            }
        }
    }

    $hash = Get-TraktSha256 $final.Image

    # The resident directory contains body checksums, not the package hash.
    # Binding the final firmware identity therefore has no hash cycle.
    [System.Convert]::FromHexString($hash).CopyTo($Package, 16)

    return [pscustomobject]@{
        Elf = $final
        ElfBytes = $resident
        Hash = $hash
        PackageHash = Get-TraktSha256 $Package
        DirectoryAddress = $indexObject.Address
        Largest = $largest
    }
}

function Export-TraktOverlayBench {
    param(
        [object]$Bound,
        [object]$Identity,
        [string]$Fingerprint,
        [byte[]]$Package
    )

    $directory = Join-Path $global:TraktRoot `
        'target/artifacts/cw-sram/release'

    $null = New-Item -ItemType Directory -Path $directory -Force

    $elfPath = Join-Path $directory 'trakt.elf'
    $binPath = Join-Path $directory 'trakt.bin'
    $reportPath = Join-Path $directory 'trakt.json'

    if (Test-Path -LiteralPath $reportPath) {
        Remove-Item -LiteralPath $reportPath -Force
    }

    [System.IO.File]::WriteAllBytes($elfPath, $Bound.ElfBytes)
    [System.IO.File]::WriteAllBytes($binPath, $Bound.Elf.Image)

    $readback = Read-TraktElf -Bytes (
        [System.IO.File]::ReadAllBytes($elfPath)
    )

    Assert-TraktStartupImage -Elf $readback -Variant standalone

    if ((Get-TraktSha256 $readback.Image) -cne $Bound.Hash -or
        (Get-TraktSha256 ([System.IO.File]::ReadAllBytes($binPath))) -cne
            $Bound.Hash) {
        throw 'Exported SRAM bench image readback failed.'
    }

    $report = [ordered]@{
        Schema = 1
        Variant = 'cw-sram'
        Profile = 'release'
        Firmware = $Identity
        Modules = @('cw','editor-overlay','editor-bench')
        InputSha256 = $Fingerprint
        BinSha256 = $Bound.Hash
        ElfSha256 = Get-TraktSha256 $Bound.ElfBytes
        PackageSha256 = Get-TraktSha256 $Package
        BenchTestAllowed = $true
        InstallAllowed = $false
        HardwareVerified = $false
        WindowAddress = 0x20001580
        WindowBytes = 2624
        FlashBytes = $readback.Memory.BinBytes
        StaticRamBytes = $readback.Memory.StaticRamBytes
        RamOutsideWindow = $readback.Memory.RamHeadroomBytes - 2624
        LargestEditor = $Bound.Largest
    }

    Write-TraktAtomicText -Path $reportPath -Text (
        (ConvertTo-Json -InputObject $report -Depth 6) + "`n"
    )

    return $binPath
}

function Invoke-TraktOverlayBenchBuild {
    param([string[]]$Arguments)

    if ($Arguments.Count -gt 1 -or
        ($Arguments.Count -eq 1 -and
            $Arguments[0] -cne '--ignore-increment')) {
        return (New-TraktResult -ExitCode 2 -Output @(
            'Usage: build overlay-test [--ignore-increment]'
        ))
    }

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

        $directory = Join-Path $global:TraktRoot `
            'target/artifacts/cw-sram/release'

        foreach ($leaf in @('trakt.json', 'trakt.bin', 'trakt.elf')) {
            $path = Join-Path $directory $leaf

            if (Test-Path -LiteralPath $path) {
                Remove-Item -LiteralPath $path -Force
            }
        }

        return (Invoke-TraktOverlayProbe -Bench)
    } catch {
        return (New-TraktResult -ExitCode 1 -Failed 1 `
            -Output @($_.Exception.Message))
    } finally {
        if ($null -ne $lock) {
            $lock.Dispose()
        }
    }
}