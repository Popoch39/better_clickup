//! A value that counts its changes, so that a view can tell whether it changed since it last read
//! it without comparing it whole.

/// A value with the number of times it was taken to be changed. Anything that changes it goes
/// through [`Self::get_mut`] or [`Self::set`], which count one change each, whether or not the
/// value ends up different: a count that moved may mean nothing changed, a count that did not move
/// always means nothing did.
pub struct Revised<T> {
    value: T,
    revision: u64,
}

impl<T> Revised<T> {
    pub fn new(value: T) -> Self {
        Self { value, revision: 0 }
    }

    pub fn get(&self) -> &T {
        &self.value
    }

    /// The value, to change it: counts a change.
    pub fn get_mut(&mut self) -> &mut T {
        self.revision += 1;
        &mut self.value
    }

    /// Replaces the value: counts a change.
    pub fn set(&mut self, value: T) {
        *self.get_mut() = value;
    }

    /// How many times the value was taken to be changed.
    pub fn revision(&self) -> u64 {
        self.revision
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reading_the_value_counts_no_change() {
        let revised = Revised::new(1);

        let _ = revised.get();

        assert_eq!(revised.revision(), 0);
    }

    #[test]
    fn taking_the_value_to_change_it_counts_a_change() {
        let mut revised = Revised::new(1);

        *revised.get_mut() += 1;
        revised.set(5);

        assert_eq!((revised.revision(), *revised.get()), (2, 5));
    }
}
