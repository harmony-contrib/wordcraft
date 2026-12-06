//! The shared Listed overview has a text-only header. Embedded apps draw their PNG there
//! and use the shared dialog for the contributor, model and language-data pages.

use craft::behavior::{SelectionChange, keyed};
use craft::ui::buttons::Link;
use craft::ui::contract::{CollectionEvent, Gap, LeastWidth, Show as _, ShowCollection as _, ShowContainer as _, clicked};
use craft::ui::dialog::{Dialog, DialogId, DialogResult, DialogStack, StackDialog};
use craft::ui::display::{Shade, Text};
use craft::ui::layout_components::Stack;
use craft::ui::patterns::form_dialogs::{AboutInfo, AboutTab, AboutWords, HostedAbout};
use craft::ui::runtime::env::{Env, Label};
use craft::ui::sections::{DialogRole, FooterButton};
use craft::ui::style::TypeRole;
use craft::ui::tabs::{Tab, TabKind, TabStrip};
use serde_json::Value;

use super::Branding;

pub(crate) struct BrandedAbout {
    pub(crate) shared: HostedAbout,
    pub(crate) info: AboutInfo,
    pub(crate) brand: Branding,
}

impl StackDialog for BrandedAbout {
    type Result = ();

    fn id(&self) -> DialogId {
        self.shared.id()
    }

    fn key(&self) -> Option<&str> {
        self.shared.key()
    }

    fn confirm(&mut self, ctx: &egui::Context) -> Option<()> {
        self.shared.confirm(ctx)
    }

    fn json_fields(&self) -> Option<Value> {
        self.shared.json_fields()
    }

    fn set_json_field(&mut self, ctx: &egui::Context, field: &str, value: Value) -> Result<(), String> {
        self.shared.set_json_field(ctx, field, value)
    }

    fn show(&mut self, ui: &mut egui::Ui, stack: &DialogStack) -> Option<DialogResult<()>> {
        if !self.json_fields().is_some_and(|fields| fields.get("tab").and_then(Value::as_str) == Some("about")) {
            return self.shared.show(ui, stack);
        }
        let words = Env::of(ui).words::<AboutWords>();
        let title = Label::from(words.title.fill(&[("app", self.brand.name)]));
        let tabs = [
            (AboutTab::About, "about", words.about_tab.clone()),
            (AboutTab::Contributors, "contributors", words.contributors_tab.clone()),
            (AboutTab::Models, "models", words.models_tab.clone()),
            (AboutTab::App(0), "languageData", Label::from(tl!("Language data"))),
        ];
        let dialog = Dialog::new(title.clone())
            .collection_body()
            .least_width(LeastWidth::WideDialog)
            .close_on_enter(true)
            .buttons([FooterButton::new(words.close.clone(), DialogRole::Accept)]);
        let out = dialog.show(ui, |ui, _| {
            let body = Stack::new().gap(Gap::Section).header(|ui, _| {
                let strip = TabStrip::new(title.clone()).kind(TabKind::Panel).shown(AboutTab::About).natural_height(true);
                let out = strip.show_items(ui, &keyed(&tabs[..], |item: &(AboutTab, &str, Label)| item.0), &mut |key, _| {
                    Tab::new(tabs.iter().find(|(tab, _, _)| tab == key).map(|(_, _, label)| label.clone()).unwrap_or_default())
                });
                for event in out.response.events {
                    if let CollectionEvent::Selection { change: SelectionChange::Set(keys), .. } = event
                        && let Some((_, name, _)) = keys.last().and_then(|key| tabs.iter().find(|(tab, _, _)| tab == key))
                    {
                        let _ = self.shared.set_json_field(ui.ctx(), "tab", Value::from(*name));
                    }
                }
            });
            body.fill_width().show(ui, |ui, _| {
                self.brand.show_icon(ui, 48.0);
                Text::new(self.info.app_name.clone()).role(TypeRole::Heading).show(ui);
                Text::new(words.version.fill(&[("version", self.info.version.as_str())])).show(ui);
                Text::new(self.info.blurb.clone()).show(ui);
                for link in &self.info.links {
                    if clicked(&Link::new(link.label.clone()).show(ui)) {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(link.url.to_string()));
                    }
                }
                Text::new(self.info.built_with.clone()).role(TypeRole::Caption).shade(Shade::Faint).show(ui);
            });
        });
        out.output.closed.map(|_| DialogResult::Ok(()))
    }
}
