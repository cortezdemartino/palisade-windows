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

function Get-UpstreamDrift([string]$Path) {
    # Uses the last fetched origin/main only; this script never fetches or changes the repository.
    $upstream = git -C $Path rev-parse --verify --quiet origin/main
    if ($LASTEXITCODE -ne 0 -or -not $upstream) { return $null }
    $behind = git -C $Path rev-list --count HEAD..origin/main
    return [ordered]@{ originMain = $upstream; commitsBehindOriginMain = [int]$behind }
}

function Test-Tool([string]$Name) { [bool](Get-Command $Name -ErrorAction SilentlyContinue) }

function Get-PnpCount([string]$Class) {
    @(Get-CimInstance Win32_PnPEntity -Filter "PNPClass = '$Class'" -ErrorAction SilentlyContinue | Where-Object Status -eq 'OK').Count
}

$windowsRevision = Get-RepositoryRevision $windowsRepository
$webRevision = if ($WebRepository) { Get-RepositoryRevision $WebRepository }

Add-Type -AssemblyName System.Windows.Forms
# Windows PowerShell is not per-monitor DPI aware, so these bounds are logical (scaled) pixels.
# Physical modes come from the video controller below; record per-monitor scaling manually.
# Geometry only. Monitor names, serials and EDID data are private device identifiers and are not collected.
$displays = @([System.Windows.Forms.Screen]::AllScreens | ForEach-Object {
    [ordered]@{ primary = $_.Primary; x = $_.Bounds.X; y = $_.Bounds.Y; width = $_.Bounds.Width; height = $_.Bounds.Height
        portrait = $_.Bounds.Height -gt $_.Bounds.Width; negativeOrigin = ($_.Bounds.X -lt 0 -or $_.Bounds.Y -lt 0) }
})
$programFiles = @($env:ProgramFiles, ${env:ProgramFiles(x86)}) | Where-Object { $_ }
function Test-Installed([string]$Relative) { [bool]($programFiles | Where-Object { Test-Path (Join-Path $_ $Relative) }) }
$vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
$msvcLinker = (Test-Tool 'link.exe') -or ((Test-Path $vswhere) -and [bool](& $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath))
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
        [ordered]@{ model = $_.Name; driverVersion = $_.DriverVersion; physicalMode = "$($_.CurrentHorizontalResolution)x$($_.CurrentVerticalResolution)" }
    })
    activeMonitorCount = @(Get-CimInstance -Namespace root/wmi -ClassName WmiMonitorBasicDisplayParams -ErrorAction SilentlyContinue | Where-Object Active).Count
    touchscreenReported = [bool](Get-CimInstance Win32_PnPEntity -Filter "PNPClass = 'HIDClass'" | Where-Object { $_.Name -match 'touch screen' -and $_.Status -eq 'OK' })
    windowsUpstream = Get-UpstreamDrift $windowsRepository
    webUpstream = $(if ($WebRepository) { Get-UpstreamDrift $WebRepository })
    logicalDisplays = $displays
    cameraCount = (Get-PnpCount 'Camera') + (Get-PnpCount 'Image')
    # Driver nodes, not physical devices: one keyboard or mouse can expose several HID collections.
    keyboardDeviceNodes = Get-PnpCount 'Keyboard'
    pointingDeviceNodes = Get-PnpCount 'Mouse'
    audioEndpointCount = Get-PnpCount 'AudioEndpoint'
    screenReaders = [ordered]@{ narrator = Test-Path (Join-Path $env:WINDIR 'System32\Narrator.exe'); nvda = Test-Installed 'NVDA\nvda.exe'; jaws = [bool]($programFiles | Where-Object { Get-ChildItem -Path $_ -Filter 'JAWS*' -Directory -ErrorAction SilentlyContinue }) }
    highContrastActive = [System.Windows.Forms.SystemInformation]::HighContrast
    browsers = [ordered]@{ edge = Test-Installed 'Microsoft\Edge\Application\msedge.exe'; chrome = Test-Installed 'Google\Chrome\Application\chrome.exe'; firefox = Test-Installed 'Mozilla Firefox\firefox.exe' }
    toolchain = [ordered]@{ git = Test-Tool 'git'; node = Test-Tool 'node'; cargo = Test-Tool 'cargo'; msvcLinker = $msvcLinker }
    artifactHashes = @($artifacts | Where-Object { $_ })
    exactArtifactsSupplied = [bool]$ArtifactPath.Count
    deviceAndCandidateApproval = 'manual verification required'
    isolatedBrowserIssuerAndServices = 'manual verification required'
} | ConvertTo-Json -Depth 5
