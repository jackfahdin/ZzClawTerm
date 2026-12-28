use std::collections::{HashMap, HashSet};

use super::report::{ImportCommitSummary, ImportOutcome, ImportOutcomeResult, ImportOutcomeTarget};
use crate::storage::StorageError;
use zzclawterm_core::session_import::credential_plan::{
    CredentialAction, CredentialConfidence, CredentialKind, PlannedCredential,
    credential_login_matches_account, merge_password, merge_ssh_key, replace_password,
    replace_ssh_key,
};
use zzclawterm_core::{
    ConnectionAuth, ConnectionPasswordSource, ConnectionUsernameSource, CredentialAuthSource,
    SavedCredential, SavedPassword, SshKey,
};

#[derive(Default)]
pub(super) struct Links {
    pub(super) mapped: HashMap<String, String>,
    pub(super) unlinked: HashSet<String>,
    pub(super) merged: HashSet<String>,
}

pub(super) trait ImportRecord: Sized {
    const KIND: CredentialKind;
    const TARGET: ImportOutcomeTarget;
    fn id(&self) -> &str;
    fn name(&self) -> &str;
    fn set_id(&mut self, id: String);
    fn merge(&self, incoming: &Self) -> Self;
    fn replace(&self, incoming: &Self) -> Self;
}

impl ImportRecord for SavedPassword {
    const KIND: CredentialKind = CredentialKind::Account;
    const TARGET: ImportOutcomeTarget = ImportOutcomeTarget::Account;
    fn id(&self) -> &str {
        &self.id
    }
    fn name(&self) -> &str {
        &self.name
    }
    fn set_id(&mut self, id: String) {
        self.id = id;
    }
    fn merge(&self, incoming: &Self) -> Self {
        merge_password(self, incoming)
    }
    fn replace(&self, incoming: &Self) -> Self {
        replace_password(self, incoming)
    }
}

impl ImportRecord for SshKey {
    const KIND: CredentialKind = CredentialKind::SshKey;
    const TARGET: ImportOutcomeTarget = ImportOutcomeTarget::SshKey;
    fn id(&self) -> &str {
        &self.id
    }
    fn name(&self) -> &str {
        &self.name
    }
    fn set_id(&mut self, id: String) {
        self.id = id;
    }
    fn merge(&self, incoming: &Self) -> Self {
        merge_ssh_key(self, incoming)
    }
    fn replace(&self, incoming: &Self) -> Self {
        replace_ssh_key(self, incoming)
    }
}

// Resolve the two collections independently: their source ids can overlap.
pub(super) fn resolve<T: ImportRecord>(
    entries: Vec<T>,
    stored: &[T],
    decisions: &[PlannedCredential],
    summary: &mut ImportCommitSummary,
    outcomes: &mut Vec<ImportOutcome>,
) -> Result<(Vec<T>, Links), StorageError> {
    let by_id: HashMap<_, _> = stored.iter().map(|entry| (entry.id(), entry)).collect();
    let mut links = Links::default();
    let mut write = Vec::new();
    let mut written = HashSet::new();
    if entries.len() != decisions.len() {
        return Err(StorageError::StaleImportPlan);
    }
    for (index, (mut entry, plan)) in entries.into_iter().zip(decisions).enumerate() {
        let source = entry.id().to_owned();
        let name = entry.name().to_owned();
        if plan.kind != T::KIND
            || plan.index != index
            || source.is_empty()
            || links.mapped.contains_key(&source)
            || links.unlinked.contains(&source)
        {
            return Err(StorageError::InvalidData(
                "ambiguous import credential".into(),
            ));
        }
        let result = match &plan.action {
            CredentialAction::Create => {
                if by_id.contains_key(source.as_str()) {
                    entry.set_id(uuid::Uuid::new_v4().to_string());
                }
                let id = entry.id().to_owned();
                links.mapped.insert(source, id.clone());
                write.push(entry);
                ImportOutcomeResult::Created { id }
            }
            CredentialAction::Skip => {
                summary.skipped_credentials += 1;
                if let Some(candidate) = plan.primary()
                    && candidate.confidence == CredentialConfidence::Exact
                    && T::KIND == CredentialKind::Account
                    && by_id.contains_key(candidate.existing.id.as_str())
                {
                    let id = candidate.existing.id.clone();
                    links.mapped.insert(source, id.clone());
                    ImportOutcomeResult::Reused { id }
                } else {
                    links.unlinked.insert(source);
                    ImportOutcomeResult::Skipped
                }
            }
            CredentialAction::Reuse(target)
            | CredentialAction::Merge(target)
            | CredentialAction::Replace(target) => {
                let id = target.id.clone();
                let Some(&stored) = by_id
                    .get(id.as_str())
                    .filter(|_| plan.candidates.iter().any(|c| c.existing.id == id))
                else {
                    return Err(StorageError::StaleImportPlan);
                };
                summary.duplicate_credentials += 1;
                links.mapped.insert(source, id.clone());
                if matches!(plan.action, CredentialAction::Reuse(_)) {
                    ImportOutcomeResult::Reused { id }
                } else if !written.insert(id.clone()) {
                    return Err(StorageError::InvalidData(
                        "multiple updates to the same credential".into(),
                    ));
                } else if matches!(plan.action, CredentialAction::Merge(_)) {
                    links.merged.insert(id.clone());
                    write.push(stored.merge(&entry));
                    ImportOutcomeResult::Merged { id }
                } else {
                    write.push(stored.replace(&entry));
                    ImportOutcomeResult::Replaced { id }
                }
            }
        };
        outcomes.push(ImportOutcome {
            target: T::TARGET,
            index,
            name,
            result,
        });
    }
    Ok((write, links))
}

pub(super) fn remap_login(auth: &mut ConnectionAuth, accounts: &Links, keys: &Links) -> usize {
    let mut dropped = 0;
    // Only a value loaded by the store itself may be treated as ciphertext.
    auth.has_password = false;
    for (slot, links) in [
        (&mut auth.account_id, accounts),
        (&mut auth.password_id, accounts),
        (&mut auth.key_id, keys),
    ] {
        let Some(id) = slot.as_deref() else {
            continue;
        };
        if let Some(target) = links.mapped.get(id) {
            *slot = Some(target.clone());
        } else if links.unlinked.contains(id) {
            *slot = None;
            dropped += 1;
        }
    }
    if auth.account_id.is_none() && auth.password_id.is_none() {
        if auth.password_source == Some(ConnectionPasswordSource::Account) {
            auth.password_source = None;
        }
        if auth.username_source == Some(ConnectionUsernameSource::Account) {
            auth.username_source = None;
        }
    }
    dropped
}

/// Resolve the autofill credentials of this import.
///
/// A credential is linked to an account only when it carries exactly that
/// account's username and password itself: linking grants the terminal the
/// right to answer a prompt with the account's secret, so it is never implied by
/// a mere pointer. Every other credential - including one that only references
/// an account - is written standalone, carrying the login it can offer (its own,
/// or the imported account's when it has none) plus its prompt patterns, which
/// is what the terminal needs to answer a login prompt at all. No account is
/// ever created, merged or replaced just to give a credential something to point
/// at.
pub(super) fn resolve_credentials(
    entries: Vec<SavedCredential>,
    account_remap: &HashMap<String, String>,
    unlinked_accounts: &HashSet<String>,
    existing: &[SavedCredential],
    source_accounts: &HashMap<String, SavedPassword>,
    linked_accounts: &HashMap<&str, &SavedPassword>,
    outcomes: &mut Vec<ImportOutcome>,
) -> Vec<SavedCredential> {
    if entries.is_empty() {
        return Vec::new();
    }
    let mut referenced: HashMap<String, String> = existing
        .iter()
        .filter_map(|credential| Some((credential.account_id.clone()?, credential.id.clone())))
        .collect();
    let mut standalone_known: HashMap<(String, String), String> = existing
        .iter()
        .filter(|credential| credential.auth_source.is_direct())
        .map(|credential| {
            (
                (
                    fold_credential_key(&credential.name),
                    fold_credential_key(&credential.username),
                ),
                credential.id.clone(),
            )
        })
        .collect();
    let mut next_order = existing
        .iter()
        .map(|credential| credential.sort_order)
        .max()
        .unwrap_or(-1);
    let mut write = Vec::new();
    for (index, mut entry) in entries.into_iter().enumerate() {
        let name = entry.name.clone();
        let outcome = |result| ImportOutcome {
            target: ImportOutcomeTarget::Autofill,
            name,
            index,
            result,
        };
        let source_id = entry.account_id.clone();
        // The account this credential could point at: a stored record the plan
        // named, or a newly written account that keeps its source id. It only
        // becomes a link when the credential carries that account's exact login.
        let candidate_account = source_id.as_deref().and_then(|id| {
            if unlinked_accounts.contains(id) {
                return None;
            }
            match account_remap.get(id) {
                Some(target) => linked_accounts.get(target.as_str()).copied(),
                None => source_accounts
                    .get(id)
                    .filter(|account| linked_accounts.contains_key(account.id.as_str())),
            }
        });
        let linked_account =
            candidate_account.filter(|account| credential_login_matches_account(&entry, account));
        entry.id = uuid::Uuid::new_v4().to_string();
        match linked_account {
            Some(account) => {
                let account_id = account.id.clone();
                if let Some(id) = referenced.get(&account_id) {
                    outcomes.push(outcome(ImportOutcomeResult::Reused { id: id.clone() }));
                    continue;
                }
                referenced.insert(account_id.clone(), entry.id.clone());
                entry.auth_source = CredentialAuthSource::Account;
                entry.account_id = Some(account_id);
                entry.account_ids.clear();
                entry.username.clear();
                entry.password = None;
                entry.has_password = false;
            }
            None => {
                // An unknown source never becomes an authorization to use a
                // secret, so it is not turned into a standalone credential.
                if matches!(entry.auth_source, CredentialAuthSource::Unsupported(_)) {
                    outcomes.push(outcome(ImportOutcomeResult::Skipped));
                    continue;
                }
                // Nothing to point at: fill the login in from the imported
                // account so the credential stands on its own.
                let account = source_id.as_deref().and_then(|id| source_accounts.get(id));
                if entry.username.trim().is_empty()
                    && let Some(account) = account
                {
                    entry.username.clone_from(&account.username);
                }
                if entry.password.is_none() {
                    entry.password = account.and_then(|account| account.password.clone());
                }
                entry.auth_source = CredentialAuthSource::Direct;
                entry.account_id = None;
                entry.account_ids.clear();
                let key = (
                    fold_credential_key(&entry.name),
                    fold_credential_key(&entry.username),
                );
                if let Some(id) = standalone_known.get(&key) {
                    outcomes.push(outcome(ImportOutcomeResult::Reused { id: id.clone() }));
                    continue;
                }
                standalone_known.insert(key, entry.id.clone());
            }
        }
        outcomes.push(outcome(ImportOutcomeResult::Created {
            id: entry.id.clone(),
        }));
        next_order = next_order.saturating_add(1);
        entry.sort_order = next_order;
        write.push(entry);
    }
    write
}

fn fold_credential_key(value: &str) -> String {
    value.trim().to_lowercase()
}
