use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, Receiver, Sender};

enum Msg {
    Line(String),
}

struct App {
    source: String,
    dest: String,
    archive: bool,
    verbose: bool,
    human_readable: bool,
    progress: bool,
    compress: bool,
    delete: bool,
    dry_run: bool,
    stats: bool,
    ssh: bool,
    excludes: String,
    log: String,
    running: bool,
    child: Option<Child>,
    last_status: Option<i32>,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
}

impl Default for App {
    fn default() -> Self {
        let (tx, rx) = channel();
        Self {
            source: String::new(),
            dest: String::new(),
            archive: true,
            verbose: true,
            human_readable: true,
            progress: true,
            compress: false,
            delete: false,
            dry_run: false,
            stats: false,
            ssh: false,
            excludes: String::new(),
            log: String::new(),
            running: false,
            child: None,
            last_status: None,
            tx,
            rx,
        }
    }
}

impl App {
    fn build_args(&self) -> Vec<String> {
        let mut args: Vec<String> = Vec::new();
        if self.archive {
            args.push("-a".to_string());
        }
        if self.verbose {
            args.push("-v".to_string());
        }
        if self.human_readable {
            args.push("-h".to_string());
        }
        if self.progress {
            args.push("--progress".to_string());
        }
        if self.compress {
            args.push("-z".to_string());
        }
        if self.delete {
            args.push("--delete".to_string());
        }
        if self.dry_run {
            args.push("--dry-run".to_string());
        }
        if self.stats {
            args.push("--stats".to_string());
        }
        if self.ssh {
            args.push("-e".to_string());
            args.push("ssh".to_string());
        }
        for line in self.excludes.lines() {
            let pat = line.trim();
            if !pat.is_empty() {
                args.push("--exclude".to_string());
                args.push(pat.to_string());
            }
        }
        args.push(self.source.trim().to_string());
        args.push(self.dest.trim().to_string());
        args
    }

    fn command_preview(&self) -> String {
        let args = self.build_args();
        let mut parts = vec!["rsync".to_string()];
        parts.extend(args.iter().map(|a| shell_quote(a)));
        parts.join(" ")
    }

    fn inputs_valid(&self) -> bool {
        !self.source.trim().is_empty() && !self.dest.trim().is_empty()
    }

    fn start_rsync(&mut self) {
        if self.running || !self.inputs_valid() {
            return;
        }
        let args = self.build_args();
        let preview = self.command_preview();
        self.log.push_str(&format!("$ {preview}\n"));
        match Command::new("rsync")
            .args(&args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
        {
            Ok(mut child) => {
                if let Some(stdout) = child.stdout.take() {
                    let tx = self.tx.clone();
                    std::thread::spawn(move || {
                        for line in BufReader::new(stdout).lines() {
                            match line {
                                Ok(l) => {
                                    if tx.send(Msg::Line(l)).is_err() {
                                        break;
                                    }
                                }
                                Err(_) => break,
                            }
                        }
                    });
                }
                if let Some(stderr) = child.stderr.take() {
                    let tx = self.tx.clone();
                    std::thread::spawn(move || {
                        for line in BufReader::new(stderr).lines() {
                            match line {
                                Ok(l) => {
                                    if tx.send(Msg::Line(l)).is_err() {
                                        break;
                                    }
                                }
                                Err(_) => break,
                            }
                        }
                    });
                }
                self.child = Some(child);
                self.running = true;
                self.last_status = None;
            }
            Err(e) => {
                self.log
                    .push_str(&format!("Erreur : impossible de lancer rsync ({e}).\n"));
            }
        }
    }

    fn stop_rsync(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
            self.running = false;
            self.log.push_str("\n--- Interrompu par l'utilisateur ---\n");
        }
    }

    fn poll(&mut self) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                Msg::Line(l) => {
                    self.log.push_str(&l);
                    self.log.push('\n');
                }
            }
        }
        if let Some(child) = &mut self.child {
            if let Ok(Some(status)) = child.try_wait() {
                let code = status.code().unwrap_or(-1);
                self.running = false;
                self.child = None;
                self.last_status = Some(code);
                self.log
                    .push_str(&format!("\n--- Terminé, code de sortie : {code} ---\n"));
            }
        }
    }
}

fn shell_quote(s: &str) -> String {
    if s.is_empty() {
        return "''".to_string();
    }
    if s.chars()
        .all(|c| c.is_ascii_alphanumeric() || "-_./:@+=,".contains(c))
    {
        s.to_string()
    } else {
        format!("'{}'", s.replace('\'', "'\\''"))
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll();
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("rsync-gui — frontal graphique pour rsync");
            ui.add_space(6.0);

            egui::Grid::new("paths").num_columns(3).spacing([8.0, 6.0]).show(ui, |ui| {
                ui.label("Source :");
                ui.add(
                    egui::TextEdit::singleline(&mut self.source)
                        .hint_text("/chemin/source ou user@host:/chemin")
                        .desired_width(f32::INFINITY),
                );
                if ui.button("Parcourir…").clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .set_title("Choisir le dossier source")
                        .pick_folder()
                    {
                        self.source = path.display().to_string();
                    }
                }
                ui.end_row();

                ui.label("Destination :");
                ui.add(
                    egui::TextEdit::singleline(&mut self.dest)
                        .hint_text("/chemin/destination ou user@host:/chemin")
                        .desired_width(f32::INFINITY),
                );
                if ui.button("Parcourir…").clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .set_title("Choisir le dossier de destination")
                        .pick_folder()
                    {
                        self.dest = path.display().to_string();
                    }
                }
                ui.end_row();
            });

            ui.add_space(6.0);
            ui.separator();
            ui.label(egui::RichText::new("Options").strong());
            egui::Grid::new("options").num_columns(4).spacing([10.0, 6.0]).show(ui, |ui| {
                ui.checkbox(&mut self.archive, "Archive (-a)");
                ui.checkbox(&mut self.verbose, "Verbeux (-v)");
                ui.checkbox(&mut self.human_readable, "Tailles lisibles (-h)");
                ui.checkbox(&mut self.progress, "Progression (--progress)");
                ui.end_row();
                ui.checkbox(&mut self.compress, "Compression (-z)");
                ui.checkbox(&mut self.delete, "Supprimer l'extras (--delete)");
                ui.checkbox(&mut self.dry_run, "Simulation (--dry-run)");
                ui.checkbox(&mut self.stats, "Statistiques (--stats)");
                ui.end_row();
                ui.checkbox(&mut self.ssh, "Destination distante via SSH (-e ssh)");
                ui.end_row();
            });

            ui.add_space(6.0);
            ui.label("Exclusions (un motif --exclude par ligne) :");
            ui.add(
                egui::TextEdit::multiline(&mut self.excludes)
                    .hint_text("*.tmp\nnode_modules/\n.git/")
                    .desired_rows(3)
                    .desired_width(f32::INFINITY),
            );

            ui.add_space(6.0);
            ui.separator();
            ui.label(egui::RichText::new("Commande :").strong());
            let preview = self.command_preview();
            let preview_color = if self.inputs_valid() {
                egui::Color32::from_rgb(120, 180, 120)
            } else {
                egui::Color32::from_rgb(220, 120, 120)
            };
            ui.add(
                egui::TextEdit::multiline(&mut preview.as_str())
                    .font(egui::TextStyle::Monospace)
                    .text_color(preview_color)
                    .desired_rows(2)
                    .desired_width(f32::INFINITY)
                    .interactive(false),
            );

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let run = ui.add_enabled(
                    !self.running && self.inputs_valid(),
                    egui::Button::new("▶ Exécuter rsync"),
                );
                if run.clicked() {
                    self.start_rsync();
                }
                let stop = ui.add_enabled(self.running, egui::Button::new("■ Arrêter"));
                if stop.clicked() {
                    self.stop_rsync();
                }
                if ui.button("📋 Copier la commande").clicked() {
                    ui.output_mut(|o| o.copied_text = self.command_preview());
                }
                if ui.button("🗑 Effacer le journal").clicked() {
                    self.log.clear();
                    self.last_status = None;
                }
            });

            if let Some(code) = self.last_status {
                let (msg, color) = if code == 0 {
                    ("Dernier transfert : OK", egui::Color32::from_rgb(120, 200, 120))
                } else {
                    ("Dernier transfert : ERREUR", egui::Color32::from_rgb(230, 110, 110))
                };
                ui.horizontal(|ui| {
                    ui.colored_label(color, format!("{msg} (code {code})"));
                });
            }

            ui.add_space(6.0);
            ui.separator();
            ui.label(egui::RichText::new("Journal").strong());
            let mut log_view = self.log.clone();
            egui::ScrollArea::vertical()
                .id_salt("log_scroll")
                .stick_to_bottom(true)
                .show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut log_view)
                            .font(egui::TextStyle::Monospace)
                            .desired_rows(12)
                            .desired_width(f32::INFINITY)
                            .interactive(false),
                    );
                });
        });
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([760.0, 700.0])
            .with_title("rsync-gui"),
        ..Default::default()
    };
    eframe::run_native(
        "rsync-gui",
        options,
        Box::new(|_cc| Ok(Box::new(App::default()))),
    )
}
