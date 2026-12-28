//! Particle effects.

use std::ffi::CString;
use std::mem::MaybeUninit;
use std::num::NonZeroU32;
use std::ptr;

use hellforge_sys as sys;

use crate::content::{Particles, Resource};
use crate::id::EntityId;
use crate::module::api_fn;
use crate::{Error, Game, Mod};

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
    /// It stops on every machine that plays it. HellForge refuses one that has ended. Needs mod SDK 22 and the `nightly` feature.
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
    /// time, and shares 64 a second. Needs mod SDK 22 and the `nightly` feature.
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
