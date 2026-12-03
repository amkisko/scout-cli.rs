use crate::cli::{Cli, TuiTabArg};
use crate::cli_error::{print_error, ErrorContext};
use crate::exit::AppExit;
use crate::{tui, util};
use scout_lib::Client;

pub(crate) fn check_input(no_input: bool, error_context: &ErrorContext) -> Result<(), AppExit> {
    if no_input {
        return Err(print_error(
            "Interactive mode disabled. Pass a subcommand for non-interactive use.",
            error_context,
        ));
    }
    if !util::stdin_is_tty() || !util::stdout_is_tty() {
        util::print_concise_usage(
            None,
            "Query ScoutAPM from the terminal. Pass a subcommand, or run \
             with no arguments in a terminal for the interactive browser.",
            &[
                "scout apps",
                "scout endpoints 123 --range 1day",
                "scout --help",
            ],
        );
        return Err(AppExit::Usage);
    }
    Ok(())
}

pub(crate) async fn run(
    client: &Client,
    cli: &Cli,
    error_context: &ErrorContext,
) -> Result<(), AppExit> {
    let tui_options = tui::Options {
        app: cli.app.clone(),
        tab: match cli.tab {
            TuiTabArg::Endpoints => tui::Tab::Endpoints,
            TuiTabArg::Insights => tui::Tab::Insights,
            TuiTabArg::Metrics => tui::Tab::Metrics,
            TuiTabArg::Errors => tui::Tab::Errors,
        },
        refresh_secs: cli.refresh,
        use_utc: cli.utc,
        no_color: cli.no_color || !util::color_enabled(cli.no_color),
    };
    tui::run(client, tui_options)
        .await
        .map_err(|error| print_error(&error, error_context))
}
