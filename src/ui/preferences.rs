use adw::{gtk, prelude::*};
use schnapsen::core::rules::RuleProfile;

use crate::app::settings::Preferences;

use super::{
    design::{CardDesign, BACKS, FRONTS},
    paint,
};

pub(super) fn present(
    settings: &Preferences,
    parent: &impl IsA<gtk::Widget>,
    profile: RuleProfile,
) -> adw::PreferencesDialog {
    let dialog = adw::PreferencesDialog::builder()
        .title(tr!("Preferences"))
        .search_enabled(false)
        .build();
    let page = adw::PreferencesPage::new();
    let appearance = adw::PreferencesGroup::builder()
        .title(tr!("Appearance"))
        .build();
    let design = CardDesign::from_ids(&settings.front_id(), &settings.back_id());

    let themes = gtk::StringList::new(&[]);
    for front in FRONTS {
        themes.append(&front.label());
    }
    let selected_front = FRONTS
        .iter()
        .position(|front| front.id == design.front.id)
        .expect("the selected card theme is registered");
    let front = adw::ComboRow::builder()
        .title(tr!("Card theme"))
        .model(&themes)
        .selected(selected_front as u32)
        .build();
    let preference = settings.clone();
    front.connect_selected_notify(move |row| {
        if let Some(front) = FRONTS.get(row.selected() as usize) {
            preference.set_front_id(front.id);
        }
    });
    appearance.add(&front);

    page.add(&appearance);

    let backs = adw::PreferencesGroup::builder()
        .title(tr!("Card backs"))
        .description(design.back.label())
        .build();
    let grid = gtk::FlowBox::builder()
        .selection_mode(gtk::SelectionMode::Browse)
        .activate_on_single_click(true)
        .homogeneous(true)
        .min_children_per_line(1)
        .max_children_per_line(BACKS.len() as u32)
        .column_spacing(6)
        .row_spacing(6)
        .build();
    grid.update_property(&[gtk::accessible::Property::Label(&tr!("Card backs"))]);
    for back in BACKS {
        let label = back.label();
        let preview = gtk::DrawingArea::builder()
            .content_width(64)
            .content_height(80)
            .can_target(false)
            .build();
        preview.set_draw_func(move |_, cairo, width, height| {
            if let Err(error) = paint::back_preview(cairo, width.into(), height.into(), back) {
                eprintln!("Could not draw a card back preview: {error}");
            }
        });
        let tile = gtk::FlowBoxChild::builder()
            .child(&preview)
            .focusable(true)
            .tooltip_text(&label)
            .build();
        tile.update_property(&[gtk::accessible::Property::Label(&label)]);
        grid.insert(&tile, -1);
        if back.id == design.back.id {
            grid.select_child(&tile);
        }
    }
    let preference = settings.clone();
    let group = backs.downgrade();
    grid.connect_selected_children_changed(move |grid| {
        if let Some(tile) = grid.selected_children().first() {
            let back = &BACKS[tile.index() as usize];
            if let Some(group) = group.upgrade() {
                group.set_description(Some(&back.label()));
            }
            preference.set_back_id(back.id);
        }
    });
    backs.add(&grid);
    page.add(&backs);

    let aids = adw::PreferencesGroup::builder()
        .title(tr!("Playing aids"))
        .build();
    let legal = adw::SwitchRow::builder()
        .title(tr!("Highlight playable cards"))
        .active(settings.show_legal())
        .build();
    let preference = settings.clone();
    legal.connect_active_notify(move |row| preference.set_show_legal(row.is_active()));
    legal.set_sensitive(profile.allows_legal_card_help());
    if !legal.is_sensitive() {
        legal.set_subtitle(&tr!("Unavailable with the active rules profile."));
    }
    aids.add(&legal);
    let eyes = adw::SwitchRow::builder()
        .title(tr!("Show opponent’s card points"))
        .active(settings.show_opponent_eyes())
        .build();
    let preference = settings.clone();
    eyes.connect_active_notify(move |row| preference.set_show_opponent_eyes(row.is_active()));
    eyes.set_sensitive(profile.allows_opponent_eyes_help());
    if !eyes.is_sensitive() {
        eyes.set_subtitle(&tr!("Unavailable with the active rules profile."));
    }
    aids.add(&eyes);
    page.add(&aids);
    dialog.add(&page);
    dialog.present(Some(parent));
    dialog
}
