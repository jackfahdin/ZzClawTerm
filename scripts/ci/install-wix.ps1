$ErrorActionPreference = 'Stop'

$version = '6.0.2'
if (dotnet tool list --global | Select-String '^wix\s') {
    dotnet tool update --global wix --version $version
} else {
    dotnet tool install --global wix --version $version
}

$tools = Join-Path ([Environment]::GetFolderPath('UserProfile')) '.dotnet/tools'
$env:PATH = "$tools$([IO.Path]::PathSeparator)$env:PATH"
if ($env:GITHUB_PATH) {
    Add-Content -Path $env:GITHUB_PATH -Value $tools
}
$actual = (wix --version).Split('+')[0]
if ($actual -ne $version) {
    throw "expected WiX $version, found $actual"
}
