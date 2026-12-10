use astrolabe_protocol::HarnessKind;
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SessionKey {
    pub harness: HarnessKind,
    pub session_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LeaseHolder {
    RelayRpc { pid: u32 },
    Terminal { terminal_id: String },
}

#[derive(Debug, Default)]
pub struct LeaseTable {
    leases: HashMap<SessionKey, LeaseHolder>,
}

impl LeaseTable {
    pub fn acquire(&mut self, key: SessionKey, holder: LeaseHolder) -> Result<(), LeaseHolder> {
        if let Some(existing) = self.leases.get(&key) {
            if existing == &holder {
                return Ok(());
            }
            return Err(existing.clone());
        }
        self.leases.insert(key, holder);
        Ok(())
    }

    pub fn release(&mut self, key: &SessionKey) -> Option<LeaseHolder> {
        self.leases.remove(key)
    }

    pub fn holder(&self, key: &SessionKey) -> Option<&LeaseHolder> {
        self.leases.get(key)
    }

    pub fn len(&self) -> usize {
        self.leases.len()
    }

    pub fn is_empty(&self) -> bool {
        self.leases.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_exclusive_lease_and_allows_handoff() {
        let mut table = LeaseTable::default();
        let key = SessionKey {
            harness: HarnessKind::Pi,
            session_id: "ses_1".into(),
        };
        assert!(table.acquire(key.clone(), LeaseHolder::RelayRpc { pid: 100 }).is_ok());
        assert_eq!(
            table.acquire(key.clone(), LeaseHolder::Terminal { terminal_id: "t1".into() }),
            Err(LeaseHolder::RelayRpc { pid: 100 })
        );
        table.release(&key);
        assert!(table.acquire(key, LeaseHolder::Terminal { terminal_id: "t1".into() }).is_ok());
    }
}
