//! API keys for local agents, kept in the operating system's credential store (macOS Keychain,
//! Secret Service on Linux, Windows Credential Manager). Never written to a file and never sent
//! back to the extension.

use crate::protocol::AgentId;
#[cfg(test)]
use std::collections::BTreeMap;
#[cfg(test)]
use std::sync::Mutex;

pub const KEYCHAIN_SERVICE: &str = "claymod-bridge";

pub const KEYCHAIN_HELP: &str = "Claymod couldn't use the system keychain. On Linux, install and unlock a Secret Service keyring (GNOME Keyring or KWallet). Or set the agent's API key variable in the environment Chrome starts with.";

#[derive(Debug)]
pub struct KeychainError;

pub trait KeyStore: Send + Sync {
    fn get(&self, agent: AgentId) -> Result<Option<String>, KeychainError>;
    fn set(&self, agent: AgentId, key: &str) -> Result<(), KeychainError>;
    /// True when a key was there.
    fn delete(&self, agent: AgentId) -> Result<bool, KeychainError>;
    /// False when no credential store is reachable (e.g. Linux without a secret service).
    fn available(&self) -> bool;
}

pub struct OsKeyStore;

impl OsKeyStore {
    fn entry(agent: &str) -> Result<keyring::Entry, KeychainError> {
        keyring::Entry::new(KEYCHAIN_SERVICE, agent).map_err(|_| KeychainError)
    }
}

impl KeyStore for OsKeyStore {
    fn get(&self, agent: AgentId) -> Result<Option<String>, KeychainError> {
        match Self::entry(agent.as_str())?.get_password() {
            Ok(key) => Ok(Some(key)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(_) => Err(KeychainError),
        }
    }

    fn set(&self, agent: AgentId, key: &str) -> Result<(), KeychainError> {
        Self::entry(agent.as_str())?.set_password(key).map_err(|_| KeychainError)
    }

    fn delete(&self, agent: AgentId) -> Result<bool, KeychainError> {
        match Self::entry(agent.as_str())?.delete_credential() {
            Ok(()) => Ok(true),
            Err(keyring::Error::NoEntry) => Ok(false),
            Err(_) => Err(KeychainError),
        }
    }

    fn available(&self) -> bool {
        Self::entry("availability-check")
            .is_ok_and(|entry| matches!(entry.get_password(), Ok(_) | Err(keyring::Error::NoEntry)))
    }
}

/// CLAYMOD_BRIDGE_NO_KEYCHAIN=1: never touch the keychain; API keys come only from environment
/// variables. For machines without a keyring, and for tests that must not read the real one.
pub struct EnvOnlyKeyStore;

impl KeyStore for EnvOnlyKeyStore {
    fn get(&self, _agent: AgentId) -> Result<Option<String>, KeychainError> {
        Ok(None)
    }
    fn set(&self, _agent: AgentId, _key: &str) -> Result<(), KeychainError> {
        Err(KeychainError)
    }
    fn delete(&self, _agent: AgentId) -> Result<bool, KeychainError> {
        Ok(false)
    }
    fn available(&self) -> bool {
        false
    }
}

/// For tests: the same contract, in memory.
#[cfg(test)]
#[derive(Default)]
pub struct MemoryKeyStore {
    keys: Mutex<BTreeMap<AgentId, String>>,
    pub broken: bool,
}

#[cfg(test)]
impl MemoryKeyStore {
    fn keys(&self) -> std::sync::MutexGuard<'_, BTreeMap<AgentId, String>> {
        self.keys.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

#[cfg(test)]
impl KeyStore for MemoryKeyStore {
    fn get(&self, agent: AgentId) -> Result<Option<String>, KeychainError> {
        if self.broken {
            return Err(KeychainError);
        }
        Ok(self.keys().get(&agent).cloned())
    }
    fn set(&self, agent: AgentId, key: &str) -> Result<(), KeychainError> {
        self.keys().insert(agent, key.to_string());
        Ok(())
    }
    fn delete(&self, agent: AgentId) -> Result<bool, KeychainError> {
        Ok(self.keys().remove(&agent).is_some())
    }
    fn available(&self) -> bool {
        !self.broken
    }
}
