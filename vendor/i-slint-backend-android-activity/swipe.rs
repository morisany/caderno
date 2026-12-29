//! Caderno: deslizar para os lados sem atrasar o toque da interface.

use std::cell::{Cell, RefCell};

/// Fases do gesto; o valor é o deslocamento horizontal em pixels lógicos.
pub enum Swipe {
    /// Devolver `true` toma o gesto para o app; a interface deixa de receber o toque.
    Start(f32),
    Move(f32),
    End(f32),
}

type Handler = Box<dyn FnMut(Swipe) -> bool>;

thread_local! {
    static HANDLER: RefCell<Option<Handler>> = const { RefCell::new(None) };
}

pub fn set_swipe_handler(handler: impl FnMut(Swipe) -> bool + 'static) {
    HANDLER.set(Some(Box::new(handler)));
}

fn call(swipe: Swipe) -> bool {
    HANDLER.with_borrow_mut(|h| h.as_mut().is_some_and(|h| h(swipe)))
}

#[derive(Clone, Copy, Default)]
enum State {
    #[default]
    Idle,
    Pending(f32, f32),
    Swiping(f32),
}

#[derive(Default)]
pub(crate) struct Tracker(Cell<State>);

/// O que fazer com um movimento do dedo.
pub(crate) enum Moved {
    /// Entregar à interface normalmente.
    Pass,
    /// O gesto acabou de ser tomado: cancelar o toque na interface.
    Take,
    /// Gesto já tomado.
    Keep,
}

impl Tracker {
    pub(crate) fn down(&self, x: f32, y: f32) {
        self.0.set(State::Pending(x, y));
    }

    pub(crate) fn moved(&self, x: f32, y: f32) -> Moved {
        match self.0.get() {
            State::Idle => Moved::Pass,
            State::Pending(x0, y0) => {
                let (dx, dy) = (x - x0, y - y0);
                if dy.abs() > 10. && dy.abs() >= dx.abs() {
                    self.0.set(State::Idle);
                } else if dx.abs() > 14. && dx.abs() > 1.5 * dy.abs() {
                    if call(Swipe::Start(dx)) {
                        self.0.set(State::Swiping(x0));
                        return Moved::Take;
                    }
                    self.0.set(State::Idle);
                }
                Moved::Pass
            }
            State::Swiping(x0) => {
                call(Swipe::Move(x - x0));
                Moved::Keep
            }
        }
    }

    /// Devolve `true` se o gesto era do app.
    pub(crate) fn up(&self, x: f32) -> bool {
        match self.0.take() {
            State::Swiping(x0) => {
                call(Swipe::End(x - x0));
                true
            }
            _ => false,
        }
    }

    pub(crate) fn cancel(&self) -> bool {
        match self.0.take() {
            State::Swiping(_) => {
                call(Swipe::End(0.));
                true
            }
            _ => false,
        }
    }
}
