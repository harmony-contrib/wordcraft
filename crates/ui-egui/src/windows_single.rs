//! The OpenHarmony Ability owns the root viewport. The shared window manager runs in
//! single-window mode, switching documents on that surface, as it does on the web.

use crate::WordApp;
use craft::ui::shell::embed;
use std::sync::Arc;

pub(crate) fn unavailable(command: &str) -> bool {
    matches!(command, "view.newWindow" | "ui.checkForUpdates" | "help.checkForUpdates")
}

/// A host that supplies its own file service also owns its panels. Otherwise open the
/// framework chooser in the root viewport, including its normal overwrite confirmation.
pub(crate) enum EmbeddedPicker {
    Pending,
    InApp(Box<craft::dialogs::service::FilePanels>),
    Host,
}

trait Surface: raw_window_handle::HasWindowHandle + raw_window_handle::HasDisplayHandle {}

impl WordApp {
    fn update_embedded_picker(&mut self, ctx: &egui::Context) {
        if matches!(self.embedded_picker, EmbeddedPicker::Pending) {
            let ctx = ctx.clone();
            let (files, panels) = craft::dialogs::service::FileService::new(craft::host::Wake::new(move || ctx.request_repaint()));
            self.host = Arc::new(self.host.with_files(Arc::new(files)));
            self.embedded_picker = EmbeddedPicker::InApp(Box::new(panels));
        }
        if let EmbeddedPicker::InApp(panels) = &mut self.embedded_picker {
            panels.pump_with(&mut self.dialog_host, None::<&&dyn Surface>);
        }
    }

    /// The Ability supplies its window through eframe; additional viewports are unavailable.
    pub fn set_window_builder(&mut self, _builder: egui::ViewportBuilder) {}

    /// Feed the embedded shell before each eframe pass, installing it before the first one.
    pub fn raw_input_hook(&mut self, ctx: &egui::Context, _raw: &mut egui::RawInput) {
        let installed = egui::Id::unique("wordcraft-embedded-runtime-installed");
        if !ctx.data(|data| data.get_temp::<bool>(installed).unwrap_or(false)) {
            let spec = craft::ui::InstallSpec::new(craft::host::target::ShellInfo::current(), Arc::new(craft::window::system::NoWindows));
            let lang = crate::i18n::Lang::from_pref(&self.ui.language);
            match embed::install(ctx, spec, &crate::ui_fonts(lang)) {
                Ok(_) | Err(craft::ui::InstallError::AlreadyInstalled) => {
                    ctx.data_mut(|data| data.insert_temp(installed, true));
                }
                Err(error) => {
                    log::error!("unable to install the embedded editor UI: {error}");
                    return;
                }
            }
        }
        self.update_embedded_picker(ctx);
        embed::before_input(ctx, |out| self.frame_input(out));
    }
}
