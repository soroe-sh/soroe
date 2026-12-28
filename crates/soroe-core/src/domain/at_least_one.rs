#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AtLeastOne<T>(Vec<T>);

impl<T> AtLeastOne<T> {
    pub fn from_vec(items: Vec<T>) -> Option<Self> {
        (!items.is_empty()).then_some(Self(items))
    }

    pub fn as_slice(&self) -> &[T] {
        &self.0
    }

    pub fn try_map<U, E>(self, each: impl FnMut(T) -> Result<U, E>) -> Result<AtLeastOne<U>, E> {
        self.0
            .into_iter()
            .map(each)
            .collect::<Result<Vec<U>, E>>()
            .map(AtLeastOne)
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

    #[test]
    fn maps_every_item_or_stops_at_the_first_refusal() {
        let items = AtLeastOne::from_vec(vec!["2", "1"]).unwrap();
        let mapped = items.clone().try_map(str::parse::<u8>).unwrap();
        assert_eq!(mapped.as_slice(), [2, 1]);
        let refused = AtLeastOne::from_vec(vec!["2", "x", "y"])
            .unwrap()
            .try_map(|item| item.parse::<u8>().map_err(|_| item));
        assert_eq!(refused, Err("x"));
        assert_eq!(items.as_slice(), ["2", "1"]);
    }
}
