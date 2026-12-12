# Despliega Gestio Libre en el servidor de Azure: compila las imágenes en esta PC, las manda por SSH
# y reinicia los contenedores que cambiaron. Se detiene al primer error.
#
# Uso (desde cualquier carpeta):
#   .\infra\produccion\desplegar.ps1               # compila y despliega
#   .\infra\produccion\desplegar.ps1 -SinCompilar  # manda las imágenes que ya están compiladas
#
# Requisitos: Docker Desktop encendido y el atajo "gestio" en ~/.ssh/config (ssh gestio).
# El .env con las contraseñas vive SOLO en el servidor (~/gestio/.env); este script no lo toca.

param(
    [switch]$SinCompilar
)

$ErrorActionPreference = 'Stop'
$servidor = 'gestio'
$dominio = 'gestion-libre.westus2.cloudapp.azure.com'
$raiz = Split-Path (Split-Path $PSScriptRoot -Parent) -Parent   # infra/produccion → raíz del proyecto
$paquete = Join-Path $env:TEMP 'gestio-imagenes.tar'

# Los programas externos (docker, ssh, scp) no lanzan excepciones al fallar: avisan con $LASTEXITCODE.
function Assert-Exito([string]$queFallo) {
    if ($LASTEXITCODE -ne 0) { throw "$queFallo (código $LASTEXITCODE)" }
}

Push-Location $raiz
try {
    Write-Host '==> 0/5 Revisando que se despliegue desde main limpio y al día...' -ForegroundColor Cyan
    $rama = git rev-parse --abbrev-ref HEAD
    if ($rama -ne 'main') { throw "Solo se despliega desde main (estás en '$rama'). Fusiona tu PR primero." }
    if (git status --porcelain) { throw 'Hay cambios sin commit: lo que se despliega debe estar guardado en git.' }
    git fetch --quiet origin main
    Assert-Exito 'no se pudo consultar GitHub'
    if ((git rev-parse HEAD) -ne (git rev-parse origin/main)) { throw 'Tu main no está igual a GitHub: haz git pull (o git push) primero.' }

    if (-not $SinCompilar) {
        Write-Host '==> 1/5 Compilando la API (Rust)...' -ForegroundColor Cyan
        docker build -t gestio-api:latest ./api
        Assert-Exito 'falló la compilación de la API'

        Write-Host '==> 1/5 Compilando la web (Flutter + nginx)...' -ForegroundColor Cyan
        # "nginx" es el contexto adicional que usa app/Dockerfile para copiar infra/nginx/default.conf.
        docker build -t gestio-web:latest --build-context nginx=./infra/nginx ./app
        Assert-Exito 'falló la compilación de la web'
    }

    Write-Host '==> 2/5 Empaquetando las imágenes...' -ForegroundColor Cyan
    docker save gestio-api:latest gestio-web:latest -o $paquete
    Assert-Exito 'falló docker save'

    Write-Host '==> 3/5 Enviando al servidor (puede tardar unos minutos)...' -ForegroundColor Cyan
    scp -C $paquete "${servidor}:"
    Assert-Exito 'falló el envío de las imágenes'
    ssh $servidor 'mkdir -p gestio'
    Assert-Exito 'no se pudo crear la carpeta en el servidor'
    scp infra/produccion/docker-compose.prod.yml infra/produccion/Caddyfile infra/produccion/nginx-ip-real.conf "${servidor}:gestio/"
    Assert-Exito 'falló el envío de los archivos de configuración'

    Write-Host '==> 4/5 Cargando las imágenes y reiniciando lo que cambió...' -ForegroundColor Cyan
    # "up -d" solo recrea los contenedores cuya imagen o configuración cambió; MariaDB y sus datos no se tocan.
    # "image prune -f" borra las imágenes viejas que quedaron sin nombre, para no llenar el disco.
    ssh $servidor 'docker load -i gestio-imagenes.tar && rm gestio-imagenes.tar && cd gestio && docker compose -f docker-compose.prod.yml up -d && docker image prune -f'
    Assert-Exito 'falló el arranque en el servidor'

    Write-Host '==> 5/5 Comprobando que la app responde...' -ForegroundColor Cyan
    Start-Sleep -Seconds 5
    curl.exe -fsS "https://$dominio/api/salud"
    Assert-Exito 'la app no responde en /api/salud'

    # Etiqueta: deja anotado en git qué versión quedó publicada (git tag -l "despliegue-*" las lista).
    $etiqueta = 'despliegue-' + (Get-Date -Format 'yyyy-MM-dd-HHmm')
    git tag -a $etiqueta -m "Desplegado en https://$dominio"
    Assert-Exito 'no se pudo crear la etiqueta'
    git push --quiet origin $etiqueta
    Assert-Exito 'no se pudo subir la etiqueta'
    Write-Host "Etiqueta: $etiqueta" -ForegroundColor Green
    Write-Host ''
    Write-Host "Listo: https://$dominio" -ForegroundColor Green
}
finally {
    Remove-Item $paquete -ErrorAction SilentlyContinue
    Pop-Location
}