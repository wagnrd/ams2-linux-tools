//! GTK4/libadwaita shell for ams2-tools.
//!
//! Thin presentation layer over `core::Session` (D9/D10): this module owns
//! widgets, dialogs, background-thread marshalling and visual state only.
//! Every mutation, validation, conflict check and state update is delegated to
//! `core::Session`.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

use adw::gio;
use adw::glib;
use adw::gtk;
use adw::prelude::*;
use libadwaita as adw;

use ams2_tools_core::reshade::{InstallOutcome, ReShadeStatus, UninstallOutcome};
use ams2_tools_core::{Error, Session};

use crate::model::{self, PresetList};

/// Reverse-DNS application id used when the GUI is eventually packaged (D4).
const APP_ID: &str = "io.github.wagnrd.Ams2Tools";

enum OperationResult {
    Installed(Result<InstallOutcome, Error>),
    Uninstalled(Result<UninstallOutcome, Error>),
}

/// Launch the GTK application.
pub fn run() -> glib::ExitCode {
    let app = adw::Application::builder().application_id(APP_ID).build();
    app.connect_activate(on_activate);
    app.run()
}

fn on_activate(app: &adw::Application) {
    if let Some(window) = app.active_window() {
        window.present();
        return;
    }
    let ui = build_ui(app);
    ui.reload_session();
    ui.window.present();
}

struct Ui {
    window: adw::ApplicationWindow,
    session: RefCell<Option<Session>>,
    status: RefCell<Option<ReShadeStatus>>,
    presets: RefCell<PresetList>,
    busy: Cell<bool>,
    busy_text: RefCell<String>,
    stack: gtk::Stack,
    error_page: adw::StatusPage,
    retry_button: gtk::Button,
    status_label: gtk::Label,
    spinner: gtk::Spinner,
    install_button: gtk::Button,
    preset_radios: Vec<gtk::CheckButton>,
    preset_badges: Vec<gtk::Label>,
    game_group: adw::PreferencesGroup,
    game_rows: RefCell<Vec<adw::ActionRow>>,
    refresh_action: gio::SimpleAction,
    install_download_action: gio::SimpleAction,
    install_file_action: gio::SimpleAction,
    uninstall_action: gio::SimpleAction,
    details_action: gio::SimpleAction,
    about_action: gio::SimpleAction,
}

fn build_ui(app: &adw::Application) -> Rc<Ui> {
    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("AMS2 Tools")
        .default_width(900)
        .default_height(700)
        .build();

    let refresh_action = gio::SimpleAction::new("refresh", None);
    let install_download_action = gio::SimpleAction::new("install-download", None);
    let install_file_action = gio::SimpleAction::new("install-from-file", None);
    let uninstall_action = gio::SimpleAction::new("uninstall", None);
    let details_action = gio::SimpleAction::new("details", None);
    let about_action = gio::SimpleAction::new("about", None);
    window.add_action(&refresh_action);
    window.add_action(&install_download_action);
    window.add_action(&install_file_action);
    window.add_action(&uninstall_action);
    window.add_action(&details_action);
    window.add_action(&about_action);

    let menu = gio::Menu::new();
    menu.append(
        Some("Download and Install ReShade…"),
        Some("win.install-download"),
    );
    menu.append(
        Some("Install ReShade from File…"),
        Some("win.install-from-file"),
    );
    menu.append(Some("Uninstall ReShade…"), Some("win.uninstall"));
    menu.append(Some("Game & Status Details"), Some("win.details"));
    menu.append(Some("Refresh Status"), Some("win.refresh"));
    menu.append(Some("About AMS2 Tools"), Some("win.about"));

    let menu_button = gtk::MenuButton::builder()
        .icon_name("open-menu-symbolic")
        .tooltip_text("Main menu")
        .menu_model(&menu)
        .build();

    let header = adw::HeaderBar::new();
    let title = adw::WindowTitle::new("AMS2 Tools", "Automobilista 2 mod manager");
    header.set_title_widget(Some(&title));
    header.pack_end(&menu_button);

    // ReShade section header: colored status text + Install button that
    // disappears once ReShade is installed, plus a spinner while working.
    let status_label = gtk::Label::new(None);
    status_label.set_valign(gtk::Align::Center);
    status_label.add_css_class(model::STATUS_NOT_INSTALLED_CLASS);

    let spinner = gtk::Spinner::new();
    spinner.set_valign(gtk::Align::Center);
    spinner.set_visible(false);

    let install_button = gtk::Button::with_label("Install");
    install_button.add_css_class("suggested-action");
    install_button.set_valign(gtk::Align::Center);
    install_button.set_tooltip_text(Some("Download and install ReShade"));

    let header_suffix = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    header_suffix.set_valign(gtk::Align::Center);
    header_suffix.append(&status_label);
    header_suffix.append(&spinner);
    header_suffix.append(&install_button);

    let reshade_group = adw::PreferencesGroup::new();
    reshade_group.set_title("ReShade");
    reshade_group.set_description(Some(
        "ReShade presets are treated as mods. Preset add/remove/edit is not yet part \
         of core, so three example presets are shown as placeholders. Only one ReShade \
         preset can be active at a time.",
    ));
    reshade_group.set_header_suffix(Some(&header_suffix));

    let presets = PresetList::new();
    let mut preset_radios = Vec::new();
    let mut preset_badges = Vec::new();
    let mut first_radio: Option<gtk::CheckButton> = None;
    for (index, preset) in model::EXAMPLE_PRESETS.iter().enumerate() {
        let row = adw::ActionRow::builder()
            .title(preset.name)
            .subtitle(preset.description)
            .build();

        let radio = gtk::CheckButton::new();
        radio.set_valign(gtk::Align::Center);
        radio.set_tooltip_text(Some("Use this ReShade preset"));
        if let Some(first) = &first_radio {
            radio.set_group(Some(first));
        } else {
            first_radio = Some(radio.clone());
        }
        let active = presets.is_active(index);
        radio.set_active(active);

        let badge = gtk::Label::new(Some("Active"));
        badge.add_css_class("accent");
        badge.add_css_class("caption");
        badge.set_valign(gtk::Align::Center);
        badge.set_visible(active);

        row.add_prefix(&radio);
        row.add_suffix(&badge);
        row.set_activatable(true);
        row.set_activatable_widget(Some(&radio));
        let radio_for_row = radio.clone();
        row.connect_activated(move |_| {
            radio_for_row.set_active(true);
        });
        reshade_group.add(&row);

        preset_radios.push(radio);
        preset_badges.push(badge);
    }

    let game_group = adw::PreferencesGroup::new();
    game_group.set_title("Automobilista 2");
    game_group.set_description(Some(
        "Game installation discovered at runtime from the Steam libraries.",
    ));

    let preferences_page = adw::PreferencesPage::new();
    preferences_page.add(&reshade_group);
    preferences_page.add(&game_group);

    let scrolled = gtk::ScrolledWindow::new();
    scrolled.set_hscrollbar_policy(gtk::PolicyType::Never);
    scrolled.set_hexpand(true);
    scrolled.set_vexpand(true);
    scrolled.set_child(Some(&preferences_page));

    let retry_button = gtk::Button::with_label("Try Again");
    retry_button.add_css_class("pill");
    retry_button.add_css_class("suggested-action");
    retry_button.set_halign(gtk::Align::Center);

    let error_page = adw::StatusPage::builder()
        .icon_name("dialog-error-symbolic")
        .title("Could not locate Automobilista 2")
        .build();
    error_page.set_child(Some(&retry_button));

    let stack = gtk::Stack::new();
    stack.add_named(&scrolled, Some("main"));
    stack.add_named(&error_page, Some("error"));
    stack.set_visible_child_name("main");

    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&header);
    toolbar.set_content(Some(&stack));
    window.set_content(Some(&toolbar));

    let ui = Rc::new(Ui {
        window,
        session: RefCell::new(None),
        status: RefCell::new(None),
        presets: RefCell::new(presets),
        busy: Cell::new(false),
        busy_text: RefCell::new(String::new()),
        stack,
        error_page,
        retry_button,
        status_label,
        spinner,
        install_button,
        preset_radios,
        preset_badges,
        game_group,
        game_rows: RefCell::new(Vec::new()),
        refresh_action,
        install_download_action,
        install_file_action,
        uninstall_action,
        details_action,
        about_action,
    });
    ui.wire_events();
    ui
}

fn info_row(title: &str, value: &str) -> adw::ActionRow {
    let row = adw::ActionRow::builder()
        .title(title)
        .subtitle(value)
        .build();
    row.set_subtitle_selectable(true);
    row.set_subtitle_lines(0);
    row
}

impl Ui {
    fn wire_events(self: &Rc<Self>) {
        {
            let weak = Rc::downgrade(self);
            self.install_button.connect_clicked(move |_| {
                if let Some(ui) = weak.upgrade() {
                    ui.confirm_download_install();
                }
            });
        }

        for (index, radio) in self.preset_radios.iter().enumerate() {
            let weak = Rc::downgrade(self);
            radio.connect_toggled(move |button| {
                if !button.is_active() {
                    return;
                }
                if let Some(ui) = weak.upgrade() {
                    ui.select_preset(index);
                }
            });
        }

        {
            let weak = Rc::downgrade(self);
            self.retry_button.connect_clicked(move |_| {
                if let Some(ui) = weak.upgrade() {
                    ui.reload_session();
                }
            });
        }

        {
            let weak = Rc::downgrade(self);
            self.install_download_action.connect_activate(move |_, _| {
                if let Some(ui) = weak.upgrade() {
                    ui.confirm_download_install();
                }
            });
        }
        {
            let weak = Rc::downgrade(self);
            self.refresh_action.connect_activate(move |_, _| {
                if let Some(ui) = weak.upgrade() {
                    ui.reload_session();
                }
            });
        }
        {
            let weak = Rc::downgrade(self);
            self.install_file_action.connect_activate(move |_, _| {
                if let Some(ui) = weak.upgrade() {
                    ui.show_install_from_file_dialog();
                }
            });
        }
        {
            let weak = Rc::downgrade(self);
            self.uninstall_action.connect_activate(move |_, _| {
                if let Some(ui) = weak.upgrade() {
                    ui.confirm_uninstall();
                }
            });
        }
        {
            let weak = Rc::downgrade(self);
            self.details_action.connect_activate(move |_, _| {
                if let Some(ui) = weak.upgrade() {
                    ui.show_details_dialog();
                }
            });
        }
        {
            let weak = Rc::downgrade(self);
            self.about_action.connect_activate(move |_, _| {
                if let Some(ui) = weak.upgrade() {
                    ui.show_about_dialog();
                }
            });
        }
    }

    fn select_preset(&self, index: usize) {
        self.presets.borrow_mut().select(index);
        let active = self.presets.borrow().active_index();
        for (i, badge) in self.preset_badges.iter().enumerate() {
            badge.set_visible(i == active);
        }
    }

    fn reload_session(self: &Rc<Self>) {
        if self.busy.get() {
            return;
        }
        match Session::discover() {
            Ok(session) => match session.status() {
                Ok(status) => {
                    *self.session.borrow_mut() = Some(session);
                    *self.status.borrow_mut() = Some(status);
                    self.clear_game_rows();
                    self.update_game_rows();
                    self.stack.set_visible_child_name("main");
                    self.update_reshade_header();
                }
                Err(error) => {
                    *self.session.borrow_mut() = None;
                    *self.status.borrow_mut() = None;
                    self.clear_game_rows();
                    self.show_session_error("Could not inspect ReShade status", &error);
                }
            },
            Err(error) => {
                *self.session.borrow_mut() = None;
                *self.status.borrow_mut() = None;
                self.clear_game_rows();
                let title = match &error {
                    Error::GameNotFound(_) | Error::ExecutableNotFound(_) => {
                        "Could not locate Automobilista 2"
                    }
                    _ => "Could not open ams2-tools session",
                };
                self.show_session_error(title, &error);
            }
        }
    }

    fn show_session_error(&self, title: &str, error: &Error) {
        self.error_page.set_title(title);
        self.error_page.set_description(Some(&error.to_string()));
        self.stack.set_visible_child_name("error");
        self.update_reshade_header();
    }

    fn clear_game_rows(&self) {
        for row in self.game_rows.borrow_mut().drain(..) {
            self.game_group.remove(&row);
        }
    }

    fn update_game_rows(&self) {
        let rows = {
            let session = self.session.borrow();
            let Some(session) = session.as_ref() else {
                return;
            };
            model::game_info_rows(session.game(), session.state_path())
        };
        let mut stored = self.game_rows.borrow_mut();
        for (title, value) in rows {
            let row = info_row(&title, &value);
            self.game_group.add(&row);
            stored.push(row);
        }
    }

    fn update_reshade_header(&self) {
        if self.busy.get() {
            self.status_label
                .remove_css_class(model::STATUS_NOT_INSTALLED_CLASS);
            self.status_label
                .remove_css_class(model::STATUS_INSTALLED_CLASS);
            self.status_label.set_text(&self.busy_text.borrow());
            self.install_button.set_visible(false);
            self.spinner.set_visible(true);
            self.spinner.start();
            self.refresh_actions();
            return;
        }

        self.spinner.stop();
        self.spinner.set_visible(false);

        let header = self.status.borrow().as_ref().map(model::reshade_header);
        match header {
            Some(header) => {
                self.status_label.set_text(&header.status_text);
                self.status_label
                    .remove_css_class(model::STATUS_NOT_INSTALLED_CLASS);
                self.status_label
                    .remove_css_class(model::STATUS_INSTALLED_CLASS);
                self.status_label.add_css_class(header.status_class);
                self.install_button
                    .set_visible(header.install_button_visible);
            }
            None => {
                self.status_label.set_text("");
                self.install_button.set_visible(false);
            }
        }
        self.refresh_actions();
    }

    fn refresh_actions(&self) {
        let has_session = self.session.borrow().is_some();
        let installed = self
            .status
            .borrow()
            .as_ref()
            .is_some_and(ReShadeStatus::installed);
        let busy = self.busy.get();
        self.refresh_action.set_enabled(!busy);
        self.install_download_action
            .set_enabled(has_session && !busy);
        self.install_file_action.set_enabled(has_session && !busy);
        self.uninstall_action
            .set_enabled(has_session && installed && !busy);
        self.details_action.set_enabled(has_session && !busy);
        self.about_action.set_enabled(true);
    }

    fn confirm_download_install(self: &Rc<Self>) {
        if self.busy.get() || self.session.borrow().is_none() {
            return;
        }
        let dialog = adw::AlertDialog::builder()
            .heading("Download and install ReShade?")
            .body(model::download_notice())
            .build();
        dialog.add_response("cancel", "Cancel");
        dialog.add_response("download", "Download and Install");
        dialog.set_response_appearance("download", adw::ResponseAppearance::Suggested);
        dialog.set_default_response(Some("cancel"));
        dialog.set_close_response("cancel");
        let weak = Rc::downgrade(self);
        dialog.connect_response(Some("download"), move |dialog, _response| {
            dialog.close();
            if let Some(ui) = weak.upgrade() {
                ui.start_download_install();
            }
        });
        dialog.present(Some(&self.window));
    }

    fn start_download_install(self: &Rc<Self>) {
        self.spawn_worker(model::installing_status_text(), |session| {
            OperationResult::Installed(session.install_reshade_downloaded(None))
        });
    }

    fn start_local_install(self: &Rc<Self>, payload: PathBuf, hlsl_compiler: Option<PathBuf>) {
        self.spawn_worker(model::installing_status_text(), move |session| {
            OperationResult::Installed(session.install_reshade(&payload, hlsl_compiler.as_deref()))
        });
    }

    fn confirm_uninstall(self: &Rc<Self>) {
        if self.busy.get() {
            return;
        }
        let installed = self
            .status
            .borrow()
            .as_ref()
            .is_some_and(ReShadeStatus::installed);
        if !installed {
            return;
        }
        let dialog = adw::AlertDialog::builder()
            .heading("Uninstall ReShade?")
            .body(
                "Only files recorded as managed by ams2-tools whose contents are unchanged \
                 will be removed. Modified files and user-created shader directories are \
                 preserved and reported.\n\nReShade can be installed again afterwards.",
            )
            .build();
        dialog.add_response("cancel", "Cancel");
        dialog.add_response("uninstall", "Uninstall");
        dialog.set_response_appearance("uninstall", adw::ResponseAppearance::Destructive);
        dialog.set_default_response(Some("cancel"));
        dialog.set_close_response("cancel");
        let weak = Rc::downgrade(self);
        dialog.connect_response(Some("uninstall"), move |dialog, _response| {
            dialog.close();
            if let Some(ui) = weak.upgrade() {
                ui.start_uninstall();
            }
        });
        dialog.present(Some(&self.window));
    }

    fn start_uninstall(self: &Rc<Self>) {
        self.spawn_worker(model::uninstalling_status_text(), |session| {
            OperationResult::Uninstalled(session.uninstall_reshade())
        });
    }

    fn spawn_worker<F>(self: &Rc<Self>, busy_text: String, job: F)
    where
        F: FnOnce(&mut Session) -> OperationResult + Send + 'static,
    {
        if self.busy.replace(true) {
            return;
        }
        let Some(mut session) = self.session.borrow_mut().take() else {
            self.busy.set(false);
            return;
        };
        *self.busy_text.borrow_mut() = busy_text;
        self.update_reshade_header();

        let weak = Rc::downgrade(self);
        let handle = gio::spawn_blocking(move || {
            let result = job(&mut session);
            let status = session.status();
            (session, result, status)
        });
        glib::MainContext::default().spawn_local(async move {
            let Ok((session, result, status)) = handle.await else {
                return;
            };
            if let Some(ui) = weak.upgrade() {
                ui.finish_operation(session, result, status);
            }
        });
    }

    fn finish_operation(
        self: &Rc<Self>,
        session: Session,
        result: OperationResult,
        status: Result<ReShadeStatus, Error>,
    ) {
        *self.session.borrow_mut() = Some(session);
        self.busy.set(false);
        self.busy_text.borrow_mut().clear();

        match status {
            Ok(status) => {
                *self.status.borrow_mut() = Some(status);
                self.clear_game_rows();
                self.update_game_rows();
                self.stack.set_visible_child_name("main");
            }
            Err(error) => {
                *self.status.borrow_mut() = None;
                self.clear_game_rows();
                self.show_session_error("Could not inspect ReShade status", &error);
            }
        }
        self.update_reshade_header();

        match result {
            OperationResult::Installed(Ok(outcome)) => {
                let heading = if outcome.mutated() {
                    "ReShade installed"
                } else {
                    "ReShade already up to date"
                };
                self.show_message_dialog(heading, &model::install_summary(&outcome));
            }
            OperationResult::Installed(Err(error)) => {
                self.show_message_dialog("ReShade installation failed", &error.to_string());
            }
            OperationResult::Uninstalled(Ok(outcome)) => {
                let heading = if !outcome.was_installed {
                    "ReShade was not installed"
                } else if outcome.mutated() {
                    "ReShade uninstalled"
                } else {
                    "No changes"
                };
                self.show_message_dialog(heading, &model::uninstall_summary(&outcome));
            }
            OperationResult::Uninstalled(Err(error)) => {
                self.show_message_dialog("ReShade uninstall failed", &error.to_string());
            }
        }
    }

    fn show_message_dialog(&self, heading: &str, body: &str) {
        let dialog = adw::AlertDialog::builder()
            .heading(heading)
            .body(body)
            .build();
        dialog.add_response("close", "Close");
        dialog.set_default_response(Some("close"));
        dialog.set_close_response("close");
        dialog.present(Some(&self.window));
    }

    fn show_install_from_file_dialog(self: &Rc<Self>) {
        if self.busy.get() || self.session.borrow().is_none() {
            return;
        }
        let dialog_window = adw::Window::builder()
            .title("Install ReShade from File")
            .transient_for(&self.window)
            .modal(true)
            .default_width(600)
            .default_height(420)
            .build();

        let toolbar = adw::ToolbarView::new();
        toolbar.add_top_bar(&adw::HeaderBar::new());

        let page = adw::PreferencesPage::new();
        let files_group = adw::PreferencesGroup::new();
        files_group.set_title("Files");
        files_group.set_description(Some(
            "Choose a local ReShade setup .exe or standalone ReShade DLL, and optionally \
             a d3dcompiler_47.dll. Local payloads never trigger a network download.",
        ));

        let payload_choice: Rc<RefCell<Option<PathBuf>>> = Rc::new(RefCell::new(None));
        let hlsl_choice: Rc<RefCell<Option<PathBuf>>> = Rc::new(RefCell::new(None));

        let payload_row = adw::ActionRow::builder()
            .title("ReShade payload")
            .subtitle("Required — ReShade setup .exe or ReShade64.dll")
            .build();
        payload_row.set_subtitle_selectable(true);
        let payload_button = gtk::Button::with_label("Choose…");
        payload_button.set_valign(gtk::Align::Center);
        payload_row.add_suffix(&payload_button);
        files_group.add(&payload_row);

        let hlsl_row = adw::ActionRow::builder()
            .title("HLSL compiler (optional)")
            .subtitle("Optional — d3dcompiler_47.dll")
            .build();
        hlsl_row.set_subtitle_selectable(true);
        let hlsl_button = gtk::Button::with_label("Choose…");
        hlsl_button.set_valign(gtk::Align::Center);
        hlsl_row.add_suffix(&hlsl_button);
        files_group.add(&hlsl_row);

        page.add(&files_group);
        toolbar.set_content(Some(&page));

        let bottom = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        bottom.set_halign(gtk::Align::End);
        let cancel_button = gtk::Button::with_label("Cancel");
        let install_button = gtk::Button::with_label("Install");
        install_button.add_css_class("suggested-action");
        install_button.set_sensitive(false);
        bottom.append(&cancel_button);
        bottom.append(&install_button);
        toolbar.add_bottom_bar(&bottom);
        dialog_window.set_content(Some(&toolbar));

        {
            let dialog_window = dialog_window.clone();
            let payload_choice = payload_choice.clone();
            let payload_row = payload_row.clone();
            let install_button = install_button.clone();
            payload_button.connect_clicked(move |_| {
                let file_dialog = gtk::FileDialog::builder()
                    .title("Choose ReShade payload")
                    .modal(true)
                    .build();
                let dialog_window = dialog_window.clone();
                let payload_choice = payload_choice.clone();
                let payload_row = payload_row.clone();
                let install_button = install_button.clone();
                file_dialog.open(
                    Some(&dialog_window),
                    None::<&gio::Cancellable>,
                    move |result| {
                        if let Ok(file) = result
                            && let Some(path) = file.path()
                        {
                            payload_row.set_subtitle(&path.display().to_string());
                            *payload_choice.borrow_mut() = Some(path);
                            install_button.set_sensitive(true);
                        }
                    },
                );
            });
        }

        {
            let dialog_window = dialog_window.clone();
            let hlsl_choice = hlsl_choice.clone();
            let hlsl_row = hlsl_row.clone();
            hlsl_button.connect_clicked(move |_| {
                let file_dialog = gtk::FileDialog::builder()
                    .title("Choose HLSL compiler DLL")
                    .modal(true)
                    .build();
                let dialog_window = dialog_window.clone();
                let hlsl_choice = hlsl_choice.clone();
                let hlsl_row = hlsl_row.clone();
                file_dialog.open(
                    Some(&dialog_window),
                    None::<&gio::Cancellable>,
                    move |result| {
                        if let Ok(file) = result
                            && let Some(path) = file.path()
                        {
                            hlsl_row.set_subtitle(&path.display().to_string());
                            *hlsl_choice.borrow_mut() = Some(path);
                        }
                    },
                );
            });
        }

        {
            let dialog_window = dialog_window.clone();
            cancel_button.connect_clicked(move |_| {
                dialog_window.close();
            });
        }

        {
            let weak = Rc::downgrade(self);
            let dialog_window = dialog_window.clone();
            let payload_choice = payload_choice.clone();
            let hlsl_choice = hlsl_choice.clone();
            install_button.connect_clicked(move |_| {
                let Some(payload) = payload_choice.borrow().clone() else {
                    return;
                };
                let hlsl_compiler = hlsl_choice.borrow().clone();
                dialog_window.close();
                if let Some(ui) = weak.upgrade() {
                    ui.start_local_install(payload, hlsl_compiler);
                }
            });
        }

        dialog_window.present();
    }

    fn show_details_dialog(self: &Rc<Self>) {
        if self.session.borrow().is_none() {
            return;
        }
        let dialog_window = adw::Window::builder()
            .title("Game & Status Details")
            .transient_for(&self.window)
            .modal(true)
            .default_width(720)
            .default_height(640)
            .build();

        let toolbar = adw::ToolbarView::new();
        toolbar.add_top_bar(&adw::HeaderBar::new());
        let page = adw::PreferencesPage::new();

        let game_group = adw::PreferencesGroup::builder()
            .title("Automobilista 2")
            .build();
        let game_rows = {
            let session = self.session.borrow();
            let Some(session) = session.as_ref() else {
                return;
            };
            model::game_info_rows(session.game(), session.state_path())
        };
        for (title, value) in game_rows {
            game_group.add(&info_row(&title, &value));
        }
        page.add(&game_group);

        let status_group = adw::PreferencesGroup::builder()
            .title("ReShade Status")
            .build();
        let status_rows = match self.status.borrow().as_ref() {
            Some(status) => model::reshade_status_rows(status),
            None => vec![("Status".to_string(), "Not available".to_string())],
        };
        for (title, value) in status_rows {
            status_group.add(&info_row(&title, &value));
        }
        page.add(&status_group);

        let scrolled = gtk::ScrolledWindow::new();
        scrolled.set_hscrollbar_policy(gtk::PolicyType::Never);
        scrolled.set_vexpand(true);
        scrolled.set_child(Some(&page));
        toolbar.set_content(Some(&scrolled));
        dialog_window.set_content(Some(&toolbar));
        dialog_window.present();
    }

    fn show_about_dialog(&self) {
        let about = adw::AboutDialog::builder()
            .application_name("AMS2 Tools")
            .application_icon("applications-games")
            .developer_name("ams2-tools contributors")
            .version(env!("CARGO_PKG_VERSION"))
            .comments("Safe Automobilista 2 mod and ReShade manager for Linux.")
            .license_type(gtk::License::MitX11)
            .build();
        about.present(Some(&self.window));
    }
}
