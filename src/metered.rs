//! Whether the connection Windows is using is metered (a mobile hotspot, a capped plan), so
//! WormHole can ask for the smaller audio streams on it. Asked of Windows' own connection
//! cost; nothing is sent anywhere.

/// True when Windows says the internet connection is metered: its cost is fixed (a data cap)
/// or variable (pay by use). Unknown, or no connection, counts as not.
#[cfg(windows)]
pub fn is_metered() -> bool {
    use windows::Networking::Connectivity::{NetworkCostType, NetworkInformation};
    let Ok(profile) = NetworkInformation::GetInternetConnectionProfile() else { return false };
    let Ok(cost) = profile.GetConnectionCost() else { return false };
    matches!(cost.NetworkCostType(), Ok(NetworkCostType::Fixed | NetworkCostType::Variable))
}

#[cfg(not(windows))]
pub fn is_metered() -> bool {
    false
}

/// The audio quality to ask for: what's chosen, unless that is high and a metered connection
/// is to have the smaller streams.
pub fn effective_high(chosen_high: bool, lower_on_metered: bool, metered: bool) -> bool {
    chosen_high && !(lower_on_metered && metered)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_high_choice_on_a_metered_connection_with_the_option_on_goes_lower() {
        assert!(effective_high(true, true, false));
        assert!(!effective_high(true, true, true));
        assert!(effective_high(true, false, true));
        assert!(!effective_high(false, true, false));
        assert!(!effective_high(false, false, false));
    }
}
