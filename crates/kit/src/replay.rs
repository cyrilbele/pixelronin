use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Event {
    pub frame: u32,
    pub buttons: u16,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Replay {
    pub schema: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cartridge_sha256: Option<String>,
    pub events: Vec<Event>,
}
impl Default for Replay {
    fn default() -> Self {
        Self {
            schema: 1,
            cartridge_sha256: None,
            events: Vec::new(),
        }
    }
}
impl Replay {
    pub fn read(bytes: &[u8], sha: &str) -> Result<Self> {
        let r: Self = serde_json::from_slice(bytes)?;
        ensure!(r.schema == 1, "unsupported replay schema");
        ensure!(
            r.cartridge_sha256.as_deref().is_none_or(|s| s == sha),
            "replay belongs to a different cartridge"
        );
        let mut last = 0;
        for e in &r.events {
            ensure!(
                e.frame > last && e.buttons <= 511,
                "invalid replay at frame {}: events must ascend and buttons must fit 9 bits",
                e.frame
            );
            last = e.frame;
        }
        Ok(r)
    }
    pub fn buttons(&self, frame: u32) -> u16 {
        let i = self.events.partition_point(|e| e.frame <= frame);
        if i == 0 {
            0
        } else {
            self.events[i - 1].buttons
        }
    }
}
