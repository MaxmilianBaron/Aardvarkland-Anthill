pub(crate) mod surfaces;
pub(crate) fn panel_index(tile: (usize, usize)) -> Option<usize> {
    crate::linear_campaign::floodway::WINCHES.iter().position(|&winch| winch == tile)
}
