//! The settings window's text boxes, made once the window is there, filled
//! when what the server keeps arrives, and what Enter (or leaving the box)
//! does in each.

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{AppContext, Context, Entity, Window};
use serde_json::json;

use super::SettingsDialog;

pub struct Inputs {
    pub name: Entity<InputState>,
    pub tz_filter: Entity<InputState>,
    pub pw_current: Entity<InputState>,
    pub pw_new: Entity<InputState>,
    pub worker: Entity<InputState>,
    pub max: Entity<InputState>,
    pub new_name: Entity<InputState>,
    pub new_email: Entity<InputState>,
    pub new_password: Entity<InputState>,
    pub reset_password: Entity<InputState>,
    /// Whether the boxes hold the server's values yet.
    filled: bool,
    _subs: Vec<gpui_kit::Subscription>,
}

/// What a box does when Enter is pressed in it, or it is left.
#[derive(Clone, Copy)]
enum Act {
    Name,
    Password,
    Instance,
    AddUser,
    Reset,
    Filter,
}

pub fn text(input: &Entity<InputState>, cx: &gpui_kit::App) -> String {
    input.read(cx).value().trim().to_owned()
}

impl SettingsDialog {
    pub fn inputs(&self) -> &Inputs {
        self.inputs.as_ref().expect("made on the first render")
    }

    pub fn ensure_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.inputs.is_none() {
            let mut subs = Vec::new();
            let mut make = |placeholder: &str, masked: bool, act: Act, window: &mut Window, cx: &mut Context<Self>| {
                let placeholder = placeholder.to_owned();
                let input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder).masked(masked));
                subs.push(cx.subscribe_in(&input, window, move |this, _, ev: &InputEvent, window, cx| {
                    this.on_input(act, ev, window, cx);
                }));
                input
            };
            self.inputs = Some(Inputs {
                name: make("Your name", false, Act::Name, window, cx),
                tz_filter: make("Find a timezone", false, Act::Filter, window, cx),
                pw_current: make("", true, Act::Password, window, cx),
                pw_new: make("", true, Act::Password, window, cx),
                worker: make("", false, Act::Instance, window, cx),
                max: make("", false, Act::Instance, window, cx),
                new_name: make("Name", false, Act::AddUser, window, cx),
                new_email: make("user@example.com", false, Act::AddUser, window, cx),
                new_password: make("Temporary password", true, Act::AddUser, window, cx),
                reset_password: make("New password", true, Act::Reset, window, cx),
                filled: false,
                _subs: subs,
            });
        }
        self.fill(window, cx);
    }

    /// The server's values into the boxes, once they arrive.
    fn fill(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(data) = &self.data else { return };
        let inputs = self.inputs.as_mut().expect("made above");
        if inputs.filled {
            return;
        }
        inputs.filled = true;
        let name = data.account.name.clone();
        inputs.name.update(cx, |i, cx| i.set_value(name, window, cx));
        if let Some(admin) = &data.admin {
            let (worker, max) = (admin.worker_minutes.to_string(), admin.max_participants.to_string());
            inputs.worker.update(cx, |i, cx| i.set_value(worker, window, cx));
            inputs.max.update(cx, |i, cx| i.set_value(max, window, cx));
        }
    }

    fn on_input(&mut self, act: Act, ev: &InputEvent, window: &mut Window, cx: &mut Context<Self>) {
        let enter = matches!(ev, InputEvent::PressEnter { .. });
        match (act, ev) {
            (Act::Filter, InputEvent::Change) => cx.notify(),
            (Act::Name, InputEvent::PressEnter { .. } | InputEvent::Blur) => self.save_name(cx),
            (Act::Instance, InputEvent::PressEnter { .. } | InputEvent::Blur) => self.save_instance(cx),
            (Act::Password, _) if enter => self.change_password(window, cx),
            (Act::AddUser, _) if enter => self.add_user(window, cx),
            (Act::Reset, _) if enter => self.reset_password(window, cx),
            _ => {}
        }
    }

    fn save_name(&mut self, cx: &mut Context<Self>) {
        let name = text(&self.inputs().name, cx);
        let Some(data) = &mut self.data else { return };
        if data.account.name == name || name.is_empty() {
            return;
        }
        data.account.name = name.clone();
        self.post("/settings".into(), json!({"name": name}), cx, |this, _, cx| this.say("Name saved.", cx));
    }

    fn save_instance(&mut self, cx: &mut Context<Self>) {
        let (worker, max) = (text(&self.inputs().worker, cx), text(&self.inputs().max, cx));
        let Some(admin) = self.data.as_ref().and_then(|d| d.admin.as_ref()) else { return };
        if worker == admin.worker_minutes.to_string() && max == admin.max_participants.to_string() {
            return;
        }
        let body = json!({"worker_minutes": worker, "max_participants": max});
        self.post("/admin/instance".into(), body, cx, |this, _, cx| {
            this.say("Instance settings saved.", cx);
            this.load(cx);
        });
    }
}
