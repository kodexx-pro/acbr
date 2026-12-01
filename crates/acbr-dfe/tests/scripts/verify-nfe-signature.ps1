param(
    [Parameter(Mandatory=$true)][string]$XmlPath,
    [string]$CertificatePath
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Security
$document = [System.Xml.XmlDocument]::new()
$document.PreserveWhitespace = $true
$document.XmlResolver = $null
$document.Load((Resolve-Path -LiteralPath $XmlPath).Path)
$signatureElement = $document.GetElementsByTagName('Signature', 'http://www.w3.org/2000/09/xmldsig#') | Select-Object -First 1
if ($null -eq $signatureElement) { throw 'XMLDSig Signature not found' }
$signedXml = [System.Security.Cryptography.Xml.SignedXml]::new($document)
$signedXml.LoadXml($signatureElement)
if ($CertificatePath) {
    $certificateBytes = [IO.File]::ReadAllBytes((Resolve-Path -LiteralPath $CertificatePath).Path)
} else {
    $certificateNode = $signatureElement.GetElementsByTagName('X509Certificate', 'http://www.w3.org/2000/09/xmldsig#') | Select-Object -First 1
    if ($null -eq $certificateNode) { throw 'X509Certificate not found' }
    $certificateBytes = [Convert]::FromBase64String($certificateNode.InnerText)
}
$certificate = [System.Security.Cryptography.X509Certificates.X509Certificate2]::new($certificateBytes)
if (-not $signedXml.CheckSignature($certificate, $true)) { throw 'Independent XMLDSig verification failed' }
'Independent XMLDSig verification passed'
