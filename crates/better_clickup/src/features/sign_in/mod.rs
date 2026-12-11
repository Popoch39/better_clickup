//! The sign-in screen: the form that opens a Session, through ClickUp OAuth in the browser or with
//! a Personal API Token, beside a sample board on ink that shows what the app is for.

mod flow_dots;
mod form;
mod pop;
mod shake;
mod showcase;
mod stage;
mod steps;
mod token_check;
mod view;

pub use view::SignInView;
