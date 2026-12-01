param(
    [Parameter(Mandatory=$true)][string]$XmlPath,
    [Parameter(Mandatory=$true)][string]$SchemaPath
)
$ErrorActionPreference = 'Stop'
$issues = [System.Collections.Generic.List[string]]::new()
$schemas = [System.Xml.Schema.XmlSchemaSet]::new()
$schemas.XmlResolver = [System.Xml.XmlUrlResolver]::new()
$null = $schemas.Add('http://www.portalfiscal.inf.br/nfe', (Resolve-Path -LiteralPath $SchemaPath).Path)
$schemas.Compile()
$settings = [System.Xml.XmlReaderSettings]::new()
$settings.DtdProcessing = [System.Xml.DtdProcessing]::Prohibit
$settings.XmlResolver = $null
$settings.ValidationType = [System.Xml.ValidationType]::Schema
$settings.Schemas = $schemas
$settings.ValidationFlags = [System.Xml.Schema.XmlSchemaValidationFlags]::ReportValidationWarnings
$settings.add_ValidationEventHandler({
    param($sender, $event)
    $issues.Add($event.Message)
})
$reader = [System.Xml.XmlReader]::Create((Resolve-Path -LiteralPath $XmlPath).Path, $settings)
try { while ($reader.Read()) { } } finally { $reader.Dispose() }
if ($issues.Count -gt 0) {
    [Console]::Error.WriteLine(($issues -join [Environment]::NewLine))
    exit 2
}
'XSD validation passed'
