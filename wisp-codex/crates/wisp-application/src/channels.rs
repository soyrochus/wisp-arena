use crate::{APP_EVENT_CAPACITY, AppCommand, AppEvent, UI_COMMAND_CAPACITY};
use crossbeam_channel::{Receiver, Sender, TrySendError, bounded};
use std::sync::Arc;

pub type RepaintSignal = Arc<dyn Fn() + Send + Sync>;

#[derive(Clone)]
pub struct UiCommandSender(Sender<AppCommand>);
impl UiCommandSender {
    pub fn try_send(&self, command: AppCommand) -> Result<(), AppCommand> {
        self.0.try_send(command).map_err(|error| match error {
            TrySendError::Full(command) | TrySendError::Disconnected(command) => command,
        })
    }
}

#[derive(Clone)]
pub struct AppEventSender {
    sender: Sender<AppEvent>,
    repaint: RepaintSignal,
}
impl AppEventSender {
    /// Control events use bounded backpressure and always request a repaint.
    pub fn send_control(&self, event: AppEvent) -> Result<(), Box<AppEvent>> {
        self.sender.send(event).map_err(|error| Box::new(error.0))?;
        (self.repaint)();
        Ok(())
    }
    pub fn try_send(&self, event: AppEvent) -> Result<(), Box<AppEvent>> {
        self.sender.try_send(event).map_err(|error| match error {
            TrySendError::Full(event) | TrySendError::Disconnected(event) => Box::new(event),
        })?;
        (self.repaint)();
        Ok(())
    }
}

pub struct AppChannels {
    pub command_sender: UiCommandSender,
    pub command_receiver: Receiver<AppCommand>,
    pub event_sender: AppEventSender,
    pub event_receiver: Receiver<AppEvent>,
}
impl AppChannels {
    pub fn new(repaint: RepaintSignal) -> Self {
        let (command_sender, command_receiver) = bounded(UI_COMMAND_CAPACITY);
        let (event_sender, event_receiver) = bounded(APP_EVENT_CAPACITY);
        Self {
            command_sender: UiCommandSender(command_sender),
            command_receiver,
            event_sender: AppEventSender {
                sender: event_sender,
                repaint,
            },
            event_receiver,
        }
    }
}
