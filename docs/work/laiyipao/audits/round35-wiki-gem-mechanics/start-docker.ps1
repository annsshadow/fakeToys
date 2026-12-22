Get-Process -Name "Docker Desktop" -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Path
Start-Process -FilePath "$env:ProgramFiles\Docker\Docker\Docker Desktop.exe"
Write-Output "DK_DONE"
