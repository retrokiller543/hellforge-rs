//! Rules for the shots of this machine's player: how they fly, what they do, and what they home in on.
//!
//! A rule is for one type of projectile, and changes each shot as it leaves the weapon. It can start at any time, and it
//! holds until it is [stopped](Mod::stop_shots) or the session ends:
//!
//! ```
//! use hellforge::{Init, Mod, Result, shots::{Homing, ShotRule}, vanilla::projectile};
//!
//! #[hellforge::mod_entry]
//! fn init(hf: &Mod<Init>) -> Result {
//!     hf.modify_shots(projectile::LAS58_TALON, ShotRule { damage: 1.5, speed: 0.5, ..ShotRule::UNCHANGED })?;
//!     hf.home_shots(projectile::LAS58_TALON, Homing { range: 60.0, ..Homing::ENEMIES })?;
//!     Ok(())
//! }
//! # fn main() {}
//! ```
//!
//! In all mods together, a type of projectile has at most one rule of each kind, and there are at most 64. To change the
//! projectile itself, for whoever fires it, set its [fields](crate::fields::ProjectileSettings) instead.

use std::num::NonZeroU32;

use hellforge_sys as sys;

use crate::content::InvalidReason;
use crate::id::{ProjectileId, ResourceId};
use crate::module::api_fn;
use crate::{Context, Error, Mod};

/// The first mod SDK with rules for shots.
const NEEDS: u32 = 11;
/// How many weapons a rule can list. HellForge drops the others.
const WEAPONS: usize = 8;

/// A rule that is on, for [`Mod::stop_shots`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ShotRuleId(NonZeroU32);

/// What a shot has more or less of than the game gives it, for [`Mod::modify_shots`]. Each number multiplies the game's, so
/// 1 is no change.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShotRule<'a> {
    /// The damage, times 0.01 to 100.
    pub damage: f32,
    /// How well it goes through armor, times 0.1 to 10.
    pub armor_penetration: f32,
    /// The speed, times 0.1 to 10.
    pub speed: f32,
    /// How fast it falls, times 0 to 20.
    pub gravity: f32,
    /// How much the air slows it, times 0 to 20.
    pub drag: f32,
    /// Only what these weapons fire, at most 8. With none, it is any weapon of the player's.
    ///
    /// A weapon is the entity in the player's hands: the `entity` of a [`WeaponId`](crate::content::WeaponId).
    pub weapons: &'a [ResourceId],
    /// Whether it also holds while other players are in the game. On their machines the shot flies as the game made it.
    pub in_multiplayer: bool,
}

impl ShotRule<'_> {
    /// The game's own shots, alone in the game.
    pub const UNCHANGED: Self = Self {
        damage: 1.0,
        armor_penetration: 1.0,
        speed: 1.0,
        gravity: 1.0,
        drag: 1.0,
        weapons: &[],
        in_multiplayer: false,
    };

    fn check(&self) -> Result<(), InvalidReason> {
        check(&[
            (is_in(self.damage, 0.01, 100.0), InvalidReason::ShotDamage),
            (is_in(self.armor_penetration, 0.1, 10.0), InvalidReason::ShotArmorPenetration),
            (is_in(self.speed, 0.1, 10.0), InvalidReason::ShotSpeed),
            (is_in(self.gravity, 0.0, 20.0), InvalidReason::ShotGravity),
            (is_in(self.drag, 0.0, 20.0), InvalidReason::ShotDrag),
            (self.weapons.len() <= WEAPONS, InvalidReason::ShotWeaponCount),
        ])
    }
}

/// What a [homing](Homing) shot goes for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HomingTarget {
    /// Enemies.
    Enemies,
    /// The other players' Helldivers.
    Helldivers,
}

/// How shots steer, for [`Mod::home_shots`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Homing<'a> {
    /// What it goes for.
    pub target: HomingTarget,
    /// How fast it turns, 1 to 1440 degrees a second.
    pub turn_rate: f32,
    /// How far from straight ahead it looks for a target, 1 to 180 degrees.
    pub cone: f32,
    /// How far it looks, 1 to 500 metres.
    pub range: f32,
    /// How far it flies before it steers, 0 to 100 metres.
    pub arm_distance: f32,
    /// How high it aims over the target's feet, -5 to 10 metres.
    pub aim_height: f32,
    /// Whether it looks for another target when the first is gone.
    pub retarget: bool,
    /// Only what these weapons fire, as in a [`ShotRule`].
    pub weapons: &'a [ResourceId],
    /// Whether it also holds while other players are in the game, as in a [`ShotRule`].
    pub in_multiplayer: bool,
}

impl Homing<'_> {
    /// Shots that go for enemies up to 100 metres away and 30 degrees off, and turn by 180 degrees a second. They steer after
    /// 5 metres, aim 1 metre up, and look for another target.
    ///
    /// HellForge has no settings of its own. These are a start to try a weapon with.
    pub const ENEMIES: Self = Self {
        target: HomingTarget::Enemies,
        turn_rate: 180.0,
        cone: 30.0,
        range: 100.0,
        arm_distance: 5.0,
        aim_height: 1.0,
        retarget: true,
        weapons: &[],
        in_multiplayer: false,
    };

    fn check(&self) -> Result<(), InvalidReason> {
        check(&[
            (is_in(self.turn_rate, 1.0, 1440.0), InvalidReason::HomingTurnRate),
            (is_in(self.cone, 1.0, 180.0), InvalidReason::HomingCone),
            (is_in(self.range, 1.0, 500.0), InvalidReason::HomingRange),
            (is_in(self.arm_distance, 0.0, 100.0), InvalidReason::HomingArmDistance),
            (is_in(self.aim_height, -5.0, 10.0), InvalidReason::HomingAimHeight),
            (self.weapons.len() <= WEAPONS, InvalidReason::ShotWeaponCount),
        ])
    }
}

fn is_in(value: f32, least: f32, most: f32) -> bool {
    (least..=most).contains(&value)
}

/// The reason of the first that does not hold.
fn check(all: &[(bool, InvalidReason)]) -> Result<(), InvalidReason> {
    all.iter().find(|(holds, _)| !holds).map_or(Ok(()), |&(_, reason)| Err(reason))
}

/// The weapons as HellForge has them: up to the first 0.
fn sources(weapons: &[ResourceId]) -> [u64; WEAPONS + 1] {
    let mut sources = [0; WEAPONS + 1];
    for (source, weapon) in sources.iter_mut().zip(weapons) {
        *source = weapon.get();
    }
    sources
}

/// # Shots
impl<C: Context> Mod<C> {
    /// Changes the shots of this type that the player fires from now on.
    ///
    /// Needs mod SDK 11.
    pub fn modify_shots(&self, projectile: ProjectileId, rule: ShotRule<'_>) -> Result<ShotRuleId, Error> {
        let modify_shots = self.require("modify_shots", NEEDS, api_fn!(self, modify_shots))?;
        rule.check().map_err(|reason| invalid(projectile, reason))?;
        let sources = sources(rule.weapons);
        let raw = sys::HfShotRule {
            size: size_of::<sys::HfShotRule>() as u32,
            projectile: projectile.0,
            sources: sources.as_ptr(),
            damage: rule.damage,
            armor_penetration: rule.armor_penetration,
            speed: rule.speed,
            gravity: rule.gravity,
            drag: rule.drag,
            flags: flags(&[(rule.in_multiplayer, sys::HF_SHOT_MULTIPLAYER)]),
        };
        // SAFETY: the loader's function, with this mod. It copies the rule and its weapons, which end with a 0, under a lock
        // of its own, so any thread may call it.
        let id = unsafe { modify_shots(self.raw().as_ptr(), &raw) };
        NonZeroU32::new(id).map(ShotRuleId).ok_or_else(|| Error::refused(self, "modify_shots"))
    }

    /// Has the shots of this type that the player fires from now on steer towards a target.
    ///
    /// Needs mod SDK 11.
    ///
    /// ```
    /// # use hellforge::{Error, Init, Mod, shots::Homing, vanilla::projectile};
    /// # fn example(hf: &Mod<Init>) {
    /// let homing = Homing { range: 1000.0, ..Homing::ENEMIES }; // at most 500
    /// assert!(matches!(hf.home_shots(projectile::LAS58_TALON, homing), Err(Error::Invalid { .. })));
    /// # }
    /// ```
    pub fn home_shots(&self, projectile: ProjectileId, homing: Homing<'_>) -> Result<ShotRuleId, Error> {
        let home = self.require("homing", NEEDS, api_fn!(self, homing))?;
        homing.check().map_err(|reason| invalid(projectile, reason))?;
        let sources = sources(homing.weapons);
        let raw = sys::HfHoming {
            size: size_of::<sys::HfHoming>() as u32,
            projectile: projectile.0,
            sources: sources.as_ptr(),
            turn_rate: homing.turn_rate,
            cone: homing.cone,
            range: homing.range,
            arm_distance: homing.arm_distance,
            aim_height: homing.aim_height,
            flags: flags(&[
                (homing.in_multiplayer, sys::HF_SHOT_MULTIPLAYER),
                (!homing.retarget, sys::HF_HOMING_NO_RETARGET),
                (homing.target == HomingTarget::Helldivers, sys::HF_HOMING_FRIENDLY),
            ]),
        };
        // SAFETY: as in `modify_shots`.
        let id = unsafe { home(self.raw().as_ptr(), &raw) };
        NonZeroU32::new(id).map(ShotRuleId).ok_or_else(|| Error::refused(self, "homing"))
    }

    /// Ends a rule, so that later shots fly as the game makes them. Returns whether it was still on.
    ///
    /// Needs mod SDK 11.
    pub fn stop_shots(&self, rule: ShotRuleId) -> Result<bool, Error> {
        let stop_shots = self.require("stop_shots", NEEDS, api_fn!(self, stop_shots))?;
        // SAFETY: the loader's function, with this mod. It has a lock of its own, so any thread may call it.
        Ok(unsafe { stop_shots(self.raw().as_ptr(), rule.0.get()) } != 0)
    }
}

fn flags(flags: &[(bool, u32)]) -> u32 {
    flags.iter().filter(|(on, _)| *on).fold(0, |all, (_, flag)| all | flag)
}

fn invalid(projectile: ProjectileId, reason: InvalidReason) -> Error {
    Error::Invalid { content: format!("a rule for projectile {projectile}"), reason }
}
