//! Application-owned OpenAI entry, isolated from document, preferences and recovery credentials.

use craft_ai_images::SecretString;

pub struct Credentials {
    memory: Option<SecretString>,
    blocked: bool,
    backend: std::sync::Arc<dyn CredentialBackend>,
}

/// Secret store boundary; fixtures never access the real OS credential store.
pub trait CredentialBackend: Send + Sync {
    fn read(&self) -> Result<Option<SecretString>, String>;
    fn write(&self, value: &SecretString) -> Result<(), String>;
    fn remove(&self) -> Result<(), String>;
}

struct OsBackend;

impl Default for Credentials {
    fn default() -> Self {
        Self::with_backend(std::sync::Arc::new(OsBackend))
    }
}

impl Credentials {
    pub fn with_backend(backend: std::sync::Arc<dyn CredentialBackend>) -> Self {
        Self { memory: None, blocked: false, backend }
    }

    pub fn status(&self) -> &'static str {
        if self.blocked {
            "No API key configured in this session"
        } else if self.memory.is_some() {
            "An API key is available in this session"
        } else {
            "API key not checked; a saved system credential is read only for an explicit request"
        }
    }

    pub fn set(&mut self, value: SecretString, remember: bool) -> Result<&'static str, String> {
        if value.is_empty() || value.expose().len() > 1024 || value.expose().chars().any(char::is_control) {
            return Err("The API key is empty or invalid".into());
        }
        self.memory = Some(value);
        self.blocked = false;
        if remember {
            if let Some(secret) = &self.memory {
                if self.backend.write(secret).is_ok() {
                    return Ok("API key saved in the system credential store");
                }
            }
            return Ok("The system credential store is unavailable; the API key is kept only in memory for this session");
        }
        Ok("API key kept only in memory for this session")
    }

    /// Called only for an explicit connection check or generation, never at startup.
    pub fn key(&mut self) -> Result<SecretString, String> {
        if self.blocked {
            return Err("Configure an OpenAI API key first".into());
        }
        if let Some(key) = &self.memory {
            return Ok(key.clone());
        }
        if let Ok(Some(value)) = self.backend.read() {
            if !value.is_empty() && value.expose().len() <= 1024 && !value.expose().chars().any(char::is_control) {
                self.memory = Some(value.clone());
                return Ok(value);
            }
        }
        Err("Configure an OpenAI API key first".into())
    }

    pub fn clear(&mut self) -> Result<(), String> {
        self.memory = None;
        self.blocked = true;
        self.backend
            .remove()
            .map_err(|_| "The key was cleared from memory, but the saved key could not be deleted; a saved system credential may remain")?;
        Ok(())
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl CredentialBackend for OsBackend {
    fn read(&self) -> Result<Option<SecretString>, String> {
        match entry().map_err(|_| "Credential store unavailable")?.get_secret() {
            Ok(bytes) => String::from_utf8(bytes).map(|v| Some(SecretString::new(v))).map_err(|_| "Invalid saved credential".into()),
            Err(keyring_core::Error::NoEntry) => Ok(None),
            Err(_) => Err("Credential store unavailable".into()),
        }
    }
    fn write(&self, value: &SecretString) -> Result<(), String> {
        entry().map_err(|_| "Credential store unavailable")?.set_secret(value.expose().as_bytes()).map_err(|_| "Credential store unavailable".into())
    }
    fn remove(&self) -> Result<(), String> {
        match entry().map_err(|_| "Credential store unavailable")?.delete_credential() {
            Ok(()) | Err(keyring_core::Error::NoEntry) => Ok(()),
            Err(_) => Err("Credential store unavailable".into()),
        }
    }
}

#[cfg(target_arch = "wasm32")]
impl CredentialBackend for OsBackend {
    fn read(&self) -> Result<Option<SecretString>, String> {
        Ok(None)
    }
    fn write(&self, _: &SecretString) -> Result<(), String> {
        Err("No secure credential store".into())
    }
    fn remove(&self) -> Result<(), String> {
        Ok(())
    }
}
#[cfg(not(target_arch = "wasm32"))]
fn entry() -> Result<keyring_core::Entry, keyring_core::Error> {
    let store = store()?;
    store.build("vectorcraft.ai.openai", "api-key", None)
}

#[cfg(not(target_arch = "wasm32"))]
fn store() -> Result<std::sync::Arc<keyring_core::CredentialStore>, keyring_core::Error> {
    #[cfg(windows)]
    {
        Ok(windows_native_keyring_store::Store::new()?)
    }
    #[cfg(target_os = "macos")]
    {
        Ok(apple_native_keyring_store::keychain::Store::new()?)
    }
    #[cfg(all(unix, not(any(target_os = "macos", target_os = "ios", target_os = "android"))))]
    {
        Ok(zbus_secret_service_keyring_store::Store::new()?)
    }
    #[cfg(not(any(windows, target_os = "macos", all(unix, not(any(target_os = "macos", target_os = "ios", target_os = "android"))))))]
    {
        Err(keyring_core::Error::NoDefaultStore)
    }
}
