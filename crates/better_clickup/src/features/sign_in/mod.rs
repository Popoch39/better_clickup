//! The sign-in screen: the form that opens a Session, through ClickUp OAuth in the browser or with
//! a Personal API Token, beside the construction of the mark of the app, on ink.

mod form;
mod pop;
mod shake;
mod showcase;
mod stage;
mod steps;
mod token_check;
mod view;

pub use view::SignInView;
