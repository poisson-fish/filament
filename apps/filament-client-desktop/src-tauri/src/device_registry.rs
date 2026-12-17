//! Native-only account-to-device bindings for packaged clients.
//!
//! The registry binds public ULIDs, enrollment and the exact certified identity.
//! Webview input must never select which encrypted store or device identity is
//! opened. One bounded, versioned record is therefore kept under fixed
//! platform-credential identifiers.

use filament_core::{DeviceId, UserId};
use filament_e2ee::DeviceCredentialPin;
use filament_protocol::MAX_ROOT_IDENTITY_ROTATIONS;
use keyring::Entry;
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

const DEVICE_REGISTRY_SERVICE: &str = "com.filament.desktop.device-registry";
const DEVICE_REGISTRY_ACCOUNT: &str = "account-device-bindings-v1";
const DEVICE_REGISTRY_VERSION: u8 = 3;
const MAX_DEVICE_REGISTRY_ACCOUNTS: usize = 16;
const MAX_DEVICE_REGISTRY_BYTES: usize = 2 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DeviceRegistryError {
    Unavailable,
    Rejected,
}

/// Only a newly allocated native binding may publish its first certificate.
/// A missing `SQLCipher` store or an empty remote directory cannot reset this.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Enrollment {
    Pending,
    Publishing(DeviceCredentialPin),
    // An older registry has a floor but no fingerprint. It may never republish.
    Legacy(u64),
    Active(u64, DeviceCredentialPin),
    // Written before sending the signed request. The predecessor cannot resume.
    Rotating(u64, DeviceCredentialPin),
    Retired(u64),
}

impl Enrollment {
    fn valid(self) -> bool {
        let max = MAX_ROOT_IDENTITY_ROTATIONS as u64;
        match self {
            Self::Pending | Self::Publishing(_) => true,
            Self::Legacy(n) | Self::Active(n, _) => n <= max,
            Self::Rotating(n, _) | Self::Retired(n) => (1..=max).contains(&n),
        }
    }

    fn allows(self, next: Self) -> bool {
        if !next.valid() {
            return false;
        }
        match (self, next) {
            (Self::Pending, Self::Publishing(_)) | (Self::Publishing(_), Self::Retired(_)) => true,
            (Self::Publishing(pin), Self::Active(0, other)) => pin == other,
            (Self::Legacy(floor), Self::Active(n, _)) => n >= floor,
            (Self::Legacy(floor), Self::Rotating(n, _)) => n > floor,
            (Self::Active(n, pin), Self::Rotating(m, other)) => {
                n.checked_add(1) == Some(m) && pin != other
            }
            (Self::Rotating(n, pin), Self::Active(m, other)) => n == m && pin == other,
            (Self::Legacy(n) | Self::Active(n, _) | Self::Rotating(n, _), Self::Retired(m)) => {
                m > n
            }
            _ => false,
        }
    }
}

pub(crate) trait DeviceRegistry: Send + Sync + 'static {
    fn load(&self) -> Result<DeviceRegistryRecord, DeviceRegistryError>;
    fn save(&self, registry: &DeviceRegistryRecord) -> Result<(), DeviceRegistryError>;

    fn binding_for(&self, user_id: UserId) -> Result<Option<DeviceBinding>, DeviceRegistryError> {
        Ok(self
            .load()?
            .bindings
            .into_iter()
            .find(|binding| binding.user_id == user_id))
    }

    fn bind(&self, user_id: UserId, device_id: DeviceId) -> Result<(), DeviceRegistryError> {
        let mut registry = self.load()?;
        if let Some(existing) = registry
            .bindings
            .iter()
            .find(|binding| binding.user_id == user_id)
        {
            return if existing.device_id == device_id {
                Ok(())
            } else {
                Err(DeviceRegistryError::Rejected)
            };
        }
        if registry.bindings.len() >= MAX_DEVICE_REGISTRY_ACCOUNTS
            || registry
                .bindings
                .iter()
                .any(|binding| binding.device_id == device_id)
        {
            return Err(DeviceRegistryError::Rejected);
        }
        registry.bindings.push(DeviceBinding {
            user_id,
            device_id,
            enrollment: Enrollment::Pending,
        });
        registry
            .bindings
            .sort_by_key(|binding| binding.user_id.to_string());
        self.save(&registry)
    }

    fn transition(
        &self,
        user_id: UserId,
        device_id: DeviceId,
        expected: Enrollment,
        next: Enrollment,
    ) -> Result<(), DeviceRegistryError> {
        let mut registry = self.load()?;
        let binding = registry
            .bindings
            .iter_mut()
            .find(|binding| binding.user_id == user_id && binding.device_id == device_id)
            .ok_or(DeviceRegistryError::Rejected)?;
        if binding.enrollment != expected {
            return Err(DeviceRegistryError::Rejected);
        }
        if expected == next {
            return Ok(());
        }
        if !expected.allows(next) {
            return Err(DeviceRegistryError::Rejected);
        }
        binding.enrollment = next;
        self.save(&registry)
    }
}

pub(crate) struct OsDeviceRegistry;

impl core::fmt::Debug for OsDeviceRegistry {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.write_str("OsDeviceRegistry(<credential metadata redacted>)")
    }
}

#[derive(Clone, Default)]
pub(crate) struct DeviceRegistryRecord {
    bindings: Vec<DeviceBinding>,
}

#[derive(Clone, Copy)]
pub(crate) struct DeviceBinding {
    user_id: UserId,
    pub(crate) device_id: DeviceId,
    pub(crate) enrollment: Enrollment,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct DeviceRegistryWire<T> {
    version: u8,
    bindings: Vec<T>,
}

// Compact tuples keep all sixteen full SHA-256 pins inside the original 2 KiB.
type BindingWire = (String, String, Enrollment);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct V1Binding {
    user_id: String,
    device_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct V2Binding {
    user_id: String,
    device_id: String,
    enrollment: V2Enrollment,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum V2Enrollment {
    Pending,
    Confirmed(u64),
}

fn registry_entry() -> Result<Entry, DeviceRegistryError> {
    Entry::new(DEVICE_REGISTRY_SERVICE, DEVICE_REGISTRY_ACCOUNT)
        .map_err(|_| DeviceRegistryError::Unavailable)
}

impl DeviceRegistry for OsDeviceRegistry {
    fn load(&self) -> Result<DeviceRegistryRecord, DeviceRegistryError> {
        let encoded = match registry_entry()?.get_secret() {
            Ok(encoded) => Zeroizing::new(encoded),
            Err(keyring::Error::NoEntry) => return Ok(DeviceRegistryRecord::default()),
            Err(_) => return Err(DeviceRegistryError::Unavailable),
        };
        decode_registry(&encoded)
    }

    fn save(&self, registry: &DeviceRegistryRecord) -> Result<(), DeviceRegistryError> {
        let encoded = encode_registry(registry)?;
        registry_entry()?
            .set_secret(&encoded)
            .map_err(|_| DeviceRegistryError::Unavailable)
    }
}

fn encode_registry(
    registry: &DeviceRegistryRecord,
) -> Result<Zeroizing<Vec<u8>>, DeviceRegistryError> {
    let wire = DeviceRegistryWire {
        version: DEVICE_REGISTRY_VERSION,
        bindings: registry
            .bindings
            .iter()
            .map(|binding| {
                (
                    binding.user_id.to_string(),
                    binding.device_id.to_string(),
                    binding.enrollment,
                )
            })
            .collect(),
    };
    let encoded =
        Zeroizing::new(serde_json::to_vec(&wire).map_err(|_| DeviceRegistryError::Unavailable)?);
    if encoded.is_empty() || encoded.len() > MAX_DEVICE_REGISTRY_BYTES {
        return Err(DeviceRegistryError::Rejected);
    }
    Ok(encoded)
}

fn decode_registry(encoded: &[u8]) -> Result<DeviceRegistryRecord, DeviceRegistryError> {
    #[derive(Deserialize)]
    struct Header {
        version: u8,
    }
    fn parse<T: serde::de::DeserializeOwned>(
        encoded: &[u8],
    ) -> Result<Vec<T>, DeviceRegistryError> {
        let wire: DeviceRegistryWire<T> =
            serde_json::from_slice(encoded).map_err(|_| DeviceRegistryError::Rejected)?;
        if wire.bindings.len() > MAX_DEVICE_REGISTRY_ACCOUNTS {
            return Err(DeviceRegistryError::Rejected);
        }
        Ok(wire.bindings)
    }

    if encoded.is_empty() || encoded.len() > MAX_DEVICE_REGISTRY_BYTES {
        return Err(DeviceRegistryError::Rejected);
    }
    let header: Header =
        serde_json::from_slice(encoded).map_err(|_| DeviceRegistryError::Rejected)?;
    let wire: Vec<BindingWire> = match header.version {
        1 => parse::<V1Binding>(encoded)?
            .into_iter()
            .map(|b| (b.user_id, b.device_id, Enrollment::Legacy(0)))
            .collect(),
        2 => parse::<V2Binding>(encoded)?
            .into_iter()
            .map(|b| {
                (
                    b.user_id,
                    b.device_id,
                    match b.enrollment {
                        V2Enrollment::Pending => Enrollment::Pending,
                        V2Enrollment::Confirmed(n) => Enrollment::Legacy(n),
                    },
                )
            })
            .collect(),
        DEVICE_REGISTRY_VERSION => parse(encoded)?,
        _ => return Err(DeviceRegistryError::Rejected),
    };
    let mut bindings = Vec::with_capacity(wire.len());
    for (user, device, enrollment) in wire {
        let user_id = UserId::try_from(user.clone()).map_err(|_| DeviceRegistryError::Rejected)?;
        let device_id =
            DeviceId::try_from(device.clone()).map_err(|_| DeviceRegistryError::Rejected)?;
        if !enrollment.valid()
            || user_id.to_string() != user
            || device_id.to_string() != device
            || bindings.iter().any(|existing: &DeviceBinding| {
                existing.user_id == user_id || existing.device_id == device_id
            })
        {
            return Err(DeviceRegistryError::Rejected);
        }
        bindings.push(DeviceBinding {
            user_id,
            device_id,
            enrollment,
        });
    }
    Ok(DeviceRegistryRecord { bindings })
}

#[cfg(test)]
mod tests {
    use super::*;

    use serde_json::json;

    fn pin() -> DeviceCredentialPin {
        filament_e2ee::MlsDevice::generate(
            UserId::new(),
            DeviceId::new(),
            &filament_e2ee::RootIdentityKey::generate(),
        )
        .unwrap()
        .credential_pin()
    }

    #[test]
    fn migration_preserves_floors_and_only_explicit_pending_enrollment() {
        let user = UserId::new();
        let device = DeviceId::new();
        for (version, value, expected) in [
            (1, None, Enrollment::Legacy(0)),
            (2, Some(json!("pending")), Enrollment::Pending),
            (2, Some(json!({"confirmed":4})), Enrollment::Legacy(4)),
        ] {
            let mut entry = json!({"user_id":user.to_string(), "device_id":device.to_string()});
            if let Some(value) = value {
                entry["enrollment"] = value;
            }
            let encoded =
                serde_json::to_vec(&json!({"version":version,"bindings":[entry]})).unwrap();
            let record = decode_registry(&encoded).unwrap();
            let decoded = decode_registry(&encode_registry(&record).unwrap()).unwrap();
            let binding = &decoded.bindings[0];
            assert_eq!(binding.user_id, user);
            assert_eq!(binding.device_id, device);
            assert!(binding.enrollment == expected);
        }
    }

    #[test]
    fn registry_rejects_ambiguous_invalid_and_oversized_records() {
        let user = UserId::new().to_string();
        let device = DeviceId::new().to_string();
        let entry = json!([user, device, "pending"]);
        let old = json!({"user_id":user, "device_id":device});
        for wire in [
            json!({"version":4,"bindings":[]}),
            json!({"version":1,"bindings":[],"credential_account":"attacker-selected"}),
            json!({"version":1,"bindings":[{"user_id":user,"device_id":device,"enrollment":"pending"}]}),
            json!({"version":2,"bindings":[old]}),
            json!({"version":2,"bindings":[{"user_id":user,"device_id":device,"enrollment":{"confirmed":101}}]}),
            json!({"version":3,"bindings":[entry,[user,DeviceId::new().to_string(),"pending"]]}),
            json!({"version":3,"bindings":[entry,[UserId::new().to_string(),device,"pending"]]}),
            json!({"version":3,"bindings":[["01arz3ndektsv4rrffq69g5fav",device,"pending"]]}),
            json!({"version":3,"bindings":[[user,device,{"confirmed":1}]]}),
            json!({"version":3,"bindings":[[user,device,{"active":[0,"short"]}]]}),
            json!({"version":3,"bindings":[[user,device,{"rotating":[0,pin()]}]]}),
            json!({"version":3,"bindings":[[user,device,{"retired":0}]]}),
            json!({"version":3,"bindings":[[user,device,{"legacy":101}]]}),
        ] {
            assert_eq!(
                decode_registry(&serde_json::to_vec(&wire).unwrap()).map(|_| ()),
                Err(DeviceRegistryError::Rejected)
            );
        }
        assert!(decode_registry(&vec![b'A'; MAX_DEVICE_REGISTRY_BYTES + 1]).is_err());
    }

    #[test]
    fn every_binding_fits_the_original_limit_at_the_maximum_rotation_floor() {
        let enrollment = Enrollment::Rotating(MAX_ROOT_IDENTITY_ROTATIONS as u64, pin());
        let record = DeviceRegistryRecord {
            bindings: (0..MAX_DEVICE_REGISTRY_ACCOUNTS)
                .map(|_| DeviceBinding {
                    user_id: UserId::new(),
                    device_id: DeviceId::new(),
                    enrollment,
                })
                .collect(),
        };
        let encoded = encode_registry(&record).unwrap();
        let decoded = decode_registry(&encoded).unwrap();
        assert_eq!(decoded.bindings.len(), MAX_DEVICE_REGISTRY_ACCOUNTS);
        assert!(decoded
            .bindings
            .iter()
            .all(|binding| binding.enrollment == enrollment));
    }

    #[test]
    fn enrollment_forbids_skips_downgrades_and_swapping_a_pinned_candidate() {
        let original = pin();
        let other = pin();
        assert!(!Enrollment::Pending.allows(Enrollment::Active(0, original)));
        assert!(!Enrollment::Publishing(original).allows(Enrollment::Active(0, other)));
        assert!(!Enrollment::Legacy(1).allows(Enrollment::Active(0, original)));
        assert!(!Enrollment::Legacy(0).allows(Enrollment::Publishing(original)));
        assert!(!Enrollment::Active(0, original).allows(Enrollment::Active(0, other)));
        assert!(!Enrollment::Active(0, original).allows(Enrollment::Rotating(2, other)));
        assert!(!Enrollment::Rotating(1, other).allows(Enrollment::Active(1, original)));
        assert!(!Enrollment::Retired(1).allows(Enrollment::Active(2, other)));
    }

    #[test]
    fn os_registry_debug_redacts_fixed_credential_identifiers() {
        assert_eq!(
            format!("{OsDeviceRegistry:?}"),
            "OsDeviceRegistry(<credential metadata redacted>)"
        );
    }
}
