//! GTK4/libadwaita shell for ams2-tools.
//!
//! Thin presentation layer over `core::Session` (D9/D10): this module owns
//! widgets, dialogs, background-thread marshalling and visual state only.
//! Every mutation, validation, conflict check and state update is delegated to
//! `core::Session`.

use std::cell::{Cell, RefCell};
use std::f64::consts::{FRAC_PI_2, TAU};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;

use adw::gio;
use adw::glib;
use adw::gtk;
use adw::gtk::pango;
use adw::prelude::*;
use libadwaita as adw;

use ams2_tools_core::reshade::{InstallOutcome, ReShadeStatus, UninstallOutcome};
use ams2_tools_core::{Error, InstallProgress, Session};

use crate::model::{self, ActivityList, ActivityStatus, ActivityTask, IndicatorState, PresetList};

/// Reverse-DNS application id used when the GUI is eventually packaged (D4).
const APP_ID: &str = "io.github.wagnrd.Ams2Tools";

/// GNOME accent blue used for the circular download-progress fill.
const PROGRESS_BLUE: (f64, f64, f64) = (53.0 / 255.0, 132.0 / 255.0, 228.0 / 255.0);

/// Idle-state indicator glyph: down arrow over a tray line, the same icon the
/// sidebar empty state uses (owner request 2026-12-25: the header button must
/// not look like a bare chevron).
const IDLE_ICON_NAME: &str = "folder-download-symbolic";

enum OperationResult {
    Installed(Result<InstallOutcome, Error>),
    Uninstalled(Result<UninstallOutcome, Error>),
}

struct ProgressEvent {
    task_id: u64,
    progress: InstallProgress,
}

/// Sends progress events from the blocking worker thread to the GTK main loop.
struct ProgressReporter {
    task_id: u64,
    sender: mpsc::Sender<ProgressEvent>,
}

impl ProgressReporter {
    fn report(&self, progress: InstallProgress) {
        let _ = self.sender.send(ProgressEvent {
            task_id: self.task_id,
            progress,
        });
    }
}

/// Theme-independent indeterminate spinner: a rotating accent arc drawn on a
/// `DrawingArea`, advanced by a GLib timeout.
///
/// The owner's session theme is `adw-gtk3` (a GTK3-era community theme) and
/// GTK4's themed `GtkSpinner` rendered blank under it during the install
/// phase (owner report, 2026-12-26). The cairo-drawn pie in the same
/// indicator renders fine there, so drawing the rotating arc ourselves keeps
/// the indeterminate state visible regardless of the active theme.
#[derive(Clone)]
struct ArcSpinner {
    area: gtk::DrawingArea,
    phase: Rc<Cell<f64>>,
    source: Rc<RefCell<Option<glib::SourceId>>>,
}

impl ArcSpinner {
    fn new(size: i32) -> Self {
        let phase = Rc::new(Cell::new(0.0_f64));
        let source: Rc<RefCell<Option<glib::SourceId>>> = Rc::new(RefCell::new(None));

        let area = gtk::DrawingArea::new();
        area.set_content_width(size);
        area.set_content_height(size);
        area.set_halign(gtk::Align::Center);
        area.set_valign(gtk::Align::Center);

        let draw_phase = Rc::clone(&phase);
        area.set_draw_func(move |_, cr, width, height| {
            let width = f64::from(width);
            let height = f64::from(height);
            let center_x = width / 2.0;
            let center_y = height / 2.0;
            let line_width = 2.5_f64.min((width.min(height) / 2.0).max(1.0));
            let radius = (width.min(height) / 2.0 - line_width / 2.0).max(0.0);
            if radius <= 0.0 {
                return;
            }

            // Neutral full ring so the slot reads even while paused.
            cr.set_source_rgba(0.5, 0.5, 0.5, 0.24);
            cr.set_line_width(line_width);
            cr.arc(center_x, center_y, radius, 0.0, TAU);
            let _ = cr.stroke();

            // Rotating accent arc (~100 degrees of sweep).
            cr.set_source_rgb(PROGRESS_BLUE.0, PROGRESS_BLUE.1, PROGRESS_BLUE.2);
            let start = draw_phase.get() - FRAC_PI_2;
            cr.arc(center_x, center_y, radius, start, start + 1.75);
            let _ = cr.stroke();
        });

        Self {
            area,
            phase,
            source,
        }
    }

    fn set_visible(&self, visible: bool) {
        self.area.set_visible(visible);
    }

    fn start(&self) {
        if self.source.borrow().is_some() {
            return;
        }
        let phase = Rc::clone(&self.phase);
        let source = Rc::clone(&self.source);
        let area = self.area.clone();
        let source_id = glib::timeout_add_local(Duration::from_millis(30), move || {
            phase.set(phase.get() + 0.25);
            area.queue_draw();
            glib::ControlFlow::Continue
        });
        *source.borrow_mut() = Some(source_id);
    }

    fn stop(&self) {
        if let Some(source_id) = self.source.borrow_mut().take() {
            source_id.remove();
        }
        self.phase.set(0.0);
    }
}

/// Shared dot indicator used by the header download button and sidebar cards.
///
/// - `Progress(fraction)` draws a blue pie/circle that fills clockwise.
/// - `Loading` shows a spinner while installs/actions run without a fraction.
/// - `Idle` shows a down arrow pointing at the downloads section.
/// - `Done`/`Failed` show completion/error glyphs in sidebar rows.
#[derive(Clone)]
struct ProgressIndicator {
    root: gtk::Stack,
    area: gtk::DrawingArea,
    spinner: ArcSpinner,
    icon: gtk::Image,
    fraction: Rc<Cell<f64>>,
}

impl ProgressIndicator {
    fn new(size: i32) -> Self {
        let root = gtk::Stack::new();
        root.set_halign(gtk::Align::Center);
        root.set_valign(gtk::Align::Center);
        root.set_hhomogeneous(false);
        root.set_vhomogeneous(false);

        let fraction = Rc::new(Cell::new(0.0_f64));
        let area = gtk::DrawingArea::new();
        area.set_content_width(size);
        area.set_content_height(size);
        area.set_halign(gtk::Align::Center);
        area.set_valign(gtk::Align::Center);
        let draw_fraction = Rc::clone(&fraction);
        area.set_draw_func(move |_, cr, width, height| {
            let width = f64::from(width);
            let height = f64::from(height);
            let center_x = width / 2.0;
            let center_y = height / 2.0;
            let radius = (width.min(height) / 2.0 - 1.5).max(0.0);
            if radius <= 0.0 {
                return;
            }

            // Neutral track so 0% still reads as a circular progress slot.
            cr.set_source_rgba(0.5, 0.5, 0.5, 0.24);
            cr.arc(center_x, center_y, radius, 0.0, TAU);
            let _ = cr.fill();

            let filled = draw_fraction.get().clamp(0.0, 1.0);
            if filled > 0.0 {
                cr.set_source_rgb(PROGRESS_BLUE.0, PROGRESS_BLUE.1, PROGRESS_BLUE.2);
                let start = -FRAC_PI_2;
                cr.move_to(center_x, center_y);
                cr.arc(center_x, center_y, radius, start, start + filled * TAU);
                cr.close_path();
                let _ = cr.fill();
            }
        });

        let spinner = ArcSpinner::new(size);

        let icon = gtk::Image::from_icon_name(IDLE_ICON_NAME);
        icon.set_pixel_size((size - 8).max(12));
        icon.set_halign(gtk::Align::Center);
        icon.set_valign(gtk::Align::Center);
        icon.add_css_class("dim-label");

        root.add_named(&area, Some("progress"));
        root.add_named(&spinner.area, Some("loading"));
        root.add_named(&icon, Some("icon"));

        let indicator = Self {
            root,
            area,
            spinner,
            icon,
            fraction,
        };
        indicator.set_state(IndicatorState::Idle);
        indicator
    }

    fn set_state(&self, state: IndicatorState) {
        match state {
            IndicatorState::Progress(fraction) => {
                self.spinner.stop();
                self.fraction.set(fraction.clamp(0.0, 1.0));
                self.area.queue_draw();
                self.root.set_visible_child_name("progress");
            }
            IndicatorState::Loading => {
                self.spinner.start();
                self.root.set_visible_child_name("loading");
            }
            IndicatorState::Idle | IndicatorState::Done | IndicatorState::Failed => {
                self.spinner.stop();
                self.icon.remove_css_class("dim-label");
                self.icon.remove_css_class("success");
                self.icon.remove_css_class("error");
                match state {
                    IndicatorState::Idle => {
                        self.icon.set_icon_name(Some(IDLE_ICON_NAME));
                        self.icon.add_css_class("dim-label");
                    }
                    IndicatorState::Done => {
                        self.icon.set_icon_name(Some("object-select-symbolic"));
                        self.icon.add_css_class("success");
                    }
                    IndicatorState::Failed => {
                        self.icon.set_icon_name(Some("dialog-error-symbolic"));
                        self.icon.add_css_class("error");
                    }
                    IndicatorState::Progress(_) | IndicatorState::Loading => unreachable!(),
                }
                self.root.set_visible_child_name("icon");
            }
        }
    }
}

/// Widgets for one card in the downloads/installs sidebar list.
struct ActivityRowWidgets {
    id: u64,
    card: gtk::Box,
    status_label: gtk::Label,
    indicator: ProgressIndicator,
    progress_bar: gtk::ProgressBar,
    indeterminate: Cell<bool>,
}

impl ActivityRowWidgets {
    fn new(task: &ActivityTask) -> Self {
        let card = gtk::Box::new(gtk::Orientation::Vertical, 0);
        card.add_css_class("card");

        let content = gtk::Box::new(gtk::Orientation::Vertical, 10);
        content.set_margin_top(12);
        content.set_margin_bottom(12);
        content.set_margin_start(12);
        content.set_margin_end(12);

        let top = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        let text_box = gtk::Box::new(gtk::Orientation::Vertical, 2);
        text_box.set_hexpand(true);
        text_box.set_valign(gtk::Align::Center);

        let title = gtk::Label::new(Some(&task.name));
        title.set_xalign(0.0);
        title.add_css_class("heading");
        title.set_ellipsize(pango::EllipsizeMode::End);

        let status_label = gtk::Label::new(Some(&task.status_text()));
        status_label.set_xalign(0.0);
        status_label.set_wrap(true);
        status_label.set_wrap_mode(pango::WrapMode::WordChar);
        status_label.add_css_class("caption");
        status_label.add_css_class("dim-label");

        text_box.append(&title);
        text_box.append(&status_label);

        let indicator = ProgressIndicator::new(28);
        indicator.root.set_valign(gtk::Align::Center);

        top.append(&text_box);
        top.append(&indicator.root);

        let progress_bar = gtk::ProgressBar::new();
        progress_bar.set_show_text(false);
        progress_bar.set_hexpand(true);

        content.append(&top);
        content.append(&progress_bar);
        card.append(&content);

        let row = Self {
            id: task.id,
            card,
            status_label,
            indicator,
            progress_bar,
            indeterminate: Cell::new(false),
        };
        row.update(task);
        row
    }

    fn update(&self, task: &ActivityTask) {
        self.status_label.set_text(&task.status_text());
        self.status_label.remove_css_class("dim-label");
        self.status_label.remove_css_class("success");
        self.status_label.remove_css_class("error");
        match task.status {
            ActivityStatus::Downloading {
                total: Some(total), ..
            } if total > 0 => {
                self.status_label.add_css_class("dim-label");
                self.progress_bar
                    .set_fraction(task.progress_fraction().unwrap_or(0.0));
            }
            ActivityStatus::Completed { .. } => {
                self.status_label.add_css_class("success");
                self.progress_bar.set_fraction(1.0);
            }
            ActivityStatus::Failed { .. } => {
                self.status_label.add_css_class("error");
                self.progress_bar.set_fraction(0.0);
            }
            _ => {
                self.status_label.add_css_class("dim-label");
                self.progress_bar.pulse();
            }
        }
        self.indeterminate.set(task.is_indeterminate());
        self.indicator.set_state(task.indicator());
    }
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

thread_local! {
    /// Strong references keeping every live UI alive.
    ///
    /// Widget callbacks capture `Weak<Ui>` to avoid reference cycles, but once
    /// `on_activate` returned nothing held a strong reference, so every weak
    /// upgrade failed and the Install button / menu actions silently did
    /// nothing. This registry is the UI's strong home for its lifetime.
    static LIVE_UI: RefCell<Vec<Rc<Ui>>> = const { RefCell::new(Vec::new()) };
}

struct Ui {
    window: adw::ApplicationWindow,
    session: RefCell<Option<Session>>,
    status: RefCell<Option<ReShadeStatus>>,
    presets: RefCell<PresetList>,
    activity: RefCell<ActivityList>,
    active_task: Cell<Option<u64>>,
    progress_source: RefCell<Option<glib::SourceId>>,
    pulse_source: RefCell<Option<glib::SourceId>>,
    busy: Cell<bool>,
    busy_text: RefCell<String>,
    stack: gtk::Stack,
    error_page: adw::StatusPage,
    retry_button: gtk::Button,
    status_label: gtk::Label,
    spinner: ArcSpinner,
    install_button: gtk::Button,
    header_indicator: ProgressIndicator,
    activity_button: gtk::ToggleButton,
    split_view: adw::OverlaySplitView,
    activity_stack: gtk::Stack,
    activity_list_box: gtk::Box,
    activity_rows: RefCell<Vec<ActivityRowWidgets>>,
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

    let header_indicator = ProgressIndicator::new(24);
    let activity_button = gtk::ToggleButton::new();
    activity_button.add_css_class("flat");
    activity_button.set_child(Some(&header_indicator.root));
    activity_button.set_tooltip_text(Some("Show downloads and installations"));
    activity_button.update_property(&[gtk::accessible::Property::Label(
        "Downloads and installations",
    )]);

    let header = adw::HeaderBar::new();
    let title = adw::WindowTitle::new("AMS2 Tools", "Automobilista 2 mod manager");
    header.set_title_widget(Some(&title));
    header.pack_start(&activity_button);
    header.pack_end(&menu_button);

    // ReShade section header: colored status text + Install button that
    // disappears once ReShade is installed, plus a spinner while working.
    let status_label = gtk::Label::new(None);
    status_label.set_valign(gtk::Align::Center);
    status_label.add_css_class(model::STATUS_NOT_INSTALLED_CLASS);

    let spinner = ArcSpinner::new(16);
    spinner.set_visible(false);

    let install_button = gtk::Button::with_label("Install");
    install_button.add_css_class("suggested-action");
    install_button.set_valign(gtk::Align::Center);
    install_button.set_tooltip_text(Some("Download and install ReShade"));

    let header_suffix = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    header_suffix.set_valign(gtk::Align::Center);
    header_suffix.append(&status_label);
    header_suffix.append(&spinner.area);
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

    let sidebar_header = adw::HeaderBar::new();
    sidebar_header.set_show_start_title_buttons(false);
    sidebar_header.set_show_end_title_buttons(false);
    let sidebar_title =
        adw::WindowTitle::new("Activity", "Current and recent downloads & installs");
    sidebar_header.set_title_widget(Some(&sidebar_title));

    let empty_box = gtk::Box::new(gtk::Orientation::Vertical, 8);
    empty_box.set_valign(gtk::Align::Center);
    empty_box.set_halign(gtk::Align::Center);
    empty_box.set_vexpand(true);
    empty_box.set_margin_start(24);
    empty_box.set_margin_end(24);

    let empty_icon = gtk::Image::from_icon_name(IDLE_ICON_NAME);
    empty_icon.set_pixel_size(48);
    empty_icon.add_css_class("dim-label");

    let empty_title = gtk::Label::new(Some("No downloads or installs yet"));
    empty_title.add_css_class("title-4");

    let empty_description = gtk::Label::new(Some(
        "Start a ReShade download or install to follow its progress here.",
    ));
    empty_description.set_wrap(true);
    empty_description.set_justify(gtk::Justification::Center);
    empty_description.add_css_class("caption");
    empty_description.add_css_class("dim-label");

    empty_box.append(&empty_icon);
    empty_box.append(&empty_title);
    empty_box.append(&empty_description);

    let activity_list_box = gtk::Box::new(gtk::Orientation::Vertical, 12);
    activity_list_box.set_margin_top(12);
    activity_list_box.set_margin_bottom(12);
    activity_list_box.set_margin_start(12);
    activity_list_box.set_margin_end(12);

    let activity_scroll = gtk::ScrolledWindow::new();
    activity_scroll.set_hscrollbar_policy(gtk::PolicyType::Never);
    activity_scroll.set_vexpand(true);
    activity_scroll.set_child(Some(&activity_list_box));

    let activity_stack = gtk::Stack::new();
    activity_stack.set_vexpand(true);
    activity_stack.add_named(&empty_box, Some("empty"));
    activity_stack.add_named(&activity_scroll, Some("list"));
    activity_stack.set_visible_child_name("empty");

    let sidebar_content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    sidebar_content.append(&activity_stack);

    let sidebar_view = adw::ToolbarView::new();
    sidebar_view.add_top_bar(&sidebar_header);
    sidebar_view.set_content(Some(&sidebar_content));
    sidebar_view.add_css_class("sidebar");

    // The split view is the window's content directly (no outer title bar
    // above it), so the sidebar header bar and the main header bar sit on the
    // same visual row, like GNOME Calendar/Files.
    let split_view = adw::OverlaySplitView::builder()
        .sidebar_position(gtk::PackType::Start)
        .collapsed(false)
        .show_sidebar(false)
        .enable_hide_gesture(true)
        .enable_show_gesture(true)
        .min_sidebar_width(320.0)
        .max_sidebar_width(420.0)
        .sidebar_width_fraction(0.32)
        .build();

    // Main content column: its own top header bar carries the window title and
    // controls, aligned with the sidebar's header bar.
    let content_toolbar = adw::ToolbarView::new();
    content_toolbar.add_top_bar(&header);
    content_toolbar.set_content(Some(&stack));

    split_view.set_content(Some(&content_toolbar));
    split_view.set_sidebar(Some(&sidebar_view));

    // GNOME HIG utility-pane pattern: narrow windows collapse the sidebar into
    // an overlay; wide windows push the content aside instead.
    let breakpoint = adw::Breakpoint::new(
        adw::BreakpointCondition::parse("max-width: 700sp").expect("valid condition"),
    );
    breakpoint.add_setter(&split_view, "collapsed", Some(&glib::Value::from(true)));
    window.add_breakpoint(breakpoint);
    window.set_content(Some(&split_view));

    let ui = Rc::new(Ui {
        window,
        session: RefCell::new(None),
        status: RefCell::new(None),
        presets: RefCell::new(presets),
        activity: RefCell::new(ActivityList::new()),
        active_task: Cell::new(None),
        progress_source: RefCell::new(None),
        pulse_source: RefCell::new(None),
        busy: Cell::new(false),
        busy_text: RefCell::new(String::new()),
        stack,
        error_page,
        retry_button,
        status_label,
        spinner,
        install_button,
        header_indicator,
        activity_button,
        split_view,
        activity_stack,
        activity_list_box,
        activity_rows: RefCell::new(Vec::new()),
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
    LIVE_UI.with(|live| live.borrow_mut().push(Rc::clone(&ui)));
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
            let split_view = self.split_view.clone();
            self.activity_button.connect_toggled(move |button| {
                split_view.set_show_sidebar(button.is_active());
            });
        }
        {
            let activity_button = self.activity_button.clone();
            self.split_view.connect_show_sidebar_notify(move |view| {
                let shown = view.shows_sidebar();
                if activity_button.is_active() != shown {
                    activity_button.set_active(shown);
                }
            });
        }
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
            self.spinner.set_visible(true);
            self.spinner.start();
            let show_install_button = self
                .status
                .borrow()
                .as_ref()
                .map(model::reshade_header)
                .is_some_and(|header| header.install_button_visible);
            self.install_button.set_visible(show_install_button);
            self.install_button.set_sensitive(false);
            self.install_button.set_label("Installing");
            self.refresh_actions();
            return;
        }

        self.spinner.stop();
        self.spinner.set_visible(false);
        self.install_button.set_sensitive(true);
        self.install_button.set_label("Install");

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

    fn start_activity(self: &Rc<Self>, name: impl Into<String>, status: ActivityStatus) -> u64 {
        let id = self.activity.borrow_mut().start(name, status);
        self.active_task.set(Some(id));
        self.sync_activity_rows();
        id
    }

    fn sync_activity_rows(self: &Rc<Self>) {
        {
            let activity = self.activity.borrow();
            let mut rows = self.activity_rows.borrow_mut();
            for task in activity.tasks() {
                if let Some(row) = rows.iter().find(|row| row.id == task.id) {
                    row.update(task);
                } else {
                    let row = ActivityRowWidgets::new(task);
                    self.activity_list_box.append(&row.card);
                    rows.push(row);
                }
            }
            self.activity_stack
                .set_visible_child_name(if activity.tasks().is_empty() {
                    "empty"
                } else {
                    "list"
                });
        }
        self.update_activity_indicators();
        self.update_pulse_source();
    }

    fn update_activity_indicators(&self) {
        let activity = self.activity.borrow();
        let state = activity.overall_indicator();
        self.header_indicator.set_state(state);
    }

    fn apply_progress_event(self: &Rc<Self>, event: ProgressEvent) {
        if !self
            .activity
            .borrow_mut()
            .apply_progress(event.task_id, event.progress)
        {
            return;
        }
        {
            let activity = self.activity.borrow();
            if let Some(task) = activity.task(event.task_id)
                && let Some(row) = self
                    .activity_rows
                    .borrow()
                    .iter()
                    .find(|row| row.id == task.id)
            {
                row.update(task);
            }
        }
        self.update_activity_indicators();
        self.update_pulse_source();
    }

    fn start_progress_polling(self: &Rc<Self>, receiver: mpsc::Receiver<ProgressEvent>) {
        if let Some(source_id) = self.progress_source.borrow_mut().take() {
            source_id.remove();
        }
        let weak = Rc::downgrade(self);
        let source_id = glib::timeout_add_local(Duration::from_millis(50), move || {
            let mut disconnected = false;
            loop {
                match receiver.try_recv() {
                    Ok(event) => {
                        if let Some(ui) = weak.upgrade() {
                            ui.apply_progress_event(event);
                        }
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
            if disconnected {
                if let Some(ui) = weak.upgrade() {
                    ui.progress_source.borrow_mut().take();
                }
                glib::ControlFlow::Break
            } else {
                glib::ControlFlow::Continue
            }
        });
        *self.progress_source.borrow_mut() = Some(source_id);
    }

    fn update_pulse_source(self: &Rc<Self>) {
        let needs_pulse = self
            .activity_rows
            .borrow()
            .iter()
            .any(|row| row.indeterminate.get());
        if !needs_pulse {
            if let Some(source_id) = self.pulse_source.borrow_mut().take() {
                source_id.remove();
            }
            return;
        }
        if self.pulse_source.borrow().is_some() {
            return;
        }
        let weak = Rc::downgrade(self);
        let source_id = glib::timeout_add_local(Duration::from_millis(100), move || {
            let Some(ui) = weak.upgrade() else {
                return glib::ControlFlow::Break;
            };
            let mut any = false;
            {
                let rows = ui.activity_rows.borrow();
                for row in rows.iter() {
                    if row.indeterminate.get() {
                        row.progress_bar.pulse();
                        any = true;
                    }
                }
            }
            if any {
                glib::ControlFlow::Continue
            } else {
                ui.pulse_source.borrow_mut().take();
                glib::ControlFlow::Break
            }
        });
        *self.pulse_source.borrow_mut() = Some(source_id);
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
        if self.busy.get() || self.session.borrow().is_none() {
            return;
        }
        let task_id = self.start_activity(
            model::download_task_name(),
            ActivityStatus::Downloading {
                downloaded: 0,
                total: None,
            },
        );
        let (sender, receiver) = mpsc::channel();
        let reporter = ProgressReporter { task_id, sender };
        self.start_progress_polling(receiver);
        self.spawn_worker(model::installing_status_text(), move |session| {
            OperationResult::Installed(
                session.install_reshade_downloaded_with_progress(None, |progress| {
                    reporter.report(progress)
                }),
            )
        });
    }

    fn start_local_install(self: &Rc<Self>, payload: PathBuf, hlsl_compiler: Option<PathBuf>) {
        if self.busy.get() || self.session.borrow().is_none() {
            return;
        }
        self.start_activity(model::local_install_task_name(), ActivityStatus::Installing);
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
        if self.busy.get() || self.session.borrow().is_none() {
            return;
        }
        self.start_activity(model::uninstall_task_name(), ActivityStatus::Uninstalling);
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
        if let Some(source_id) = self.progress_source.borrow_mut().take() {
            source_id.remove();
        }
        if let Some(task_id) = self.active_task.take() {
            let mut activity = self.activity.borrow_mut();
            match &result {
                OperationResult::Installed(Ok(outcome)) => {
                    let message = if outcome.mutated() {
                        "ReShade installed"
                    } else {
                        "Already up to date"
                    };
                    activity.complete(task_id, message);
                }
                OperationResult::Installed(Err(error)) => {
                    activity.fail(task_id, error.to_string());
                }
                OperationResult::Uninstalled(Ok(outcome)) => {
                    let message = if !outcome.was_installed {
                        "ReShade was not installed"
                    } else if outcome.mutated() {
                        "ReShade uninstalled"
                    } else {
                        "No changes"
                    };
                    activity.complete(task_id, message);
                }
                OperationResult::Uninstalled(Err(error)) => {
                    activity.fail(task_id, error.to_string());
                }
            }
        }
        self.sync_activity_rows();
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
