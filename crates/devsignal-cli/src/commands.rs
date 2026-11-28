use devsignal_core::{
    config::{Config, ConfigError},
    domain::valid_login,
    schema::config_v1,
};

use crate::{Cli, Command, ConfigCommand, Error, demo, files, write_stdout};

const STARTER: &str = include_str!("../assets/starter.toml");
const TEMPLATE: &str = include_str!("../assets/README.template.md");
const VERSION: &str = concat!("devsignal ", env!("CARGO_PKG_VERSION"), "\n");

pub(crate) fn run(cli: Cli) -> Result<(), Error> {
    match cli.command {
        Command::Init { username, theme } => {
            if !valid_login(&username) {
                return Err(ConfigError::Field {
                    field: "profile.username",
                    rule: "invalid login",
                }
                .into());
            }
            if theme != "command-centre" {
                return Err(ConfigError::Field {
                    field: "theme.name",
                    rule: "expected command-centre",
                }
                .into());
            }
            let starter = STARTER.replacen("__USERNAME__", &username, 1);
            let config = Config::parse(&starter)?;
            files::init(&cli.config, &config.output, &starter, TEMPLATE)
        }
        Command::Validate => files::validate(&cli.config),
        Command::Config {
            command: ConfigCommand::Schema,
        } => {
            let mut json = serde_json::to_string_pretty(&config_v1()).map_err(|_| Error::Output)?;
            json.push('\n');
            write_stdout(json.as_bytes())
        }
        Command::Build {
            demo: synthetic,
            theme,
            out,
        } => {
            if !synthetic || theme != "command-centre" {
                return Err(Error::Path(
                    "build currently supports only --demo with the command-centre theme",
                ));
            }
            demo::build(&out)?;
            write_stdout(b"Built synthetic demo artifacts.\n")
        }
        Command::Check { input } => {
            demo::check(&input)?;
            write_stdout(b"Verified synthetic demo artifacts.\n")
        }
        Command::Preview { input } => {
            let preview = demo::check(&input)?;
            let path = preview
                .to_str()
                .filter(|path| !path.chars().any(char::is_control))
                .ok_or(Error::Path("preview path is not displayable"))?;
            write_stdout(format!("{path}\n").as_bytes())
        }
        #[cfg(unix)]
        Command::Activity { command } => crate::activity::run(command),
        Command::Doctor => write_stdout(
            concat!(
                "devsignal ",
                env!("CARGO_PKG_VERSION"),
                "\n",
                "local-only: init, validate, config schema, build --demo, check, preview\n"
            )
            .as_bytes(),
        ),
        Command::Version => write_stdout(VERSION.as_bytes()),
    }
}
