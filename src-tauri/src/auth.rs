use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};
use tokio::sync::oneshot;

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(tag = "mode", rename_all = "lowercase")]
pub enum Account {
    Microsoft {
        username: String,
        uuid: String,
        #[serde(rename = "accessToken")]
        access_token: String,
    },
    Offline {
        username: String,
        uuid: String,
    },
}

#[tauri::command]
pub fn create_offline_account(username: String) -> Account {
    let input = format!("OfflinePlayer:{}", username);
    let mut digest = md5::compute(input.as_bytes()).0;
    digest[6] = (digest[6] & 0x0f) | 0x30;
    digest[8] = (digest[8] & 0x3f) | 0x80;
    let uuid = format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        digest[0], digest[1], digest[2], digest[3],
        digest[4], digest[5], digest[6], digest[7],
        digest[8], digest[9], digest[10], digest[11],
        digest[12], digest[13], digest[14], digest[15]
    );
    Account::Offline { username, uuid }
}

#[tauri::command]
pub async fn login_microsoft_webview(app: AppHandle) -> Result<Account, String> {
    if let Some(old) = app.get_webview_window("ms-login") {
        let _ = old.close();
    }

    let auth_url: tauri::Url = "https://login.live.com/oauth20_authorize.srf?client_id=00000000402b5328&response_type=code&redirect_uri=https://login.live.com/oauth20_desktop.srf&scope=service::user.auth.xboxlive.com::MBI_SSL"
        .parse()
        .map_err(|e| format!("URL inválida: {}", e))?;

    let (tx, rx) = oneshot::channel::<Result<String, String>>();
    let tx_nav = Arc::new(Mutex::new(Some(tx)));
    let tx_close = Arc::clone(&tx_nav);
    let app_nav = app.clone();

    let win = WebviewWindowBuilder::new(&app, "ms-login", WebviewUrl::External(auth_url))
        .title("Iniciar sesión con Microsoft")
        .inner_size(500.0, 680.0)
        .resizable(true)
        .on_navigation(move |url| {
            let s = url.as_str();
            if s.starts_with("https://login.live.com/oauth20_desktop.srf") {
                let mut code_found = None;
                let mut err_found = None;
                for (k, v) in url.query_pairs() {
                    if k == "code" {
                        code_found = Some(v.to_string());
                    } else if k == "error_description" || k == "error" {
                        err_found = Some(v.to_string());
                    }
                }
                if let Some(sender) = tx_nav.lock().unwrap().take() {
                    if let Some(code) = code_found {
                        let _ = sender.send(Ok(code));
                    } else {
                        let _ = sender.send(Err(err_found.unwrap_or_else(|| "Inicio de sesión cancelado.".into())));
                    }
                }
                if let Some(w) = app_nav.get_webview_window("ms-login") {
                    let _ = w.close();
                }
                return false;
            }
            true
        })
        .build()
        .map_err(|e| format!("No se pudo abrir la ventana de Microsoft: {}", e))?;

    win.on_window_event(move |event| {
        if let tauri::WindowEvent::Destroyed = event {
            if let Some(sender) = tx_close.lock().unwrap().take() {
                let _ = sender.send(Err("Ventana cerrada antes de completar el inicio de sesión.".into()));
            }
        }
    });

    let code = tokio::time::timeout(Duration::from_secs(180), rx)
        .await
        .map_err(|_| "Tiempo de espera agotado.".to_string())?
        .map_err(|_| "Inicio de sesión cancelado.".to_string())??;

    let client = reqwest::Client::new();

    // 1. Exchange code for Live access_token
    let token_res: serde_json::Value = client
        .post("https://login.live.com/oauth20_token.srf")
        .form(&[
            ("client_id", "00000000402b5328"),
            ("code", code.as_str()),
            ("grant_type", "authorization_code"),
            ("redirect_uri", "https://login.live.com/oauth20_desktop.srf"),
            ("scope", "service::user.auth.xboxlive.com::MBI_SSL"),
        ])
        .send()
        .await
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;

    let ms_access_token = token_res["access_token"]
        .as_str()
        .ok_or_else(|| format!("Error obteniendo token de Microsoft: {}", token_res))?;

    // 2. Xbox Live
    let xbl_res: serde_json::Value = client
        .post("https://user.auth.xboxlive.com/user/authenticate")
        .json(&serde_json::json!({
            "Properties": {
                "AuthMethod": "RPS",
                "SiteName": "user.auth.xboxlive.com",
                "RpsTicket": ms_access_token
            },
            "RelyingParty": "http://auth.xboxlive.com",
            "TokenType": "JWT"
        }))
        .send()
        .await
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;

    let xbl_token = xbl_res["Token"].as_str().ok_or("No XBL token")?;
    let uhs = xbl_res["DisplayClaims"]["xui"][0]["uhs"]
        .as_str()
        .ok_or("No UHS")?;

    // 3. XSTS
    let xsts_res: serde_json::Value = client
        .post("https://xsts.auth.xboxlive.com/xsts/authorize")
        .json(&serde_json::json!({
            "Properties": {
                "SandboxId": "RETAIL",
                "UserTokens": [xbl_token]
            },
            "RelyingParty": "rp://api.minecraftservices.com/",
            "TokenType": "JWT"
        }))
        .send()
        .await
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;

    let xsts_token = xsts_res["Token"].as_str().ok_or("No XSTS token")?;

    // 4. Minecraft Services Login
    let mc_auth: serde_json::Value = client
        .post("https://api.minecraftservices.com/authentication/login_with_xbox")
        .json(&serde_json::json!({
            "identityToken": format!("XBL3.0 x={};{}", uhs, xsts_token)
        }))
        .send()
        .await
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;

    let mc_token = mc_auth["access_token"].as_str().ok_or("No MC access token")?;

    // 5. Minecraft Profile
    let profile: serde_json::Value = client
        .get("https://api.minecraftservices.com/minecraft/profile")
        .bearer_auth(mc_token)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;

    let username = profile["name"]
        .as_str()
        .ok_or("Esta cuenta de Microsoft no posee Minecraft Java Edition.")?
        .to_string();
    let uuid = profile["id"].as_str().ok_or("No UUID")?.to_string();

    Ok(Account::Microsoft {
        username,
        uuid,
        access_token: mc_token.to_string(),
    })
}
