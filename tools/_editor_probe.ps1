#Requires -Version 7.3
# Link each editor independently at the same physical SRAM address.
# These links have no runtime loader and must never be installed.

function Get-TraktEditorProbeScript {
    param(
        [ValidateSet('channel','browser','route','signal','range')]
        [string]$Editor
    )

    $source = [System.IO.File]::ReadAllText(
        (Join-Path $global:TraktRoot 'link/firmware.ld')
    ).Replace("`r`n", "`n")

    $memory = '    RAM (rw)   : ORIGIN = 0x20000000, LENGTH = 16K'
    $phdr = '    retained PT_LOAD FLAGS(6);'
    $vector = '    .vector_table ORIGIN(FLASH) :'
    $flash = '    FLASH (rx) : ORIGIN = 0x08002800, LENGTH = 118K'

    foreach ($anchor in @($memory, $phdr, $vector, $flash)) {
        if ([regex]::Matches(
            $source, [regex]::Escape($anchor)
        ).Count -ne 1) {
            throw "Unexpected linker declaration: $anchor"
        }
    }

    # The analysis region permits reporting an oversized module.
    # The actual admission limit is still the physical stack boundary.
    $source = $source.Replace(
        $flash,
        '    FLASH (rx) : ORIGIN = 0x08002800, LENGTH = 1024K'
    )

    $source = $source.Replace(
        $memory,
        $memory + "`n" +
        '    EDITOR (rx) : ORIGIN = 0x20001580, LENGTH = 8K'
    )

    $source = $source.Replace(
        $phdr,
        $phdr + "`n" + '    editor PT_LOAD FLAGS(5);'
    )

    # Select the input sections before the ordinary .text wildcard.
    # The synthetic LMA is outside the firmware load image and is not
    # an address assigned to the physical external Flash.
    $section = @"
    .editor 0x20001580 : AT(0x01000000)
    {
        . = ALIGN(4);
        __editor_start = .;
        KEEP(*(.text.trakt_editor_${Editor}_key))
        __editor_key_end = .;
        . = ALIGN(4);
        __editor_render_start = .;
        KEEP(*(.text.trakt_editor_${Editor}_render))
        __editor_render_end = .;
        . = ALIGN(4);
        __editor_end = .;
    } > EDITOR :editor

    ASSERT(__editor_key_end > __editor_start, "Missing editor input.")
    ASSERT(__editor_render_end > __editor_render_start, "Missing editor renderer.")
    ASSERT(__bss_end <= 0x20001580, "Editor overlaps resident RAM.")

"@

    return $source.Replace($vector, $section + "`n" + $vector)
}

function Read-TraktEditorProbe {
    param(
        [byte[]]$Bytes,
        [string]$Editor
    )

    $layout = Get-TraktLayout
    $window = 0x20001580L
    $limit = $layout.StackTop - $layout.StackSize
    $capacity = $limit - $window

    if ($Bytes.Length -lt 52 -or
        (Get-TraktU32 $Bytes 0) -ne 0x464C457F -or
        $Bytes[4] -ne 1 -or $Bytes[5] -ne 1 -or
        (Get-TraktU16 $Bytes 16) -ne 2 -or
        (Get-TraktU16 $Bytes 18) -ne 40) {
        throw 'Expected an ARM ELF32 executable.'
    }

    $table = Get-TraktU32 $Bytes 28
    $stride = Get-TraktU16 $Bytes 42
    $count = Get-TraktU16 $Bytes 44

    if ($stride -ne 32 -or $count -lt 2 -or $count -gt 64) {
        throw 'Unexpected program header table.'
    }

    Assert-TraktSpan $table ($count * $stride) 0 $Bytes.Length 'probe headers'

    $found = 0
    $moduleBytes = 0L
    $residentEnd = $layout.FlashOrigin
    $residentRamEnd = $layout.RamOrigin
    $moduleCrc = 0

    for ($index = 0; $index -lt $count; $index++) {
        $at = $table + $index * $stride

        if ((Get-TraktU32 $Bytes $at) -ne 1) {
            continue
        }

        $offset = Get-TraktU32 $Bytes ($at + 4)
        $address = Get-TraktU32 $Bytes ($at + 8)
        $load = Get-TraktU32 $Bytes ($at + 12)
        $file = Get-TraktU32 $Bytes ($at + 16)
        $memory = Get-TraktU32 $Bytes ($at + 20)
        $flags = Get-TraktU32 $Bytes ($at + 24)

        if ($file -gt $memory) {
            throw 'Invalid probe segment sizes.'
        }

        Assert-TraktSpan $offset $file 0 $Bytes.Length 'probe file segment'

        if ($memory -eq 0) {
            continue
        }

        if ($address -eq $window -and $load -eq 0x01000000) {
            if ($flags -ne 5 -or $file -ne $memory -or
                $file -eq 0 -or $file -gt 8192) {
                throw "Invalid editor segment: $Editor"
            }

            $found++
            $moduleBytes = $file

            [byte[]]$body = [byte[]]::new([int]$file)
            [System.Array]::Copy(
                $Bytes, [int]$offset, $body, 0, [int]$file
            )
            $moduleCrc = Get-TraktCrc32 $body
            continue
        }

        if ($address -ge $layout.RamOrigin -and
            $address -lt $layout.RetainedOrigin) {
            if (($flags -band 1) -ne 0) {
                throw 'Unexpected executable resident RAM segment.'
            }

            $residentRamEnd = [math]::Max(
                [long]$residentRamEnd, [long]($address + $memory)
            )
        }

        if ($file -gt 0) {
            Assert-TraktSpan $load $file $layout.FlashOrigin `
                (1024 * 1024) 'resident Flash probe'

            $residentEnd = [math]::Max(
                [long]$residentEnd, [long]($load + $file)
            )
        }
    }

    if ($found -ne 1) {
        throw "Expected one executable editor segment: $Editor"
    }
    if ($residentRamEnd -gt $window) {
        throw "Resident RAM overlaps editor window: $Editor"
    }

    return [pscustomobject]@{
        Name = $Editor
        Size = $moduleBytes
        Capacity = $capacity
        Remaining = $capacity - $moduleBytes
        ResidentFlash = $residentEnd - $layout.FlashOrigin
        ResidentGap = $window - $residentRamEnd
        Crc32 = $moduleCrc
    }
}

function Invoke-TraktEditorProbe {
    $lines = [System.Collections.Generic.List[string]]::new()

    try {
        $audit = Invoke-TraktAudit
        if ($audit.ExitCode -ne 0) { return $audit }

        Assert-TraktBuildEnvironment
        $variant = Get-TraktVariant 'cw'
        $layout = Get-TraktLayout

        $window = 0x20001580L
        $limit = $layout.StackTop - $layout.StackSize
        $capacity = $limit - $window

        if ($capacity -ne 2624 -or
            $layout.RamSize -ne 16384 -or
            $layout.StackSize -ne 8192) {
            throw 'Unexpected SRAM or stack layout.'
        }

        $identity = Get-TraktVersionText (Read-TraktVersion)
        $toolchain = Get-TraktToolchain
        $fingerprint = Get-TraktBuildFingerprint $toolchain

        $llvm = [regex]::Match(
            $toolchain.Rust, '(?m)^LLVM version:\s*([^\r\n]+)'
        )

        $lines.Add("Editor placement: release/cw | $($identity.Version)")

        if ($llvm.Success) {
            $lines.Add("LLVM: $($llvm.Groups[1].Value.Trim())")
        }
        $lines.Add(('SRAM window: 0x{0:X8}..0x{1:X8} exclusive' -f
            $window, $limit))
        $lines.Add("Window capacity: $capacity B")
        $lines.Add('')
        $lines.Add('Editor       SRAM B    Free B   Resident B    CRC32')

        $largest = 0L
        $failures = 0
        $minimumGap = [long]::MaxValue

        foreach ($editor in @('channel','browser','route','signal','range')) {
            Write-Host "Linking editor: $editor" -ForegroundColor DarkGray

            $directory = Join-Path $global:TraktRoot (
                "target/editor-probe/$editor"
            )

            $null = New-Item -ItemType Directory -Path $directory -Force
            $script = Join-Path $directory 'editor.ld'

            $body = Get-TraktEditorProbeScript -Editor $editor
            [System.IO.File]::WriteAllText(
                $script, $body, [System.Text.Encoding]::ASCII
            )

            $scriptHash = Get-TraktSha256 (
                [System.Text.Encoding]::ASCII.GetBytes($body)
            )

            # A changed linker script must invalidate Cargo's cached link.
            $linkFile = Join-Path $directory (
                'editor-' + $scriptHash.Substring(0, 16) + '.ld'
            )
            [System.IO.File]::WriteAllText(
                $linkFile, $body, [System.Text.Encoding]::ASCII
            )

            $flags = @(
                '-C', 'target-cpu=cortex-m0plus',
                '-C', ('link-arg=-T' + $linkFile.Replace('\', '/'))
            )

            $arguments = @(
                'build', '--offline', '--locked',
                '--manifest-path', (Join-Path $global:TraktRoot 'Cargo.toml'),
                '--target', 'thumbv6m-none-eabi',
                '--target-dir', $directory,
                '--bin', 'trakt',
                '--profile', 'release',
                '--message-format=json'
            ) + $variant.CargoArguments

            $run = ConvertFrom-TraktCargo (
                Invoke-TraktCargo -Arguments $arguments -Environment @{
                    CARGO_ENCODED_RUSTFLAGS = ($flags -join [char]0x1F)
                }
            )

            if ($run.ExitCode -ne 0) {
                $lines.Add("FAIL: $editor")
                foreach ($line in $run.Output) {
                    $lines.Add($line)
                }
                $failures++
                continue
            }

            if ($run.Artifacts.Count -ne 1) {
                throw "Expected one ELF for editor $editor."
            }

            $bytes = [System.IO.File]::ReadAllBytes($run.Artifacts[0])
            $result = Read-TraktEditorProbe -Bytes $bytes -Editor $editor

            $largest = [math]::Max(
                [long]$largest, [long]$result.Size
            )
            $minimumGap = [math]::Min(
                [long]$minimumGap, [long]$result.ResidentGap
            )

            $status = if ($result.Remaining -lt 0) {
                $failures++
                'OVER'
            } else {
                'OK'
            }

            $lines.Add((
                '{0,-12} {1,6}    {2,6}   {3,10}    {4:X8}  {5}' -f
                $result.Name, $result.Size, $result.Remaining,
                $result.ResidentFlash, $result.Crc32, $status
            ))
        }

        if ((Get-TraktBuildFingerprint $toolchain) -cne $fingerprint) {
            throw 'Build inputs changed during editor placement analysis.'
        }

        $lines.Add('')
        $lines.Add("Largest linked editor: $largest B")

        if ($minimumGap -ne [long]::MaxValue) {
            $lines.Add("Minimum resident RAM gap: $minimumGap B")
        }

        $lines.Add('Each row is an independent link, not a combined image.')
        $lines.Add('Resident Flash includes all other editors.')
        $lines.Add('No runtime loader, firmware export, or device access.')

        return (New-TraktResult -ExitCode ([int]($failures -gt 0)) `
            -Passed (5 - $failures) -Failed $failures `
            -Output $lines.ToArray())
    } catch {
        $lines.Add("FAIL: $($_.Exception.Message)")
        return (New-TraktResult -ExitCode 1 -Failed 1 `
            -Output $lines.ToArray())
    }
}