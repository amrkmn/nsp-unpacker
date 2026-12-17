#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::borrow::Cow;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::Duration;

use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _, StyledExt as _, Theme, ThemeMode,
    WindowExt as _,
    button::{Button, ButtonVariants as _},
    dialog::{DialogDescription, DialogFooter},
    h_flex,
    input::{Input, InputState, Textarea, TextareaState},
    label::Label,
    progress::Progress,
    scroll::{ScrollableElement as _, ScrollbarAxis},
    v_flex,
};
use gpui_kit::*;

use nsp_unpacker::config::{AppConfig, ThemePref, load_config, save_config};
use nsp_unpacker::extractor::{
    APP_NAME, APP_VERSION, Extractor, NSTOOL_CREDIT, ProgressEvent, RealRunner, detect_nstool,
    detect_prod_keys, expand_user_path, parse_nsp_paths,
};

const OWN_LICENSE: &str = include_str!("../LICENSE");
const NSTOOL_LICENSE: &str = include_str!("../licenses/NSTool-MIT.txt");
const GEIST_LICENSE: &str = include_str!("../licenses/Geist-OFL.txt");

const UI_FONT_FAMILY: &str = "Geist";
const MONO_FONT_FAMILY: &str = "Geist Mono";

fn load_embedded_fonts(cx: &App) {
    let fonts = vec![
        Cow::Borrowed(include_bytes!("../assets/fonts/Geist-Regular.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../assets/fonts/Geist-Medium.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../assets/fonts/Geist-SemiBold.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../assets/fonts/Geist-Bold.ttf").as_slice()),
        Cow::Borrowed(include_bytes!("../assets/fonts/GeistMono-Regular.ttf").as_slice()),
    ];
    let _ = cx.text_system().add_fonts(fonts);
}

enum WorkerMessage {
    Log(String),
    Progress(ProgressEvent),
    Done(PathBuf),
    Error(String),
}

struct UnpackerApp {
    tool_input: Entity<InputState>,
    keys_input: Entity<InputState>,
    output_input: Entity<InputState>,
    nsp_paths: Vec<PathBuf>,
    nsp_scroll_handle: ScrollHandle,
    log_input: Entity<TextareaState>,
    log_buffer: String,
    theme_pref: ThemePref,
    running: bool,
    cancelled: Arc<AtomicBool>,
    indeterminate: bool,
    progress_value: f32,
    percent_text: String,
    status_text: String,
    current_file_text: String,
}

fn clickable_button(id: impl Into<ElementId>, disabled: bool) -> Button {
    let btn = Button::new(id).disabled(disabled);
    if disabled { btn } else { btn.cursor_pointer() }
}

fn open_notice_dialog(
    window: &mut Window,
    cx: &mut App,
    title: impl Into<SharedString>,
    description: impl Into<SharedString>,
) {
    let title: SharedString = title.into();
    let description: SharedString = description.into();
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .title(title.clone())
            .overlay(true)
            .overlay_closable(true)
            .close_button(false)
            .child(DialogDescription::new().child(description.clone()))
            .footer(
                DialogFooter::new().child(
                    clickable_button("notice-ok", false)
                        .label("OK")
                        .primary()
                        .on_click(|_, window, cx| {
                            window.close_dialog(cx);
                        }),
                ),
            )
    });
}

fn apply_theme_pref(pref: ThemePref, window: &mut Window, cx: &mut App) {
    match pref {
        ThemePref::System => Theme::sync_system_appearance(Some(window), cx),
        ThemePref::Light => Theme::change(ThemeMode::Light, Some(window), cx),
        ThemePref::Dark => Theme::change(ThemeMode::Dark, Some(window), cx),
    }
    Theme::update(cx, |theme| {
        theme.font_family = UI_FONT_FAMILY.into();
        theme.mono_font_family = MONO_FONT_FAMILY.into();
        let alpha = if theme.mode.is_dark() { 0.65 } else { 0.45 };
        theme.colors.overlay = hsla(0.0, 0.0, 0.0, alpha);
    });
}

impl UnpackerApp {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let saved = load_config();
        apply_theme_pref(saved.theme, window, cx);
        cx.observe_window_appearance(window, |this, window, cx| {
            if this.theme_pref == ThemePref::System {
                apply_theme_pref(ThemePref::System, window, cx);
                cx.notify();
            }
        })
        .detach();

        let saved_tool = saved
            .nstool_path
            .as_deref()
            .map(expand_user_path)
            .filter(|p| p.is_file());
        let resolved_tool = saved_tool.or_else(detect_nstool);

        let saved_keys = saved
            .keys_path
            .as_deref()
            .map(expand_user_path)
            .filter(|p| p.is_file());
        let resolved_keys = saved_keys.or_else(|| detect_prod_keys(resolved_tool.as_deref()));

        let tool_default = resolved_tool
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        let keys_default = resolved_keys
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();

        let tool_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Path to nstool executable")
                .default_value(tool_default)
        });
        let keys_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Path to prod.keys")
                .default_value(keys_default)
        });
        let output_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Choose a new or empty output folder")
        });
        let log_input = cx.new(|cx| {
            TextareaState::new(window, cx).placeholder("Extraction log will appear here…")
        });

        Self {
            tool_input,
            keys_input,
            output_input,
            nsp_paths: Vec::new(),
            nsp_scroll_handle: ScrollHandle::new(),
            log_input,
            log_buffer: String::new(),
            theme_pref: saved.theme,
            running: false,
            cancelled: Arc::new(AtomicBool::new(false)),
            indeterminate: false,
            progress_value: 0.0,
            percent_text: "0.0%".to_string(),
            status_text: "Ready - percentage is based on completed files in the current stage."
                .to_string(),
            current_file_text: String::new(),
        }
    }

    fn persist_config(&self, cx: &App) {
        let tool = self.tool_input.read(cx).value().trim().to_string();
        let keys = self.keys_input.read(cx).value().trim().to_string();
        save_config(&AppConfig {
            nstool_path: (!tool.is_empty()).then_some(tool),
            keys_path: (!keys.is_empty()).then_some(keys),
            theme: self.theme_pref,
        });
    }

    fn browse_path(
        &mut self,
        target: Entity<InputState>,
        directory: bool,
        save_after: bool,
        prompt: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: !directory,
            directories: directory,
            multiple: false,
            prompt: Some(prompt.into()),
        });
        let window_handle = window.window_handle();
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = receiver.await {
                if let Some(path) = paths.into_iter().next() {
                    let text = path.to_string_lossy().into_owned();
                    let _ = window_handle.update(cx, |_, window, cx| {
                        target.update(cx, |state, cx| {
                            state.set_value(text, window, cx);
                        });
                        if save_after {
                            let _ = this.update(cx, |app, cx| {
                                app.persist_config(cx);
                            });
                        }
                    });
                }
            }
        })
        .detach();
    }

    fn push_nsp_paths(&mut self, paths: impl IntoIterator<Item = PathBuf>, cx: &mut Context<Self>) {
        let mut changed = false;
        for path in paths {
            if !self.nsp_paths.contains(&path) {
                self.nsp_paths.push(path);
                changed = true;
            }
        }
        if changed {
            cx.notify();
        }
    }

    fn remove_nsp_path(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.nsp_paths.len() {
            self.nsp_paths.remove(index);
            cx.notify();
        }
    }

    fn add_nsp_files(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Select base, update, and DLC NSPs".into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(selected))) = receiver.await {
                if selected.is_empty() {
                    return;
                }
                let _ = this.update(cx, |app, cx| {
                    app.push_nsp_paths(selected, cx);
                });
            }
        })
        .detach();
    }

    fn open_paste_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let paste_state = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder("Paste .nsp paths here, one per line (quoted paths are accepted)")
        });
        let app = cx.entity().downgrade();
        window.open_dialog(cx, move |dialog, _, _| {
            let paste_for_ok = paste_state.clone();
            let app_for_ok = app.clone();
            let paste_for_btn = paste_state.clone();
            let app_for_btn = app.clone();
            dialog
                .title("Paste NSP paths")
                .overlay(true)
                .overlay_closable(true)
                .close_button(false)
                .w(px(620.0))
                .child(Textarea::new(&paste_state).h(px(200.0)))
                .on_ok(move |_, _, cx| {
                    let raw = paste_for_ok.read(cx).value().to_string();
                    let parsed = parse_nsp_paths(&raw);
                    if let Some(app) = app_for_ok.upgrade() {
                        app.update(cx, |this, cx| {
                            this.push_nsp_paths(parsed, cx);
                        });
                    }
                    true
                })
                .footer(
                    DialogFooter::new()
                        .child(
                            clickable_button("paste-cancel", false)
                                .label("Cancel")
                                .on_click(|_, window, cx| {
                                    window.close_dialog(cx);
                                }),
                        )
                        .child(
                            clickable_button("paste-ok", false)
                                .label("Add")
                                .primary()
                                .on_click(move |_, window, cx| {
                                    let raw = paste_for_btn.read(cx).value().to_string();
                                    let parsed = parse_nsp_paths(&raw);
                                    if let Some(app) = app_for_btn.upgrade() {
                                        app.update(cx, |this, cx| {
                                            this.push_nsp_paths(parsed, cx);
                                        });
                                    }
                                    window.close_dialog(cx);
                                }),
                        ),
                )
        });
    }

    fn clear_paths(&mut self, cx: &mut Context<Self>) {
        if !self.nsp_paths.is_empty() {
            self.nsp_paths.clear();
            cx.notify();
        }
    }

    fn append_log(&mut self, line: &str, window: &mut Window, cx: &mut Context<Self>) {
        if !self.log_buffer.is_empty() {
            self.log_buffer.push('\n');
        }
        self.log_buffer.push_str(line);
        let full = self.log_buffer.clone();
        self.log_input.update(cx, |state, cx| {
            state.set_value(full, window, cx);
        });
    }

    fn apply_progress(&mut self, event: ProgressEvent) {
        let Some(total) = event.total else {
            self.indeterminate = true;
            self.progress_value = 0.0;
            self.percent_text = "...".to_string();
            self.status_text = event.stage;
            self.current_file_text.clear();
            return;
        };

        self.indeterminate = false;
        let pct = event.percentage().unwrap_or(0.0);
        self.progress_value = pct as f32;
        self.percent_text = format!("{pct:.1}%");
        self.status_text = format!(
            "{} - {}/{} files completed",
            event.stage,
            format_count(event.completed),
            format_count(total)
        );
        if event.current.is_empty() {
            self.current_file_text.clear();
        } else {
            let mib = (event.current_bytes as f64) / (1024.0 * 1024.0);
            self.current_file_text = format!("Writing {} ({mib:.1} MiB written)", event.current);
        }
    }

    fn start_extraction(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.running {
            return;
        }
        let tool_raw = self.tool_input.read(cx).value().to_string();
        let keys_raw = self.keys_input.read(cx).value().to_string();
        let output_raw = self.output_input.read(cx).value().to_string();

        if tool_raw.trim().is_empty() || keys_raw.trim().is_empty() || output_raw.trim().is_empty()
        {
            open_notice_dialog(
                window,
                cx,
                "Missing paths",
                "Choose NSTool, prod.keys, and an output folder.",
            );
            return;
        }

        let tool = expand_user_path(&tool_raw);
        let keys = expand_user_path(&keys_raw);
        let output = expand_user_path(&output_raw);
        let inputs = self.nsp_paths.clone();
        self.persist_config(cx);

        self.running = true;
        self.cancelled.store(false, Ordering::SeqCst);
        self.indeterminate = true;
        self.progress_value = 0.0;
        self.percent_text = "...".to_string();
        self.status_text = "Preparing extraction...".to_string();
        self.current_file_text.clear();
        cx.notify();

        let (tx, rx) = mpsc::channel::<WorkerMessage>();
        let cancelled = self.cancelled.clone();

        thread::spawn(move || {
            let log_tx = tx.clone();
            let prog_tx = tx.clone();
            let mut extractor = Extractor::new(
                tool,
                keys,
                output.clone(),
                cancelled,
                RealRunner,
                move |line| {
                    let _ = log_tx.send(WorkerMessage::Log(line));
                },
                move |event| {
                    let _ = prog_tx.send(WorkerMessage::Progress(event));
                },
            );
            match extractor.extract(&inputs) {
                Ok(()) => {
                    let _ = tx.send(WorkerMessage::Done(output));
                }
                Err(mut detail) => {
                    if let Some(work) = extractor.work {
                        detail.push_str(&format!("\nWorking files retained: {}", work.display()));
                    }
                    let _ = tx.send(WorkerMessage::Error(detail));
                }
            }
        });

        let window_handle = window.window_handle();
        cx.spawn(async move |this, cx| {
            let mut finished = false;
            while !finished {
                let mut batch = Vec::new();
                loop {
                    match rx.try_recv() {
                        Ok(msg) => batch.push(msg),
                        Err(mpsc::TryRecvError::Empty) => break,
                        Err(mpsc::TryRecvError::Disconnected) => {
                            finished = true;
                            break;
                        }
                    }
                }

                if !batch.is_empty() {
                    let update_res = window_handle.update(cx, |_, window, cx| {
                        let _ = this.update(cx, |app, cx| {
                            for msg in batch {
                                match msg {
                                    WorkerMessage::Log(line) => app.append_log(&line, window, cx),
                                    WorkerMessage::Progress(event) => app.apply_progress(event),
                                    WorkerMessage::Done(out_dir) => {
                                        app.running = false;
                                        app.indeterminate = false;
                                        app.nsp_paths.clear();
                                        finished = true;
                                        let out_str = out_dir.display().to_string();
                                        app.append_log(&out_str, window, cx);
                                        open_notice_dialog(
                                            window,
                                            cx,
                                            "Extraction complete",
                                            format!(
                                                "RomFS / ExeFS extraction complete.\n\n{out_str}"
                                            ),
                                        );
                                    }
                                    WorkerMessage::Error(detail) => {
                                        app.running = false;
                                        app.indeterminate = false;
                                        app.status_text = if app.cancelled.load(Ordering::SeqCst) {
                                            "Cancelled".to_string()
                                        } else {
                                            "Extraction stopped".to_string()
                                        };
                                        finished = true;
                                        app.append_log(&detail, window, cx);
                                        open_notice_dialog(
                                            window,
                                            cx,
                                            "Extraction stopped",
                                            detail,
                                        );
                                    }
                                }
                            }
                            cx.notify();
                        });
                    });
                    if update_res.is_err() {
                        break;
                    }
                }

                if !finished {
                    cx.background_executor()
                        .timer(Duration::from_millis(50))
                        .await;
                }
            }
        })
        .detach();
    }

    fn cancel_extraction(&mut self, cx: &mut Context<Self>) {
        if self.running {
            self.cancelled.store(true, Ordering::SeqCst);
            self.status_text = "Cancelling...".to_string();
            cx.notify();
        }
    }

    fn toggle_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.theme_pref = self.theme_pref.next();
        apply_theme_pref(self.theme_pref, window, cx);
        self.persist_config(cx);
        cx.notify();
    }

    fn open_credits(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let credits_body = format!(
            "{APP_NAME} {APP_VERSION}\n\
            Cross-platform Rust/GPUI rewrite following https://github.com/adombs/nsp-unpacker\n\
            Original NSP Unpacker copyright (c) 2026 adombs (MIT License).\n\
            This is an independent project and is not affiliated with or endorsed by the original author.\n\n\
            Extraction powered by Nintendo Switch Tool (NSTool).\n\
            Original author: Jack (jakcron)\n\
            https://github.com/jakcron/nstool\n\n\
            This application provides a GUI and automation around the separate NSTool executable.\n\
            No endorsement by the NSTool author is implied.\n\n\
            --- NSP Unpacker license ---\n\n\
            {}\n\n\
            --- NSTool-MIT.txt ---\n\n\
            {}\n\n\
            --- Geist-OFL.txt ---\n\n\
            {}",
            OWN_LICENSE.trim(),
            NSTOOL_LICENSE.trim(),
            GEIST_LICENSE.trim(),
        );
        let credits_state = cx.new(|cx| TextareaState::new(window, cx).default_value(credits_body));
        window.open_dialog(cx, move |dialog, _, _| {
            dialog
                .title("Credits & licenses")
                .overlay(true)
                .overlay_closable(true)
                .close_button(false)
                .w(px(640.0))
                .child(Textarea::new(&credits_state).readonly(true).h(px(360.0)))
                .footer(
                    DialogFooter::new().child(
                        clickable_button("credits-close", false)
                            .label("Close")
                            .primary()
                            .on_click(|_, window, cx| {
                                window.close_dialog(cx);
                            }),
                    ),
                )
        });
    }
}

fn format_count(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, ch) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out.chars().rev().collect()
}

impl Render for UnpackerApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let theme_label = self.theme_pref.label();
        let running = self.running;

        let tool_entity = self.tool_input.clone();
        let keys_entity = self.keys_input.clone();
        let output_entity = self.output_input.clone();

        v_flex()
            .size_full()
            .p_4()
            .gap_3()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            // Header
            .child(
                h_flex()
                    .flex_shrink_0()
                    .justify_between()
                    .items_start()
                    .gap_2()
                    .child(
                        v_flex()
                            .gap_1()
                            .child(Label::new("Extract NSP game files").text_xl().font_bold())
                            .child(
                                Label::new(
                                    "Add base game, updates, and DLC together. The newest supplied update is applied automatically.",
                                )
                                .text_sm()
                                .text_color(muted),
                            ),
                    )
                    .child(
                        clickable_button("theme-toggle", false)
                            .label(theme_label)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.toggle_theme(window, cx);
                            })),
                    ),
            )
            // Tool / Keys / Output rows
            .child(
                v_flex()
                    .flex_shrink_0()
                    .gap_2()
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .child(
                                Label::new("NSTool executable")
                                    .w(px(155.0))
                                    .whitespace_nowrap(),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .child(Input::new(&self.tool_input).disabled(running)),
                            )
                            .child(
                                clickable_button("browse-tool", running)
                                    .label("Browse…")
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.browse_path(
                                            tool_entity.clone(),
                                            false,
                                            true,
                                            "Select NSTool executable",
                                            window,
                                            cx,
                                        );
                                    })),
                            ),
                    )
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .child(
                                Label::new("prod.keys")
                                    .w(px(155.0))
                                    .whitespace_nowrap(),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .child(Input::new(&self.keys_input).disabled(running)),
                            )
                            .child(
                                clickable_button("browse-keys", running)
                                    .label("Browse…")
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.browse_path(
                                            keys_entity.clone(),
                                            false,
                                            true,
                                            "Select prod.keys",
                                            window,
                                            cx,
                                        );
                                    })),
                            ),
                    )
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .child(
                                Label::new("Output folder")
                                    .w(px(155.0))
                                    .whitespace_nowrap(),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .child(Input::new(&self.output_input).disabled(running)),
                            )
                            .child(
                                clickable_button("browse-output", running)
                                    .label("Browse…")
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.browse_path(
                                            output_entity.clone(),
                                            true,
                                            false,
                                            "Choose an empty output folder",
                                            window,
                                            cx,
                                        );
                                    })),
                            ),
                    ),
            )
            // NSP file list
            .child({
                let count = self.nsp_paths.len();
                let header_label = if count == 0 {
                    "NSP files".to_string()
                } else {
                    format!("NSP files ({count})")
                };
                let border = cx.theme().border;
                let list_bg = cx.theme().secondary;

                let list_content = if self.nsp_paths.is_empty() {
                    v_flex()
                        .size_full()
                        .items_center()
                        .justify_center()
                        .p_4()
                        .child(
                            Label::new(
                                "No NSP files added yet. Click Add NSP files…, Paste paths…, or drop .nsp files here.",
                            )
                            .text_sm()
                            .text_color(muted),
                        )
                } else {
                    let mut rows = v_flex().w_full();
                    for (idx, path) in self.nsp_paths.iter().enumerate() {
                        let file_name = path
                            .file_name()
                            .map(|s| s.to_string_lossy().into_owned())
                            .unwrap_or_else(|| path.display().to_string());
                        let parent_dir = path
                            .parent()
                            .map(|p| p.display().to_string())
                            .unwrap_or_default();
                        let is_last = idx + 1 == count;

                        let mut row = h_flex()
                            .id(("nsp-row", idx))
                            .w_full()
                            .px_2p5()
                            .py_1()
                            .gap_2()
                            .items_center()
                            .justify_between();
                        if !is_last {
                            row = row.border_b_1().border_color(border);
                        }

                        rows = rows.child(
                            row.child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .child(
                                        Label::new(file_name)
                                            .id(("nsp-name", idx))
                                            .text_xs()
                                            .font_medium(),
                                    )
                                    .child(
                                        Label::new(parent_dir)
                                            .id(("nsp-dir", idx))
                                            .text_size(px(11.0))
                                            .text_color(muted),
                                    ),
                            )
                            .child(
                                clickable_button(("remove-nsp", idx), running)
                                    .label("×")
                                    .ghost()
                                    .xsmall()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.remove_nsp_path(idx, cx);
                                    })),
                            ),
                        );
                    }
                    rows
                };

                v_flex()
                    .gap_1()
                    .flex_1()
                    .min_h(px(110.0))
                    .child(Label::new(header_label).text_sm().flex_shrink_0())
                    .child(
                        div()
                            .id("nsp-list-scroll")
                            .flex_1()
                            .min_h_0()
                            .rounded(px(6.0))
                            .border_1()
                            .border_color(border)
                            .bg(list_bg)
                            .overflow_y_scroll()
                            .track_scroll(&self.nsp_scroll_handle)
                            .scrollbar(&self.nsp_scroll_handle, ScrollbarAxis::Vertical)
                            .on_drop(cx.listener(|this, dropped: &ExternalPaths, _, cx| {
                                if !this.running {
                                    this.push_nsp_paths(dropped.paths().iter().cloned(), cx);
                                }
                            }))
                            .child(list_content),
                    )
            })
            // Action buttons
            .child(
                h_flex()
                    .flex_shrink_0()
                    .justify_between()
                    .items_center()
                    .child(
                        h_flex()
                            .gap_2()
                            .child(
                                clickable_button("add-nsps", running)
                                    .label("Add NSP files…")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.add_nsp_files(window, cx);
                                    })),
                            )
                            .child(
                                clickable_button("paste-paths", running)
                                    .label("Paste paths…")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.open_paste_dialog(window, cx);
                                    })),
                            )
                            .child(
                                clickable_button(
                                    "clear-list",
                                    running || self.nsp_paths.is_empty(),
                                )
                                .label("Clear list")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.clear_paths(cx);
                                })),
                            ),
                    )
                    .child(
                        h_flex()
                            .gap_2()
                            .child(
                                clickable_button("cancel-btn", !running)
                                    .label("Cancel")
                                    .danger()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.cancel_extraction(cx);
                                    })),
                            )
                            .child(
                                clickable_button("extract-btn", running)
                                    .label("Extract")
                                    .primary()
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.start_extraction(window, cx);
                                    })),
                            ),
                    ),
            )
            // Progress section
            .child(
                v_flex()
                    .flex_shrink_0()
                    .gap_1()
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .child(
                                div().flex_1().child(
                                    Progress::new("extract-progress")
                                        .value(self.progress_value)
                                        .loading(self.indeterminate),
                                ),
                            )
                            .child(Label::new(self.percent_text.clone()).w(px(56.0))),
                    )
                    .child(Label::new(self.status_text.clone()).text_sm())
                    .child(
                        Label::new(if self.current_file_text.is_empty() {
                            " ".to_string()
                        } else {
                            self.current_file_text.clone()
                        })
                        .text_xs()
                        .text_color(muted),
                    ),
            )
            // Log output
            .child(
                v_flex()
                    .gap_1()
                    .flex_1()
                    .min_h(px(90.0))
                    .child(Label::new("Log").text_sm().flex_shrink_0())
                    .child(
                        div().flex_1().min_h_0().child(
                            Textarea::new(&self.log_input)
                                .font_family(MONO_FONT_FAMILY)
                                .small()
                                .readonly(true)
                                .h_full(),
                        ),
                    ),
            )
            // Footer
            .child(
                v_flex()
                    .flex_shrink_0()
                    .gap_1()
                    .child(
                        Label::new(
                            "Choose an empty output folder. DLC stays separate. Failed/cancelled runs retain working files.",
                        )
                        .text_xs()
                        .text_color(muted),
                    )
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .child(Label::new(NSTOOL_CREDIT).text_xs().text_color(muted))
                            .child(
                                clickable_button("credits-btn", false)
                                    .label("Credits & licenses")
                                    .ghost()
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.open_credits(window, cx);
                                    })),
                            ),
                    ),
            )
    }
}

fn main() {
    if std::env::args().any(|a| a == "--version" || a == "-V") {
        println!("{APP_NAME} {APP_VERSION}");
        return;
    }

    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(|cx| {
            gpui_kit::init(cx);
            load_embedded_fonts(cx);

            let bounds = Bounds::centered(None, size(px(840.0), px(760.0)), cx);
            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: Some(TitlebarOptions {
                        title: Some(format!("{APP_NAME} {APP_VERSION}").into()),
                        ..Default::default()
                    }),
                    window_min_size: Some(size(px(680.0), px(620.0))),
                    ..Default::default()
                },
                cx,
                |window, cx| cx.new(|cx| UnpackerApp::new(window, cx)),
            )
            .detach_and_log_err(cx);
        });
}
