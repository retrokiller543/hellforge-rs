//! Entities near a point.

use std::num::NonZeroU32;

use hellforge_sys as sys;

use crate::content::InvalidReason;
use crate::id::{EntityId, ResourceId};
use crate::module::api_fn;
use crate::{Context, Error, Mod};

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
    /// All enemies within this many metres, with their buildings and guns.
    ///
    /// HellForge goes by whose side something is on, not by whether it walks. What moves by itself should have
    /// an [`AiEnemy`](crate::fields::AiEnemy) component, which is there when one of its fields can be read. That is a guess from
    /// the game's data:
    ///
    /// ```
    /// use hellforge::fields::AiEnemy;
    /// use hellforge::world::{EntityQuery, FoundEntity};
    /// use hellforge::{Error, Game, Mod};
    ///
    /// fn walking(hf: &Mod<Game>, near: [f32; 3]) -> Result<Vec<FoundEntity>, Error> {
    ///     let mut found = hf.find_entities(EntityQuery::enemies(near, 30.0), 64)?;
    ///     found.retain(|enemy| enemy.resource.is_some_and(|kind| hf.get(kind, AiEnemy::COMBAT_SPEED).is_ok()));
    ///     Ok(found)
    /// }
    /// ```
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
    /// ```
    /// use hellforge::world::EntityQuery;
    /// use hellforge::{Error, Game, Mod, vanilla::entity};
    ///
    /// fn nearest_charger(hf: &Mod<Game>, from: [f32; 3]) -> Result<(), Error> {
    ///     let chargers = EntityQuery { resource: Some(entity::CHARGER), ..EntityQuery::enemies(from, 50.0) };
    ///     if let Some(charger) = hf.find_entities(chargers, 1)?.first() {
    ///         hf.log(format_args!("{} is {} metres away", charger.entity, charger.distance));
    ///     }
    ///     Ok(())
    /// }
    /// ```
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
