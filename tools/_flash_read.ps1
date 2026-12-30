#Requires -Version 7.3
# Checked read-only external Flash mapping and complete binary export.

function New-TraktFlashRequest {
    param([int]$Selector)

    if (-not (
        ($Selector -ge 0 -and $Selector -lt 4096) -or
        ($Selector -ge 0x8000 -and $Selector -lt 0x8200)
    )) {
        throw 'Invalid Flash selector.'
    }

    $low = $Selector -band 255
    $high = ($Selector -shr 8) -band 255

    return ,([byte[]]@(
        84, 75, 82, 68,
        $low, $high, ($low -bxor 255), ($high -bxor 255)
    ))
}

function ConvertFrom-TraktFlashReply {
    param(
        [byte[]]$Bytes,
        [int]$Selector
    )

    $length = if ($Selector -band 0x8000) { 1 } else { 512 }

    if ($Bytes.Length -ne $length + 12) {
        throw 'Unexpected Flash response length.'
    }

    if ([System.Text.Encoding]::ASCII.GetString($Bytes, 0, 4) -cne 'TKFD') {
        throw 'Unexpected Flash response signature.'
    }

    if ([System.BitConverter]::ToUInt16($Bytes, 4) -ne $Selector) {
        throw 'Flash response selector mismatch.'
    }

    if ([System.BitConverter]::ToUInt16($Bytes, 6) -ne $length) {
        throw 'Flash response payload length mismatch.'
    }

    $expected = [System.BitConverter]::ToUInt32($Bytes, 8 + $length)
    [byte[]]$covered = [byte[]]::new(8 + $length)
    [System.Array]::Copy($Bytes, $covered, $covered.Length)

    if ((Get-TraktCrc32 $covered) -ne $expected) {
        throw 'Flash response CRC32 mismatch.'
    }

    [byte[]]$payload = [byte[]]::new($length)
    [System.Array]::Copy($Bytes, 8, $payload, 0, $length)

    return ,$payload
}

function Receive-TraktFlashBlock {
    param(
        [object]$Port,
        [int]$Selector
    )

    [byte[]]$request = New-TraktFlashRequest $Selector
    $length = if ($Selector -band 0x8000) { 13 } else { 524 }

    $failure = ''

    for ($attempt = 0; $attempt -lt 3; $attempt++) {
        try {
            if ($attempt -ne 0) {
                Start-Sleep -Milliseconds 250
                $Port.DiscardInBuffer()
            }

            $Port.Write($request, 0, $request.Length)

            [byte[]]$response = [byte[]]::new($length)
            $received = 0
            $watch = [System.Diagnostics.Stopwatch]::StartNew()

            while ($received -lt $length) {
                if ($watch.ElapsedMilliseconds -ge 5000) {
                    throw 'Flash response deadline expired.'
                }

                $count = $Port.Read(
                    $response, $received, ($length - $received)
                )

                if ($count -le 0) {
                    throw 'Serial input ended unexpectedly.'
                }

                $received += $count
            }

            $payload = ConvertFrom-TraktFlashReply `
                -Bytes $response -Selector $Selector

            return ,$payload
        } catch {
            $failure = $_.Exception.Message
        }
    }

    throw ('Flash selector 0x{0:X4}: {1}' -f $Selector, $failure)
}

function Get-TraktFlashMap {
    param([byte[]]$Bytes)

    if ($Bytes.Length -ne 2097152) {
        throw 'A complete external Flash image must contain 2097152 bytes.'
    }

    [byte[]]$map = [byte[]]::new(512)

    for ($sector = 0; $sector -lt 512; $sector++) {
        for ($block = 0; $block -lt 8; $block++) {
            $offset = $sector * 4096 + $block * 512

            for ($index = 0; $index -lt 512; $index++) {
                if ($Bytes[$offset + $index] -ne 255) {
                    $map[$sector] = $map[$sector] -bor (1 -shl $block)
                    break
                }
            }
        }
    }

    return ,$map
}

function Format-TraktFlashMap {
    param([byte[]]$Map)

    if ($Map.Length -ne 512) {
        throw 'Expected exactly 512 sector observations.'
    }

    $lines = [System.Collections.Generic.List[string]]::new()
    $erased = 0
    $largest = 0
    $largestStart = 0
    $start = 0
    $previous = ''

    $lines.Add('External Flash: 2097152 B / 512 sectors / 4096 B each')
    $lines.Add('Start     End       Sectors    KiB  State')

    for ($sector = 0; $sector -le 512; $sector++) {
        $state = if ($sector -eq 512) {
            'END'
        } elseif ($sector -eq 0x10) {
            'CALIBRATION'
        } elseif ($sector -eq 0x197) {
            'JOURNAL A'
        } elseif ($sector -eq 0x198) {
            'JOURNAL B'
        } elseif ($Map[$sector] -eq 0) {
            'ERASED'
        } else {
            'OCCUPIED'
        }

        if ($sector -eq 0) {
            $previous = $state
            continue
        }

        if ($state -ceq $previous) {
            continue
        }

        $count = $sector - $start

        $lines.Add((
            '0x{0:X6}  0x{1:X6}  {2,6}  {3,5}  {4}' -f
            ($start * 4096), ($sector * 4096 - 1),
            $count, ($count * 4), $previous
        ))

        if ($previous -ceq 'ERASED') {
            $erased += $count

            if ($count -gt $largest) {
                $largest = $count
                $largestStart = $start
            }
        }

        $start = $sector
        $previous = $state
    }

    $lines.Add('')
    $lines.Add("Erased outside reserved sectors: $erased sectors")
    $lines.Add("Erased extent total: $($erased * 4) KiB")

    if ($largest -gt 0) {
        $lines.Add((
            'Largest erased extent: 0x{0:X6}..0x{1:X6} / {2} KiB' -f
            ($largestStart * 4096),
            (($largestStart + $largest) * 4096 - 1),
            ($largest * 4)
        ))
    }

    $lines.Add(('Calibration bitmap: 0x{0:X2}' -f $Map[0x10]))
    $lines.Add(('Journal A bitmap:   0x{0:X2}' -f $Map[0x197]))
    $lines.Add(('Journal B bitmap:   0x{0:X2}' -f $Map[0x198]))
    $lines.Add('Erased contents do not establish sector ownership.')

    return $lines.ToArray()
}

function Invoke-TraktFlashRead {
    param([string[]]$Arguments)

    $port = $null
    $stream = $null
    $temporary = $null
    $created = $false

    try {
        $mapping = $Arguments.Count -eq 2 -and $Arguments[0] -ceq 'map'
        $dumping = $Arguments.Count -eq 3 -and $Arguments[0] -ceq 'dump'

        if (-not $mapping -and -not $dumping) {
            throw 'Usage: flash map COMn|FILE; flash dump COMn FILE'
        }

        $source = $Arguments[1]

        if ($mapping -and (Test-Path -LiteralPath $source -PathType Leaf)) {
            $item = Get-Item -LiteralPath $source

            if ($item.Length -ne 2097152) {
                throw 'Expected a complete 2097152-byte Flash dump.'
            }

            $bytes = [System.IO.File]::ReadAllBytes($item.FullName)
            $map = Get-TraktFlashMap $bytes

            return (New-TraktResult -Passed 1 -Output @(
                "File: $($item.FullName)"
                "SHA256: $(Get-TraktSha256 $bytes)"
                Format-TraktFlashMap $map
            ))
        }

        if ($source -notmatch '^COM[0-9]+$') {
            throw 'Expected a Windows COM port or a complete Flash dump.'
        }

        if ($dumping) {
            $destination = [System.IO.Path]::GetFullPath($Arguments[2])
            $temporary = $destination + '.part'

            if ((Test-Path -LiteralPath $destination) -or
                (Test-Path -LiteralPath $temporary)) {
                throw 'Dump refuses to overwrite an existing file.'
            }

            $directory = [System.IO.Path]::GetDirectoryName($destination)
            if (-not (Test-Path -LiteralPath $directory -PathType Container)) {
                throw 'The output directory does not exist.'
            }
        }

        if (-not ([System.Management.Automation.PSTypeName]'System.IO.Ports.SerialPort').Type) {
            Add-Type -AssemblyName System.IO.Ports
        }

        $port = [System.IO.Ports.SerialPort]::new(
            $source, 38400,
            [System.IO.Ports.Parity]::None, 8,
            [System.IO.Ports.StopBits]::One
        )

        $port.Handshake = [System.IO.Ports.Handshake]::None
        $port.DtrEnable = $false
        $port.RtsEnable = $false
        $port.ReadTimeout = 3000
        $port.WriteTimeout = 500
        $port.Open()
        $port.DiscardInBuffer()

        # Verify the inspection endpoint before creating a dump file.
        $calibration = Receive-TraktFlashBlock -Port $port -Selector 0x8010

        if (($calibration[0] -band 1) -eq 0) {
            throw 'The factory calibration block appears erased.'
        }

        $watch = [System.Diagnostics.Stopwatch]::StartNew()

        if ($mapping) {
            [byte[]]$map = [byte[]]::new(512)

            for ($sector = 0; $sector -lt 512; $sector++) {
                $reply = Receive-TraktFlashBlock `
                    -Port $port -Selector (0x8000 -bor $sector)

                $map[$sector] = $reply[0]

                if (($sector -band 31) -eq 31) {
                    Write-Host (
                        "`rReading Flash map: {0,3}/512" -f ($sector + 1)
                    ) -NoNewline -ForegroundColor DarkGray
                }
            }

            Write-Host ''

            if ($map[0x10] -ne $calibration[0]) {
                throw 'Calibration sector occupancy changed during mapping.'
            }

            return (New-TraktResult -Passed 512 -Output @(
                Format-TraktFlashMap $map
                "Elapsed: $(Format-Duration $watch.Elapsed.TotalMilliseconds)"
            ))
        }

        $stream = [System.IO.File]::Open(
            $temporary,
            [System.IO.FileMode]::CreateNew,
            [System.IO.FileAccess]::Write,
            [System.IO.FileShare]::None
        )
        $created = $true

        for ($block = 0; $block -lt 4096; $block++) {
            [byte[]]$payload = Receive-TraktFlashBlock `
                -Port $port -Selector $block

            $stream.Write($payload, 0, 512)

            if (($block -band 31) -eq 31) {
                Write-Host (
                    "`rReading Flash dump: {0,4}/4096 / {1,4} KiB" -f
                    ($block + 1), (($block + 1) / 2)
                ) -NoNewline -ForegroundColor DarkGray
            }
        }

        Write-Host ''

        $stream.Flush($true)
        $stream.Dispose()
        $stream = $null

        $bytes = [System.IO.File]::ReadAllBytes($temporary)

        if ($bytes.Length -ne 2097152) {
            throw 'The completed output has an unexpected length.'
        }

        [byte[]]$factory = [byte[]]::new(512)
        [System.Array]::Copy($bytes, 0x10000, $factory, 0, 512)
        $checked = Get-TraktCalibrationInfo $factory

        if (($checked.Flags -band 1) -eq 0) {
            throw 'The dump contains an invalid factory calibration block.'
        }

        $hash = Get-TraktSha256 $bytes
        [System.IO.File]::Move($temporary, $destination)
        $created = $false

        return (New-TraktResult -Passed 4096 -Output @(
            "Dump: $destination"
            'Size: 2097152 B'
            "SHA256: $hash"
            ('Calibration CRC32: {0:X8}' -f $checked.Crc32)
            "Elapsed: $(Format-Duration $watch.Elapsed.TotalMilliseconds)"
        ))
    } catch {
        return (New-TraktResult -ExitCode 1 -Failed 1 -Output @(
            $_.Exception.Message
        ))
    } finally {
        if ($null -ne $stream) {
            $stream.Dispose()
        }

        if ($null -ne $port) {
            if ($port.IsOpen) { $port.Close() }
            $port.Dispose()
        }

        if ($created -and $temporary -and
            (Test-Path -LiteralPath $temporary)) {
            [System.IO.File]::Delete($temporary)
        }
    }
}

function Invoke-TraktFlashReadTests {
    $passed = 0
    $failures = [System.Collections.Generic.List[string]]::new()

    $cases = [ordered]@{
        'Flash request byte order' = {
            $bytes = New-TraktFlashRequest 0x8197
            [System.Convert]::ToHexString($bytes) -ceq '544B52449781687E'
        }

        'Flash selectors reject unassigned ranges' = {
            foreach ($value in @(-1,4096,32767,33280,65535)) {
                $rejected = $false
                try { $null = New-TraktFlashRequest $value }
                catch { $rejected = $true }

                if (-not $rejected) {
                    throw "Invalid selector accepted: $value"
                }
            }
            $true
        }

        'Flash response CRC covers selector and payload' = {
            foreach ($selector in @(0,4095,0x8000,0x81FF)) {
                $length = if ($selector -band 0x8000) { 1 } else { 512 }
                $packet = [byte[]]::new($length + 12)

                [System.Text.Encoding]::ASCII.GetBytes('TKFD').CopyTo($packet, 0)
                [System.BitConverter]::GetBytes([uint16]$selector).CopyTo($packet, 4)
                [System.BitConverter]::GetBytes([uint16]$length).CopyTo($packet, 6)

                $packet[8] = 0xA5
                $covered = [byte[]]::new(8 + $length)
                [System.Array]::Copy($packet, $covered, $covered.Length)

                [System.BitConverter]::GetBytes(
                    [uint32](Get-TraktCrc32 $covered)
                ).CopyTo($packet, 8 + $length)

                $result = ConvertFrom-TraktFlashReply $packet $selector

                if ($result.Length -ne $length -or $result[0] -ne 0xA5) {
                    throw 'Flash response fields changed.'
                }

                foreach ($at in @(0,4,6,8,($packet.Length - 1))) {
                    $packet[$at] = $packet[$at] -bxor 1
                    $rejected = $false

                    try {
                        $null = ConvertFrom-TraktFlashReply $packet $selector
                    } catch {
                        $rejected = $true
                    }

                    $packet[$at] = $packet[$at] -bxor 1

                    if (-not $rejected) {
                        throw "Corrupt reply accepted at byte $at."
                    }
                }
            }

            $true
        }

        'Flash map preserves reserved sector boundaries' = {
            $map = [byte[]]::new(512)
            $output = (Format-TraktFlashMap $map) -join "`n"

            $output.Contains('CALIBRATION') -and
                $output.Contains('JOURNAL A') -and
                $output.Contains('JOURNAL B') -and
                $output.Contains('509 sectors') -and
                $output.Contains('0x011000..0x196FFF')
        }

        'Flash map detects first and last bytes of physical blocks' = {
            $bytes = [byte[]]::new(2097152)
            [System.Array]::Fill[byte]($bytes, 255)

            $bytes[0] = 0
            $bytes[4095] = 0
            $bytes[0x10000] = 0
            $bytes[0x197000] = 0
            $bytes[0x198000] = 0
            $bytes[2097151] = 0

            $map = Get-TraktFlashMap $bytes

            $map.Length -eq 512 -and
                $map[0] -eq 129 -and
                $map[1] -eq 0 -and
                $map[0x10] -eq 1 -and
                $map[0x197] -eq 1 -and
                $map[0x198] -eq 1 -and
                $map[511] -eq 128
        }
    }

    foreach ($name in $cases.Keys) {
        try {
            if (& $cases[$name]) {
                $passed++
            } else {
                $failures.Add("FAIL: $name")
            }
        } catch {
            $failures.Add("FAIL: $name; $($_.Exception.Message)")
        }
    }

    return (New-TraktResult -ExitCode ([int]($failures.Count -gt 0)) `
        -Passed $passed -Failed $failures.Count -Output $failures.ToArray())
}