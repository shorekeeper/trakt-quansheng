#Requires -Version 7.3
# Joint SRAM placement of the five concrete editor modules.
# Analysis artifacts are isolated from normal firmware exports.

function Get-TraktOverlayNames {
    return @('channel', 'browser', 'route', 'signal', 'range')
}

function Get-TraktOverlayScript {
    param([string]$Primary)

    $names = @(Get-TraktOverlayNames)
    if ($Primary -cnotin $names) {
        throw "Unknown editor: $Primary"
    }

    $source = [System.IO.File]::ReadAllText(
        (Join-Path $global:TraktRoot 'link/firmware.ld')
    ).Replace("`r`n", "`n")

    $memory = '    RAM (rw)   : ORIGIN = 0x20000000, LENGTH = 16K'
    $phdr = '    retained PT_LOAD FLAGS(6);'
    $vector = '    .vector_table ORIGIN(FLASH) :'

    foreach ($anchor in @($memory, $phdr, $vector)) {
        if ([regex]::Matches(
            $source, [regex]::Escape($anchor)
        ).Count -ne 1) {
            throw "Unexpected linker declaration: $anchor"
        }
    }

    $source = $source.Replace(
        $memory,
        $memory + "`n" +
        '    EDITOR (rx) : ORIGIN = 0x20001580, LENGTH = 2624'
    )

    $headers = [System.Collections.Generic.List[string]]::new()

    foreach ($name in $names) {
        $headers.Add("    ov_$name PT_LOAD FLAGS(5);")
    }

    $source = $source.Replace(
        $phdr,
        $phdr + "`n" + ($headers -join "`n")
    )

    # Every link contains all editor functions. The first member owns
    # the range-extension thunks allocated for its resident calls.
    # Input and rendering share one input-section description so thunk
    # insertion does not split the two callable entry bodies.
    $order = @($Primary) + @($names | Where-Object { $_ -cne $Primary })

    $body = [System.Collections.Generic.List[string]]::new()
    $body.Add('    __trakt_editor_window = ORIGIN(EDITOR);')
    $body.Add('    OVERLAY 0x20001580 : NOCROSSREFS AT(0x01000000)')
    $body.Add('    {')

    foreach ($name in $order) {
        $body.Add("        .ov_$name")
        $body.Add('        {')
        $body.Add(
            "            *(.text.trakt_editor_${name}_key .text.trakt_editor_${name}_render)"
        )
        $body.Add("        } :ov_$name")
    }

    $body.Add('    } > EDITOR')
    $body.Add('')
    $body.Add('    ASSERT(__bss_end <= 0x20001580, "Resident SRAM overlaps editors.")')
    $body.Add('    ASSERT(__stack_limit == 0x20001FC0, "Unexpected stack boundary.")')

    foreach ($name in $names) {
        $body.Add(
            "    ASSERT(SIZEOF(.ov_$name) > 0, `"Missing editor $name.`")"
        )
        $body.Add(
            "    ASSERT(SIZEOF(.ov_$name) <= 2624, `"Oversized editor $name.`")"
        )
    }

    $body.Add('')

    return $source.Replace(
        $vector,
        ($body -join "`n") + "`n" + $vector
    )
}

function Get-TraktOverlaySections {
    param([byte[]]$Bytes)

    if ($Bytes.Length -lt 52 -or
        (Get-TraktU32 $Bytes 0) -ne 0x464C457F -or
        $Bytes[4] -ne 1 -or $Bytes[5] -ne 1 -or
        (Get-TraktU16 $Bytes 16) -ne 2 -or
        (Get-TraktU16 $Bytes 18) -ne 40) {
        throw 'Expected an ARM ELF32 executable.'
    }

    $table = Get-TraktU32 $Bytes 32
    $stride = Get-TraktU16 $Bytes 46
    $count = Get-TraktU16 $Bytes 48
    $namesIndex = Get-TraktU16 $Bytes 50

    if ($stride -ne 40 -or $count -lt 2 -or
        $namesIndex -eq 0 -or $namesIndex -ge $count) {
        throw 'Invalid overlay section table.'
    }

    Assert-TraktSpan $table ($stride * $count) 0 $Bytes.Length 'overlay sections'

    $namesAt = $table + $stride * $namesIndex
    $names = [pscustomobject]@{
        Offset = Get-TraktU32 $Bytes ($namesAt + 16)
        Size = Get-TraktU32 $Bytes ($namesAt + 20)
    }

    Assert-TraktSpan $names.Offset $names.Size 0 $Bytes.Length 'overlay names'

    $sections = [System.Collections.Generic.List[object]]::new()

    for ($index = 0; $index -lt $count; $index++) {
        $at = $table + $index * $stride
        $section = [pscustomobject]@{
            Index = $index
            Header = $at
            Name = Get-TraktElfString $Bytes $names (Get-TraktU32 $Bytes $at)
            Type = Get-TraktU32 $Bytes ($at + 4)
            Flags = Get-TraktU32 $Bytes ($at + 8)
            Address = Get-TraktU32 $Bytes ($at + 12)
            Offset = Get-TraktU32 $Bytes ($at + 16)
            Size = Get-TraktU32 $Bytes ($at + 20)
            Link = Get-TraktU32 $Bytes ($at + 24)
            Info = Get-TraktU32 $Bytes ($at + 28)
            EntrySize = Get-TraktU32 $Bytes ($at + 36)
        }

        if ($section.Type -ne 8) {
            Assert-TraktSpan $section.Offset $section.Size 0 `
                $Bytes.Length 'overlay section contents'
        }

        $sections.Add($section)
    }

    return $sections.ToArray()
}

function Read-TraktOverlayImage {
    param(
        [byte[]]$Bytes,
        [string]$Primary,
        [switch]$Bench,
        [switch]$Local
    )

    $layout = Get-TraktLayout
    $names = @(Get-TraktOverlayNames)
    $sections = @(Get-TraktOverlaySections $Bytes)

    $window = 0x20001580L
    $limit = $layout.StackTop - $layout.StackSize

    if ($limit - $window -ne 2624) {
        throw 'Unexpected editor SRAM window.'
    }

    $programTable = Get-TraktU32 $Bytes 28
    $programStride = Get-TraktU16 $Bytes 42
    $programCount = Get-TraktU16 $Bytes 44

    if ($programStride -ne 32 -or $programCount -gt 64) {
        throw 'Invalid overlay program headers.'
    }

    Assert-TraktSpan $programTable ($programCount * 32) 0 `
        $Bytes.Length 'overlay program headers'

    $overlays = @{}
    $ranges = [System.Collections.Generic.List[object]]::new()

    foreach ($name in $names) {
        $found = @($sections | Where-Object {
            $_.Name -ceq ".ov_$name"
        })

        if ($found.Count -ne 1) {
            throw "Expected one section for $name."
        }

        $section = $found[0]

        if ($section.Type -ne 1 -or
            ($section.Flags -band 7) -ne 6 -or
            $section.Address -ne $window -or
            $section.Size -eq 0 -or
            $section.Size -gt 2624) {
            throw "Invalid executable section for $name."
        }

        $overlays[$name] = $section

        $ranges.Add(@{
            Start = $section.Offset
            Size = $section.Size
        })
    }

    Assert-TraktDisjoint -Ranges $ranges.ToArray() -Name 'editor file data'

    # This detached ELF copy is used only for resident accounting.
    # Validate every editor segment before excluding it from that view.
    # The original executable and the production ELF reader stay unchanged.
    [byte[]]$resident = $Bytes.Clone()
    $seen = @{}
    $loadRanges = [System.Collections.Generic.List[object]]::new()

    for ($index = 0; $index -lt $programCount; $index++) {
        $at = $programTable + $index * 32

        if ((Get-TraktU32 $Bytes $at) -ne 1) {
            continue
        }

        $offset = Get-TraktU32 $Bytes ($at + 4)
        $address = Get-TraktU32 $Bytes ($at + 8)
        $load = Get-TraktU32 $Bytes ($at + 12)
        $fileSize = Get-TraktU32 $Bytes ($at + 16)
        $memorySize = Get-TraktU32 $Bytes ($at + 20)
        $flags = Get-TraktU32 $Bytes ($at + 24)

        if ($address -ne $window) {
            if ($memorySize -gt 0 -and
                $address -lt $limit -and
                $address + $memorySize -gt $window) {
                throw 'Resident memory intersects the editor window.'
            }
            continue
        }

        if ($flags -ne 5 -or $fileSize -ne $memorySize -or
            $fileSize -eq 0 -or $fileSize -gt 2624) {
            throw 'Malformed executable editor segment.'
        }

        Assert-TraktSpan $load $fileSize 0x01000000 16384 `
            'synthetic editor load addresses'

        $owners = @($names | Where-Object {
            $overlays[$_].Offset -eq $offset -and
            $overlays[$_].Size -eq $fileSize
        })

        if ($owners.Count -ne 1 -or $seen.ContainsKey($owners[0])) {
            throw 'Editor segment ownership is ambiguous.'
        }

        $name = $owners[0]
        $seen[$name] = $true

        if ($name -ceq $Primary -and $load -ne 0x01000000) {
            throw "Primary editor is not the first load member: $name"
        }

        $loadRanges.Add(@{ Start = $load; Size = $fileSize })

        [System.BitConverter]::GetBytes([uint32]0).CopyTo(
            $resident, [int]$at
        )

        $header = $overlays[$name].Header
        $newFlags = [uint32]($overlays[$name].Flags -band 0xFFFFFFFDL)

        [System.BitConverter]::GetBytes($newFlags).CopyTo(
            $resident, [int]($header + 8)
        )
    }

    if ($seen.Count -ne $names.Count) {
        throw 'Not all editor load segments were found.'
    }

    Assert-TraktDisjoint -Ranges $loadRanges.ToArray() `
        -Name 'synthetic editor load data'

    $elf = Read-TraktElf -Bytes $resident

    # The SRAM bench retains CW but omits UART, Spectrum and diagnostics.
    # The standalone storage contract has exactly that optional BSS layout.
    $storageVariant = if ($Bench -or $Local) { 'cw-local' } else { 'cw' }
    Assert-TraktStartupImage -Elf $elf -Variant $storageVariant

    if ($elf.Memory.RamHeadroomBytes -lt 2624) {
        throw 'Resident SRAM leaves insufficient editor space.'
    }

    $entries = [ordered]@{}

    foreach ($name in $names) {
        $section = $overlays[$name]

        $functions = @($elf.Symbols | Where-Object {
            $_.Section -ceq $section.Name -and
            $_.Kind -ceq 'function' -and
            $_.Name.StartsWith('_ZN')
        })

        $key = @($functions | Where-Object {
            (Format-TraktSymbolName $_.Name) -match '::(channel_)?key$'
        })

        $render = @($functions | Where-Object {
            (Format-TraktSymbolName $_.Name) -match '::(channel_)?render$'
        })

        if ($key.Count -ne 1 -or $render.Count -ne 1) {
            $actual = @($functions | ForEach-Object {
                Format-TraktSymbolName $_.Name
            }) -join ', '

            throw "Unexpected entries for ${name}: $actual"
        }

        foreach ($entry in @($key[0], $render[0])) {
            if (($entry.Address -band 1) -ne 1) {
                throw "Non-Thumb editor entry: $($entry.Name)"
            }

            $address = $entry.Address - 1

            Assert-TraktSpan $address $entry.Size `
                $window $section.Size 'editor function'
        }

        if ($key[0].Address -eq $render[0].Address) {
            throw "Editor entry alias: $name"
        }

        $entries[$name] = [pscustomobject]@{
            Key = $key[0].Address - $window
            Render = $render[0].Address - $window
        }
    }

    $selected = $overlays[$Primary]

    # Physical payload lengths use four-byte alignment. Padding belongs
    # to the checked image and is deterministic across repeated packing.
    $length = [int](($selected.Size + 3) -band 0xFFFFFFFCL)

    if ($length -gt 2624) {
        throw "Aligned editor exceeds SRAM: $Primary"
    }

    [byte[]]$payload = [byte[]]::new($length)

    [System.Array]::Copy(
        $Bytes, [int]$selected.Offset,
        $payload, 0, [int]$selected.Size
    )

    $thunks = @($elf.Symbols | Where-Object {
        $_.Section -ceq $selected.Name -and
        $_.Name -match '^__Thumb'
    })

    # An editor must carry its own long-call destinations. All such
    # destinations must be resident executable Flash, not another editor.
    foreach ($thunk in $thunks) {
        $at = [int](($thunk.Address -band 0xFFFFFFFEL) - $window)

        if ($thunk.Size -ne 12) {
            throw "Unexpected Thumb thunk size in $Primary."
        }

        Assert-TraktSpan $at 12 0 $payload.Length 'editor thunk'

        if ((Get-TraktU16 $payload $at) -ne 0xB403 -or
            (Get-TraktU16 $payload ($at + 2)) -ne 0x4801 -or
            (Get-TraktU16 $payload ($at + 4)) -ne 0x9001 -or
            (Get-TraktU16 $payload ($at + 6)) -ne 0xBD01) {
            throw "Unknown Thumb thunk implementation in $Primary."
        }

        $destination = Get-TraktU32 $payload ($at + 8)
        $text = @($elf.Sections | Where-Object { $_.Name -ceq '.text' })

        if ($text.Count -ne 1 -or ($destination -band 1) -ne 1) {
            throw "Invalid editor thunk destination in $Primary."
        }

        Assert-TraktSpan ($destination - 1) 2 `
            $text[0].Address $text[0].Size 'resident Thumb destination'
    }

    return [pscustomobject]@{
        Name = $Primary
        Payload = $payload
        ResidentElf = $resident
        ResidentSymbols = $elf.Symbols
        Crc32 = Get-TraktCrc32 $payload
        Entries = $entries
        Thunks = $thunks.Count
        Resident = $elf.Image
        ResidentHash = Get-TraktSha256 $elf.Image
        ResidentBytes = $elf.Memory.BinBytes
        StaticRam = $elf.Memory.StaticRamBytes
        WindowGap = $elf.Memory.RamHeadroomBytes - 2624
    }
}

function New-TraktOverlayPackage {
    param([object[]]$Modules)

    $names = @(Get-TraktOverlayNames)

    if ($Modules.Count -ne 5) {
        throw 'Expected five linked editor images.'
    }

    # Header occupies 128 bytes. The resident SHA256 binds the package
    # to the exact linked firmware, independently of the display version.
    #
    # 00..03  TKOV
    # 04..07  format version
    # 08..11  editor count
    # 12..15  total used bytes
    # 16..47  resident SHA256
    # 48..127 five descriptors, sixteen bytes each
    #
    # Descriptor: SRAM image offset in package, length, CRC32,
    # and two sixteen-bit Thumb entry offsets.
    $length = 128

    foreach ($module in $Modules) {
        $length += $module.Payload.Length
    }

    if ($length -gt 12288) {
        throw 'Editor package exceeds one external bank.'
    }

    [byte[]]$bytes = [byte[]]::new($length)
    [System.Text.Encoding]::ASCII.GetBytes('TKOV').CopyTo($bytes, 0)

    [System.BitConverter]::GetBytes([uint32]1).CopyTo($bytes, 4)
    [System.BitConverter]::GetBytes([uint32]5).CopyTo($bytes, 8)
    [System.BitConverter]::GetBytes([uint32]$length).CopyTo($bytes, 12)

    [System.Convert]::FromHexString(
        $Modules[0].ResidentHash
    ).CopyTo($bytes, 16)

    $offset = 128

    for ($index = 0; $index -lt 5; $index++) {
        $module = $Modules[$index]
        $name = $names[$index]

        if ($module.Name -cne $name -or
            $module.ResidentHash -cne $Modules[0].ResidentHash) {
            throw 'Package editor order or resident identity mismatch.'
        }

        $entry = $module.Entries[$name]
        $position = 48 + $index * 16

        [System.BitConverter]::GetBytes(
            [uint32]$offset
        ).CopyTo($bytes, $position)

        [System.BitConverter]::GetBytes(
            [uint32]$module.Payload.Length
        ).CopyTo($bytes, $position + 4)

        [System.BitConverter]::GetBytes(
            [uint32]$module.Crc32
        ).CopyTo($bytes, $position + 8)

        [System.BitConverter]::GetBytes(
            [uint16]$entry.Key
        ).CopyTo($bytes, $position + 12)

        [System.BitConverter]::GetBytes(
            [uint16]$entry.Render
        ).CopyTo($bytes, $position + 14)

        $module.Payload.CopyTo($bytes, $offset)
        $offset += $module.Payload.Length
    }

    if ($offset -ne $length) {
        throw 'Unexpected editor package extent.'
    }

    return ,$bytes
}

function Invoke-TraktOverlayProbe {
    param(
        [switch]$Bench,
        [string]$Bank = ''
    )

    $local = $Bank -cin 'A','B'

    if (($Bank -and -not $local) -or ($Bench -and $local)) {
        return (New-TraktResult -ExitCode 2 -Output @(
            'Invalid editor installation composition.'
        ))
    }

    $lines = [System.Collections.Generic.List[string]]::new()
    $modules = [System.Collections.Generic.List[object]]::new()

    try {
        $audit = Invoke-TraktAudit
        if ($audit.ExitCode -ne 0) { return $audit }

        Assert-TraktBuildEnvironment

        $layout = Get-TraktLayout
        $toolchain = Get-TraktToolchain
        $fingerprint = Get-TraktBuildFingerprint $toolchain
        $identity = Get-TraktVersionText (Read-TraktVersion)

        $features = if ($Bench) {
            'cw,editor-overlay,editor-bench'
        } elseif ($Bank -ceq 'A') {
            'cw,editor-overlay'
        } elseif ($Bank -ceq 'B') {
            'cw,editor-overlay,editor-bank-b'
        } else {
            'uart,cw,editor-overlay'
        }

        $variant = [pscustomobject]@{
            CargoArguments = @(
                '--no-default-features', '--features', $features
            )
        }

        $relative = if ($Bench) {
            'target/overlay-test'
        } elseif ($local) {
            "target/overlay-local-$Bank"
        } else {
            'target/overlay-probe'
        }

        $directory = Join-Path $global:TraktRoot $relative
        $null = New-Item -ItemType Directory -Path $directory -Force

        $packagePath = Join-Path $directory 'editors.tkov'
        $manifestPath = Join-Path $directory 'editors.json'

        foreach ($path in @($packagePath, $manifestPath)) {
            if (Test-Path -LiteralPath $path) {
                Remove-Item -LiteralPath $path -Force
            }
        }

        $composition = if ($Bench) {
            'cw-sram'
        } elseif ($local) {
            "cw-spi-$Bank"
        } else {
            'cw-overlay'
        }
        $lines.Add("Joint editor placement: release/$composition | $($identity.Version)")
        $lines.Add("Features: $features")
        $lines.Add('Window: 0x20001580..0x20001FBF / 2624 B')
        $lines.Add('')
        $lines.Add('Editor       Bytes  Free  Thunks   Key    Draw     CRC32')

        $reference = $null
        $largest = 0
        $total = 0

        foreach ($primary in Get-TraktOverlayNames) {
            Write-Host "Joint link: $primary" -ForegroundColor DarkGray

            $work = Join-Path $directory $primary
            $null = New-Item -ItemType Directory -Path $work -Force

            $body = Get-TraktOverlayScript $primary
            $hash = Get-TraktSha256 (
                [System.Text.Encoding]::ASCII.GetBytes($body)
            )

            $scriptPath = Join-Path $work (
                'overlay-' + $hash.Substring(0, 16) + '.ld'
            )

            [System.IO.File]::WriteAllText(
                $scriptPath, $body, [System.Text.Encoding]::ASCII
            )

            $flags = @(
                '-C', 'target-cpu=cortex-m0plus',
                '-C', ('link-arg=-T' + $scriptPath.Replace('\', '/'))
            )

            $arguments = @(
                'build', '--offline', '--locked',
                '--manifest-path', (Join-Path $global:TraktRoot 'Cargo.toml'),
                '--target', 'thumbv6m-none-eabi',
                '--target-dir', $work,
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
                return (New-TraktResult -ExitCode $run.ExitCode `
                    -Output ($lines.ToArray() + $run.Output))
            }

            if ($run.Artifacts.Count -ne 1) {
                throw "Expected one joint executable for $primary."
            }

            $bytes = [System.IO.File]::ReadAllBytes($run.Artifacts[0])
            $result = Read-TraktOverlayImage `
                -Bytes $bytes -Primary $primary -Bench:$Bench -Local:$local

            if ($null -eq $reference) {
                $reference = $result
            } else {
                if ($result.ResidentHash -cne $reference.ResidentHash) {
                    $common = [math]::Min(
                        $result.Resident.Length,
                        $reference.Resident.Length
                    )

                    $first = 0
                    while ($first -lt $common -and
                        $result.Resident[$first] -eq $reference.Resident[$first]) {
                        $first++
                    }

                    throw (
                        'Resident mismatch: {0} vs {1}; first difference 0x{2:X8}; sizes {3}/{4} B' -f
                        $reference.Name, $primary,
                        ($layout.FlashOrigin + $first),
                        $reference.Resident.Length,
                        $result.Resident.Length
                    )
                }

                foreach ($name in Get-TraktOverlayNames) {
                    $left = $reference.Entries[$name]
                    $right = $result.Entries[$name]

                    if ($left.Key -ne $right.Key -or
                        $left.Render -ne $right.Render) {
                        throw "Editor entry moved between joint links: $name"
                    }
                }
            }

            $entry = $result.Entries[$primary]
            $size = $result.Payload.Length
            $largest = [math]::Max([int]$largest, [int]$size)
            $total += $size

            $lines.Add((
                '{0,-12} {1,5} {2,5} {3,7}   {4:X4}   {5:X4}  {6:X8}' -f
                $primary, $size, (2624 - $size),
                $result.Thunks, $entry.Key, $entry.Render, $result.Crc32
            ))

            $modules.Add($result)
        }

        if ((Get-TraktBuildFingerprint $toolchain) -cne $fingerprint) {
            throw 'Build inputs changed during joint placement.'
        }

        [byte[]]$package = New-TraktOverlayPackage -Modules $modules.ToArray()

        $bound = Complete-TraktOverlayImage `
            -Modules $modules.ToArray() -Package $package `
            -Bench:$Bench -Local:$local

        if ((Get-TraktBuildFingerprint $toolchain) -cne $fingerprint) {
            throw 'Build inputs changed during resident descriptor binding.'
        }

        $manifest = [ordered]@{
            Format = 1
            AnalysisOnly = (-not $Bench -and -not $local)
            InstallAllowed = $false
            Firmware = $identity
            Variant = $composition
            Bank = $Bank
            InputSha256 = $fingerprint
            ResidentSha256 = $bound.Hash
            PackageSha256 = Get-TraktSha256 $package
            PackageBytes = $package.Length
            WindowAddress = 0x20001580
            WindowBytes = 2624
            Modules = @(
                foreach ($module in $modules) {
                    [ordered]@{
                        Name = $module.Name
                        Bytes = $module.Payload.Length
                        Crc32 = $module.Crc32
                        Key = $module.Entries[$module.Name].Key
                        Render = $module.Entries[$module.Name].Render
                        Thunks = $module.Thunks
                    }
                }
            )
        }

        [System.IO.File]::WriteAllBytes($packagePath, $package)

        $readback = [System.IO.File]::ReadAllBytes($packagePath)
        if ((Get-TraktSha256 $readback) -cne $manifest.PackageSha256) {
            throw 'Editor package readback mismatch.'
        }

        Write-TraktAtomicText -Path $manifestPath -Text (
            (ConvertTo-Json -InputObject $manifest -Depth 6) + "`n"
        )

        $lines.Add('')
        $lines.Add('Resident identity: identical across all five links')
        $lines.Add("Resident Flash: $($reference.ResidentBytes) B")
        $lines.Add("Free Flash: $($layout.FlashSize - $reference.ResidentBytes) B")
        $lines.Add("Static RAM: $($reference.StaticRam) B")
        $lines.Add("RAM outside editor window: $($reference.WindowGap) B")
        $lines.Add("Largest editor: $largest B")
        $lines.Add("Editor payloads: $total B")
        $lines.Add("Package: $($package.Length) / 12288 B")
        $lines.Add("Package SHA256: $($manifest.PackageSha256)")
        $lines.Add("Output: $packagePath")
        $lines.Add(('Resident directory: 0x{0:X8} / 80 B' -f
            $bound.DirectoryAddress))

        if ($Bench) {
            $bin = Export-TraktOverlayBench `
                -Bound $bound -Identity $identity `
                -Fingerprint $fingerprint -Package $package

            $lines.Add('Transport: internal Flash to executable SRAM')
            $lines.Add('CW enabled; UART omitted in this bench composition.')
            $lines.Add('External editor storage is not written.')
            $lines.Add("BIN SHA256: $($bound.Hash)")
            $lines.Add("Bench BIN: $bin")
        } elseif ($local) {
            $pair = New-TraktEditorPair `
                -Bound $bound -Package $package `
                -Bank $Bank -Identity $identity `
                -Fingerprint $fingerprint -Toolchain $toolchain

            $lines.Add('')
            $lines.Add("External bank: $Bank")
            $lines.Add(('External address: 0x{0:X6}' -f $pair.Address))
            $lines.Add("Installer Flash: $($pair.InstallerBytes) B")
            $lines.Add("Runtime Flash: $($bound.Elf.Memory.BinBytes) B")
            $lines.Add("Free runtime Flash: $($bound.Elf.Memory.FlashRemainingBytes) B")
            $lines.Add("Installer: $($pair.Installer)")
            $lines.Add("Runtime: $($pair.Runtime)")
            $lines.Add('The installer requires local confirmation and an erased bank.')
        } else {
            $lines.Add('Transport: external SPI Flash to executable SRAM')
            $lines.Add('Resident accounting includes the runtime loader.')
            $lines.Add('Analysis only. No firmware BIN exported.')
        }

        return (New-TraktResult -Passed 5 -Output $lines.ToArray())
    } catch {
        $lines.Add("FAIL: $($_.Exception.Message)")
        return (New-TraktResult -ExitCode 1 -Failed 1 `
            -Output $lines.ToArray())
    }
}