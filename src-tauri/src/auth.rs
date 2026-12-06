use serde::{Deserialize, Serialize};
use std::time::Duration;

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

#[derive(Debug, Serialize, Deserialize)]
pub struct DeviceCodeResponse {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    pub interval: u64,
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
pub async fn start_microsoft_device_auth(client_id: String) -> Result<DeviceCodeResponse, String> {
    let client = reqwest::Client::new();
    let res = client
        .post("https://login.microsoftonline.com/consumers/oauth2/v2.0/devicecode")
        .form(&[
            ("client_id", client_id.as_str()),
            ("scope", "XboxLive.signin offline_access"),
        ])
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !res.status().is_success() {
        return Err(format!("Error Microsoft DeviceCode: {}", res.text().await.unwrap_or_default()));
    }
    res.json::<DeviceCodeResponse>().await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn poll_microsoft_auth(
    client_id: String,
    device_code: String,
    interval_secs: u64,
) -> Result<Account, String> {
    let client = reqwest::Client::new();
    let mut ms_access_token = String::new();

    for _ in 0..60 {
        tokio::time::sleep(Duration::from_secs(interval_secs.max(3))).await;
        let res = client
            .post("https://login.microsoftonline.com/consumers/oauth2/v2.0/token")
            .form(&[
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
                ("client_id", client_id.as_str()),
                ("device_code", device_code.as_str()),
            ])
            .send()
            .await
            .map_err(|e| e.to_string())?;

        let val: serde_json::Value = res.json().await.map_err(|e| e.to_string())?;
        if let Some(tok) = val.get("access_token").and_then(|v| v.as_str()) {
            ms_access_token = tok.to_string();
            break;
        }
        let err = val.get("error").and_then(|v| v.as_str()).unwrap_or("");
        if err != "authorization_pending" && err != "slow_down" {
            return Err(format!("Auth cancelada o expirada: {}", err));
        }
    }

    if ms_access_token.is_empty() {
        return Err("Tiempo de espera agotado para iniciar sesión con Microsoft.".into());
    }

    // 1. Xbox Live
    let xbl_res: serde_json::Value = client
        .post("https://user.auth.xboxlive.com/user/authenticate")
        .json(&serde_json::json!({
            "Properties": {
                "AuthMethod": "RPS",
                "SiteName": "user.auth.xboxlive.com",
                "RpsTicket": format!("d={}", ms_access_token)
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

    // 2. XSTS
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

    // 3. Minecraft Services Login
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

    // 4. Minecraft Profile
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
