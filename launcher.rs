use crate::auth::Account;
use directories::BaseDirs;
use serde::{Deserialize, Serialize};
use sha1::{Digest as Sha1Digest, Sha1};
use sha2::Sha256;
use std::collections::HashSet;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use tauri::{AppHandle, Emitter};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchOptions {
    pub server_name: String,
    pub server_ip: String,
    pub server_port: u16,
    pub minecraft_version: String,
    pub fabric_loader_version: String,
    pub mods_manifest_url: String,
    pub discord_client_id: String,
    pub ram_gb: u32,
    pub auto_connect: bool,
    pub account: Account,
}

#[derive(Serialize, Clone)]
struct ProgressPayload {
    stage: String,
    message: String,
    percent: f32,
}

#[derive(Deserialize)]
struct ModsManifest {
    files: Vec<ManifestFile>,
}

#[derive(Deserialize)]
struct ManifestFile {
    path: String,   // e.g. "mods/sodium.jar"
    url: String,
    sha256: String,
}

fn emit_progress(app: &AppHandle, stage: &str, message: &str, percent: f32) {
    let _ = app.emit(
        "launch-progress",
        ProgressPayload {
            stage: stage.to_string(),
            message: message.to_string(),
            percent,
        },
    );
}

fn emit_log(app: &AppHandle, line: &str) {
    let _ = app.emit("launch-log", line.to_string());
}

pub fn get_instance_dir(server_name: &str) -> Result<PathBuf, String> {
    let base = BaseDirs::new().ok_or("No se encontró AppData")?;
    let slug: String = server_name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect();
    Ok(base.data_dir().join(format!(".{}-launcher", slug)))
}

#[tauri::command]
pub fn open_game_folder(server_name: String) -> Result<(), String> {
    let dir = get_instance_dir(&server_name)?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    #[cfg(target_os = "windows")]
    Command::new("explorer").arg(&dir).spawn().map_err(|e| e.to_string())?;
    Ok(())
}

fn verify_sha1(path: &Path, expected: &str) -> bool {
    if let Ok(bytes) = fs::read(path) {
        let hash = hex::encode(Sha1::digest(&bytes));
        return hash.eq_ignore_ascii_case(expected);
    }
    false
}

fn verify_sha256(path: &Path, expected: &str) -> bool {
    if let Ok(bytes) = fs::read(path) {
        let hash = hex::encode(Sha256::digest(&bytes));
        return hash.eq_ignore_ascii_case(expected);
    }
    false
}

async fn download_file(client: &reqwest::Client, url: &str, dest: &Path) -> Result<(), String> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let bytes = client
        .get(url)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?
        .bytes()
        .await
        .map_err(|e| e.to_string())?;
    let mut f = fs::File::create(dest).map_err(|e| e.to_string())?;
    f.write_all(&bytes).map_err(|e| e.to_string())?;
    Ok(())
}

async fn ensure_java_21(app: &AppHandle, client: &reqwest::Client, base_dir: &Path) -> Result<PathBuf, String> {
    let java_dir = base_dir.join("runtime").join("java-21");
    let javaw = java_dir.join("bin").join("javaw.exe");
    if javaw.exists() {
        return Ok(javaw);
    }

    emit_progress(app, "java", "Descargando Java 21 (Adoptium)...", 8.0);
    emit_log(app, "[Java] Descargando JRE 21 desde Adoptium...");
    let zip_path = base_dir.join("runtime").join("jre21.zip");
    let url = "https://api.adoptium.net/v3/binary/latest/21/ga/windows/x64/jre/hotspot/normal/eclipse";
    download_file(client, url, &zip_path).await?;

    emit_progress(app, "java", "Extrayendo Java 21...", 14.0);
    let file = fs::File::open(&zip_path).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    fs::create_dir_all(&java_dir).map_err(|e| e.to_string())?;

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        let name = entry.name().to_string();
        // Strip top-level folder (e.g. jdk-21.0.x-jre/)
        let rel = match name.split_once('/') {
            Some((_, rest)) if !rest.is_empty() => rest,
            _ => continue,
        };
        let out_path = java_dir.join(rel);
        if entry.is_dir() {
            fs::create_dir_all(&out_path).map_err(|e| e.to_string())?;
        } else {
            if let Some(p) = out_path.parent() {
                fs::create_dir_all(p).map_err(|e| e.to_string())?;
            }
            let mut out_file = fs::File::create(&out_path).map_err(|e| e.to_string())?;
            std::io::copy(&mut entry, &mut out_file).map_err(|e| e.to_string())?;
        }
    }
    let _ = fs::remove_file(&zip_path);
    Ok(javaw)
}

#[tauri::command]
pub async fn install_and_launch(app: AppHandle, options: LaunchOptions) -> Result<(), String> {
    let base_dir = get_instance_dir(&options.server_name)?;
    fs::create_dir_all(&base_dir).map_err(|e| e.to_string())?;
    let client = reqwest::Client::builder()
        .user_agent("BolitasafioLauncher/1.0")
        .build()
        .map_err(|e| e.to_string())?;

    // 1. Java 21
    let javaw = ensure_java_21(&app, &client, &base_dir).await?;

    // 2. Mojang Version Manifest
    emit_progress(&app, "vanilla", "Obteniendo manifiesto de Minecraft...", 18.0);
    let manifest: serde_json::Value = client
        .get("https://piston-meta.mojang.com/mc/game/version_manifest_v2.json")
        .send()
        .await
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;

    let version_url = manifest["versions"]
        .as_array()
        .and_then(|arr| {
            arr.iter()
                .find(|v| v["id"].as_str() == Some(&options.minecraft_version))
        })
        .and_then(|v| v["url"].as_str())
        .ok_or("Versión de Minecraft no encontrada")?;

    let mc_meta: serde_json::Value = client
        .get(version_url)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;

    // Download client.jar
    let client_jar = base_dir
        .join("versions")
        .join(&options.minecraft_version)
        .join(format!("{}.jar", options.minecraft_version));
    let client_dl = &mc_meta["downloads"]["client"];
    let client_sha1 = client_dl["sha1"].as_str().unwrap_or("");
    if !verify_sha1(&client_jar, client_sha1) {
        emit_progress(&app, "vanilla", "Descargando Minecraft client.jar...", 25.0);
        download_file(&client, client_dl["url"].as_str().unwrap(), &client_jar).await?;
    }

    // 3. Libraries (Vanilla)
    let libs_dir = base_dir.join("libraries");
    let mut classpath: Vec<PathBuf> = vec![client_jar.clone()];

    if let Some(libs) = mc_meta["libraries"].as_array() {
        let total = libs.len().max(1);
        for (idx, lib) in libs.iter().enumerate() {
            // Skip non-windows rules
            if let Some(rules) = lib["rules"].as_array() {
                let mut allowed = false;
                for r in rules {
                    let action = r["action"].as_str() == Some("allow");
                    let os_ok = r["os"]["name"].as_str().map(|n| n == "windows").unwrap_or(true);
                    if os_ok {
                        allowed = action;
                    }
                }
                if !allowed {
                    continue;
                }
            }
            if let Some(artifact) = lib["downloads"]["artifact"].as_object() {
                let path_rel = artifact["path"].as_str().unwrap();
                let url = artifact["url"].as_str().unwrap();
                let sha1 = artifact["sha1"].as_str().unwrap_or("");
                let dest = libs_dir.join(path_rel);
                if !verify_sha1(&dest, sha1) {
                    let pct = 28.0 + (idx as f32 / total as f32) * 20.0;
                    emit_progress(&app, "libs", "Descargando librerías...", pct);
                    download_file(&client, url, &dest).await?;
                }
                classpath.push(dest);
            }
        }
    }

    // 4. Assets
    emit_progress(&app, "assets", "Verificando assets de Minecraft...", 50.0);
    let asset_index_id = mc_meta["assetIndex"]["id"].as_str().unwrap_or("17");
    let asset_index_url = mc_meta["assetIndex"]["url"].as_str().unwrap();
    let indexes_dir = base_dir.join("assets").join("indexes");
    let objects_dir = base_dir.join("assets").join("objects");
    let index_path = indexes_dir.join(format!("{}.json", asset_index_id));
    if !index_path.exists() {
        download_file(&client, asset_index_url, &index_path).await?;
    }
    let index_json: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&index_path).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    if let Some(objs) = index_json["objects"].as_object() {
        let total = objs.len().max(1);
        for (i, (_name, obj)) in objs.iter().enumerate() {
            let hash = obj["hash"].as_str().unwrap();
            let prefix = &hash[..2];
            let dest = objects_dir.join(prefix).join(hash);
            if !dest.exists() {
                if i % 25 == 0 {
                    let pct = 52.0 + (i as f32 / total as f32) * 18.0;
                    emit_progress(&app, "assets", "Descargando recursos...", pct);
                }
                let url = format!("https://resources.download.minecraft.net/{}/{}", prefix, hash);
                download_file(&client, &url, &dest).await?;
            }
        }
    }

    // 5. Fabric Loader
    emit_progress(&app, "fabric", "Instalando perfil de Fabric...", 72.0);
    let fabric_url = format!(
        "https://meta.fabricmc.net/v2/versions/loader/{}/{}/profile/json",
        options.minecraft_version, options.fabric_loader_version
    );
    let fabric_meta: serde_json::Value = client
        .get(&fabric_url)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;

    let main_class = fabric_meta["mainClass"]
        .as_str()
        .unwrap_or("net.fabricmc.loader.impl.launch.knot.KnotClient")
        .to_string();

    if let Some(f_libs) = fabric_meta["libraries"].as_array() {
        for lib in f_libs {
            let name = lib["name"].as_str().unwrap();
            let base_url = lib["url"].as_str().unwrap_or("https://maven.fabricmc.net/");
            let parts: Vec<&str> = name.split(':').collect();
            if parts.len() == 3 {
                let group = parts[0].replace('.', "/");
                let artifact = parts[1];
                let version = parts[2];
                let rel = format!("{}/{}/{}/{}-{}.jar", group, artifact, version, artifact, version);
                let dest = libs_dir.join(&rel);
                if !dest.exists() {
                    let dl = format!("{}{}", base_url, rel);
                    download_file(&client, &dl, &dest).await?;
                }
                classpath.push(dest);
            }
        }
    }

    // 6. Sync Mods Manifest from GitHub Releases
    if !options.mods_manifest_url.contains("TU_USUARIO") && !options.mods_manifest_url.is_empty() {
        emit_progress(&app, "mods", "Sincronizando mods del servidor...", 84.0);
        if let Ok(resp) = client.get(&options.mods_manifest_url).send().await {
            if resp.status().is_success() {
                if let Ok(manifest) = resp.json::<ModsManifest>().await {
                    let mut valid_mods = HashSet::new();
                    let total = manifest.files.len().max(1);
                    for (idx, f) in manifest.files.iter().enumerate() {
                        let dest = base_dir.join(&f.path);
                        if f.path.starts_with("mods/") {
                            if let Some(fname) = dest.file_name().and_then(|n| n.to_str()) {
                                valid_mods.insert(fname.to_string());
                            }
                        }
                        if !verify_sha256(&dest, &f.sha256) {
                            let pct = 85.0 + (idx as f32 / total as f32) * 12.0;
                            emit_progress(&app, "mods", &format!("Descargando {}", f.path), pct);
                            download_file(&client, &f.url, &dest).await?;
                        }
                    }
                    // Clean extra mods not in manifest
                    let mods_dir = base_dir.join("mods");
                    if let Ok(entries) = fs::read_dir(&mods_dir) {
                        for entry in entries.flatten() {
                            if let Some(fname) = entry.file_name().to_str() {
                                if fname.ends_with(".jar") && !valid_mods.contains(fname) {
                                    let _ = fs::remove_file(entry.path());
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // 7. Launch Game
    emit_progress(&app, "launch", "Iniciando Minecraft...", 98.0);
    let cp_str = classpath
        .iter()
        .map(|p| p.to_string_lossy().to_string())
        .collect::<Vec<_>>()
        .join(";");

    let (username, uuid, access_token, user_type) = match &options.account {
        Account::Microsoft {
            username,
            uuid,
            access_token,
        } => (username.clone(), uuid.clone(), access_token.clone(), "msa"),
        Account::Offline { username, uuid } => {
            (username.clone(), uuid.clone(), "0".to_string(), "legacy")
        }
    };

    let mut cmd = Command::new(&javaw);
    cmd.current_dir(&base_dir)
        .arg(format!("-Xmx{}G", options.ram_gb))
        .arg("-Xms1G")
        .arg("-XX:+UseG1GC")
        .arg("-cp")
        .arg(cp_str)
        .arg(main_class)
        .arg("--username")
        .arg(username)
        .arg("--version")
        .arg(&options.minecraft_version)
        .arg("--gameDir")
        .arg(&base_dir)
        .arg("--assetsDir")
        .arg(base_dir.join("assets"))
        .arg("--assetIndex")
        .arg(asset_index_id)
        .arg("--uuid")
        .arg(uuid)
        .arg("--accessToken")
        .arg(access_token)
        .arg("--userType")
        .arg(user_type);

    if options.auto_connect {
        cmd.arg("--quickPlayMultiplayer")
            .arg(format!("{}:{}", options.server_ip, options.server_port));
    }

    emit_log(&app, "[Launch] Ejecutando Minecraft...");
    cmd.spawn().map_err(|e| format!("Error al iniciar Java: {}", e))?;
    Ok(())
}
