#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AtLeastOne<T>(Vec<T>);

impl<T> AtLeastOne<T> {
    pub fn from_vec(items: Vec<T>) -> Option<Self> {
        (!items.is_empty()).then_some(Self(items))
    }

    pub fn as_slice(&self) -> &[T] {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_an_empty_list() {
        assert_eq!(AtLeastOne::<u8>::from_vec(Vec::new()), None);
    }

    #[test]
    fn keeps_the_items_in_order() {
        let items = AtLeastOne::from_vec(vec![2, 1]).map(|items| items.as_slice().to_vec());
        assert_eq!(items, Some(vec![2, 1]));
    }
}
