//! The window: source, output, options, list of sequences, log and progress.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eframe::egui;

use crate::engine::{self, count, duration_text, size_text};
use crate::language::{self, t, Language};

enum Message {
    Line(String, usize, usize),
    Finished(engine::Summary),
}

#[derive(PartialEq)]
enum Dialog {
    None,
    /// Show what will happen and wait for a yes.
    Confirm(Vec<String>),
    Notice(String),
    /// The window should close while files are being processed.
    Close,
}

struct App {
    source: String,
    output: String,
    in_place: bool,
    compression: String,
    threads: usize,
    /// Let the program choose the number of files at once.
    auto_threads: bool,
    /// Skip the check. Only possible with an output folder.
    skip_check: bool,
    recursive: bool,
    copy_extras: bool,
    findings: engine::Findings,
    /// Folder that `findings` came from. The text field may say something else by now.
    loaded: PathBuf,
    files: Vec<PathBuf>,
    on_network: bool,
    /// Header details per sequence, read once. The window redraws up to 60 times a
    /// second, reading the file each time would be too much.
    details: HashMap<String, Vec<String>>,
    info: Vec<String>,
    log: Vec<String>,
    progress: (usize, usize),
    status: String,
    running: bool,
    started: Instant,
    cancel: Arc<AtomicBool>,
    messages: Option<Receiver<Message>>,
    worker: Option<std::thread::JoinHandle<()>>,
    dialog: Dialog,
    close_after_run: bool,
}

impl Default for App {
    fn default() -> Self {
        Self {
            source: String::new(),
            output: String::new(),
            in_place: false,
            compression: "zip".into(),
            threads: 4,
            auto_threads: true,
            skip_check: false,
            recursive: true,
            copy_extras: true,
            findings: Default::default(),
            loaded: PathBuf::new(),
            files: Vec::new(),
            on_network: false,
            details: HashMap::new(),
            info: Vec::new(),
            log: Vec::new(),
            progress: (0, 0),
            status: t!("Choose a source folder."),
            running: false,
            started: Instant::now(),
            cancel: Default::default(),
            messages: None,
            worker: None,
            dialog: Dialog::None,
            close_after_run: false,
        }
    }
}

impl App {
    fn settings(&self) -> engine::Settings {
        engine::Settings {
            compression: self.compression.clone(),
            force: false,
            sequential: false,
            // Originals are always checked. If writing went wrong, there would be
            // nothing left to go back to.
            no_verify: self.skips_check(),
        }
    }

    fn skips_check(&self) -> bool {
        self.skip_check && !self.in_place
    }

    fn output_folder(&self) -> Option<PathBuf> {
        (!self.in_place).then(|| PathBuf::from(self.output.trim()))
    }

    fn load_source(&mut self) {
        self.loaded = PathBuf::from(&self.source);
        self.findings = Default::default();
        self.details.clear();
        self.files.clear();
        self.info.clear();
        if !self.loaded.is_dir() {
            self.status = t!("This is not a folder: {0}", self.loaded.display());
            return;
        }
        self.on_network = engine::is_network_path(&self.loaded);
        self.findings = engine::find(&self.loaded, self.recursive);
        self.files = self.findings.exr_files();
        self.info = self.findings.notes();
        if self.files.is_empty() {
            self.status = t!("No EXR files found in this folder.");
            return;
        }
        if self.auto_threads {
            self.threads = engine::recommended_jobs(&self.files);
        }
        self.status = t!("Ready: {0}.", self.totals());
    }

    fn totals(&self) -> String {
        format!(
            "{}, {}, {}",
            count(self.findings.sequences.len(), "sequence"),
            count(self.files.len(), "EXR file"),
            size_text(self.findings.bytes())
        )
    }

    /// Checks everything and asks for confirmation.
    fn prepare_run(&mut self) {
        // A path typed by hand is not loaded yet. Without this the run would use the
        // files of the previous folder.
        if self.loaded.as_os_str() != self.source.as_str() {
            self.load_source();
        }
        if self.files.is_empty() {
            self.dialog = Dialog::Notice(t!("Choose a source folder with EXR files first."));
            return;
        }
        if !self.in_place && self.output.trim().is_empty() {
            self.dialog = Dialog::Notice(t!(
                "No output folder chosen.\n\nChoose one, or tick \"Replace the originals\"."
            ));
            return;
        }
        let output = self.output_folder();
        self.dialog = match engine::check_run(
            &self.loaded,
            output.as_deref(),
            self.in_place,
            self.recursive,
            &self.settings(),
        ) {
            Ok(()) => Dialog::Confirm(self.confirmation(output)),
            Err(reason) => Dialog::Notice(t!("This does not work: {0}", reason)),
        };
    }

    fn confirmation(&self, output: Option<PathBuf>) -> Vec<String> {
        let mut text = vec![
            self.totals(),
            t!("Method: {0}, lossless", self.compression),
            String::new(),
        ];
        match &output {
            None => {
                text.push(t!("The originals in this folder will be REPLACED:"));
                text.push(self.loaded.display().to_string());
                text.push(t!("Each file only after its check passed. Keep a backup."));
            }
            Some(folder) => {
                text.push(t!("Output folder:"));
                text.push(folder.display().to_string());
                if std::fs::read_dir(folder).is_ok_and(|mut d| d.next().is_some()) {
                    text.push(t!(
                        "It is not empty. Files with the same name will be OVERWRITTEN."
                    ));
                }
                if self.skips_check() {
                    text.push(t!(
                        "The output will NOT be checked. The originals stay as they are."
                    ));
                }
            }
        }
        let extras = self.findings.extras.len();
        if extras > 0 {
            text.push(String::new());
            let files = count(extras, "other file");
            let size = size_text(self.findings.extra_bytes());
            text.push(if self.in_place {
                t!("{0} ({1}) will be left alone.", files, size)
            } else if self.copy_extras {
                t!("{0} ({1}) will be copied unchanged.", files, size)
            } else {
                t!(
                    "{0} ({1}) will NOT be copied. The output folder will have gaps there.",
                    files,
                    size
                )
            });
        }
        let left_out = self.findings.read_errors.len() + self.findings.skipped.len();
        if left_out > 0 {
            text.push(String::new());
            text.push(t!(
                "WARNING: {0} entries of the source are left out, see the list.",
                left_out
            ));
        }
        text
    }

    fn start_run(&mut self, ctx: &egui::Context) {
        let output = self.output_folder();
        let jobs = engine::build_jobs(
            &self.findings,
            &self.loaded,
            output.as_deref(),
            self.copy_extras,
        );
        let settings = self.settings();
        let threads = self.threads.max(1);

        self.log = vec![
            format!("{} -> {}", count(jobs.len(), "file"), settings.compression),
            match &output {
                None => t!("Replacing the originals"),
                Some(folder) => t!("Output folder: {0}", folder.display()),
            },
            if settings.no_verify {
                t!("Check: OFF")
            } else {
                t!("Check: every file is read again and compared")
            },
            "-".repeat(60),
        ];
        self.progress = (0, jobs.len());
        self.started = Instant::now();
        self.running = true;
        self.cancel = Default::default();

        let (sender, receiver) = channel();
        self.messages = Some(receiver);
        let cancel = self.cancel.clone();
        let findings = self.findings.clone();
        let ctx = ctx.clone();
        self.worker = Some(std::thread::spawn(move || {
            let on_line = |text: String, done: usize, total: usize| {
                let _ = sender.send(Message::Line(text, done, total));
                ctx.request_repaint();
            };
            let summary = engine::run(&jobs, &findings, &settings, threads, &on_line, &cancel);
            let _ = sender.send(Message::Finished(summary));
            ctx.request_repaint();
        }));
    }

    fn cancel_run(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
        self.status = t!("Cancelling, finishing the current files ...");
    }

    fn progress_text(&self) -> String {
        let (done, total) = self.progress;
        let elapsed = self.started.elapsed().as_secs_f64();
        let mut text = if done == 0 {
            t!("Working ...")
        } else {
            t!("{0} of {1}", done, total)
        };
        text.push_str(&format!("   {}", t!("{0} elapsed", duration_text(elapsed))));
        // Small copied files come first and finish at once. An estimate from them alone
        // would be far too short.
        if done >= self.threads && done < total {
            let left = elapsed / done as f64 * (total - done) as f64;
            text.push_str(&format!("   {}", t!("about {0} left", duration_text(left))));
        }
        text
    }

    fn receive_messages(&mut self) {
        let Some(messages) = self.messages.take() else {
            return;
        };
        loop {
            match messages.try_recv() {
                Ok(Message::Line(text, done, total)) => {
                    self.log.push(text);
                    self.progress = (done, total);
                }
                Ok(Message::Finished(summary)) => return self.finish_run(&summary),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    // Ended without a summary. The window must not wait forever.
                    self.running = false;
                    self.status = t!("The run stopped unexpectedly.");
                    return;
                }
            }
        }
        self.messages = Some(messages);
        // In every frame and not only after a file, so that the clock keeps running while
        // large files are on their way.
        if !self.cancel.load(Ordering::Relaxed) {
            self.status = self.progress_text();
        }
    }

    fn finish_run(&mut self, s: &engine::Summary) {
        self.running = false;
        // The files have changed, so read the folder again. That sets its own status.
        self.load_source();
        let time = duration_text(s.seconds);
        self.status = if s.cancelled {
            t!("Cancelled after {0}.", time)
        } else if s.has_errors() {
            t!(
                "Finished in {0}, but {1} failed and there were {2}.",
                time,
                count(s.failed, "file"),
                count(s.read_errors, "read error")
            )
        } else {
            t!("Finished in {0}, {1}.", time, s.throughput())
        };
    }

    /// Holds back the closing of the window while files are being processed.
    fn handle_close(&mut self, ctx: &egui::Context) {
        if self.running {
            if ctx.input(|i| i.viewport().close_requested()) {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                if !self.close_after_run {
                    self.dialog = Dialog::Close;
                }
            }
            return;
        }
        if self.dialog == Dialog::Close {
            self.dialog = Dialog::None;
        }
        if std::mem::take(&mut self.close_after_run) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    // ------------------------------------------------------------ drawing

    fn draw(&mut self, root: &mut egui::Ui) {
        let ctx = root.ctx().clone();
        self.receive_messages();
        self.handle_close(&ctx);
        self.draw_dialog(&ctx);

        // Inputs are locked while a question is open or files are being processed.
        // Otherwise someone could tick "Replace the originals" after confirming, and
        // something else would start than what was confirmed.
        let unlocked = !self.running && self.dialog == Dialog::None;
        egui::Panel::bottom("actions").show(root, |ui| self.draw_actions(ui, unlocked));
        egui::CentralPanel::default().show(root, |ui| {
            ui.add_enabled_ui(unlocked, |ui| self.draw_options(ui));
            ui.add_space(4.0);
            ui.separator();
            self.draw_lists(ui);
        });
        if self.running {
            ctx.request_repaint_after(Duration::from_millis(150));
        }
    }

    fn draw_dialog(&mut self, ctx: &egui::Context) {
        let (title, lines, yes, no) = match &self.dialog {
            Dialog::None => return,
            Dialog::Confirm(text) => (
                t!("Start now?"),
                text.clone(),
                Some(t!("Start")),
                t!("Go back"),
            ),
            Dialog::Notice(text) => (t!("Please check"), vec![text.clone()], None, t!("OK")),
            Dialog::Close => (
                t!("Files are still being processed"),
                vec![
                    t!("The current files will be finished, the others stay as they are."),
                    t!("Then the window closes."),
                ],
                Some(t!("Stop and close")),
                t!("Keep working"),
            ),
        };
        let (mut accepted, mut dismissed) = (false, false);
        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                for line in &lines {
                    ui.label(line);
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    accepted = yes.is_some_and(|text| ui.button(text).clicked());
                    dismissed = ui.button(no).clicked();
                });
            });
        if accepted {
            match std::mem::replace(&mut self.dialog, Dialog::None) {
                Dialog::Close => {
                    self.close_after_run = true;
                    self.cancel_run();
                }
                _ => self.start_run(ctx),
            }
        } else if dismissed {
            self.dialog = Dialog::None;
        }
    }

    fn draw_actions(&mut self, ui: &mut egui::Ui, unlocked: bool) {
        ui.add_space(6.0);
        let (done, total) = self.progress;
        let fraction = done as f32 / total.max(1) as f32;
        ui.add(egui::ProgressBar::new(fraction).show_percentage());
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let ready = unlocked && !self.source.trim().is_empty();
            if ui
                .add_enabled(ready, egui::Button::new(t!("Compress")))
                .clicked()
            {
                self.prepare_run();
            }
            if ui
                .add_enabled(self.running, egui::Button::new(t!("Cancel")))
                .clicked()
            {
                self.cancel_run();
            }
            ui.label(&self.status);
        });
        ui.add_space(6.0);
    }

    fn draw_options(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            row_label(ui, t!("Source folder"));
            // Buttons are placed from the right, the text field takes the rest.
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(t!("Reload")).clicked() {
                    self.load_source();
                }
                if folder_field(ui, &mut self.source) {
                    self.load_source();
                }
            });
        });
        ui.horizontal(|ui| {
            row_label(ui, t!("Output folder"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_enabled_ui(!self.in_place, |ui| folder_field(ui, &mut self.output));
            });
        });
        ui.horizontal(|ui| {
            ui.checkbox(
                &mut self.in_place,
                t!("Replace the originals (no output folder)"),
            );
            ui.add_space(16.0);
            ui.add_enabled_ui(!self.in_place, |ui| {
                ui.checkbox(&mut self.skip_check, t!("Do not check the output"));
            });
        });
        ui.horizontal(|ui| {
            if ui
                .checkbox(&mut self.recursive, t!("Include subfolders"))
                .changed()
                && !self.source.is_empty()
            {
                self.load_source();
            }
            ui.add_space(16.0);
            ui.add_enabled_ui(!self.in_place, |ui| {
                ui.checkbox(&mut self.copy_extras, t!("Copy other files too"))
                    .on_hover_text(
                        t!("Copies PNG, MOV, JSON and everything else unchanged. Without them the output folder has gaps."),
                    );
            });
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let label = |name: &str| format!("{name} - {}", engine::method_description(name));
            ui.label(t!("Method"));
            egui::ComboBox::from_id_salt("method")
                .selected_text(label(&self.compression))
                .width(360.0)
                .show_ui(ui, |ui| {
                    for name in engine::METHODS {
                        ui.selectable_value(&mut self.compression, name.to_string(), label(name));
                    }
                });
            ui.label(t!("Files at once"));
            if ui.checkbox(&mut self.auto_threads, t!("automatic")).changed()
                && self.auto_threads
                && !self.files.is_empty()
            {
                self.threads = engine::recommended_jobs(&self.files);
            }
            ui.add_enabled(
                !self.auto_threads,
                egui::DragValue::new(&mut self.threads).range(1..=64),
            );
            if self.on_network {
                ui.label(t!("network drive")).on_hover_text(
                    t!("The connection usually sets the pace here. If a run is slow, try another number of files at once."),
                );
            }
        });
        let (color, text) = if self.skips_check() {
            (
                egui::Color32::from_rgb(200, 90, 20),
                t!("Lossless. The output will NOT be checked."),
            )
        } else {
            (
                egui::Color32::from_rgb(60, 150, 60),
                t!("Lossless. Every file is read again and compared with the original."),
            )
        };
        ui.horizontal(|ui| {
            ui.colored_label(color, text);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                self.draw_language(ui);
            });
        });
    }

    fn draw_language(&mut self, ui: &mut egui::Ui) {
        let before = language::get();
        let mut chosen = before;
        egui::ComboBox::from_id_salt("language")
            .selected_text(before.name())
            .show_ui(ui, |ui| {
                for language in Language::ALL {
                    ui.selectable_value(&mut chosen, language, language.name());
                }
            })
            .response
            .on_hover_text(t!("Language"));
        if chosen != before {
            self.set_language(chosen);
        }
    }

    /// The list and the status hold finished text, so they are made again. The log stays
    /// in the language it was written in.
    fn set_language(&mut self, language: Language) {
        language::set(language);
        if self.source.trim().is_empty() {
            self.status = t!("Choose a source folder.");
        } else {
            self.load_source();
        }
    }

    fn draw_lists(&mut self, ui: &mut egui::Ui) {
        // Before a run there is no log, so the list gets most of the space.
        let height = ui.available_height();
        let share = if self.log.is_empty() { 0.82 } else { 0.55 };

        ui.label(t!("Sequences"));
        let background = ui.visuals().extreme_bg_color;
        egui::Frame::NONE
            .fill(background)
            .inner_margin(8)
            .show(ui, |ui| {
                egui::ScrollArea::both()
                    .id_salt("sequences")
                    .max_height((height * share - 48.0).max(80.0))
                    .auto_shrink([false, false])
                    .show(ui, |ui| self.draw_sequences(ui));
            });
        ui.separator();
        ui.label(t!("Log"));
        egui::ScrollArea::both()
            .id_salt("log")
            .max_height((height * (1.0 - share) - 30.0).max(60.0))
            .auto_shrink([false, false])
            .stick_to_bottom(true)
            .show(ui, |ui| {
                for line in &self.log {
                    ui.monospace(line);
                }
            });
    }

    fn draw_sequences(&mut self, ui: &mut egui::Ui) {
        for note in &self.info {
            ui.monospace(note);
        }
        let only_one = self.findings.sequences.len() == 1;
        for s in &self.findings.sequences {
            // Two sequences in different subfolders can have the same pattern.
            let id = format!("{}|{}", s.folder.display(), s.pattern);
            egui::CollapsingHeader::new(egui::RichText::new(engine::sequence_line(s)).monospace())
                .id_salt(&id)
                .default_open(only_one)
                .show(ui, |ui| {
                    let lines = self
                        .details
                        .entry(id.clone())
                        .or_insert_with(|| engine::describe(&s.files[0]));
                    for line in lines {
                        ui.monospace(line.as_str());
                    }
                });
        }
        let extras = &self.findings.extras;
        if !extras.is_empty() {
            let title = t!(
                "{0}, not compressed: {1}",
                count(extras.len(), "other file"),
                size_text(self.findings.extra_bytes())
            );
            egui::CollapsingHeader::new(egui::RichText::new(title).monospace())
                .id_salt("extras")
                .show(ui, |ui| {
                    for (path, bytes) in extras {
                        ui.monospace(format!("{}  ({})", path.display(), size_text(*bytes)));
                    }
                });
        }
    }
}

/// A label with the same width in both rows, so that the text fields line up.
fn row_label(ui: &mut egui::Ui, text: String) {
    let size = egui::vec2(125.0, ui.spacing().interact_size.y);
    let layout = egui::Layout::left_to_right(egui::Align::Center);
    ui.allocate_ui_with_layout(size, layout, |ui| {
        ui.set_min_width(size.x);
        ui.label(text);
    });
}

/// A button for the folder dialog and a text field. Returns true after a choice.
fn folder_field(ui: &mut egui::Ui, text: &mut String) -> bool {
    let mut chosen = false;
    if ui.button(t!("Browse ...")).clicked() {
        if let Some(folder) = rfd::FileDialog::new().pick_folder() {
            *text = folder.display().to_string();
            chosen = true;
        }
    }
    ui.add_sized(
        [ui.available_width(), 22.0],
        egui::TextEdit::singleline(text),
    );
    chosen
}

impl eframe::App for App {
    fn ui(&mut self, root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(root);
    }

    /// Last resort if the program ends without the question, for example with Cmd+Q:
    /// start no new files and let the current ones finish.
    fn on_exit(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

/// Uses the fonts of the system where their place is known. A missing file is no error,
/// the fonts that come with egui stay as the fallback.
fn system_fonts() -> egui::FontDefinitions {
    let (text, mono): (&[&str], &[&str]) = if cfg!(windows) {
        (
            &[r"C:\Windows\Fonts\segoeui.ttf"],
            &[
                r"C:\Windows\Fonts\CascadiaMono.ttf",
                r"C:\Windows\Fonts\consola.ttf",
            ],
        )
    } else if cfg!(target_os = "macos") {
        (
            &["/System/Library/Fonts/SFNS.ttf"],
            &[
                "/System/Library/Fonts/SFNSMono.ttf",
                "/System/Library/Fonts/Menlo.ttc",
            ],
        )
    } else {
        // Linux distributions keep their fonts in different places.
        (&[], &[])
    };
    let mut fonts = egui::FontDefinitions::default();
    for (name, family, paths) in [
        ("system-text", egui::FontFamily::Proportional, text),
        ("system-mono", egui::FontFamily::Monospace, mono),
    ] {
        if let Some(bytes) = paths.iter().find_map(|p| std::fs::read(p).ok()) {
            fonts
                .font_data
                .insert(name.into(), Arc::new(egui::FontData::from_owned(bytes)));
            fonts
                .families
                .entry(family)
                .or_default()
                .insert(0, name.into());
        }
    }
    fonts
}

fn set_style(ctx: &egui::Context) {
    ctx.set_fonts(system_fonts());
    ctx.all_styles_mut(|style| {
        use egui::{FontFamily::Monospace, FontFamily::Proportional, FontId, TextStyle};
        style.text_styles = [
            (TextStyle::Heading, FontId::new(19.0, Proportional)),
            (TextStyle::Body, FontId::new(15.0, Proportional)),
            (TextStyle::Button, FontId::new(15.0, Proportional)),
            (TextStyle::Small, FontId::new(12.0, Proportional)),
            // A little smaller, so that a sequence fits into one line.
            (TextStyle::Monospace, FontId::new(13.0, Monospace)),
        ]
        .into();
        style.spacing.item_spacing = egui::vec2(8.0, 6.0);
        style.spacing.button_padding = egui::vec2(12.0, 6.0);
        style.spacing.interact_size.y = 26.0;
    });
}

/// Smallest size of the window. The options fit into this width in every language.
const SMALLEST: [f32; 2] = [880.0, 600.0];

pub fn start() -> eframe::Result<()> {
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"))
        .expect("the embedded icon is a valid PNG");
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1080.0, 820.0])
            .with_min_inner_size(SMALLEST)
            .with_icon(icon),
        ..Default::default()
    };
    eframe::run_native(
        "Organics EXR Compressor",
        options,
        Box::new(|cc| {
            set_style(&cc.egui_ctx);
            Ok(Box::new(App::default()))
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Draws one frame without a window and returns the commands for the window.
    fn frame(app: &mut App, ctx: &egui::Context, close: bool) -> Vec<egui::ViewportCommand> {
        let mut input = egui::RawInput::default();
        if close {
            let root = input.viewports.entry(egui::ViewportId::ROOT).or_default();
            root.events.push(egui::ViewportEvent::Close);
        }
        let mut output = ctx.run_ui(input, |ui| app.draw(ui));
        output.textures_delta.clear();
        output.viewport_output[&egui::ViewportId::ROOT]
            .commands
            .clone()
    }

    #[test]
    fn closing_during_a_run_asks_first() {
        let ctx = egui::Context::default();
        let (sender, receiver) = channel();
        let mut app = App {
            running: true,
            messages: Some(receiver),
            ..Default::default()
        };
        let commands = frame(&mut app, &ctx, true);
        assert!(commands.contains(&egui::ViewportCommand::CancelClose));
        assert!(app.dialog == Dialog::Close);
        assert!(
            !app.cancel.load(Ordering::Relaxed),
            "keeps working without an answer"
        );

        // "Stop and close": the window closes only after the last message.
        app.dialog = Dialog::None;
        app.close_after_run = true;
        app.cancel_run();
        let commands = frame(&mut app, &ctx, true);
        assert!(commands.contains(&egui::ViewportCommand::CancelClose));
        assert!(!commands.contains(&egui::ViewportCommand::Close));
        sender.send(Message::Finished(Default::default())).unwrap();
        assert!(frame(&mut app, &ctx, false).contains(&egui::ViewportCommand::Close));
    }

    #[test]
    fn closing_without_a_run_just_closes() {
        let commands = frame(&mut App::default(), &egui::Context::default(), true);
        assert!(!commands.contains(&egui::ViewportCommand::CancelClose));
    }

    #[test]
    fn the_clock_runs_while_the_first_files_take_long() {
        let ctx = egui::Context::default();
        let (sender, receiver) = channel();
        let mut app = App {
            running: true,
            messages: Some(receiver),
            threads: 2,
            progress: (0, 4),
            started: Instant::now().checked_sub(Duration::from_secs(20)).unwrap(),
            ..Default::default()
        };
        frame(&mut app, &ctx, false);
        assert!(app.status.contains("elapsed"), "{}", app.status);
        // Two files run at once, so the first one alone says little about the rest.
        for (done, estimate) in [(1, false), (2, true)] {
            sender.send(Message::Line("x".into(), done, 4)).unwrap();
            frame(&mut app, &ctx, false);
            assert_eq!(app.status.contains("left"), estimate, "{}", app.status);
        }
    }

    #[test]
    fn a_worker_that_died_does_not_block_the_window() {
        let (sender, receiver) = channel();
        drop(sender);
        let mut app = App {
            running: true,
            messages: Some(receiver),
            ..Default::default()
        };
        frame(&mut app, &egui::Context::default(), false);
        assert!(!app.running);
    }

    #[test]
    fn output_equal_to_source_never_gets_to_the_confirmation() {
        let folder = std::env::temp_dir().join(format!("oec_gui_{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let color = |_, _| (0.1_f32, 0.2_f32, 0.3_f32, 1.0_f32);
        exr::prelude::write_rgba_file(folder.join("a.exr"), 4, 4, color).unwrap();
        let mut app = App {
            source: folder.display().to_string(),
            output: folder.join(".").display().to_string(),
            ..Default::default()
        };
        app.prepare_run();
        assert!(matches!(app.dialog, Dialog::Notice(_)));
        app.in_place = true;
        app.prepare_run();
        assert!(matches!(app.dialog, Dialog::Confirm(_)));
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn system_fonts_can_be_used() {
        let ctx = egui::Context::default();
        ctx.set_fonts(system_fonts());
        let mut app = App {
            log: vec!["0123 abc".into()],
            ..Default::default()
        };
        frame(&mut app, &ctx, false);
        frame(&mut app, &ctx, false);
    }

    /// Every text in the window, together with the place it takes up. Loading the system
    /// fonts takes a while, so a test keeps one context.
    fn texts(
        ctx: &egui::Context,
        app: &mut App,
        language: Language,
        width: f32,
    ) -> Vec<(String, egui::Rect)> {
        fn collect(shape: &egui::Shape, texts: &mut Vec<(String, egui::Rect)>) {
            match shape {
                egui::Shape::Text(t) => {
                    texts.push((t.galley.text().to_string(), t.visual_bounding_rect()));
                }
                egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| collect(s, texts)),
                _ => {}
            }
        }
        language::set(language);
        let size = egui::vec2(width, 2000.0);
        let mut found = Vec::new();
        // A dialog needs a first frame to measure itself.
        for _ in 0..3 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| app.draw(ui));
            output.textures_delta.clear();
            found.clear();
            output
                .shapes
                .iter()
                .for_each(|s| collect(&s.shape, &mut found));
        }
        language::set(Language::English);
        found
    }

    #[test]
    fn no_text_of_the_window_stays_english() {
        let ctx = egui::Context::default();
        set_style(&ctx);
        // Network note, both states of the check, and all dialogs.
        let app = |dialog: Dialog, skip_check: bool| App {
            status: String::new(),
            on_network: true,
            skip_check,
            dialog,
            ..Default::default()
        };
        for make in [
            || Dialog::None,
            || Dialog::Close,
            || Dialog::Confirm(Vec::new()),
            || Dialog::Notice(String::new()),
        ] {
            for skip in [false, true] {
                let english = texts(&ctx, &mut app(make(), skip), Language::English, 1080.0);
                assert!(english.iter().any(|(t, _)| t == "Source folder"));
                for language in [Language::German, Language::Spanish] {
                    let other = texts(&ctx, &mut app(make(), skip), language, 1080.0);
                    assert_eq!(english.len(), other.len());
                    for (text, _) in &other {
                        // The percentage, the number of files at once, and a word that
                        // is the same in German.
                        let same = ["", "0%", "4", "OK"].contains(&text.as_str());
                        assert!(
                            same || !english.iter().any(|(e, _)| e == text),
                            "{language:?}: {text}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn changing_the_language_translates_the_status() {
        let mut app = App::default();
        assert_eq!(app.status, "Choose a source folder.");
        app.set_language(Language::German);
        assert_eq!(app.status, "Wähle einen Quellordner.");
        app.source = "/this/does/not/exist".into();
        app.set_language(Language::Spanish);
        assert_eq!(app.status, "Esto no es una carpeta: /this/does/not/exist");
        app.set_language(Language::English);
    }

    #[test]
    fn texts_do_not_overlap_in_the_smallest_window() {
        let ctx = egui::Context::default();
        set_style(&ctx);
        for language in Language::ALL {
            for skip_check in [false, true] {
                let mut app = App {
                    on_network: true,
                    skip_check,
                    ..Default::default()
                };
                let mut texts = texts(&ctx, &mut app, language, SMALLEST[0]);
                // The empty text fields.
                texts.retain(|(text, _)| !text.is_empty());
                for (i, (a, place)) in texts.iter().enumerate() {
                    assert!(place.right() <= SMALLEST[0], "{language:?}, cut off: {a}");
                    for (b, other) in &texts[i + 1..] {
                        let shared = place.intersect(*other);
                        let overlap = shared.width() > 1.0 && shared.height() > 1.0;
                        assert!(!overlap, "{language:?}: {a} / {b}");
                    }
                }
            }
        }
    }
}
