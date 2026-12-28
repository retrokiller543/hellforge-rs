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
//! Every machine can look for [entities near a point](Mod::find_entities) and play [effects](Mod::play_effect):
//!
//! ```
//! use hellforge::world::EntityQuery;
//! use hellforge::{Error, Game, Mod, vanilla::entity};
//!
//! fn nearest_charger(hf: &Mod<Game>, from: [f32; 3]) -> Result<(), Error> {
//!     let chargers = EntityQuery { resource: Some(entity::CHARGER), ..EntityQuery::enemies(from, 50.0) };
//!     if let Some(charger) = hf.find_entities(chargers, 1)?.first() {
//!         hf.log(format_args!("{} is {} metres away", charger.entity, charger.distance));
//!     }
//!     Ok(())
//! }
//! ```

use std::ffi::CString;
use std::mem::MaybeUninit;
use std::num::NonZeroU32;
use std::ptr;
use std::time::Duration;

use hellforge_sys as sys;

use crate::act::{act, answer};
use crate::content::{InvalidReason, Particles, Resource};
use crate::id::{EntityId, ExplosionId, ProjectileId, ResourceId};
use crate::module::api_fn;
use crate::{Context, Error, Game, Mod};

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

/// Whose side entities are on, as the Helldivers see it: `Sides::ENEMIES`, or several with [`and`](Self::and).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Sides(u32);

impl Sides {
    /// Those of a [`Side::Enemy`].
    pub const ENEMIES: Self = Self(sys::HF_FIND_HOSTILE);
    /// Those of a [`Side::Friend`].
    pub const FRIENDS: Self = Self(sys::HF_FIND_FRIENDLY);
    /// Those of [`Side::Neither`].
    pub const NEITHER: Self = Self(sys::HF_FIND_NEUTRAL);
    /// All of them.
    pub const ANY: Self = Self(sys::HF_FIND_ANY);

    /// These and the others.
    pub const fn and(self, others: Self) -> Self {
        Self(self.0 | others.0)
    }
}

/// Whose side an entity is on, as the Helldivers see it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Side {
    /// It has another faction than the Helldivers', or none and is of a type that enemies are.
    Enemy,
    /// It has the Helldivers' faction, as they and their sentries do.
    Friend,
    /// It has no faction, and enemies are not of its type.
    Neither,
}

/// Which entities [`Mod::find_entities`] looks for.
///
/// ```
/// # use hellforge::world::{EntityQuery, Sides};
/// # let position = [0.0; 3];
/// let query = EntityQuery { sides: Sides::ANY, ..EntityQuery::enemies(position, 30.0) };
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EntityQuery {
    /// The point to look around.
    pub centre: [f32; 3],
    /// How far from the centre they can be, in metres.
    pub radius: f32,
    /// Whose side they are on.
    pub sides: Sides,
    /// What they are, when only that counts.
    pub resource: Option<ResourceId>,
    /// The game's bits for factions, of which they have at least one. The Helldivers' is 1.
    pub factions: Option<NonZeroU32>,
    /// Whether those that are down but not dead count too.
    pub with_downed: bool,
}

impl EntityQuery {
    /// All enemies within this many metres.
    pub const fn enemies(centre: [f32; 3], radius: f32) -> Self {
        Self { centre, radius, sides: Sides::ENEMIES, resource: None, factions: None, with_downed: true }
    }

    fn to_raw(self) -> sys::HfEntityQuery {
        sys::HfEntityQuery {
            size: size_of::<sys::HfEntityQuery>() as u32,
            sides: self.sides.0,
            centre: self.centre,
            radius: self.radius,
            resource: self.resource.map_or(0, ResourceId::get),
            faction: self.factions.map_or(0, NonZeroU32::get),
            flags: if self.with_downed { 0 } else { sys::HF_FIND_NO_DOWNED },
        }
    }
}

/// An entity from [`Mod::find_entities`], as it was at the time.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct FoundEntity {
    /// The entity.
    pub entity: EntityId,
    /// What it is, when the game says.
    pub resource: Option<ResourceId>,
    /// Where it is.
    pub position: [f32; 3],
    /// How far it is from the centre of the query, in metres.
    pub distance: f32,
    /// Its health.
    pub health: i32,
    /// The most health it can have, when known.
    pub max_health: Option<i32>,
    /// Whose side it is on.
    pub side: Side,
    /// The game's bits for its factions, or 0. The Helldivers' is 1.
    pub factions: u32,
    /// Whether it is down, but not dead.
    pub is_downed: bool,
    /// Whether this machine simulates it.
    pub is_authority: bool,
    /// The engine's handle of its unit, for [`sys`].
    pub unit: u32,
}

impl FoundEntity {
    fn new(raw: &sys::HfFoundEntity) -> Self {
        let has = |flag| raw.flags & flag != 0;
        Self {
            entity: EntityId(raw.entity),
            resource: ResourceId::try_new(raw.resource),
            position: raw.position,
            distance: raw.distance,
            health: raw.health,
            max_health: (raw.max_health != -1).then_some(raw.max_health),
            side: if has(sys::HF_FOUND_HOSTILE) {
                Side::Enemy
            } else if has(sys::HF_FOUND_FRIENDLY) {
                Side::Friend
            } else {
                Side::Neither
            },
            factions: raw.faction,
            is_downed: has(sys::HF_FOUND_DOWNED),
            is_authority: has(sys::HF_FOUND_AUTHORITY),
            unit: raw.unit,
        }
    }
}

/// The most entities that HellForge finds at once.
const MOST_FOUND: usize = 2048;

/// # The mission
impl<C: Context> Mod<C> {
    /// The living entities with health near a point, the nearest first and at most `limit` of them. There are none outside a
    /// mission.
    ///
    /// Any thread can call it, on every machine. It reads the health of all there is, so a few times a second is enough.
    /// HellForge finds at most 2048. Needs mod SDK 22.
    pub fn find_entities(&self, query: EntityQuery, limit: usize) -> Result<Vec<FoundEntity>, Error> {
        let find_entities = self.require("find_entities", 22, api_fn!(self, find_entities))?;
        // HellForge would take these for a mistake, and answer that there are none.
        if query.radius.is_nan() || query.radius <= 0.0 {
            return Err(Error::Invalid { content: "a query".to_owned(), reason: InvalidReason::FindRadius });
        }
        let mut found = Vec::<sys::HfFoundEntity>::with_capacity(limit.min(MOST_FOUND));
        let room = found.capacity().min(MOST_FOUND);
        if room == 0 {
            return Ok(Vec::new());
        }
        // SAFETY: the loader's function, with this mod, from any thread. It fills in as many of the list as it says, which
        // has room for as many as it is told.
        unsafe {
            let count = find_entities(self.raw().as_ptr(), &query.to_raw(), found.as_mut_ptr(), room as u32);
            found.set_len((count as usize).min(room));
        }
        Ok(found.iter().take(limit).map(FoundEntity::new).collect())
    }
}

/// A particle effect to play, for [`Mod::play_effect`].
#[derive(Debug, Clone, Copy)]
pub struct Effect<'a> {
    /// The effect. It must be loaded: by [`Mod::load_package`], by the mod's data or with the entity.
    pub particles: Resource<Particles>,
    /// Where it plays.
    pub at: EffectPlace<'a>,
    /// Whether every machine of the lobby that has the mod plays it too. An entity then needs a
    /// [`NetworkId`](crate::id::NetworkId).
    pub shared: bool,
}

/// Where an [`Effect`] plays.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EffectPlace<'a> {
    /// At a place in the mission, where it stays.
    Position([f32; 3]),
    /// On an entity, with which it moves and goes.
    Entity {
        /// The entity.
        entity: EntityId,
        /// The node of its model that it hangs from. Without one that is the root.
        node: Option<&'a str>,
        /// How far from the node it is, in metres along the node's own axes.
        offset: [f32; 3],
    },
}

impl<'a> Effect<'a> {
    /// One that stays at this position.
    pub const fn at(particles: Resource<Particles>, position: [f32; 3]) -> Self {
        Self { particles, at: EffectPlace::Position(position), shared: false }
    }

    /// One on the root of an entity.
    pub const fn on(particles: Resource<Particles>, entity: EntityId) -> Self {
        Self { particles, at: EffectPlace::Entity { entity, node: None, offset: [0.0; 3] }, shared: false }
    }

    /// One on a node of an entity's model.
    pub const fn on_node(particles: Resource<Particles>, entity: EntityId, node: &'a str) -> Self {
        Self { particles, at: EffectPlace::Entity { entity, node: Some(node), offset: [0.0; 3] }, shared: false }
    }

    /// The same on every machine of the lobby.
    pub const fn shared(self) -> Self {
        Self { shared: true, ..self }
    }
}

/// An effect that plays, from [`Mod::play_effect`].
///
/// It is only a number, so it can be copied and kept. It may have ended by now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PlayingEffect(NonZeroU32);

impl PlayingEffect {
    /// Lets it run out: it makes no new particles, and those that are there stay for their time.
    ///
    /// It stops on every machine that plays it. HellForge refuses one that has ended. Needs mod SDK 22.
    pub fn stop(self, hf: &Mod<Game>) -> Result<(), Error> {
        self.end(hf, sys::HF_EFFECT_STOP)
    }

    /// Takes it away at once, with its particles. The rest is as for [`stop`](Self::stop).
    pub fn remove(self, hf: &Mod<Game>) -> Result<(), Error> {
        self.end(hf, sys::HF_EFFECT_DESTROY)
    }

    fn end(self, hf: &Mod<Game>, how: u32) -> Result<(), Error> {
        let stop_effect = hf.require("stop_effect", 22, api_fn!(hf, stop_effect))?;
        // SAFETY: the loader's function, with this mod, on the game thread. It takes any number for the effect.
        match unsafe { stop_effect(hf.raw().as_ptr(), self.0.get(), how) } {
            0 => Err(Error::refused(hf, "stop_effect")),
            _ => Ok(()),
        }
    }
}

/// # The mission
impl Mod<Game> {
    /// Plays a particle effect, on any machine.
    ///
    /// ```
    /// use hellforge::content::{Particles, Resource};
    /// # use hellforge::{Error, Game, Mod, id::EntityId, world::Effect};
    ///
    /// const SPARKS: Resource<Particles> = Resource::new("yourname/your_mod/sparks");
    ///
    /// # fn example(hf: &Mod<Game>, sentry: EntityId) -> Result<(), Error> {
    /// let sparks = hf.play_effect(Effect::on_node(SPARKS, sentry, "attach_muzzle").shared())?;
    /// sparks.stop(hf)?;
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// HellForge refuses it when the effect is not loaded, or the entity or its node does not exist. It keeps 256 effects at a
    /// time, and shares 64 a second. Needs mod SDK 22.
    pub fn play_effect(&self, effect: Effect<'_>) -> Result<PlayingEffect, Error> {
        let play_effect = self.require("play_effect", 22, api_fn!(self, play_effect))?;
        let (entity, node, position) = match effect.at {
            EffectPlace::Position(position) => (0, None, position),
            EffectPlace::Entity { entity, node, offset } => (entity.0, node, offset),
        };
        let refused = |reason: &str| Error::Refused { call: "play_effect", reason: Some(reason.to_owned()) };
        // HellForge would play it at the offset in the world.
        if entity == 0 && matches!(effect.at, EffectPlace::Entity { .. }) {
            return Err(refused("0 is no entity"));
        }
        let node = node.map(CString::new).transpose().map_err(|_| refused("a node's name has no NUL"))?;
        // SAFETY: every part of it may be 0.
        let mut raw: sys::HfEffect = unsafe { MaybeUninit::zeroed().assume_init() };
        raw.size = size_of::<sys::HfEffect>() as u32;
        raw.flags = if effect.shared { sys::HF_EFFECT_SHARED } else { 0 };
        raw.particles = effect.particles.hash();
        raw.entity = entity;
        raw.node = node.as_deref().map_or(ptr::null(), |node| node.as_ptr());
        raw.position = position;
        // SAFETY: the loader's function, with this mod, on the game thread. The struct and its text last for the call.
        let playing = unsafe { play_effect(self.raw().as_ptr(), &raw) };
        NonZeroU32::new(playing).map(PlayingEffect).ok_or_else(|| Error::refused(self, "play_effect"))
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
    pub fn call_pelican(&self, call: PelicanCall) -> Result<EntityId, Error> {
        let mut pelican = 0;
        act!(self, spawn_pelican(&call.to_raw(), &mut pelican))?;
        EntityId::unless_zero(pelican).ok_or_else(|| Error::refused(self, "spawn_pelican"))
    }

    /// Stops the mission's timer, until [`resume_mission_timer`](Self::resume_mission_timer) or the next mission.
    ///
    /// Needs mod SDK 11.
    pub fn pause_mission_timer(&self) -> Result<(), Error> {
        act!(self, freeze_mission_timer(1))
    }

    /// Lets the mission's timer go on.
    ///
    /// Needs mod SDK 11.
    pub fn resume_mission_timer(&self) -> Result<(), Error> {
        act!(self, freeze_mission_timer(0))
    }
}
