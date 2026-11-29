#![allow(dead_code)]
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use crate::models::ServerProfile;

pub struct ServerStore {
    path: PathBuf,
}

impl ServerStore {
    pub fn new() -> Self {
        let mut path = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
        path.push("shift");
        let _ = fs::create_dir_all(&path);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o700));
        }
        path.push("servers.json");
        Self { path }
    }

    pub fn get_all(&self) -> Vec<ServerProfile> {
        if !self.path.exists() {
            return Vec::new();
        }
        match fs::read_to_string(&self.path) {
            Ok(content) => serde_json::from_str(&content).unwrap_or_default(),
            Err(_) => Vec::new(),
        }
    }

    pub fn save_all(&self, servers: &[ServerProfile]) -> bool {
        let Ok(json) = serde_json::to_string_pretty(servers) else {
            return false;
        };
        if let Some(parent) = self.path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
            let mut opts = fs::OpenOptions::new();
            opts.write(true).create(true).truncate(true).mode(0o600);
            if let Ok(mut file) = opts.open(&self.path) {
                let ok = file.write_all(json.as_bytes()).is_ok();
                let _ = fs::set_permissions(&self.path, fs::Permissions::from_mode(0o600));
                return ok;
            }
            false
        }
        #[cfg(not(unix))]
        {
            fs::write(&self.path, json).is_ok()
        }
    }

    pub fn add_server(&self, profile: ServerProfile) {
        let mut servers = self.get_all();
        servers.retain(|s| !(s.host == profile.host && s.user == profile.user));
        servers.insert(0, profile);
        self.save_all(&servers);
    }

    pub fn update_server(&self, profile: ServerProfile) {
        let mut servers = self.get_all();
        if let Some(idx) = servers.iter().position(|s| s.id == profile.id) {
            servers[idx] = profile;
        } else {
            servers.push(profile);
        }
        self.save_all(&servers);
    }

    pub fn delete_server(&self, id: &str) {
        let mut servers = self.get_all();
        servers.retain(|s| s.id != id);
        self.save_all(&servers);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{OverwritePolicy, Protocol};

    #[test]
    fn test_server_store_load() {
        let store = ServerStore::new();
        let servers = store.get_all();
        println!("Loaded {} servers from config", servers.len());
    }

    #[test]
    fn deserializes_legacy_server_json_with_defaults() {
        let legacy = r#"[{
            "id": "example.com_root",
            "name": "Prod",
            "host": "example.com",
            "port": 22,
            "user": "root",
            "password": "secret",
            "proto": "sftp",
            "default_remote_dir": "/var/www",
            "default_local_dir": null
        }]"#;
        let parsed: Vec<ServerProfile> = serde_json::from_str(legacy).unwrap();
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].proto, Protocol::Sftp);
        assert!(parsed[0].passive_mode);
        assert!(!parsed[0].show_hidden);
        assert!(!parsed[0].allow_insecure_tls);
        assert_eq!(parsed[0].ssh_key_path, None);
        assert_eq!(parsed[0].overwrite_policy, OverwritePolicy::Overwrite);
    }
}
