use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum Command {
    SetPower { state: PowerState },
    Status,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Response {
    Ok,
    State { state: PowerState },
    Error { message: String },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PowerState {
    On,
    Off,
}

impl Response {
    pub fn ok() -> Self {
        Response::Ok
    }

    pub fn state(state: PowerState) -> Self {
        Response::State { state }
    }

    pub fn err(msg: impl Into<String>) -> Self {
        Response::Error {
            message: msg.into(),
        }
    }
}
