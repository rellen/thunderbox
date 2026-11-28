//! The scale that writes a count of bytes.

use serde::{Deserialize, Serialize};

/// The scale that writes a count of bytes.
///
/// A scale is a step and a list of letters. A panel writes the letter of the
/// scale after a number, so that the number stays short. The dashboard names
/// the scale in the `scale` field of a panel. A data source names it in the
/// `scale` field of [`crate::FieldConfig`].
///
/// ADR 0097 in `docs/contributor/adr` states why the default is the IEC scale.
///
/// # Examples
///
/// ```
/// use thunderbox_core::Scale;
/// assert_eq!(Scale::default(), Scale::Iec);
/// assert_ne!(Scale::Iec, Scale::Si);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Scale {
    /// The IEC scale counts in steps of 1024. Its letters are `Ki`, `Mi`,
    /// `Gi`, `Ti`, and `Pi`. Tools such as `top` count memory in this way. The
    /// scale is the default one.
    #[default]
    Iec,
    /// The SI scale counts in steps of 1000. Its letters are `K`, `M`, `G`,
    /// `T`, and `P`.
    Si,
}

impl Scale {
    /// Returns the number that one letter of the scale multiplies.
    ///
    /// # Examples
    ///
    /// ```
    /// use thunderbox_core::Scale;
    /// assert_eq!(Scale::Iec.step(), 1024.0);
    /// assert_eq!(Scale::Si.step(), 1000.0);
    /// ```
    pub fn step(self) -> f64 {
        match self {
            Self::Iec => 1024.0,
            Self::Si => 1000.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_scale_is_the_iec_scale() {
        assert_eq!(Scale::default(), Scale::Iec);
    }

    #[test]
    fn a_scale_reads_and_writes_a_lowercase_name() {
        #[derive(Debug, PartialEq, Serialize, Deserialize)]
        struct Holder {
            scale: Scale,
        }
        for (text, scale) in [("iec", Scale::Iec), ("si", Scale::Si)] {
            let holder: Holder = toml::from_str(&format!("scale = \"{text}\"")).unwrap();
            assert_eq!(holder, Holder { scale });
            assert_eq!(
                toml::to_string(&holder).unwrap().trim(),
                format!("scale = \"{text}\"")
            );
        }
        assert!(toml::from_str::<Holder>("scale = \"Iec\"").is_err());
        assert!(toml::from_str::<Holder>("scale = \"binary\"").is_err());
    }

    #[test]
    fn the_step_of_the_iec_scale_is_1024_and_the_step_of_the_si_scale_is_1000() {
        assert_eq!(Scale::Iec.step(), 1024.0);
        assert_eq!(Scale::Si.step(), 1000.0);
    }
}
