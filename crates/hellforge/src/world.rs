//! What a mod finds in a running mission, and puts into it: explosions, projectiles, effects and Pelicans.
//!
//! ```
//! use hellforge::{Game, Mod, Result, event::BugholeClosed, on, vanilla::explosion};
//!
//! #[on(bughole)]
//! fn closed(hf: &Mod<Game>, hole: &BugholeClosed) -> Result {
//!     if let (true, Some(position)) = (hole.is_owned, hole.position) {
//!         let _ = hf.spawn_explosion(explosion::G7_PINEAPPLE_DETONATION, position)?;
//!     }
//!     Ok(())
//! }
//! # fn main() {}
//! ```
//!
//! Only the host of a mission can do these, or a player who is alone. Positions are in metres, with z up, like those of
//! the [events](crate::event).
//!
//! From mod SDK 22 on, every machine can also look for [entities near a point](Mod::find_entities) and play
//! [effects](Mod::play_effect).

use std::time::Duration;

use hellforge_sys as sys;

use crate::act::{act, answer};
use crate::id::{EntityId, ExplosionId, ProjectileId};
use crate::{Error, Game, Mod};

#[cfg(feature = "sdk-22")]
mod effect;
#[cfg(feature = "sdk-22")]
mod find;

#[cfg(feature = "sdk-22")]
pub use effect::{Effect, EffectPlace, PlayingEffect};
#[cfg(feature = "sdk-22")]
pub use find::{EntityQuery, FoundEntity, Side, Sides};

/// Whether an explosion or a projectile is there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[must_use = "it may not be there yet"]
pub enum SpawnState {
    /// The game makes it in this update or the next.
    Spawned,
    /// It is not there: the game does not have its files in memory. HellForge now loads them, so ask again in a later
    /// update.
    Loading,
}

impl SpawnState {
    fn new(answer: u32) -> Self {
        if answer == sys::HF_ACT_WAITING { Self::Loading } else { Self::Spawned }
    }
}

/// A transport Pelican to call in, for [`Mod::call_pelican`].
///
/// ```
/// # use hellforge::{Error, Game, Mod, world::PelicanCall};
/// # use std::time::Duration;
/// # fn example(hf: &Mod<Game>, position: [f32; 3]) -> Result<(), Error> {
/// let pelican = hf.call_pelican(PelicanCall { hover: Duration::from_secs(20), ..PelicanCall::to(position) })?;
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PelicanCall {
    /// What it hovers over.
    pub position: [f32; 3],
    /// How long it hovers there, at most two minutes. It does so only while the player is alone in the game.
    pub hover: Duration,
    /// How far away it starts, above 0 and at most 1000 metres. HellForge's own is 250.
    pub distance: Option<f32>,
    /// How high it starts, above 0 and at most 500 metres. HellForge's own is 80.
    pub height: Option<f32>,
    /// Which way it flies, along x and y, of any length but 0. By itself, that is from the player's Helldiver to the position.
    pub heading: Option<[f32; 2]>,
}

impl PelicanCall {
    /// One that leaves as soon as it is there.
    pub const fn to(position: [f32; 3]) -> Self {
        Self { position, hover: Duration::ZERO, distance: None, height: None, heading: None }
    }

    /// HellForge has 0 for what is left out. It would take a heading that is not finite, so that is left out too.
    fn to_raw(self) -> sys::HfPelicanCall {
        let heading = self.heading.and_then(|[x, y]| {
            let length = f64::from(x).hypot(y.into());
            length.is_normal().then(|| [x, y].map(|part| (f64::from(part) / length) as f32))
        });
        sys::HfPelicanCall {
            size: size_of::<sys::HfPelicanCall>() as u32,
            position: self.position,
            hover_seconds: self.hover.as_secs_f32(),
            approach_distance: self.distance.unwrap_or(0.0),
            approach_height: self.height.unwrap_or(0.0),
            facing: heading.unwrap_or_default(),
        }
    }
}

/// # The mission
///
/// Only the host of a mission can do these, or a player who is alone.
impl Mod<Game> {
    /// Makes an explosion, one of [`vanilla::explosion`](crate::vanilla::explosion) or a mod's. What it kills is credited to
    /// this machine's player.
    ///
    /// The first of a kind can be [`Loading`](SpawnState::Loading). Needs mod SDK 11.
    #[crate::since(11)]
    pub fn spawn_explosion(&self, explosion: ExplosionId, position: [f32; 3]) -> Result<SpawnState, Error> {
        answer!(self, spawn_explosion(explosion.0, position.as_ptr())).map(SpawnState::new)
    }

    /// Fires a projectile, one of [`vanilla::projectile`](crate::vanilla::projectile) or a mod's, as if the player's
    /// Helldiver had.
    ///
    /// It starts at the position and flies along the direction, which can have any length but 0. The first of a kind can be
    /// [`Loading`](SpawnState::Loading). Needs mod SDK 11.
    ///
    /// ```
    /// # use hellforge::{Error, Game, Mod, vanilla::projectile, world::SpawnState};
    /// # fn example(hf: &Mod<Game>, [x, y, z]: [f32; 3]) -> Result<SpawnState, Error> {
    /// // From 50 metres up, straight down.
    /// hf.spawn_projectile(projectile::LAS58_TALON, [x, y, z + 50.0], [0.0, 0.0, -1.0])
    /// # }
    /// ```
    #[crate::since(11)]
    pub fn spawn_projectile(
        &self,
        projectile: ProjectileId,
        position: [f32; 3],
        direction: [f32; 3],
    ) -> Result<SpawnState, Error> {
        answer!(self, spawn_projectile(projectile.0, position.as_ptr(), direction.as_ptr())).map(SpawnState::new)
    }

    /// Calls in a transport Pelican, and returns its entity. At most four can be out at once.
    ///
    /// Needs mod SDK 11.
    #[crate::since(11)]
    pub fn call_pelican(&self, call: PelicanCall) -> Result<EntityId, Error> {
        let mut pelican = 0;
        act!(self, spawn_pelican(&call.to_raw(), &mut pelican))?;
        EntityId::unless_zero(pelican).ok_or_else(|| Error::refused(self, "spawn_pelican"))
    }

    /// Stops the mission's timer, until [`resume_mission_timer`](Self::resume_mission_timer) or the next mission.
    ///
    /// Needs mod SDK 11.
    #[crate::since(11)]
    pub fn pause_mission_timer(&self) -> Result<(), Error> {
        act!(self, freeze_mission_timer(1))
    }

    /// Lets the mission's timer go on.
    ///
    /// Needs mod SDK 11.
    #[crate::since(11)]
    pub fn resume_mission_timer(&self) -> Result<(), Error> {
        act!(self, freeze_mission_timer(0))
    }
}
