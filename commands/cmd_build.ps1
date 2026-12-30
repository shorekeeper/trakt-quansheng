#Requires -Version 7.3
# Dispatch through the existing command registry and result contract.

param(
    [Parameter(ValueFromRemainingArguments)]
    [AllowEmptyCollection()]
    [AllowEmptyString()]
    [string[]]$RawArgs = @()
)

$ErrorActionPreference = 'Stop'
if (-not (Get-Command Invoke-TraktAction -ErrorAction SilentlyContinue)) {
    . (Join-Path $PSScriptRoot '../tools/bootstrap.ps1')
}
if ($RawArgs.Count -gt 0 -and $RawArgs[0] -ceq 'overlay-local') {
    [string[]]$remaining = @($RawArgs | Select-Object -Skip 1)
    return (Invoke-TraktEditorPairBuild -Arguments $remaining)
}

if ($RawArgs.Count -gt 0 -and $RawArgs[0] -ceq 'overlay-test') {
    [string[]]$remaining = @($RawArgs | Select-Object -Skip 1)
    return (Invoke-TraktOverlayBenchBuild -Arguments $remaining)
}

Invoke-TraktAction -Name 'build' -Arguments $RawArgs