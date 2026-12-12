//! Shared owner-side workbench command names and argument validation.
// The local UI and executable checks use these commands. A future MCP adapter
// must authenticate and authorize requests before asking the UI owner to dispatch.
use serde_json::{Value,json};

#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub(super) enum WorkbenchCommand {
    Connect, Check, Disconnect, Run, Apply, ConnectionStatus, Commands, Communication, Parameters, RunResult,
}

impl WorkbenchCommand {
    const ALL: [Self;10] = [Self::Connect,Self::Check,Self::Disconnect,Self::Run,
        Self::Apply,Self::ConnectionStatus,Self::Commands,Self::Communication,Self::Parameters,Self::RunResult];

    pub(super) fn id(self) -> &'static str {
        match self {
            Self::Connect => "connection.connect",
            Self::Check => "connection.check",
            Self::Disconnect => "connection.disconnect",
            Self::Run => "model.run",
            Self::Apply => "parameters.apply",
            Self::ConnectionStatus => "connection.status",
            Self::Commands => "app.commands",
            Self::Communication => "communication.list",
            Self::Parameters => "parameters.list",
            Self::RunResult => "run.result",
        }
    }

    pub(super) fn parse(name:&str,args:&Value) -> Result<Self,String> {
        let command = Self::ALL.into_iter().find(|command|command.id()==name)
            .ok_or("Unknown workbench command")?;
        if !args.as_object().is_some_and(|object|object.is_empty()) {
            return Err("Expected an empty arguments object".into());
        }
        Ok(command)
    }

    pub(super) fn catalogue() -> Value {
        json!({"commands":Self::ALL.into_iter().map(|command|json!({
            "name":command.id(),
            "inputSchema":{"type":"object","properties":{},"additionalProperties":false}
        })).collect::<Vec<_>>()})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_unique_commands_and_strict_arguments() {
        let ids = WorkbenchCommand::ALL.map(WorkbenchCommand::id);
        assert_eq!(ids.into_iter().collect::<std::collections::BTreeSet<_>>().len(),10);
        for command in WorkbenchCommand::ALL {
            assert_eq!(WorkbenchCommand::parse(command.id(),&json!({})),Ok(command));
            for args in [Value::Null,json!([]),json!({"document":"other"})] {
                assert!(WorkbenchCommand::parse(command.id(),&args).is_err());
            }
        }
        assert!(WorkbenchCommand::parse("engine.execute",&json!({})).is_err());
        assert_eq!(WorkbenchCommand::catalogue()["commands"].as_array().unwrap().len(),10);
    }
}
