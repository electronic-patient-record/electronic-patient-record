//! The standard versions this service targets, and which of them it claims (OM-15, `spec/interoperability`).
//!
//! A target is not a claim. The R4 CapabilityStatement says it conforms only to what is claimed here, and names the
//! rest as targets. The table in the spec, [`TARGETS`] and the CapabilityStatement are held together by a test.

/// One standard and the version targeted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Target {
    /// Its name, as the spec's table writes it.
    pub name: &'static str,
    /// Its FHIR package id, or `-` when it has none (USCDI).
    pub package: &'static str,
    /// The version targeted.
    pub version: &'static str,
    /// Whether the service claims to conform to it.
    pub claimed: bool,
}

/// Every standard targeted, in the spec's order.
pub const TARGETS: [Target; 6] = [
    Target {
        name: "FHIR R4",
        package: "hl7.fhir.r4.core",
        version: "4.0.1",
        claimed: true,
    },
    Target {
        name: "UK Core",
        package: "fhir.r4.ukcore.stu2",
        version: "2.0.1",
        claimed: false,
    },
    Target {
        name: "US Core",
        package: "hl7.fhir.us.core",
        version: "6.1.0",
        claimed: false,
    },
    Target {
        name: "USCDI",
        package: "-",
        version: "v3",
        claimed: false,
    },
    Target {
        name: "SMART App Launch",
        package: "hl7.fhir.uv.smart-app-launch",
        version: "2.2.0",
        claimed: false,
    },
    Target {
        name: "Bulk Data Access",
        package: "hl7.fhir.uv.bulkdata",
        version: "2.0.0",
        claimed: false,
    },
];

/// The FHIR version claimed, for `fhirVersion`.
pub const FHIR_VERSION: &str = TARGETS[0].version;

/// The guides claimed, as `package|version`, for `implementationGuide`: none until one is built and validated.
#[must_use]
pub fn claimed_guides() -> Vec<String> {
    TARGETS
        .iter()
        .skip(1)
        .filter(|t| t.claimed)
        .map(|t| format!("{}|{}", t.package, t.version))
        .collect()
}

/// The sentence the CapabilityStatement carries about what is targeted and not claimed.
#[must_use]
pub fn targets_sentence() -> String {
    let named: Vec<String> = TARGETS
        .iter()
        .filter(|t| !t.claimed)
        .map(|t| format!("{} {}", t.name, t.version))
        .collect();
    format!(
        "Targeted, not claimed (no conformance is claimed to these): {}.",
        named.join(", ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rows of the spec's table, as (name, package, version, claimed).
    fn spec_rows() -> Vec<[String; 4]> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../spec/interoperability/index.md");
        let text = std::fs::read_to_string(&path).unwrap();
        let (_, rest) = text
            .split_once("| Standard | Package | Version | Claimed | Tasks |")
            .expect("the table of standard versions");
        rest.lines()
            .skip(2)
            .take_while(|l| l.starts_with('|'))
            .map(|l| {
                let f: Vec<String> = l.split('|').map(|c| c.trim().to_string()).collect();
                [f[1].clone(), f[2].clone(), f[3].clone(), f[4].clone()]
            })
            .collect()
    }

    #[test]
    fn the_spec_table_and_the_targets_agree_row_for_row() {
        let ours: Vec<[String; 4]> = TARGETS
            .iter()
            .map(|t| {
                [
                    t.name.into(),
                    t.package.into(),
                    t.version.into(),
                    if t.claimed { "yes" } else { "no" }.into(),
                ]
            })
            .collect();
        assert_eq!(spec_rows(), ours);
    }

    #[test]
    fn only_fhir_itself_is_claimed_and_every_target_is_named_as_a_target() {
        assert_eq!(FHIR_VERSION, "4.0.1");
        assert!(claimed_guides().is_empty());
        let sentence = targets_sentence();
        for t in TARGETS.iter().filter(|t| !t.claimed) {
            assert!(
                sentence.contains(&format!("{} {}", t.name, t.version)),
                "{sentence}"
            );
        }
    }
}
