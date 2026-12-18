# Launcher Exclusivo para Servidor de Minecraft (Tauri v2 + Rust + React)

Este proyecto replica la arquitectura de launchers ligeros (~12 MB) hechos en **Tauri v2**, con soporte para:
- **Minecraft 1.21.1 + Fabric** (descarga automática de Java 21 vía Adoptium, cliente Vanilla, librerías, assets y perfil de Fabric).
- **Cuentas Microsoft (Premium)** vía Device Code Flow + **Modo Offline (No-Premium)**.
- **Sincronización de mods por SHA-256** usando un archivo `mods-manifest.json` alojado en **GitHub Releases**.
- **Estado del servidor en vivo** (jugadores online y latencia) + **Auto-conexión** (`--quickPlayMultiplayer`).

## 1. Personalización rápida
1. Edita `src/config/server.ts`:
   - Cambia `serverName`, `serverTagline`, `serverIp`, `serverPort`.
   - Cambia `modsManifestUrl` por la URL de tu release en GitHub.
   - *(Opcional)* Si quieres login con Microsoft, crea una app gratuita en **Azure Portal (App Registrations)** habilitando *Public client flows* y pega el `Application (client) ID` en `microsoftClientId`.
2. Reemplaza `src-tauri/icons/icon.ico` con el ícono de tu servidor (puedes convertir un PNG a `.ico` antes de compilar).
3. En `src-tauri/tauri.conf.json`, ajusta `productName`, `identifier` y la URL del `updater`.

## 2. Publicar tus mods en GitHub Releases
1. Crea una carpeta `modpack/mods/` y coloca ahí los `.jar` de tu servidor.
2. Ejecuta:
   ```bash
   python scripts/generate-manifest.py ./modpack https://github.com/TU_USUARIO/TU_REPO/releases/download/mods-v1
   ```
3. Sube los `.jar` y el `mods-manifest.json` generado a un Release en tu repositorio de GitHub.

## 3. Compilar el `.exe`
- **En tu PC (Windows):** Instala [Node.js](https://nodejs.org/) y [Rust](https://rustup.rs/), luego haz doble clic en `build.bat`. El instalador quedará en `src-tauri/target/release/bundle/nsis/`.
- **Automático en la nube (GitHub Actions):** Sube este proyecto a GitHub y ejecuta el workflow `Build Windows Launcher` desde la pestaña *Actions* para generar el `.exe` sin instalar nada en tu PC.
