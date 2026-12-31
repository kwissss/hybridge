// The rows of a sorted board, each with its place. Equal values share a place, and the next one
// counts them all.
pub(super) fn with_places<T, V: PartialEq + Copy>(
    sorted: Vec<T>,
    value: impl Fn(&T) -> V,
) -> impl Iterator<Item = (usize, T)> {
    let mut above: Option<(usize, V)> = None;
    sorted.into_iter().enumerate().map(move |(index, row)| {
        let value = value(&row);
        let place = match above {
            Some((place, same)) if same == value => place,
            _ => index + 1,
        };
        above = Some((place, value));
        (place, row)
    })
}
