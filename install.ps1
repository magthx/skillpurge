# Installs the latest skillpurge for the current user and puts it on PATH. No administrator rights needed.
#   irm https://raw.githubusercontent.com/magthx/skillpurge/main/install.ps1 | iex
# Set SKILLPURGE_DIR to install somewhere else.
& {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'
    $dir = if ($env:SKILLPURGE_DIR) { $env:SKILLPURGE_DIR } else { Join-Path $env:LOCALAPPDATA 'Programs\skillpurge' }
    $file = 'skillpurge-x86_64-pc-windows-msvc.zip'
    $base = 'https://github.com/magthx/skillpurge/releases/latest/download'
    $tmp = Join-Path ([IO.Path]::GetTempPath()) "skillpurge-$([Guid]::NewGuid())"
    New-Item -ItemType Directory $tmp | Out-Null
    try {
        Invoke-WebRequest "$base/$file" -OutFile "$tmp\$file" -UseBasicParsing
        Invoke-WebRequest "$base/SHA256SUMS" -OutFile "$tmp\SHA256SUMS" -UseBasicParsing
        $line = Get-Content "$tmp\SHA256SUMS" | Where-Object { $_.EndsWith($file) }
        if (-not $line -or ($line -split '\s+')[0] -ne (Get-FileHash "$tmp\$file" -Algorithm SHA256).Hash) {
            throw 'Checksum mismatch; nothing was installed.'
        }
        Expand-Archive "$tmp\$file" "$tmp\out"
        New-Item -ItemType Directory -Force $dir | Out-Null
        Copy-Item "$tmp\out\skillpurge.exe" $dir -Force
    } finally {
        Remove-Item -Recurse -Force $tmp
    }

    # Read and write the raw registry value so entries like %USERPROFILE% are kept as they are.
    $path = (Get-Item 'HKCU:\Environment').GetValue('Path', '', 'DoNotExpandEnvironmentNames')
    if (($path -split ';') -notcontains $dir) {
        $new = (@($path.TrimEnd(';'), $dir) | Where-Object { $_ }) -join ';'
        Set-ItemProperty 'HKCU:\Environment' Path $new -Type ExpandString
        # Tells Windows the environment changed, so new terminals see it without signing out.
        [Environment]::SetEnvironmentVariable('SKILLPURGE_REFRESH', '1', 'User')
        [Environment]::SetEnvironmentVariable('SKILLPURGE_REFRESH', $null, 'User')
    }
    if (($env:Path -split ';') -notcontains $dir) { $env:Path = "$env:Path;$dir" }
    Write-Host "skillpurge installed in $dir. Type: skillpurge"
}
