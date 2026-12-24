use std::collections::HashMap;
use std::sync::Arc;

use crate::image_presentation::render_image_from_bgra;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use gpui::{AppContext as _, Context, PathPromptOptions, RenderImage, Window};
use zzclawterm_core::models::sessions::ConnectionCustomIcon;
use zzclawterm_preview::icons::{self, IconDecodeError};
use zzclawterm_store::StoreDomain;

use crate::features::{ZzClawTermApp, runtime_jobs::await_blocking_job};

#[derive(Default)]
pub(in crate::features) struct CustomIconState {
    pub records: Vec<ConnectionCustomIcon>,
    pub images: Arc<HashMap<String, Arc<RenderImage>>>,
    generation: u64,
}

const MAX_ICON_BYTES: usize = 2 * 1024 * 1024;

fn decode_icon(record: &ConnectionCustomIcon) -> Result<Arc<RenderImage>, String> {
    let (_, encoded) = record
        .data_url
        .split_once(',')
        .ok_or(rust_i18n::t!("runtimeStatus.invalidImageDataUrl").into_owned())?;
    if encoded.len() > MAX_ICON_BYTES * 4 / 3 + 4 {
        return Err(rust_i18n::t!("runtimeStatus.iconExceeds2Mib").into_owned());
    }
    let bytes = STANDARD
        .decode(encoded)
        .map_err(|_| rust_i18n::t!("runtimeStatus.invalidImageEncoding").into_owned())?;
    let raster = icons::decode_icon(&bytes).map_err(|error| match error {
        IconDecodeError::InvalidFormat => {
            rust_i18n::t!("runtimeStatus.invalidImageFormat").into_owned()
        }
        IconDecodeError::UnsupportedFormat | IconDecodeError::InvalidOrOversizedImage => {
            rust_i18n::t!("runtimeStatus.invalidOrOversizedIcon").into_owned()
        }
    })?;
    render_image_from_bgra(raster.width, raster.height, &raster.pixels)
}

impl ZzClawTermApp {
    fn invalidate_connection_icon_views(&mut self, cx: &mut Context<Self>) {
        self.flush_connection_panel_snapshot(cx);
        cx.notify();
    }

    pub(in crate::features) fn update_custom_icons(
        &mut self,
        records: Vec<ConnectionCustomIcon>,
        cx: &mut Context<Self>,
    ) {
        if self.connection_state.custom_icons.records == records {
            return;
        }
        let state = &mut self.connection_state.custom_icons;
        state.records = records.clone();
        state.generation = state.generation.wrapping_add(1);
        let generation = state.generation;
        cx.spawn(async move |this, cx| {
            let images = cx
                .background_spawn(async move {
                    records
                        .into_iter()
                        .filter_map(|record| {
                            decode_icon(&record).ok().map(|image| (record.id, image))
                        })
                        .collect::<HashMap<_, _>>()
                })
                .await;
            let _ = this.update(cx, |app, cx| {
                if app.connection_state.custom_icons.generation != generation {
                    return;
                }
                app.connection_state.custom_icons.images = Arc::new(images);
                app.invalidate_connection_icon_views(cx);
            });
        })
        .detach();
    }

    pub(in crate::features) fn import_connection_custom_icon(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let origin_window = Some(window.window_handle());
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        let jobs = self.blocking_jobs.clone();
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = picker.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let result =
                await_blocking_job(jobs.submit_task("connection-icon-import", move |_| {
                    use std::io::Read as _;
                    let file = std::fs::File::open(&path)
                        .map_err(|_| rust_i18n::t!("runtimeStatus.cannotOpenIcon").into_owned())?;
                    let mut bytes = Vec::new();
                    file.take((MAX_ICON_BYTES + 1) as u64)
                        .read_to_end(&mut bytes)
                        .map_err(|_| rust_i18n::t!("runtimeStatus.cannotReadIcon").into_owned())?;
                    if bytes.len() > MAX_ICON_BYTES {
                        return Err(rust_i18n::t!("runtimeStatus.iconExceeds2Mib").into_owned());
                    }
                    let mime = icons::detect_icon_mime(&bytes).map_err(|_| {
                        rust_i18n::t!("runtimeStatus.unsupportedIconFormat").into_owned()
                    })?;
                    let data_url = format!("data:{mime};base64,{}", STANDARD.encode(bytes));
                    let name = path
                        .file_stem()
                        .and_then(|name| name.to_str())
                        .unwrap_or("Icon")
                        .to_string();
                    let now = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_millis() as u64;
                    let record = ConnectionCustomIcon::from_legacy_data_url(&data_url, name, now)
                        .ok_or(rust_i18n::t!("runtimeStatus.invalidIcon").into_owned())?;
                    decode_icon(&record)?;
                    Ok::<_, String>(record)
                }))
                .await
                .and_then(|result| result);
            let _ = this.update(cx, |app, cx| match result {
                Ok(record) => {
                    let id = record.id.clone();
                    app.submit_store_request(
                        0,
                        zzclawterm_store::store_mutation(StoreDomain::Connections, move |store| {
                            store.save_connection_custom_icon(&record)?;
                            store.load_sessions()
                        }),
                        move |app, event, cx| match event.outcome {
                            Ok(sessions) => {
                                app.apply_loaded_sessions(sessions, cx);
                                app.set_connection_editor_icon(Some(&id), cx);
                            }
                            Err(_) => app.notify_operation_at(
                                origin_window,
                                "icon-save",
                                zzclawterm_ui::notification::ZzClawNotificationKind::Error,
                                rust_i18n::t!("dialog.customIconFailed").to_string(),
                                cx,
                            ),
                        },
                        cx,
                    );
                }
                Err(_) => app.notify_operation_at(
                    origin_window,
                    "icon-import",
                    zzclawterm_ui::notification::ZzClawNotificationKind::Error,
                    rust_i18n::t!("dialog.customIconFailed").to_string(),
                    cx,
                ),
            });
        })
        .detach();
    }

    pub(in crate::features) fn delete_connection_custom_icon(
        &mut self,
        id: String,
        cx: &mut Context<Self>,
    ) {
        self.submit_store_request(
            0,
            zzclawterm_store::store_mutation(StoreDomain::Connections, move |store| {
                store.delete_connection_custom_icon(&id)?;
                store.load_sessions()
            }),
            |app, event, cx| match event.outcome {
                Ok(sessions) => {
                    app.apply_loaded_sessions(sessions, cx);
                    app.set_connection_editor_icon(None, cx);
                }
                Err(_) => app.notify_operation(
                    "icon-delete",
                    zzclawterm_ui::notification::ZzClawNotificationKind::Error,
                    rust_i18n::t!("dialog.customIconFailed").to_string(),
                    cx,
                ),
            },
            cx,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::decode_icon;
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    use zzclawterm_core::models::sessions::ConnectionCustomIcon;
    #[test]
    fn imported_image_is_decoded_and_invalid_payload_is_rejected() {
        let bytes = include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../zzclawterm-app/resources/icons/32x32.png"
        ));
        let url = format!("data:image/png;base64,{}", STANDARD.encode(bytes));
        let mut record =
            ConnectionCustomIcon::from_legacy_data_url(&url, "fixture".into(), 1).unwrap();
        let saved_record = record.clone();
        assert!(decode_icon(&record).is_ok());
        assert_eq!(record, saved_record);
        assert_eq!(record.data_url, url);
        record.data_url = "data:image/png;base64,AA==".into();
        assert!(decode_icon(&record).is_err());
    }
}
