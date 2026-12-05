# Script de orquestación: prepara la pila aislada de QA, corre las pruebas de Playwright y la apaga.
#
# Uso (desde cualquier carpeta):
#   .\QA\correr.ps1             # rápido, sin ventana
#   .\QA\correr.ps1 -Ver        # navegador visible y lento para mirar el flujo
#   .\QA\correr.ps1 -Interfaz   # modo interfaz de Playwright
#   .\QA\correr.ps1 -Conservar  # no apaga la pila de QA al terminar
#   .\QA\correr.ps1 -Pruebas 11-panel,12-auditoria   # solo esas pruebas
#
# SEGURIDAD: usa el proyecto de Docker "gestio-qa" (puertos 8081 y 3307, volúmenes propios) y
# NUNCA lee ni toca el .env ni los datos reales. Las contraseñas se generan al azar en cada corrida.

param(
    [switch]$Ver,
    [switch]$Interfaz,
    [switch]$Conservar,
    [string[]]$Pruebas = @()   # solo esas pruebas, por nombre de archivo (ej. -Pruebas 11-panel,12-auditoria)
)

$ErrorActionPreference = 'Stop'
$carpetaQA = $PSScriptRoot
$raiz = Split-Path $carpetaQA -Parent
$archivoEntorno = Join-Path $carpetaQA '.env.qa'
$proyecto = 'gestio-qa'
$urlSalud = 'http://localhost:8081/api/salud'
$codigoSalida = 1

# Genera una cadena aleatoria solo con letras y números (va dentro de una URL de conexión).
function Nuevo-Secreto([int]$largo = 20) {
    $caracteres = [char[]]'abcdefghijkmnopqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ23456789'
    -join (1..$largo | ForEach-Object { $caracteres | Get-Random })
}

# Ejecuta docker compose sobre el proyecto de QA (nunca sobre el proyecto real).
function Invoke-ComposeQA {
    docker compose -p $proyecto --env-file $archivoEntorno `
        -f (Join-Path $raiz 'docker-compose.yml') -f (Join-Path $carpetaQA 'docker-compose.qa.yml') @args
    if ($LASTEXITCODE -ne 0) { throw "docker compose falló (código $LASTEXITCODE)" }
}

Push-Location $raiz
try {
    # 1. Compilar la web
    Write-Host '==> Compilando la web de Flutter...' -ForegroundColor Cyan
    Push-Location (Join-Path $raiz 'app')
    try {
        flutter build web --release --no-web-resources-cdn
        if ($LASTEXITCODE -ne 0) { throw 'flutter build web falló' }
    } finally { Pop-Location }

    # 2. Credenciales aleatorias de esta corrida
    Write-Host '==> Generando credenciales aleatorias en QA/.env.qa...' -ForegroundColor Cyan
    $valores = [ordered]@{
        MARIADB_ROOT_PASSWORD    = Nuevo-Secreto 24
        MARIADB_PASSWORD         = Nuevo-Secreto 24
        ADMIN_INICIAL_CORREO     = 'admin.qa@gestio.test'
        ADMIN_INICIAL_CONTRASENA = Nuevo-Secreto 16
        PUERTO_API               = '8000'
        COOKIE_SEGURA            = 'false'
        # Todas las pruebas salen de una sola IP: con el límite normal (10/min) las más largas fallarían.
        LIMITE_LOGIN_POR_MINUTO  = '200'
    }
    $valores.GetEnumerator() | ForEach-Object { "$($_.Key)=$($_.Value)" } | Set-Content -Path $archivoEntorno -Encoding utf8

    # 3. Pila limpia: "down -v" solo del proyecto gestio-qa, luego levantar
    Write-Host '==> Levantando la pila de QA (proyecto gestio-qa)...' -ForegroundColor Cyan
    Invoke-ComposeQA down -v --remove-orphans
    Invoke-ComposeQA up -d --build --wait

    $listo = $false
    foreach ($intento in 1..60) {
        try {
            if ((Invoke-WebRequest -Uri $urlSalud -UseBasicParsing -TimeoutSec 3).StatusCode -eq 200) { $listo = $true; break }
        } catch { Start-Sleep -Seconds 2 }
    }
    if (-not $listo) { throw "La API no respondió en $urlSalud" }

    # 4. Variables para Playwright (solo en este proceso)
    $env:QA_ADMIN_CORREO = $valores.ADMIN_INICIAL_CORREO
    $env:QA_ADMIN_CONTRASENA = $valores.ADMIN_INICIAL_CONTRASENA
    $env:QA_MARIADB_ROOT_PASSWORD = $valores.MARIADB_ROOT_PASSWORD
    $env:QA_PROYECTO_COMPOSE = $proyecto
    $env:QA_ARCHIVO_ENTORNO = $archivoEntorno
    $env:QA_VER = if ($Ver) { '1' } else { '0' }

    # 5. Correr las pruebas
    Write-Host '==> Corriendo las pruebas de Playwright...' -ForegroundColor Cyan
    Push-Location $carpetaQA
    try {
        corepack pnpm@12.23.0 install --frozen-lockfile
        $argumentos = @('exec', 'playwright', 'test')
        if ($Ver) { $argumentos += '--headed' }
        if ($Interfaz) { $argumentos += '--ui' }
        if ($Pruebas.Count -gt 0) { $argumentos += $Pruebas }
        corepack pnpm@12.23.0 @argumentos
        $codigoSalida = $LASTEXITCODE
    } finally { Pop-Location }

    Write-Host "==> Reporte HTML: $(Join-Path $carpetaQA 'reporte\index.html')" -ForegroundColor Cyan
    Write-Host '    Para abrirlo: cd QA; corepack pnpm@12.23.0 exec playwright show-report reporte'
} catch {
    Write-Host "ERROR: $_" -ForegroundColor Red
    $codigoSalida = 1
} finally {
    # 6. Apagar y borrar los datos de QA, salvo que se pida conservarlos
    if ($Conservar) {
        Write-Host '==> -Conservar: la pila de QA sigue encendida en http://localhost:8081' -ForegroundColor Yellow
    } elseif (Test-Path $archivoEntorno) {
        Write-Host '==> Apagando la pila de QA...' -ForegroundColor Cyan
        try { Invoke-ComposeQA down -v --remove-orphans } catch { Write-Host "No se pudo apagar: $_" -ForegroundColor Red }
    }
    Pop-Location
}
exit $codigoSalida
