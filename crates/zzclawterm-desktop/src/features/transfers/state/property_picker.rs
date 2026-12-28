use super::TransferFeatureState;
use crate::models::TransferPropertiesField;
use gpui::UniformListScrollHandle;
use std::sync::Arc;
use zzclawterm_files::sftp::{SftpIdentityKind, SftpRemoteIdentity};

pub(in crate::features) enum IdentityOptions {
    Loading,
    Available(Arc<[SftpRemoteIdentity]>),
    Unavailable,
}

pub(super) struct IdentityPicker {
    kind: SftpIdentityKind,
    filtering: bool,
    scroll: UniformListScrollHandle,
    options: IdentityOptions,
}

impl IdentityPicker {
    pub(super) fn on_input(&mut self, field: TransferPropertiesField) {
        if matches!(
            (self.kind, field),
            (SftpIdentityKind::Owner, TransferPropertiesField::Owner)
                | (SftpIdentityKind::Group, TransferPropertiesField::Group)
        ) {
            self.filtering = true;
            self.scroll = UniformListScrollHandle::new();
        }
    }
}

impl TransferFeatureState {
    pub(in crate::features) fn identity_options(
        &self,
        kind: SftpIdentityKind,
    ) -> Option<(u64, bool, &IdentityOptions)> {
        let picker = self
            .file_ops
            .identity_picker
            .as_ref()
            .filter(|picker| picker.kind == kind)?;
        Some((
            self.file_ops.identity_request,
            picker.filtering,
            &picker.options,
        ))
    }

    pub(in crate::features) fn identity_scroll(&self) -> Option<UniformListScrollHandle> {
        self.file_ops
            .identity_picker
            .as_ref()
            .map(|picker| picker.scroll.clone())
    }

    pub(in crate::features) fn open_identity_picker(
        &mut self,
        kind: SftpIdentityKind,
    ) -> Option<u64> {
        let state = self.properties_dialog()?;
        if state.saving || state.properties.is_none() {
            return None;
        }
        self.file_ops.identity_request = self.file_ops.identity_request.wrapping_add(1);
        self.file_ops.identity_picker = Some(IdentityPicker {
            kind,
            filtering: false,
            scroll: UniformListScrollHandle::new(),
            options: IdentityOptions::Loading,
        });
        Some(self.file_ops.identity_request)
    }

    pub(in crate::features) fn close_identity_picker(&mut self, request: u64) -> bool {
        self.file_ops.identity_request == request && self.file_ops.identity_picker.take().is_some()
    }

    pub(in crate::features) fn complete_identity_picker(
        &mut self,
        request: u64,
        entries: Option<Arc<[SftpRemoteIdentity]>>,
    ) -> bool {
        if self.file_ops.identity_request != request {
            return false;
        }
        let Some(picker) = self.file_ops.identity_picker.as_mut() else {
            return false;
        };
        if !matches!(picker.options, IdentityOptions::Loading) {
            return false;
        }
        picker.options = entries.map_or(IdentityOptions::Unavailable, IdentityOptions::Available);
        true
    }

    pub(in crate::features) fn select_property_identity(&mut self, request: u64, id: u32) -> bool {
        let Some(picker) = self.file_ops.identity_picker.as_ref() else {
            return false;
        };
        if self.file_ops.identity_request != request {
            return false;
        }
        let IdentityOptions::Available(entries) = &picker.options else {
            return false;
        };
        let Some(entry) = entries.iter().find(|entry| entry.id == id) else {
            return false;
        };
        let field = match picker.kind {
            SftpIdentityKind::Owner => TransferPropertiesField::Owner,
            SftpIdentityKind::Group => TransferPropertiesField::Group,
        };
        // The attribute writer interprets numeric input as an ID, even for
        // an account whose name happens to consist of digits.
        let value = if entry.name.parse::<u32>().is_ok() {
            entry.id.to_string()
        } else {
            entry.name.clone()
        };
        self.file_ops.identity_picker = None;
        self.set_properties_input(field, value)
    }
}
