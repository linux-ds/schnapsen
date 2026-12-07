use adw::prelude::*;
use schnapsen::core::rules::{GameVariant, RuleProfile};

use super::profile_label;

pub(super) fn dialog(active: RuleProfile) -> adw::PreferencesDialog {
    let dialog = adw::PreferencesDialog::builder()
        .title(tr!("Game Help"))
        .search_enabled(false)
        .build();
    let page = adw::PreferencesPage::new();
    let status = adw::PreferencesGroup::new();
    status.add(&topic(&tr!("Active rules profile"), &profile_label(active)));
    page.add(&status);

    let group = adw::PreferencesGroup::new();
    group.set_title(&tr!("Getting started"));
    group.add(&topic(&tr!("Goal and play"), &tr!("You and the computer each get five cards. Win tricks and use declarations to reach 66 card points. Each trick starts with one player leading a card and the other answering. The winner leads the next trick.")));
    group.add(&topic(&tr!("Rank and card points"), &tr!("From strongest to weakest: Ace (11), Ten (10), King (4), Ober or Queen (3), Unter or Jack (2).")));
    group.add(&topic(&tr!("Trump and the stock"), &tr!("The face-up card under the stock sets the trump suit. Trump beats other suits; otherwise the highest card of the suit led wins. While the stock is open, you may answer with any card. The winner draws first, the loser second. The face-up trump is drawn last.")));
    group.add(&topic(&tr!("When the stock is empty or closed"), &tr!("No more cards are drawn. When answering, win with a higher card of the suit led if possible. Otherwise follow suit, play trump if you cannot follow suit, or discard any card if you have neither.")));
    page.add(&group);

    let group = adw::PreferencesGroup::new();
    group.set_title(&tr!("Special actions"));
    group.add(&topic(&tr!("Declare 20 or 40"), &tr!("On lead, select a King and Ober (Queen) of the same suit and declare the pair. It is worth 40 in trump or 20 otherwise. In Soft, either card may be led, and the points count once you have won a trick. In Sharp, you must already have won a trick and must lead the King.")));
    group.add(&topic(&tr!("Exchange trump or close the stock"), &tr!("Both actions require an open stock and the lead before you play a card. Select the trump Unter (Jack), then tap the face-up trump or press T to exchange them. Tap the face-down pile or press Z to close the stock. If you close it, you must reach 66 under the active rules. See the profile comparison for timing and minimum stock sizes.")));
    group.add(&topic(&tr!("Claim 66"), &tr!("House rules end the hand automatically at 66. In Classic and Tournament, claim after winning a trick before drawing, or after your own declaration before the reply. Continue waives that chance. A false claim costs 3 game points if the opponent has no trick, otherwise 2. A closed stock can raise the penalty to 3.")));
    page.add(&group);

    let group = adw::PreferencesGroup::new();
    group.set_title(&tr!("Scoring"));
    group.add(&topic(&tr!("Game points"), &tr!("A win at 66 is worth 1 game point if the opponent has at least 33 card points, 2 if they are below 33 with a trick, or 3 if they have no trick. Without a finish at 66, the last trick wins 1 game point if nobody closed the stock.")));
    group.add(&topic(&tr!("Scoring a closed stock"), &tr!("If the closer wins at 66, use the opponent’s score at closing in House rules and Classic, or at the end of the hand in Tournament. If the hand ends without the closer winning at 66, the opponent gets 3 if they had no trick at closing, otherwise 2.")));
    group.add(&topic(&tr!("Bummerl and Schneider"), &tr!("Both players start at 7. Subtract each hand’s game points from the winner’s score. The first to reach 0 wins the match, and the loser gets one Bummerl. With double Schneider enabled, a loss at 7 earns the loser two Bummerls. Tournament always counts one.")));
    page.add(&group);

    let group = adw::PreferencesGroup::new();
    group.set_title(&tr!("Playing aids"));
    group.add(&topic(&tr!("Card point totals and legal cards"), &tr!("House rules show your card points. You can also show the opponent’s points and highlight playable cards in Preferences. Classic and Tournament disable these aids. See the profile comparison for trick review.")));
    page.add(&group);

    let comparison = adw::PreferencesGroup::builder()
        .title(tr!("Compare rules profiles"))
        .description(tr!("Stock limits include the face-up trump card. After a Classic or Tournament hand, both trick piles are available for review."))
        .build();
    for &profile in GameVariant::AustrianSchnapsen.profiles() {
        comparison.add(&topic(&profile_label(profile), &profile_summary(profile)));
    }
    page.add(&comparison);
    dialog.add(&page);
    dialog
}

fn topic(title: &str, body: &str) -> adw::ActionRow {
    adw::ActionRow::builder()
        .title(title)
        .subtitle(body)
        .subtitle_lines(0)
        .use_markup(false)
        .build()
}

fn profile_summary(profile: RuleProfile) -> String {
    match profile {
        RuleProfile::Soft => tr!("Exchange and close after the first completed trick with at least four stock cards. Your tricks and the opponent’s first trick are available for review. That first trick stays face up."),
        RuleProfile::Sharp => tr!("Same stock actions as House rules · Soft. Trick review is unavailable."),
        RuleProfile::ClassicSoft => tr!("Exchange from the start with at least two stock cards; close from the start with at least four. Review your own tricks during the hand."),
        RuleProfile::ClassicSharp => tr!("Exchange after the first completed trick with at least four stock cards; close from the start with at least four. No trick review during the hand."),
        RuleProfile::TournamentSoft => tr!("Stock actions and trick review as in Classic · Soft. Stock closing uses the opponent’s final score on success. Double Schneider is disabled."),
        RuleProfile::TournamentSharp => tr!("Stock actions and trick review as in Classic · Sharp. Stock closing uses the opponent’s final score on success. Double Schneider is disabled."),
    }
}
