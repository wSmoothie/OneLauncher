//! The import screens' rules, page frame and instance cards. The screens that
//! use them come in the next change
#![allow(dead_code)]

mod card;
mod frame;
pub(crate) mod plan;
mod poster;
pub(crate) mod sources;

#[derive(Clone, PartialEq)]
pub(crate) struct Toast {
    pub(crate) text: String,
    pub(crate) undo: plan::MainUndo,
}
