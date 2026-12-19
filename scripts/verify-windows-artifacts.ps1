# Read-only inventory for Windows PowerShell 5.1 and PowerShell 7.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Portable,
    [string]$Installed,
    [string]$Setup,
    [string]$Msi,
    [ValidatePattern('^[0-9a-fA-F]{64}$')][string]$ExpectedPortableSha256
)
$ErrorActionPreference = 'Stop'
function Read-RunnerArtifact([string]$Role, [string]$FilePath) {
    $item = Get-Item -LiteralPath $FilePath -ErrorAction Stop
    if ($item -isnot [System.IO.FileInfo]) { throw "Expected a file for $Role" }
    $digest = (Get-FileHash -LiteralPath $item.FullName -Algorithm SHA256).Hash
    $signature = Get-AuthenticodeSignature -LiteralPath $item.FullName
    $subject = if ($signature.SignerCertificate) { $signature.SignerCertificate.Subject } else { $null }
    [pscustomobject]@{
        Role = $Role
        Name = $item.Name
        Bytes = $item.Length
        Version = $item.VersionInfo.ProductVersion
        SHA256 = $digest
        Authenticode = $signature.Status.ToString()
        Publisher = $subject
    }
}
$rows = @(Read-RunnerArtifact 'Portable' $Portable)
$issues = @()
if ($ExpectedPortableSha256 -and $rows[0].SHA256 -ne $ExpectedPortableSha256) {
    $issues += 'Portable differs from expected SHA-256'
}
if ($Installed) {
    $app = Read-RunnerArtifact 'Installed' $Installed
    $rows += $app
    if ($app.SHA256 -ne $rows[0].SHA256) { $issues += 'Installed and portable payloads differ' }
}
if ($Setup) { $rows += Read-RunnerArtifact 'Setup' $Setup }
if ($Msi) { $rows += Read-RunnerArtifact 'MSI' $Msi }
foreach ($row in $rows) {
    if ($row.Authenticode -notin @('Valid','NotSigned')) { $issues += "$($row.Role) signature status $($row.Authenticode)" }
}
[pscustomobject]@{ Artifacts=$rows; Issues=$issues } | ConvertTo-Json -Depth 4
if ($issues.Count -gt 0) { throw ($issues -join ' / ') }
