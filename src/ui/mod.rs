use adw::{gio, glib, gtk, prelude::*};
use schnapsen::core::{
    game::Player,
    match_play::Match,
    rules::{Difficulty, GameVariant, MatchConfig, RuleProfile, SchneiderRule},
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use crate::app::{
    save::{self, Snapshot},
    settings::Preferences,
};

mod design;
mod help;
mod input;
mod layout;
mod paint;
mod preferences;
mod result;
mod review;
mod table;
mod turn;
mod window_state;

fn variant_label(variant: GameVariant) -> String {
    match variant {
        GameVariant::AustrianSchnapsen => tr!("Austrian two-player Schnapsen"),
    }
}

fn profile_label(profile: RuleProfile) -> String {
    match profile {
        RuleProfile::Soft => tr!("House rules · Soft"),
        RuleProfile::Sharp => tr!("House rules · Sharp"),
        RuleProfile::ClassicSoft => tr!("Classic · Soft"),
        RuleProfile::ClassicSharp => tr!("Classic · Sharp"),
        RuleProfile::TournamentSoft => tr!("Tournament rules · Soft"),
        RuleProfile::TournamentSharp => tr!("Tournament rules · Sharp"),
    }
}

fn difficulty_label(difficulty: Difficulty) -> String {
    match difficulty {
        Difficulty::Easy => tr!("Easy"),
        Difficulty::Medium => tr!("Medium"),
        Difficulty::Hard => tr!("Hard"),
    }
}

fn match_subtitle(config: MatchConfig) -> String {
    tr!(
        "{profile} · {difficulty}",
        profile = profile_label(config.profile),
        difficulty = difficulty_label(config.difficulty),
    )
}

fn choose_index(upper: usize) -> usize {
    adw::glib::random_int_range(0, upper as i32) as usize
}

fn apply_preferences(table: &mut table::Table, preferences: &Preferences) {
    table.set_design(design::CardDesign::from_ids(
        &preferences.front_id(),
        &preferences.back_id(),
    ));
    table.set_show_legal(preferences.show_legal());
    table.set_show_opponent_eyes(preferences.show_opponent_eyes());
}

fn match_choices(
    options: &gtk::Box,
    caption: &str,
    labels: &[String],
    selected: usize,
) -> Vec<gtk::CheckButton> {
    let label = gtk::Label::new(Some(caption));
    label.set_xalign(0.0);
    options.append(&label);

    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    row.set_homogeneous(true);
    row.update_property(&[gtk::accessible::Property::Label(caption)]);
    let mut choices = Vec::with_capacity(labels.len());
    for (index, label) in labels.iter().enumerate() {
        let choice = gtk::CheckButton::with_label(label);
        choice.set_group(choices.first());
        choice.set_active(index == selected);
        row.append(&choice);
        choices.push(choice);
    }
    options.append(&row);
    choices
}

fn selected_choice(choices: &[gtk::CheckButton]) -> usize {
    choices
        .iter()
        .position(gtk::CheckButton::is_active)
        .expect("one match option is selected in each group")
}

pub fn build_window(app: &adw::Application, preferences: &Preferences) -> adw::ApplicationWindow {
    let mut store = save::for_app();
    let (snapshot, load_error) = match store.load() {
        Ok(snapshot) => (snapshot, None),
        Err(error) => (None, Some(error)),
    };
    let Snapshot { session, selection } = snapshot.unwrap_or_else(|| Snapshot {
        session: Match::with_config(
            Player::Local,
            MatchConfig {
                difficulty: preferences.next_difficulty(),
                ..MatchConfig::default()
            },
            choose_index,
        ),
        selection: Vec::new(),
    });
    let initial_config = session.config();
    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let header = adw::HeaderBar::new();
    let title = adw::WindowTitle::new("Schnapsen", &match_subtitle(initial_config));
    header.set_title_widget(Some(&title));
    let options = gtk::Box::new(gtk::Orientation::Vertical, 8);
    options.set_margin_start(12);
    options.set_margin_end(12);
    options.set_margin_top(12);
    options.set_margin_bottom(12);
    let match_actions = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    match_actions.set_homogeneous(true);
    let [new_match, reset_bummerls] = [
        (
            tr!("New Match"),
            tr!("Starts a new match with the settings selected here. You can also reset the Bummerl counters."),
        ),
        (
            tr!("Reset Bummerl…"),
            tr!("Both Bummerl counters will be set to zero. The current match score stays the same."),
        ),
    ]
    .map(|(caption, tooltip)| {
        let label = gtk::Label::builder()
            .label(&caption)
            .justify(gtk::Justification::Center)
            .wrap(true)
            .max_width_chars(12)
            .build();
        let button = gtk::Button::builder()
            .child(&label)
            .height_request(52)
            .tooltip_text(&tooltip)
            .build();
        button.update_property(&[gtk::accessible::Property::Label(&caption)]);
        match_actions.append(&button);
        button
    });
    options.append(&match_actions);
    options.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    options.append(&gtk::Label::new(Some(&tr!("For the next match"))));
    let game_variant = initial_config.variant;
    options.append(&gtk::Label::new(Some(&variant_label(game_variant))));
    let profiles = game_variant.profiles();
    let families = [tr!("House rules"), tr!("Classic"), tr!("Tournament rules")];
    let styles = [tr!("Soft"), tr!("Sharp")];
    let initial = profiles
        .iter()
        .position(|&p| p == initial_config.profile)
        .unwrap();
    // Keep the menu in a single popover so GTK can dismiss it on outside clicks.
    let family = match_choices(&options, &tr!("Rules profile"), &families, initial / 2);
    let style = match_choices(&options, &tr!("Playing style"), &styles, initial % 2);
    let description = gtk::Label::new(None);
    description.set_wrap(true);
    description.set_max_width_chars(30);
    description.set_xalign(0.0);
    options.append(&description);
    let schneider = gtk::CheckButton::with_label(&tr!("Count Schneider double"));
    schneider.set_active(initial_config.schneider == SchneiderRule::Double);
    let draft_schneider = Rc::new(Cell::new(schneider.is_active()));
    let saved_draft = draft_schneider.clone();
    schneider.connect_toggled(move |button| {
        if button.is_sensitive() {
            saved_draft.set(button.is_active());
        }
    });
    let update_family = {
        let description = description.downgrade();
        let schneider = schneider.downgrade();
        move |index: usize| {
            if let (Some(description), Some(schneider)) =
                (description.upgrade(), schneider.upgrade())
            {
                let profile = profiles[index * 2];
                let text = if !profile.manual_claim() {
                    tr!("Automatic finish at 66. Playing aids available.")
                } else if profile.allows_double_schneider() {
                    tr!("Manual claims. Stock closing is scored at the time of closing.")
                } else {
                    tr!("Manual claims. Successful stock closing is scored at the end of the hand.")
                };
                description.set_text(&text);
                let allowed = profile.allows_double_schneider();
                schneider.set_sensitive(false);
                schneider.set_active(allowed && draft_schneider.get());
                schneider.set_sensitive(allowed);
                schneider.set_tooltip_text(
                    (!allowed)
                        .then(|| tr!("Tournament rules count Schneider once."))
                        .as_deref(),
                );
            }
        }
    };
    update_family(initial / 2);
    for (index, choice) in family.iter().enumerate() {
        let update_family = update_family.clone();
        choice.connect_toggled(move |choice| {
            if choice.is_active() {
                update_family(index);
            }
        });
    }
    options.append(&schneider);
    let difficulty = match_choices(
        &options,
        &tr!("Computer difficulty"),
        &Difficulty::ALL.map(difficulty_label),
        Difficulty::ALL
            .iter()
            .position(|&level| level == preferences.next_difficulty())
            .unwrap(),
    );
    for (&level, choice) in Difficulty::ALL.iter().zip(&difficulty) {
        let preferences = preferences.clone();
        choice.connect_toggled(move |choice| {
            if choice.is_active() {
                preferences.set_next_difficulty(level);
            }
        });
    }
    let popover = gtk::Popover::new();
    popover.set_child(Some(&options));
    let match_menu = gtk::MenuButton::builder()
        .label(tr!("Match"))
        .popover(&popover)
        .build();
    header.pack_start(&match_menu);
    let app_menu = gio::Menu::new();
    app_menu.append(Some(&tr!("Preferences")), Some("win.preferences"));
    app_menu.append(Some(&tr!("Game Help")), Some("win.help"));
    app_menu.append(Some(&tr!("About Schnapsen")), Some("win.about"));
    app_menu.append(Some(&tr!("Quit")), Some("win.quit"));
    app.set_accels_for_action("win.quit", &["<Primary>q"]);
    let app_menu = gtk::MenuButton::builder()
        .icon_name("open-menu-symbolic")
        .tooltip_text(tr!("Open menu"))
        .menu_model(&app_menu)
        .build();
    header.pack_end(&app_menu);
    content.append(&header);

    let table = gtk::DrawingArea::builder()
        .width_request(layout::MIN_WIDTH)
        .height_request(layout::MIN_HEIGHT)
        .vexpand(true)
        .focusable(true)
        .build();
    let mut model = table::Table::new(session);
    model.restore_selection(selection);
    let state = Rc::new(RefCell::new(model));
    apply_preferences(&mut state.borrow_mut(), preferences);
    let overlay = adw::ToastOverlay::new();
    let modal_layer = gtk::Overlay::new();
    modal_layer.set_child(Some(&overlay));
    let table_overlay = gtk::Overlay::new();
    table_overlay.set_vexpand(true);
    table_overlay.set_child(Some(&table));
    let actions = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    actions.set_halign(gtk::Align::Center);
    actions.set_valign(gtk::Align::Center);
    let play = gtk::Button::with_label(&tr!("Play card"));
    let king = gtk::Button::new();
    let ober = gtk::Button::new();
    let claim = gtk::Button::with_label(&tr!("Claim 66"));
    let continue_claim = gtk::Button::with_label(&tr!("Continue"));
    let announcement = gtk::Label::new(None);
    announcement.add_css_class("title-3");
    // Match the dark table background in both system color schemes.
    let announcement_attributes = gtk::pango::AttrList::new();
    announcement_attributes.insert(gtk::pango::AttrColor::new_foreground(
        0xffff, 0xffff, 0xf000,
    ));
    announcement.set_attributes(Some(&announcement_attributes));
    for button in [&play, &king, &ober, &claim, &continue_claim] {
        button.set_visible(false);
        button.set_height_request(44);
        button.set_valign(gtk::Align::Center);
        actions.append(button);
    }
    for button in [&play, &king, &ober] {
        button.add_css_class("suggested-action");
    }
    announcement.set_visible(false);
    actions.append(&announcement);
    table_overlay.add_overlay(&actions);
    table_overlay.set_measure_overlay(&actions, false);
    let controls = turn::TableControls {
        play: play.downgrade(),
        king: king.downgrade(),
        ober: ober.downgrade(),
        announcement: announcement.downgrade(),
        claim: claim.downgrade(),
        continue_claim: continue_claim.downgrade(),
    };
    let timers = turn::TurnTimers::new(&state, &table, &overlay, &modal_layer, controls, store);
    let touch = input::attach(&table, &state, &timers);
    for (button, play_ober) in [(&king, false), (&ober, true)] {
        let model = state.clone();
        let turns = timers.clone();
        let area = table.downgrade();
        button.connect_clicked(move |_| {
            if !turns.input_blocked() && model.borrow_mut().announce_selected(play_ober) {
                if let Some(area) = area.upgrade() {
                    area.grab_focus();
                }
                turns.refresh();
            }
        });
    }
    for (button, claim) in [(&claim, true), (&continue_claim, false)] {
        let model = state.clone();
        let turns = timers.clone();
        let area = table.downgrade();
        button.connect_clicked(move |_| {
            if !turns.input_blocked()
                && model.borrow().session().claim_player() == Some(Player::Local)
            {
                model.borrow_mut().decide_claim(claim);
                if let Some(area) = area.upgrade() {
                    area.grab_focus();
                }
                turns.refresh();
            }
        });
    }
    let play_model = state.clone();
    let play_timers = timers.clone();
    let play_area = table.downgrade();
    play.connect_clicked(move |_| {
        if play_timers.input_blocked() {
            return;
        }
        play_model.borrow_mut().play_selected();
        if let Some(area) = play_area.upgrade() {
            area.grab_focus();
        }
        play_timers.refresh();
    });
    let new_match_timers = timers.clone();
    let new_match_popover = popover.downgrade();
    new_match.connect_clicked(move |_| {
        if let Some(popover) = new_match_popover.upgrade() {
            popover.popdown();
        }
        new_match_timers.request_new_match(None);
    });
    let reset_timers = timers.clone();
    let reset_popover = popover.downgrade();
    reset_bummerls.connect_clicked(move |_| {
        if let Some(popover) = reset_popover.upgrade() {
            popover.popdown();
        }
        reset_timers.request_reset_bummerls();
    });
    let preference_model = Rc::downgrade(&state);
    let preference_timers = Rc::downgrade(&timers);
    preferences.connect_changed(move |preferences| {
        if let (Some(model), Some(timers)) =
            (preference_model.upgrade(), preference_timers.upgrade())
        {
            apply_preferences(&mut model.borrow_mut(), preferences);
            timers.refresh_appearance();
        }
    });
    let touch = touch.downgrade();
    timers.set_advance(move |model, action| {
        if let turn::MatchAction::New { reset_bummerls } = action {
            let profile = profiles[selected_choice(&family) * 2 + selected_choice(&style)];
            let config = MatchConfig {
                variant: game_variant,
                difficulty: Difficulty::ALL[selected_choice(&difficulty)],
                profile,
                schneider: if profile.allows_double_schneider() && schneider.is_active() {
                    SchneiderRule::Double
                } else {
                    SchneiderRule::Single
                },
            };
            model.replace_match(config, reset_bummerls, choose_index);
        } else {
            model.next_hand(choose_index)?;
        }
        title.set_subtitle(&match_subtitle(model.session().config()));
        if let Some(touch) = touch.upgrade() {
            touch.reset();
        }
        Ok(())
    });
    let preferences_model = Rc::downgrade(&state);
    table.set_draw_func(move |area, cr, width, height| {
        let state = state.borrow();
        let mut placements = layout::arrange(&state, width.into(), height.into());
        if let Some((card, dx, dy)) = state.mouse_drag.and_then(input::MouseDrag::preview) {
            layout::offset_hand_card(&mut placements, card, dx, dy);
        }
        let focus = state.focus().filter(|_| area.has_visible_focus());
        if let Err(error) = paint::table(cr, &placements, focus, state.design()).and_then(|()| {
            if state.session().config().profile.allows_own_eyes() {
                paint::eyes(
                    cr,
                    width.into(),
                    height.into(),
                    state.local_eyes(),
                    state.opponent_eyes(),
                )?;
            }
            paint::match_status(cr, width.into(), height.into(), state.session())?;
            if let Some(suit) = state.trump_indicator() {
                paint::trump(cr, width.into(), height.into(), suit, state.design().front)?;
            }
            Ok(())
        }) {
            eprintln!("Could not draw the card table: {error}");
        }
    });
    content.append(&table_overlay);
    overlay.set_child(Some(&content));

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("Schnapsen")
        .content(&modal_layer)
        .build();
    window_state::restore(&window, preferences);
    timers.bind_save(&window, load_error, preferences);
    let preferences_action = gio::SimpleAction::new("preferences", None);
    let parent = window.downgrade();
    let preferences = preferences.clone();
    let presented = glib::WeakRef::<adw::PreferencesDialog>::new();
    let settings_timers = timers.clone();
    preferences_action.connect_activate(move |_, _| {
        if let Some(parent) = parent.upgrade() {
            if !settings_timers.input_blocked() && presented.upgrade().is_none() {
                if let Some(model) = preferences_model.upgrade() {
                    let profile = model.borrow().session().config().profile;
                    let dialog = preferences::present(&preferences, &parent, profile);
                    presented.set(Some(&dialog));
                }
            }
        }
    });
    window.add_action(&preferences_action);

    let help_action = gio::SimpleAction::new("help", None);
    help_action.connect_activate(move |_, _| timers.request_help());
    window.add_action(&help_action);

    let about_action = gio::SimpleAction::new("about", None);
    let parent = window.downgrade();
    about_action.connect_activate(move |_, _| {
        if let Some(parent) = parent.upgrade() {
            show_about(&parent);
        }
    });
    window.add_action(&about_action);
    GtkWindowExt::set_focus(&window, Some(&table));
    window
}

fn show_about(parent: &adw::ApplicationWindow) {
    let dialog = adw::AboutDialog::builder()
        .application_icon(crate::app::APP_ID)
        .application_name("Schnapsen")
        .version(env!("CARGO_PKG_VERSION"))
        .developer_name("Linux DS Team")
        .comments(tr!(
            "Play the Austrian two-player card game against the computer."
        ))
        .website(env!("CARGO_PKG_REPOSITORY"))
        .issue_url(concat!(env!("CARGO_PKG_REPOSITORY"), "/issues"))
        .license_type(gtk::License::Gpl30)
        .build();
    dialog.add_legal_section(
        &tr!("Card artwork and application icon"),
        Some("© Schnapsen contributors"),
        gtk::License::Custom,
        Some("CC BY-SA 4.0\nhttps://creativecommons.org/licenses/by-sa/4.0/"),
    );
    dialog.present(Some(parent));
}
