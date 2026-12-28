//! Writes what armor and helmet every player wears, and the passives that these give, to the mod's log. In co-op too.
//!
//! HellForge tells a mod only the passives of its own player. The game has a record for each player on every machine, so this reads
//! those. It changes nothing.

mod names;
mod worn;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

use hellforge::{Game, Init, Loader, Mod, Result, on, tracing};
use names::Name;
use worn::{Armory, GameMemory, Layout, Outfit, Piece, Player};

/// Seconds between two looks.
const EVERY: f32 = 0.5;

/// Looks in a row that may fail before the mod stops. HellForge can still be busy with the game's code at first.
const TRIES: u32 = 60;

static READY: AtomicBool = AtomicBool::new(false);

#[hellforge::mod_entry]
fn init(hf: &Mod<Init>) -> Result {
    let build = hf.game_build();
    if build != worn::BUILD {
        let why = format!("off: this is game build {build}, and the mod knows only {}", worn::BUILD);
        tracing::warn!("{why}");
        hf.set_status(why)?;
        return Ok(());
    }
    let report = Mutex::new(Report::default());
    hf.on_update(move |hf, seconds| {
        if READY.load(Ordering::Acquire) {
            report.lock().unwrap_or_else(PoisonError::into_inner).update(hf, seconds);
        }
    })?;
    Ok(())
}

/// The game has its list of armor by now, or soon after.
#[on(entities_ready)]
fn ready(_: &Mod<Loader>) {
    READY.store(true, Ordering::Release);
}

#[derive(Default)]
struct Report {
    /// Seconds until the next look.
    wait: f32,
    failed: u32,
    armory: Option<Armory>,
    players: Vec<Player>,
    status: String,
}

impl Report {
    fn update(&mut self, hf: &Mod<Game>, seconds: f32) {
        self.wait -= seconds;
        if self.failed == TRIES || self.wait > 0.0 {
            return;
        }
        self.wait = EVERY;
        let status = match GameMemory::new(hf).and_then(|memory| self.look(&memory)) {
            Ok(()) => {
                self.failed = 0;
                if self.players.is_empty() {
                    "waiting for players".to_owned()
                } else {
                    self.players.iter().map(summary).collect::<Vec<_>>().join("; ")
                }
            }
            Err(why) => {
                self.failed += 1;
                match self.failed {
                    1 => tracing::warn!("{why}; it tries again"),
                    TRIES => tracing::warn!("it stops: {why}"),
                    _ => {}
                }
                format!("{}: {why}", if self.failed == TRIES { "off" } else { "trying again" })
            }
        };
        if status != self.status {
            // The log has it all, so it does not matter if this fails.
            let _ = hf.set_status(&status);
            self.status = status;
        }
    }

    fn look(&mut self, memory: &GameMemory) -> Result<(), Layout> {
        let Some((armory, players)) = worn::read(memory)? else { return Ok(()) };
        if self.armory.as_ref() != Some(&armory) {
            tracing::info!(
                "the game has {} armors, helmets and capes, and {} passives; free passive numbers: {:?}",
                armory.kits,
                armory.passives,
                armory.free
            );
            self.armory = Some(armory);
        }
        for player in &players {
            if !self.players.contains(player) {
                tracing::info!("{}", line(player, players.len()));
            }
        }
        for gone in self.players.iter().filter(|old| players.iter().all(|player| player.peer != old.peer)) {
            tracing::info!("{} left", who(gone));
        }
        self.players = players;
        Ok(())
    }
}

/// The end of the peer id is enough to tell players apart, and all of it is nobody else's business if the log is shared.
fn who(player: &Player) -> String {
    if player.is_local { "you".to_owned() } else { format!("player {:04x}", player.peer.0 & 0xFFFF) }
}

fn line(player: &Player, players: usize) -> String {
    let who = who(player);
    match &player.outfit {
        Ok(Outfit { armor, helmet }) => {
            format!("{who} ({players} in the game): {}; {}", piece("armor", armor), piece("helmet", helmet))
        }
        Err(why) => format!("{who} ({players} in the game): {why}"),
    }
}

fn piece(what: &str, piece: &Piece) -> String {
    let Piece { kit, passive, own } = piece;
    let mut text = format!("{what} {kit:08x} gives {}", Name(*passive));
    match own {
        Some(own) if own == passive => {}
        Some(own) => text += &format!(", and its own is {}", Name(*own)),
        None => text += ", and it is not in the game's list",
    }
    text
}

/// For the Mods page, which has room for little.
fn summary(player: &Player) -> String {
    let who = if player.is_local { "you" } else { "ally" };
    match &player.outfit {
        Ok(outfit) => format!("{who}: {}", Name(outfit.armor.passive)),
        Err(_) => format!("{who}: not known yet"),
    }
}
