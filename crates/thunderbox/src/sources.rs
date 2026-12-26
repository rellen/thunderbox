//! The part that turns the declarations of a dashboard into a registry.
//!
//! A dashboard names each data source that it needs, and it states the type of
//! that data source in the `kind` field. This module makes one data source for
//! each declaration. Each type of data source reads its own options, so this
//! module passes the declaration on and reads no option itself.
//!
//! A feature selects the types that a build of the program holds.
//! ADR 0011 in `docs/contributor/adr` states that rule.

use std::sync::Arc;

use thunderbox_core::{Dashboard, Error, Result, SourceDecl};
use thunderbox_source::{DataSource, Registry};
use thunderbox_source_sysinfo::SysinfoSource;
use thunderbox_source_testdata::TestData;

#[cfg(feature = "prometheus")]
use thunderbox_source_prometheus::Prometheus;

/// The types of data source that this build of the program can make.
const KINDS: &[&str] = &[
    thunderbox_source_sysinfo::KIND,
    thunderbox_source_testdata::KIND,
    #[cfg(feature = "prometheus")]
    thunderbox_source_prometheus::KIND,
];

/// Returns a registry that holds one data source for each declaration.
///
/// The program calls [`build_with_machines`], and the tests call this
/// function.
///
/// # Errors
///
/// This function returns the errors of [`build_with_machines`].
#[cfg(test)]
pub fn build(dashboard: &Dashboard) -> Result<Registry> {
    build_with_machines(dashboard).map(|(registry, _)| registry)
}

/// Returns a registry that holds one data source for each declaration, and
/// each data source of the kind `sysinfo` once more, as its own type.
///
/// The list holds the data sources in the order of their names, and the
/// registry holds the same values. The program opens the store file through
/// the list. ADR 0185 in `docs/contributor/adr` records the rule.
///
/// # Errors
///
/// This function returns an error in each of these conditions:
///
/// - the dashboard declares a type of data source that this build of the
///   program does not hold;
/// - a declaration holds an option that its own type of data source rejects.
pub fn build_with_machines(dashboard: &Dashboard) -> Result<(Registry, Vec<Arc<SysinfoSource>>)> {
    let mut registry = Registry::new();
    let mut machines = Vec::new();
    for (uid, declaration) in &dashboard.sources {
        let source: Arc<dyn DataSource> = if declaration.kind == thunderbox_source_sysinfo::KIND {
            let machine = Arc::new(sysinfo(declaration)?);
            machines.push(Arc::clone(&machine));
            machine
        } else {
            one(uid, declaration)?
        };
        registry.insert(uid.clone(), source);
    }
    Ok((registry, machines))
}

/// Returns one data source.
fn one(uid: &str, declaration: &SourceDecl) -> Result<Arc<dyn DataSource>> {
    match declaration.kind.as_str() {
        thunderbox_source_sysinfo::KIND => Ok(Arc::new(sysinfo(declaration)?)),
        thunderbox_source_testdata::KIND => Ok(Arc::new(TestData::from_declaration(declaration)?)),
        #[cfg(feature = "prometheus")]
        thunderbox_source_prometheus::KIND => {
            Ok(Arc::new(Prometheus::from_declaration(declaration)?))
        }
        other => Err(Error::Dashboard(format!(
            "the data source {uid:?} has the type {other:?}, and this program \
             makes these types: {}",
            KINDS.join(", ")
        ))),
    }
}

/// Returns the data source that reads this machine.
///
/// The function passes the whole declaration to the data source, which reads
/// the options `history` and `collect`. A test reads the type that this
/// function returns, because a registry holds each data source behind the
/// trait alone.
///
/// # Errors
///
/// This function returns an error when the declaration holds an option that
/// the data source rejects.
pub(crate) fn sysinfo(declaration: &SourceDecl) -> Result<SysinfoSource> {
    SysinfoSource::from_declaration(declaration)
}

#[cfg(test)]
mod tests {
    use super::*;
    use thunderbox_source_sysinfo::Schedule;

    fn dashboard(sources: &str) -> Dashboard {
        let text = format!("title = \"x\"\n{sources}");
        Dashboard::from_toml(&text).expect("The test must hold a correct dashboard.")
    }

    #[test]
    fn build_makes_one_data_source_for_each_declaration() {
        let dash = dashboard(
            "[source.a]\nkind = \"testdata\"\nseries = 2\n\
             [source.b]\nkind = \"testdata\"\n",
        );
        let registry = build(&dash).unwrap();
        assert_eq!(registry.len(), 2);
        assert_eq!(registry.uids().collect::<Vec<_>>(), vec!["a", "b"]);
        assert_eq!(registry.get("a").unwrap().descriptor().kind, "testdata");
    }

    #[test]
    fn build_with_machines_lists_each_sysinfo_source_in_the_order_of_the_names() {
        let dash = dashboard(
            "[source.b]\nkind = \"sysinfo\"\nstore = false\n\
             [source.t]\nkind = \"testdata\"\n\
             [source.a]\nkind = \"sysinfo\"\n",
        );
        let (registry, machines) = build_with_machines(&dash).unwrap();
        assert_eq!(registry.len(), 3);
        assert_eq!(
            machines.len(),
            2,
            "The list must hold the two sysinfo sources."
        );
        assert!(
            machines[0].keeps_store_file() && !machines[1].keeps_store_file(),
            "The list must hold a first and b second."
        );
    }

    #[test]
    fn build_returns_a_registry_with_no_data_source_for_a_dashboard_that_names_none() {
        assert!(build(&dashboard("")).unwrap().is_empty());
    }

    #[test]
    fn build_returns_an_error_for_a_type_that_this_program_does_not_hold() {
        let error = build(&dashboard("[source.a]\nkind = \"influxdb\"\n"))
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("influxdb"),
            "The message must name the type. {error}"
        );
        assert!(
            error.contains("testdata"),
            "The message must list the types that the program holds. {error}"
        );
    }

    /// Only the build with no feature `prometheus` holds this test, because
    /// the default build makes that type. The dashboard declares another
    /// unknown type. The error names the unknown type too, so a declaration of
    /// `prometheus` would put that word into a correct error. ADR 0218 in
    /// `docs/contributor/adr` records the check of this build.
    #[cfg(not(feature = "prometheus"))]
    #[test]
    fn a_build_without_the_feature_prometheus_does_not_list_that_type() {
        let error = build(&dashboard("[source.a]\nkind = \"influxdb\"\n"))
            .unwrap_err()
            .to_string();
        let (_, kinds) = error
            .split_once("this program makes these types: ")
            .expect("The message must list the types that the program makes.");
        assert_eq!(
            kinds, "sysinfo, testdata",
            "The list must name each type of this build and no other type. The page \
             docs/user/how-to/install-thunderbox.md shows the same list."
        );
    }

    #[test]
    fn build_returns_an_error_that_names_a_data_source_with_a_wrong_option() {
        let error = build(&dashboard(
            "[source.slow]\nkind = \"testdata\"\nspeed = 2\n",
        ))
        .unwrap_err()
        .to_string();
        assert!(
            error.contains("speed"),
            "The message must name the option. {error}"
        );
    }

    #[cfg(feature = "prometheus")]
    #[test]
    fn build_makes_a_prometheus_data_source() {
        let dash = dashboard(
            "[source.prom]\nkind = \"prometheus\"\n\
             url = \"http://127.0.0.1:9090\"\nmin_step = \"15s\"\n",
        );
        let registry = build(&dash).unwrap();
        let descriptor = registry.get("prom").unwrap().descriptor();
        assert_eq!(descriptor.kind, "prometheus");
        assert!(descriptor.downsamples);
    }

    #[test]
    fn build_makes_the_data_source_that_reads_this_machine() {
        let registry = build(&dashboard("[source.machine]\nkind = \"sysinfo\"\n")).unwrap();
        assert_eq!(
            registry.get("machine").unwrap().descriptor().kind,
            "sysinfo"
        );
    }

    /// Returns the data source `machine` of a dashboard, as the type that
    /// reads this machine.
    fn machine(sources: &str) -> SysinfoSource {
        let dash = dashboard(sources);
        let declaration = dash
            .sources
            .get("machine")
            .expect("The dashboard must declare the data source machine.");
        sysinfo(declaration).expect("The declaration must load.")
    }

    #[test]
    fn build_gives_a_sysinfo_source_the_collection_that_its_declaration_states() {
        let stated = machine(
            "[source.machine]\nkind = \"sysinfo\"\ncollect = \"250ms\"\nprocesses = \"query\"\n",
        );
        assert_eq!(
            stated.collect_schedule(),
            Schedule::Every(std::time::Duration::from_millis(250)),
            "The data source must take the collection that its declaration states."
        );
        assert_eq!(
            stated.processes_schedule(),
            Schedule::Query,
            "The data source must take the list of the processes as its declaration states."
        );
        let default = machine("[source.machine]\nkind = \"sysinfo\"\n");
        assert_eq!(
            default.collect_schedule(),
            Schedule::Every(std::time::Duration::from_secs(1)),
            "A declaration with no collection must take a sample each second."
        );
        assert_eq!(
            default.processes_schedule(),
            Schedule::Every(std::time::Duration::from_secs(2)),
            "A declaration with no option processes must take a list each 2 seconds."
        );
        // The function `build` makes the data source through the same function.
        build(&dashboard(
            "[source.machine]\nkind = \"sysinfo\"\ncollect = \"250ms\"\n",
        ))
        .expect("A collection of 250 ms must load.");
    }

    #[test]
    fn build_returns_the_error_of_the_option_collect() {
        let error = build(&dashboard(
            "[source.machine]\nkind = \"sysinfo\"\ncollect = \"100ms\"\n",
        ))
        .expect_err("A collection of 100 ms must return an error.")
        .to_string();
        assert!(
            error.contains(
                "the option collect of a sysinfo source holds \"100ms\", and the value must be \
                 \"query\" or a duration from 250ms to 1m"
            ),
            "The message must name the option, the value, and the range. {error}"
        );
    }

    /// The data source reads the option `history` from the declaration that
    /// this module gives it. A test of the time that the store keeps needs a
    /// clock that a test can drive. The crate of the data source holds those
    /// tests.
    #[test]
    fn build_returns_the_error_of_the_option_history() {
        let error = build(&dashboard(
            "[source.machine]\nkind = \"sysinfo\"\nhistory = \"59s\"\n",
        ))
        .expect_err("A history of 59 seconds must return an error.")
        .to_string();
        assert!(
            error.contains(
                "the option history of a sysinfo source holds \"59s\", and the value must be \
                 a duration from 1m to 24h"
            ),
            "The message must name the option, the value, and the range. {error}"
        );
    }

    #[test]
    fn the_dashboard_inside_the_program_names_a_type_that_this_program_makes() {
        let text = include_str!("floc.toml");
        let dash = Dashboard::from_toml(text).expect("The dashboard must be correct.");
        build(&dash).expect("The program must be able to make its own data sources.");
    }

    #[test]
    fn the_dashboard_inside_the_program_keeps_24_hours_of_history() {
        // The comment above the table [source.machine] of floc.toml states
        // the history of the built-in dashboard and its reason. The default
        // of the data source stays at one hour. ADR 0187 in
        // docs/contributor/adr records that rule.
        let dash = Dashboard::from_toml(include_str!("floc.toml"))
            .expect("The dashboard must be correct.");
        let machine = dash
            .sources
            .get("machine")
            .expect("The dashboard must declare the data source machine.");
        assert_eq!(
            machine
                .options
                .get("history")
                .and_then(|value| value.as_str()),
            Some("24h"),
            "The built-in dashboard must keep 24 hours of history. {:?}",
            machine.options
        );
    }

    #[test]
    fn the_dashboard_inside_the_program_refreshes_each_2_seconds_and_takes_the_default_schedules() {
        // The comment above the table [source.machine] of floc.toml names
        // both values and their reasons. ADR 0171 in docs/contributor/adr
        // records them.
        let dash = Dashboard::from_toml(include_str!("floc.toml"))
            .expect("The dashboard must be correct.");
        assert_eq!(
            dash.refresh.as_deref(),
            Some("2s"),
            "The built-in dashboard must draw new numbers each 2 seconds."
        );
        let machine = dash
            .sources
            .get("machine")
            .expect("The dashboard must declare the data source machine.");
        assert!(
            !machine.options.contains_key("collect"),
            "The built-in dashboard must take the default collection of one second. {:?}",
            machine.options
        );
        assert!(
            !machine.options.contains_key("processes"),
            "The built-in dashboard must take the default list of the processes. {:?}",
            machine.options
        );
        let source = sysinfo(machine).expect("The declaration must load.");
        assert_eq!(
            source.collect_schedule(),
            Schedule::Every(std::time::Duration::from_secs(1)),
            "The data source of the built-in dashboard must take a sample each second."
        );
        assert_eq!(
            source.processes_schedule(),
            Schedule::Every(std::time::Duration::from_secs(2)),
            "The built-in dashboard must take a list of the processes each 2 seconds."
        );
    }

    #[cfg(feature = "prometheus")]
    #[test]
    fn the_dashboard_that_reads_prometheus_is_correct() {
        // The project offers this file to a person who runs a Prometheus
        // server. A fault in it would reach that person, and not a test.
        let text = include_str!("../../../dashboards/prometheus.toml");
        let dash = Dashboard::from_toml(text).expect("The dashboard must be correct.");
        let registry = build(&dash).expect("The program must be able to make the data source.");
        assert_eq!(
            registry.get("prom").unwrap().descriptor().kind,
            "prometheus"
        );
        assert_eq!(dash.panels.len(), 4);
        assert_eq!(
            dash.variables[0].name, "instance",
            "The file offers a variable to a person who runs a server."
        );
    }

    /// The project offers this file to every person, because the testdata data
    /// source needs no server. A fault in it would reach that person, and not
    /// a test.
    #[test]
    fn the_dashboard_that_shows_the_variables_is_correct() {
        let text = include_str!("../../../dashboards/variables.toml");
        let dash = Dashboard::from_toml(text).expect("The dashboard must be correct.");
        build(&dash).expect("The program must be able to make the data source.");
        assert_eq!(dash.variables.len(), 1);
        assert_eq!(dash.variables[0].name, "signal");
        for panel in &dash.panels {
            for target in &panel.targets {
                assert_eq!(
                    target.expr, "$signal",
                    "Every panel of this dashboard must read the variable."
                );
            }
        }
    }

    /// The project offers this file to every person, as it offers the file of
    /// the variables. A fault in it would reach that person, and not a test.
    #[test]
    fn the_dashboard_that_shows_the_row_panels_is_correct() {
        let text = include_str!("../../../dashboards/rows.toml");
        let dash = Dashboard::from_toml(text).expect("The dashboard must be correct.");
        build(&dash).expect("The program must be able to make the data source.");
        let rows: Vec<&str> = dash
            .panels
            .iter()
            .filter(|panel| panel.kind == thunderbox_core::PanelKind::Row)
            .map(|panel| panel.title.as_str())
            .collect();
        assert_eq!(rows, vec!["load", "network", "processes"]);
        assert!(
            dash.panels
                .iter()
                .any(|panel| panel.collapsed == Some(true)),
            "The file shows a row panel that starts collapsed."
        );
    }

    #[cfg(feature = "prometheus")]
    #[test]
    fn build_returns_an_error_for_a_prometheus_address_that_is_not_correct() {
        let error = build(&dashboard(
            "[source.prom]\nkind = \"prometheus\"\nurl = \"nine thousand\"\n",
        ))
        .unwrap_err()
        .to_string();
        assert!(
            error.contains("nine thousand"),
            "The message is wrong. {error}"
        );
    }
}
