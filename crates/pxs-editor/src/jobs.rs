//! Work that waits on the network or the disk runs on a thread and comes back as a message.

use std::sync::mpsc::{channel, Receiver, Sender};

pub struct Jobs<M> {
    tx: Sender<M>,
    rx: Receiver<M>,
    ctx: egui::Context,
    pub running: usize,
}

impl<M: Send + 'static> Jobs<M> {
    pub fn new(ctx: egui::Context) -> Jobs<M> {
        let (tx, rx) = channel();
        Jobs { tx, rx, ctx, running: 0 }
    }

    /// Runs `f` on a thread; what it returns arrives through `poll`.
    pub fn spawn(&mut self, f: impl FnOnce() -> M + Send + 'static) {
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        self.running += 1;
        std::thread::spawn(move || {
            let _ = tx.send(f());
            ctx.request_repaint();
        });
    }

    /// A sender for jobs that report more than once (a build's progress).
    pub fn sender(&self) -> (Sender<M>, egui::Context) {
        (self.tx.clone(), self.ctx.clone())
    }

    pub fn poll(&mut self) -> Vec<M> {
        let out: Vec<M> = self.rx.try_iter().collect();
        out
    }
}
