[CmdletBinding()]
param(
    [string]$WebRepository,
    [string[]]$ArtifactPath = @()
)

$ErrorActionPreference = 'Stop'
$windowsRepository = Split-Path $PSScriptRoot -Parent

function Get-RepositoryRevision([string]$Path) {
    $revision = git -C $Path rev-parse --verify HEAD
    if ($LASTEXITCODE -ne 0) { throw "Cannot resolve Git HEAD for $Path" }
    return $revision
}

$windowsRevision = Get-RepositoryRevision $windowsRepository
$webRevision = if ($WebRepository) { Get-RepositoryRevision $WebRepository }
$os = Get-CimInstance Win32_OperatingSystem
$artifacts = foreach ($path in $ArtifactPath) {
    $digest = Get-FileHash -LiteralPath $path -Algorithm SHA256
    [ordered]@{ file = Split-Path $digest.Path -Leaf; sha256 = $digest.Hash.ToLowerInvariant() }
}

[ordered]@{
    recordedAtUtc = [datetime]::UtcNow.ToString('o')
    evidenceType = 'environment-preflight'
    windowsSha = $windowsRevision
    webSha = $webRevision
    os = $os.Caption
    osVersion = $os.Version
    architecture = $os.OSArchitecture
    gpu = @(Get-CimInstance Win32_VideoController | ForEach-Object {
        [ordered]@{ model = $_.Name; driverVersion = $_.DriverVersion }
    })
    activeMonitorCount = @(Get-CimInstance -Namespace root/wmi -ClassName WmiMonitorBasicDisplayParams -ErrorAction SilentlyContinue | Where-Object Active).Count
    touchscreenReported = [bool](Get-CimInstance Win32_PnPEntity -Filter "PNPClass = 'HIDClass'" | Where-Object { $_.Name -match 'touch screen' -and $_.Status -eq 'OK' })
    artifactHashes = @($artifacts | Where-Object { $_ })
    exactArtifactsSupplied = [bool]$ArtifactPath.Count
    deviceAndCandidateApproval = 'manual verification required'
    isolatedBrowserIssuerAndServices = 'manual verification required'
} | ConvertTo-Json -Depth 5
