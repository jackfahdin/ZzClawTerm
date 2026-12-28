/// Outcome of one import commit, including duplicate resolution counts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ImportCommitSummary {
    /// Records written as new connections.
    pub imported: usize,
    /// Stored connections updated in place by filling empty fields.
    pub merged: usize,
    /// Stored connections overwritten by the imported record.
    pub replaced: usize,
    /// Imported entries whose duplicate was left untouched.
    pub skipped: usize,
    /// Replacements that also changed the stored group.
    pub moved_groups: usize,
    /// Merge entries whose imported record disagreed with the stored one.
    pub field_diffs: usize,
    /// Imported accounts and keys that reused an existing record.
    pub duplicate_credentials: usize,
    /// Imported accounts and keys the user chose not to write.
    pub skipped_credentials: usize,
    /// Session credential references dropped because their record was skipped.
    pub dropped_credentials: usize,
    /// Proxy chains dropped because their jump host was skipped.
    pub proxy_downgraded: usize,
    /// Autofill credentials written next to the accounts they follow.
    pub autofill_credentials: usize,
}

impl ImportCommitSummary {
    pub fn total_written(self) -> usize {
        self.imported + self.merged + self.replaced
    }
}

/// Coarse stages reported while an import is being written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportProgressPhase {
    Preparing,
    Sessions,
    Credentials,
    Proxy,
    Committing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImportProgress {
    pub phase: ImportProgressPhase,
    pub done: usize,
    pub total: usize,
}

/// Which prepared collection an outcome row belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ImportOutcomeTarget {
    Connection,
    Account,
    SshKey,
    Autofill,
}

/// What happened to one prepared entry, for the wizard's result table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImportOutcomeResult {
    Created {
        id: String,
    },
    Merged {
        id: String,
    },
    Replaced {
        id: String,
    },
    /// Kept an existing record untouched; sessions point at it.
    Reused {
        id: String,
    },
    /// Reported as skipped; the stored record (if any) stays untouched.
    Skipped,
    /// The entry could not be written and the import was rolled back.
    Failed {
        message: String,
    },
}

#[derive(Clone, Debug)]
pub struct ImportOutcome {
    pub target: ImportOutcomeTarget,
    /// Index into the prepared collection for that target.
    pub index: usize,
    /// Display name captured before the prepared import is consumed.
    pub name: String,
    pub result: ImportOutcomeResult,
}

#[derive(Clone, Debug, Default)]
pub struct ImportCommitReport {
    pub summary: ImportCommitSummary,
    pub outcomes: Vec<ImportOutcome>,
}
