#![allow(dead_code)]
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;
use ssh2::Session;
use suppaftp::{FtpStream, NativeTlsConnector, NativeTlsFtpStream};
use crate::models::{FileItem, OverwritePolicy, Protocol, ServerProfile};

pub enum ClientConnection {
    Ftp(FtpStream),
    Ftps(NativeTlsFtpStream),
    Sftp {
        session: Session,
        sftp: ssh2::Sftp,
    },
}

#[derive(Debug)]
pub enum TransferError {
    Cancelled,
    Message(String),
}

impl TransferError {
    pub fn is_cancelled(&self) -> bool {
        matches!(self, Self::Cancelled)
    }

    pub fn into_message(self) -> String {
        match self {
            Self::Cancelled => "Aktarım iptal edildi.".to_string(),
            Self::Message(m) => m,
        }
    }
}

/// Runtime knobs set from Settings (main thread) and read by workers.
pub mod tuning {
    use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64};
    /// TCP connect timeout in seconds.
    pub static CONNECT_TIMEOUT_SECS: AtomicU64 = AtomicU64::new(15);
    /// Transfer speed limit in bytes per second; 0 = unlimited.
    pub static SPEED_LIMIT_BPS: AtomicU64 = AtomicU64::new(0);
    /// Permission bits for files uploaded over SFTP; 0 = server default.
    pub static SFTP_FILE_MODE: AtomicU32 = AtomicU32::new(0);
    /// Try ssh-agent when neither password nor key is given.
    pub static SFTP_USE_AGENT: AtomicBool = AtomicBool::new(true);
}

fn connect_timeout() -> std::time::Duration {
    std::time::Duration::from_secs(tuning::CONNECT_TIMEOUT_SECS.load(Ordering::Relaxed).max(1))
}

/// TCP connection with a connect timeout and a read/write timeout, so a
/// server (or proxy) that accepts but never answers cannot hang Shift.
fn tcp_connect(addr: &str) -> Result<TcpStream, String> {
    let stream = TcpStream::connect_timeout(&resolve(addr)?, connect_timeout()).map_err(|e| e.to_string())?;
    let io = Some(connect_timeout() * 4);
    let _ = stream.set_read_timeout(io);
    let _ = stream.set_write_timeout(io);
    Ok(stream)
}

fn resolve(addr: &str) -> Result<std::net::SocketAddr, String> {
    use std::net::ToSocketAddrs;
    addr.to_socket_addrs()
        .map_err(|e| format!("Adres çözümlenemedi ({}): {}", addr, e))?
        .next()
        .ok_or_else(|| format!("Adres çözümlenemedi: {}", addr))
}

pub fn expand_tilde(input: &str) -> PathBuf {
    let trimmed = input.trim();
    if trimmed == "~" {
        return dirs::home_dir().unwrap_or_else(|| PathBuf::from(trimmed));
    }
    if let Some(rest) = trimmed.strip_prefix("~/") {
        if let Some(home) = dirs::home_dir() {
            return home.join(rest);
        }
    }
    PathBuf::from(trimmed)
}

fn copy_with_progress<R: Read, W: Write, F: FnMut(u64)>(
    reader: &mut R,
    writer: &mut W,
    cancel: &AtomicBool,
    mut on_bytes: F,
) -> Result<u64, TransferError> {
    let mut buf = [0u8; 32 * 1024];
    let mut total: u64 = 0;
    let mut last_emit = Instant::now();
    let started = Instant::now();

    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(TransferError::Cancelled);
        }
        let n = reader
            .read(&mut buf)
            .map_err(|e| TransferError::Message(format!("Okuma hatası: {}", e)))?;
        if n == 0 {
            break;
        }
        writer
            .write_all(&buf[..n])
            .map_err(|e| TransferError::Message(format!("Yazma hatası: {}", e)))?;
        total += n as u64;
        // Speed limit: stay at or below the configured average rate.
        let limit = tuning::SPEED_LIMIT_BPS.load(Ordering::Relaxed);
        if limit > 0 {
            let due = std::time::Duration::from_secs_f64(total as f64 / limit as f64);
            let spent = started.elapsed();
            if due > spent {
                std::thread::sleep((due - spent).min(std::time::Duration::from_millis(500)));
            }
        }
        if last_emit.elapsed().as_millis() >= 100 {
            on_bytes(total);
            last_emit = Instant::now();
        }
    }
    writer
        .flush()
        .map_err(|e| TransferError::Message(format!("Yazma tamamlanamadı: {}", e)))?;
    on_bytes(total);
    Ok(total)
}

pub struct BackendEngine;

impl BackendEngine {
    pub fn sanitize_host(input: &str) -> (String, Option<u16>) {
        let mut clean = input.trim().to_string();
        if let Some(pos) = clean.find("://") {
            clean = clean[pos + 3..].to_string();
        }
        if let Some(pos) = clean.find('/') {
            clean = clean[..pos].to_string();
        }
        if let Some(pos) = clean.find('@') {
            clean = clean[pos + 1..].to_string();
        }
        if let Some(pos) = clean.rfind(':') {
            let port_str = &clean[pos + 1..];
            if let Ok(p) = port_str.parse::<u16>() {
                return (clean[..pos].to_string(), Some(p));
            }
        }
        (clean, None)
    }

    pub fn connect(
        proto: Protocol,
        host: &str,
        port: u16,
        user: &str,
        pass: &str,
    ) -> Result<ClientConnection, String> {
        let profile = ServerProfile {
            id: String::new(),
            name: host.to_string(),
            host: host.to_string(),
            port,
            user: user.to_string(),
            password: Some(pass.to_string()),
            proto,
            default_remote_dir: None,
            default_local_dir: None,
            ssh_key_path: None,
            show_hidden: false,
            passive_mode: true,
            overwrite_policy: OverwritePolicy::Overwrite,
            allow_insecure_tls: false,
        };
        Self::connect_profile(&profile)
    }

    pub fn connect_profile(profile: &ServerProfile) -> Result<ClientConnection, String> {
        let (clean_host, override_port) = Self::sanitize_host(&profile.host);
        let actual_port = override_port.unwrap_or(profile.port);
        let pass = profile.password.as_deref().unwrap_or("");
        let ftp_mode = if profile.passive_mode {
            suppaftp::Mode::Passive
        } else {
            suppaftp::Mode::Active
        };

        match profile.proto {
            Protocol::Ftp => {
                let addr = format!("{}:{}", clean_host, actual_port);
                let stream = tcp_connect(&addr).map_err(|e| format!("FTP Bağlantı Hatası: {}", e))?;
                let mut ftp = FtpStream::connect_with_stream(stream).map_err(|e| format!("FTP Bağlantı Hatası: {}", e))?;
                ftp.login(profile.user.as_str(), pass).map_err(|e| format!("FTP Giriş Başarısız: {}", e))?;
                ftp.set_mode(ftp_mode);
                // Servers default to ASCII (TYPE A), which rewrites line endings
                // and corrupts binary files.
                ftp.transfer_type(suppaftp::types::FileType::Binary).map_err(|e| format!("FTP ikili moda geçilemedi: {}", e))?;
                Ok(ClientConnection::Ftp(ftp))
            }
            Protocol::Ftps => {
                let addr = format!("{}:{}", clean_host, actual_port);
                let stream = tcp_connect(&addr).map_err(|e| format!("FTPS Bağlantı Hatası: {}", e))?;
                let ftp = NativeTlsFtpStream::connect_with_stream(stream).map_err(|e| format!("FTPS Bağlantı Hatası: {}", e))?;
                let connector = native_tls::TlsConnector::builder()
                    .danger_accept_invalid_certs(profile.allow_insecure_tls)
                    .build()
                    .map_err(|e| format!("TLS Yapılandırma Hatası: {}", e))?;
                let mut ftps = ftp
                    .into_secure(NativeTlsConnector::from(connector), &clean_host)
                    .map_err(|e| {
                        if profile.allow_insecure_tls {
                            format!("TLS El Sıkışması Başarısız: {}", e)
                        } else {
                            format!(
                                "TLS El Sıkışması Başarısız: {} (Kendinden imzalı sertifika kullanıyorsanız sunucu ayarlarından TLS doğrulamasını esnetebilirsiniz.)",
                                e
                            )
                        }
                    })?;
                ftps.login(profile.user.as_str(), pass).map_err(|e| format!("FTPS Giriş Başarısız: {}", e))?;
                ftps.set_mode(ftp_mode);
                ftps.transfer_type(suppaftp::types::FileType::Binary).map_err(|e| format!("FTPS ikili moda geçilemedi: {}", e))?;
                Ok(ClientConnection::Ftps(ftps))
            }
            Protocol::Sftp => {
                let addr = format!("{}:{}", clean_host, actual_port);
                let tcp = tcp_connect(&addr).map_err(|e| format!("SSH/SFTP Bağlantı Hatası: {}", e))?;
                let mut sess = Session::new().map_err(|e| format!("SSH Oturumu Oluşturulamadı: {}", e))?;
                // libssh2 blocking calls (handshake, auth, transfers) time out too.
                sess.set_timeout((connect_timeout().as_millis() * 4) as u32);
                sess.set_tcp_stream(tcp);
                sess.handshake().map_err(|e| format!("SSH El Sıkışması Başarısız: {}", e))?;

                let key_raw = profile.ssh_key_path.as_deref().unwrap_or("").trim();
                if !key_raw.is_empty() {
                    let key_path = expand_tilde(key_raw);
                    if !key_path.exists() {
                        return Err(format!("SSH özel anahtar dosyası bulunamadı: {}", key_path.display()));
                    }
                    let passphrase = (!pass.is_empty()).then_some(pass);
                    sess.userauth_pubkey_file(&profile.user, None, &key_path, passphrase)
                        .map_err(|e| format!("SSH Anahtar Doğrulama Başarısız: {}", e))?;
                } else if pass.is_empty() && !tuning::SFTP_USE_AGENT.load(Ordering::Relaxed) {
                    return Err("Parola veya SSH anahtarı girilmedi (ssh-agent Ayarlar → SFTP'de kapalı).".to_string());
                } else if pass.is_empty() {
                    if let Err(agent_err) = sess.userauth_agent(&profile.user) {
                        return Err(format!(
                            "Parola veya SSH anahtarı girilmedi; ssh-agent doğrulaması da başarısız oldu: {}",
                            agent_err
                        ));
                    }
                } else {
                    sess.userauth_password(&profile.user, pass)
                        .map_err(|e| format!("SSH Kimlik Doğrulama Başarısız: {}", e))?;
                }

                if !sess.authenticated() {
                    return Err("Kimlik doğrulama reddedildi.".to_string());
                }

                let sftp = sess.sftp().map_err(|e| format!("SFTP Kanalı Açılamadı: {}", e))?;
                Ok(ClientConnection::Sftp { session: sess, sftp })
            }
        }
    }

    /// Cheap round trip that keeps idle sessions open (Pure-FTPd and many
    /// shared hosts drop the control connection after ~60 s) and tells
    /// whether the connection is still usable.
    pub fn keepalive(conn: &mut ClientConnection) -> Result<(), String> {
        match conn {
            ClientConnection::Ftp(ftp) => ftp.noop().map_err(|e| e.to_string()),
            ClientConnection::Ftps(ftps) => ftps.noop().map_err(|e| e.to_string()),
            ClientConnection::Sftp { sftp, .. } => sftp.stat(Path::new(".")).map(|_| ()).map_err(|e| e.to_string()),
        }
    }

    pub fn remote_file_exists(conn: &mut ClientConnection, remote_dir: &str, name: &str) -> bool {
        let full = if remote_dir == "/" {
            format!("/{}", name)
        } else {
            format!("{}/{}", remote_dir.trim_end_matches('/'), name)
        };
        match conn {
            ClientConnection::Sftp { sftp, .. } => sftp.stat(Path::new(&full)).is_ok(),
            ClientConnection::Ftp(_) | ClientConnection::Ftps(_) => {
                Self::list_directory(conn, remote_dir)
                    .map(|items| items.iter().any(|it| it.name == name))
                    .unwrap_or(false)
            }
        }
    }

    fn parse_ftp_list_lines(list_lines: Vec<String>, clean_path: &str) -> Vec<FileItem> {
        let mut items = Vec::new();
        for line in list_lines {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() < 9 {
                continue;
            }
            let perms = parts[0];
            let is_dir = perms.starts_with('d');
            let size = parts[4].parse::<u64>().unwrap_or(0);
            let name = parts[8..].join(" ");
            if name == "." || name == ".." {
                continue;
            }

            let full_path = if clean_path == "/" {
                format!("/{}", name)
            } else {
                format!("{}/{}", clean_path.trim_end_matches('/'), name)
            };

            items.push(FileItem {
                name,
                is_dir,
                size,
                modified_time: chrono::Utc::now().timestamp(),
                permissions: perms.to_string(),
                path: full_path,
            });
        }
        items
    }

    pub fn list_directory(conn: &mut ClientConnection, path: &str) -> Result<Vec<FileItem>, String> {
        let clean_path = if path.is_empty() { "/" } else { path };

        match conn {
            ClientConnection::Ftp(ftp) => {
                ftp.cwd(clean_path).map_err(|e| format!("FTP Dizin Hatası: {}", e))?;
                let list_lines = ftp.list(None).map_err(|e| format!("FTP Listeleme Hatası: {}", e))?;
                Ok(Self::parse_ftp_list_lines(list_lines, clean_path))
            }
            ClientConnection::Ftps(ftps) => {
                ftps.cwd(clean_path).map_err(|e| format!("FTPS Dizin Hatası: {}", e))?;
                let list_lines = ftps.list(None).map_err(|e| format!("FTPS Listeleme Hatası: {}", e))?;
                Ok(Self::parse_ftp_list_lines(list_lines, clean_path))
            }
            ClientConnection::Sftp { sftp, .. } => {
                let p = Path::new(clean_path);
                let dir_entries = sftp.readdir(p).map_err(|e| format!("SFTP Listeleme Hatası: {}", e))?;
                let mut items = Vec::new();

                for (path_buf, stat) in dir_entries {
                    let name = path_buf.file_name().unwrap_or_default().to_string_lossy().to_string();
                    if name == "." || name == ".." {
                        continue;
                    }
                    let is_dir = stat.is_dir();
                    let size = stat.size.unwrap_or(0);
                    let full_path = path_buf.to_string_lossy().to_string();

                    items.push(FileItem {
                        name,
                        is_dir,
                        size,
                        modified_time: stat.mtime.unwrap_or(0) as i64,
                        permissions: format!("{:o}", stat.perm.unwrap_or(0)),
                        path: full_path,
                    });
                }
                Ok(items)
            }
        }
    }

    pub fn create_directory(conn: &mut ClientConnection, current_dir: &str, folder_name: &str) -> Result<(), String> {
        match conn {
            ClientConnection::Ftp(ftp) => {
                let _ = ftp.cwd(current_dir);
                ftp.mkdir(folder_name).map_err(|e| format!("Klasör oluşturulamadı: {}", e))?;
                Ok(())
            }
            ClientConnection::Ftps(ftps) => {
                let _ = ftps.cwd(current_dir);
                ftps.mkdir(folder_name).map_err(|e| format!("Klasör oluşturulamadı: {}", e))?;
                Ok(())
            }
            ClientConnection::Sftp { sftp, .. } => {
                let full = if current_dir == "/" {
                    format!("/{}", folder_name)
                } else {
                    format!("{}/{}", current_dir.trim_end_matches('/'), folder_name)
                };
                sftp.mkdir(Path::new(&full), 0o755).map_err(|e| format!("Klasör oluşturulamadı: {}", e))?;
                Ok(())
            }
        }
    }

    pub fn delete_item(conn: &mut ClientConnection, full_path: &str, is_dir: bool) -> Result<(), String> {
        let parent = Path::new(full_path).parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_else(|| "/".into());
        let name = Path::new(full_path).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();

        match conn {
            ClientConnection::Ftp(ftp) => {
                let _ = ftp.cwd(&parent);
                if is_dir {
                    ftp.rmdir(&name).map_err(|e| format!("Klasör silinemedi: {}", e))?;
                } else {
                    ftp.rm(&name).map_err(|e| format!("Dosya silinemedi: {}", e))?;
                }
                Ok(())
            }
            ClientConnection::Ftps(ftps) => {
                let _ = ftps.cwd(&parent);
                if is_dir {
                    ftps.rmdir(&name).map_err(|e| format!("Klasör silinemedi: {}", e))?;
                } else {
                    ftps.rm(&name).map_err(|e| format!("Dosya silinemedi: {}", e))?;
                }
                Ok(())
            }
            ClientConnection::Sftp { sftp, .. } => {
                let p = Path::new(full_path);
                if is_dir {
                    sftp.rmdir(p).map_err(|e| format!("Klasör silinemedi: {}", e))?;
                } else {
                    sftp.unlink(p).map_err(|e| format!("Dosya silinemedi: {}", e))?;
                }
                Ok(())
            }
        }
    }

    pub fn rename_item(conn: &mut ClientConnection, old_path: &str, new_path: &str) -> Result<(), String> {
        let parent = Path::new(old_path).parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_else(|| "/".into());
        let old_name = Path::new(old_path).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let new_name = Path::new(new_path).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();

        match conn {
            ClientConnection::Ftp(ftp) => {
                let _ = ftp.cwd(&parent);
                ftp.rename(&old_name, &new_name).map_err(|e| format!("Yeniden adlandırılamadı: {}", e))?;
                Ok(())
            }
            ClientConnection::Ftps(ftps) => {
                let _ = ftps.cwd(&parent);
                ftps.rename(&old_name, &new_name).map_err(|e| format!("Yeniden adlandırılamadı: {}", e))?;
                Ok(())
            }
            ClientConnection::Sftp { sftp, .. } => {
                sftp.rename(Path::new(old_path), Path::new(new_path), None)
                    .map_err(|e| format!("Yeniden adlandırılamadı: {}", e))?;
                Ok(())
            }
        }
    }

    pub fn download_file(conn: &mut ClientConnection, remote_path: &str, local_path: &Path) -> Result<(), String> {
        let cancel = AtomicBool::new(false);
        Self::download_file_with_progress(conn, remote_path, local_path, 0, &cancel, |_, _| {})
            .map(|_| ())
            .map_err(|e| e.into_message())
    }

    pub fn download_file_with_progress<F>(
        conn: &mut ClientConnection,
        remote_path: &str,
        local_path: &Path,
        known_size: u64,
        cancel: &AtomicBool,
        mut on_progress: F,
    ) -> Result<u64, TransferError>
    where
        F: FnMut(u64, u64),
    {
        let parent = Path::new(remote_path).parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_else(|| "/".into());
        let name = Path::new(remote_path).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();

        match conn {
            ClientConnection::Ftp(ftp) => {
                let _ = ftp.cwd(&parent);
                let total_size = if known_size > 0 {
                    known_size
                } else {
                    ftp.size(&name).map(|s| s as u64).unwrap_or(0)
                };
                let mut local_file = std::fs::File::create(local_path)
                    .map_err(|e| TransferError::Message(format!("Yerel dosya oluşturulamadı: {}", e)))?;
                let mut stream = ftp
                    .retr_as_stream(&name)
                    .map_err(|e| TransferError::Message(format!("FTP İndirme Hatası: {}", e)))?;
                let res = copy_with_progress(&mut stream, &mut local_file, cancel, |done| {
                    on_progress(done, total_size);
                });
                drop(local_file);
                match res {
                    Ok(bytes) => {
                        ftp.finalize_retr_stream(stream)
                            .map_err(|e| TransferError::Message(format!("FTP İndirme Tamamlama Hatası: {}", e)))?;
                        Ok(bytes)
                    }
                    Err(e) => {
                        let _ = ftp.abort(stream);
                        let _ = std::fs::remove_file(local_path);
                        Err(e)
                    }
                }
            }
            ClientConnection::Ftps(ftps) => {
                let _ = ftps.cwd(&parent);
                let total_size = if known_size > 0 {
                    known_size
                } else {
                    ftps.size(&name).map(|s| s as u64).unwrap_or(0)
                };
                let mut local_file = std::fs::File::create(local_path)
                    .map_err(|e| TransferError::Message(format!("Yerel dosya oluşturulamadı: {}", e)))?;
                let mut stream = ftps
                    .retr_as_stream(&name)
                    .map_err(|e| TransferError::Message(format!("FTPS İndirme Hatası: {}", e)))?;
                let res = copy_with_progress(&mut stream, &mut local_file, cancel, |done| {
                    on_progress(done, total_size);
                });
                drop(local_file);
                match res {
                    Ok(bytes) => {
                        ftps.finalize_retr_stream(stream)
                            .map_err(|e| TransferError::Message(format!("FTPS İndirme Tamamlama Hatası: {}", e)))?;
                        Ok(bytes)
                    }
                    Err(e) => {
                        let _ = ftps.abort(stream);
                        let _ = std::fs::remove_file(local_path);
                        Err(e)
                    }
                }
            }
            ClientConnection::Sftp { sftp, .. } => {
                let mut remote_file = sftp
                    .open(Path::new(remote_path))
                    .map_err(|e| TransferError::Message(format!("SFTP dosya açılamadı: {}", e)))?;
                let total_size = remote_file
                    .stat()
                    .ok()
                    .and_then(|s| s.size)
                    .unwrap_or(known_size);
                let mut local_file = std::fs::File::create(local_path)
                    .map_err(|e| TransferError::Message(format!("Yerel dosya oluşturulamadı: {}", e)))?;
                let res = copy_with_progress(&mut remote_file, &mut local_file, cancel, |done| {
                    on_progress(done, total_size);
                });
                drop(local_file);
                if res.is_err() {
                    let _ = std::fs::remove_file(local_path);
                }
                res
            }
        }
    }

    pub fn upload_file(conn: &mut ClientConnection, local_path: &Path, remote_path: &str) -> Result<(), String> {
        let cancel = AtomicBool::new(false);
        Self::upload_file_with_progress(conn, local_path, remote_path, &cancel, |_, _| {})
            .map(|_| ())
            .map_err(|e| e.into_message())
    }

    pub fn upload_file_with_progress<F>(
        conn: &mut ClientConnection,
        local_path: &Path,
        remote_path: &str,
        cancel: &AtomicBool,
        mut on_progress: F,
    ) -> Result<u64, TransferError>
    where
        F: FnMut(u64, u64),
    {
        let parent = Path::new(remote_path).parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_else(|| "/".into());
        let name = Path::new(remote_path).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();

        match conn {
            ClientConnection::Ftp(ftp) => {
                let _ = ftp.cwd(&parent);
                let mut local_file = std::fs::File::open(local_path)
                    .map_err(|e| TransferError::Message(format!("Yerel dosya açılamadı: {}", e)))?;
                let total_size = local_file.metadata().map(|m| m.len()).unwrap_or(0);
                let mut stream = ftp
                    .put_with_stream(&name)
                    .map_err(|e| TransferError::Message(format!("FTP Yükleme Hatası: {}", e)))?;
                let res = copy_with_progress(&mut local_file, &mut stream, cancel, |done| {
                    on_progress(done, total_size);
                });
                match res {
                    Ok(bytes) => {
                        ftp.finalize_put_stream(stream)
                            .map_err(|e| TransferError::Message(format!("FTP Yükleme Tamamlama Hatası: {}", e)))?;
                        Ok(bytes)
                    }
                    Err(e) => {
                        let _ = ftp.abort(stream);
                        Err(e)
                    }
                }
            }
            ClientConnection::Ftps(ftps) => {
                let _ = ftps.cwd(&parent);
                let mut local_file = std::fs::File::open(local_path)
                    .map_err(|e| TransferError::Message(format!("Yerel dosya açılamadı: {}", e)))?;
                let total_size = local_file.metadata().map(|m| m.len()).unwrap_or(0);
                let mut stream = ftps
                    .put_with_stream(&name)
                    .map_err(|e| TransferError::Message(format!("FTPS Yükleme Hatası: {}", e)))?;
                let res = copy_with_progress(&mut local_file, &mut stream, cancel, |done| {
                    on_progress(done, total_size);
                });
                match res {
                    Ok(bytes) => {
                        ftps.finalize_put_stream(stream)
                            .map_err(|e| TransferError::Message(format!("FTPS Yükleme Tamamlama Hatası: {}", e)))?;
                        Ok(bytes)
                    }
                    Err(e) => {
                        let _ = ftps.abort(stream);
                        Err(e)
                    }
                }
            }
            ClientConnection::Sftp { sftp, .. } => {
                let mut local_file = std::fs::File::open(local_path)
                    .map_err(|e| TransferError::Message(format!("Yerel dosya açılamadı: {}", e)))?;
                let total_size = local_file.metadata().map(|m| m.len()).unwrap_or(0);
                let mode = tuning::SFTP_FILE_MODE.load(Ordering::Relaxed);
                let opened = if mode == 0 {
                    sftp.create(Path::new(remote_path))
                } else {
                    sftp.open_mode(
                        Path::new(remote_path),
                        ssh2::OpenFlags::WRITE | ssh2::OpenFlags::CREATE | ssh2::OpenFlags::TRUNCATE,
                        mode as i32,
                        ssh2::OpenType::File,
                    )
                };
                let mut remote_file = opened.map_err(|e| TransferError::Message(format!("SFTP uzak dosya oluşturulamadı: {}", e)))?;
                copy_with_progress(&mut local_file, &mut remote_file, cancel, |done| {
                    on_progress(done, total_size);
                })
            }
        }
    }
}
