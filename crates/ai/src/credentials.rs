//! Account-local connection storage, separate from portable document workspaces.
//! Windows seals records with current-user DPAPI; Unix uses owner-only files.
use crate::auth::{Credentials, Identity};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Model {
    pub slug: String,
    pub display_name: String,
}
pub fn models(value: &serde_json::Value) -> Result<Vec<Model>, String> {
    let array = value["models"]
        .as_array()
        .filter(|a| a.len() <= 3000)
        .ok_or("OpenAI returned an invalid account model catalog.")?;
    let mut models = vec![];
    let mut seen = std::collections::HashSet::new();
    for m in array.iter().filter(|m| m["visibility"] == "list") {
        let slug = m["slug"]
            .as_str()
            .filter(|s| {
                !s.is_empty()
                    && s.len() <= 128
                    && s.chars()
                        .all(|c| c.is_ascii_alphanumeric() || "._:-".contains(c))
            })
            .ok_or("OpenAI returned an invalid model identifier.")?;
        let name = m["display_name"]
            .as_str()
            .filter(|s| !s.is_empty() && s.len() <= 200)
            .ok_or("OpenAI returned an invalid model label.")?;
        if seen.insert(slug) {
            models.push(Model {
                slug: slug.into(),
                display_name: name.into(),
            });
        }
    }
    if models.is_empty() {
        return Err(
            "This account has no models available for display. Check its ChatGPT plan permissions."
                .into(),
        );
    }
    Ok(models)
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Account {
    pub id: String,
    pub identity: Identity,
    pub credentials: Option<Credentials>,
    pub models: Vec<Model>,
    pub welcome_seen: bool,
}
impl Account {
    pub fn label(&self) -> String {
        format!(
            "{} · connection {}",
            if self.identity.email.is_empty() {
                "ChatGPT account"
            } else {
                &self.identity.email
            },
            &self.id[..8.min(self.id.len())]
        )
    }
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct State {
    pub version: u32,
    pub host_id: String,
    pub accounts: Vec<Account>,
    pub active: Option<String>,
}
impl State {
    pub fn active(&self) -> Option<&Account> {
        self.active
            .as_ref()
            .and_then(|id| self.accounts.iter().find(|a| &a.id == id))
    }
    pub fn install(&mut self, credentials: Credentials) -> Result<String, String> {
        credentials.validate()?;
        if self.accounts.iter().any(|a| {
            a.identity.client_id == credentials.identity.client_id
                && (a.identity.subject != credentials.identity.subject
                    || a.identity.issuer != credentials.identity.issuer)
        }) {
            return Err(
                "A client registration cannot change its verified account identity.".into(),
            );
        }
        let id = crate::hash(
            format!(
                "{}\n{}\n{}",
                credentials.identity.issuer,
                credentials.identity.subject,
                credentials.identity.client_id
            )
            .as_bytes(),
        );
        if let Some(a) = self.accounts.iter_mut().find(|a| a.id == id) {
            a.identity = credentials.identity.clone();
            a.credentials = Some(credentials);
            a.models.clear();
        } else {
            if self.accounts.len() >= 20 {
                return Err("The saved account limit was reached.".into());
            }
            self.accounts.push(Account {
                id: id.clone(),
                identity: credentials.identity.clone(),
                credentials: Some(credentials),
                models: vec![],
                welcome_seen: false,
            });
        }
        self.active = Some(id.clone());
        Ok(id)
    }
    fn validate(&self) -> Result<(), String> {
        if self.version != 1
            || self.host_id.len() != 45
            || !self.host_id.starts_with("urn:uuid:")
            || self.accounts.len() > 20
        {
            return Err("Unsupported or invalid ChatGPT connection data.".into());
        }
        let mut ids = std::collections::HashSet::new();
        for a in &self.accounts {
            let id = crate::hash(
                format!(
                    "{}\n{}\n{}",
                    a.identity.issuer, a.identity.subject, a.identity.client_id
                )
                .as_bytes(),
            );
            if a.id != id || !ids.insert(&a.id) || a.models.len() > 3000 {
                return Err("Inconsistent ChatGPT account registration.".into());
            }
            if let Some(c) = &a.credentials {
                c.validate()?;
                if c.identity.client_id != a.identity.client_id
                    || c.identity.subject != a.identity.subject
                    || c.identity.issuer != a.identity.issuer
                {
                    return Err("Inconsistent account credentials.".into());
                }
            }
        }
        if self.active.as_ref().is_some_and(|id| !ids.contains(id)) {
            return Err("The active ChatGPT account is missing.".into());
        }
        Ok(())
    }
}
#[derive(Clone)]
pub struct Store {
    root: PathBuf,
}
pub struct Lease {
    pub state: State,
    _lock: File,
    root: PathBuf,
}
impl Store {
    pub fn default_location() -> Result<Self, String> {
        let base = directories::BaseDirs::new()
            .ok_or("No account-local connection directory is available.")?;
        Ok(Self::under(
            base.data_local_dir().join("ComplyPH-Connections"),
        ))
    }
    pub fn under(root: PathBuf) -> Self {
        Self { root }
    }
    pub fn lock(&self) -> Result<Lease, String> {
        complyph_paths::secure_directory(&self.root)
            .map_err(|_| "The ChatGPT connection directory could not be protected.")?;
        let lockpath = self.root.join("connection.lock");
        reject_link(&lockpath)?;
        let mut options = OpenOptions::new();
        options.read(true).write(true).create(true).truncate(false);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let lock = options
            .open(&lockpath)
            .map_err(|_| "The connection lock could not be opened.")?;
        lock.try_lock().map_err(
            |_| "Another ComplyPH window is using this connection. Finish that action first.",
        )?;
        let path = self.root.join("connections.bin");
        reject_link(&path)?;
        let state = if path.exists() {
            let mut bytes = vec![];
            File::open(&path)
                .map_err(|_| "The protected connection data could not be opened.")?
                .take(256 * 1024 + 1)
                .read_to_end(&mut bytes)
                .map_err(|_| "Connection data could not be read.")?;
            if bytes.len() > 256 * 1024 {
                return Err("The connection data exceeded its limit.".into());
            }
            let plain = unseal(&bytes)?;
            serde_json::from_slice::<State>(&plain)
                .map_err(|_| "The protected connection data is invalid.")?
        } else {
            State {
                version: 1,
                host_id: crate::host_id()?,
                accounts: vec![],
                active: None,
            }
        };
        state.validate()?;
        let lease = Lease {
            state,
            _lock: lock,
            root: self.root.clone(),
        };
        if !path.exists() {
            lease.save()?;
        }
        Ok(lease)
    }
}
fn reject_link(path: &Path) -> Result<(), String> {
    if let Ok(m) = fs::symlink_metadata(path)
        && (m.file_type().is_symlink() || !m.is_file())
    {
        return Err("Connection storage cannot use a link or non-file entry.".into());
    }
    Ok(())
}
impl Lease {
    pub fn save(&self) -> Result<(), String> {
        self.state.validate()?;
        let plain = serde_json::to_vec(&self.state)
            .map_err(|_| "The connection data could not be encoded.")?;
        if plain.len() > 192 * 1024 {
            return Err("The connection data exceeded its local limit.".into());
        }
        let bytes = seal(&plain)?;
        let target = self.root.join("connections.bin");
        reject_link(&target)?;
        let mut temp = tempfile::NamedTempFile::new_in(&self.root)
            .map_err(|_| "Protected connection storage could not be prepared.")?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            temp.as_file()
                .set_permissions(fs::Permissions::from_mode(0o600))
                .map_err(|_| "Connection file protection failed.")?;
        }
        temp.write_all(&bytes)
            .and_then(|_| temp.as_file().sync_all())
            .map_err(|_| "The protected connection data could not be written.")?;
        temp.persist(&target)
            .map_err(|_| "The protected connection update could not be committed.")?;
        Ok(())
    }
}
#[cfg(not(windows))]
fn seal(bytes: &[u8]) -> Result<Vec<u8>, String> {
    Ok([b"CPHAI1-LOCAL\0".as_slice(), bytes].concat())
}
#[cfg(not(windows))]
fn unseal(bytes: &[u8]) -> Result<Vec<u8>, String> {
    bytes
        .strip_prefix(b"CPHAI1-LOCAL\0")
        .map(|b| b.to_vec())
        .ok_or("The connection data format is unsupported.".into())
}
#[cfg(windows)]
fn seal(bytes: &[u8]) -> Result<Vec<u8>, String> {
    crypt(bytes, false)
}
#[cfg(windows)]
fn unseal(bytes: &[u8]) -> Result<Vec<u8>, String> {
    crypt(
        bytes
            .strip_prefix(b"CPHAI1-DPAPI\0")
            .ok_or("The Windows connection data is not protected.")?,
        true,
    )
}
#[cfg(windows)]
fn crypt(bytes: &[u8], decrypt: bool) -> Result<Vec<u8>, String> {
    use windows_sys::Win32::{Foundation::LocalFree, Security::Cryptography::*};
    let input = CRYPT_INTEGER_BLOB {
        cbData: bytes.len() as u32,
        pbData: bytes.as_ptr().cast_mut(),
    };
    let mut output: CRYPT_INTEGER_BLOB = unsafe { std::mem::zeroed() };
    // SAFETY: live bounded input; DPAPI owns output and it is freed on every path.
    let ok = unsafe {
        if decrypt {
            CryptUnprotectData(
                &input,
                std::ptr::null_mut(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        } else {
            CryptProtectData(
                &input,
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        }
    };
    if ok == 0 {
        return Err("Windows could not unlock this account-local connection. Sign in on this computer using its owning Windows account.".into());
    }
    let data =
        unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize) }.to_vec();
    unsafe {
        LocalFree(output.pbData.cast());
    }
    Ok(if decrypt {
        data
    } else {
        [b"CPHAI1-DPAPI\0".as_slice(), data.as_slice()].concat()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn host_identity_survives_signout_and_concurrent_changes_are_refused() {
        let t = tempfile::tempdir().unwrap();
        let store = Store::under(t.path().join("connections"));
        let lease = store.lock().unwrap();
        let host = lease.state.host_id.clone();
        assert!(store.lock().is_err());
        lease.save().unwrap();
        drop(lease);
        assert_eq!(store.lock().unwrap().state.host_id, host);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(t.path().join("connections/connections.bin"))
                    .unwrap()
                    .permissions()
                    .mode()
                    & 0o777,
                0o600
            );
        }
    }
    #[cfg(unix)]
    #[test]
    fn linked_connection_root_does_not_read_write_or_chmod_its_target() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let temp = tempfile::tempdir().unwrap();
        let target = temp.path().join("unrelated");
        fs::create_dir(&target).unwrap();
        fs::set_permissions(&target, fs::Permissions::from_mode(0o755)).unwrap();
        let link = temp.path().join("connections");
        symlink(&target, &link).unwrap();
        assert!(Store::under(link).lock().is_err());
        assert_eq!(
            fs::metadata(&target).unwrap().permissions().mode() & 0o777,
            0o755
        );
        assert_eq!(fs::read_dir(&target).unwrap().count(), 0);
    }
    #[test]
    fn model_choices_use_account_order_and_reject_hidden_or_invalid_entries() {
        let models=models(&serde_json::json!({"models":[{"slug":"fixture-b","display_name":"B","visibility":"list"},{"slug":"hidden","display_name":"Hidden","visibility":"hidden"},{"slug":"fixture-a","display_name":"A","visibility":"list"}]})).unwrap();
        assert_eq!(
            models.iter().map(|m| m.slug.as_str()).collect::<Vec<_>>(),
            vec!["fixture-b", "fixture-a"]
        );
    }
}
