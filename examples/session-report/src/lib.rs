//! Lists the mods of the session and what they added in the mod's log, and again when that changes.

use hellforge::id::{ItemId, ResourceId};
use hellforge::session::ModKind;
use hellforge::{Init, Loader, Mod, Result, on, tracing};

#[hellforge::mod_entry]
fn init(_: &Mod<Init>) -> Result {
    Ok(())
}

/// Every mod's weapons are in by now.
#[on(entities_ready)]
fn ready(hf: &Mod<Loader>) -> Result {
    report(hf)?;

    // The type says what the name is of.
    let rifle: Option<ItemId> = hf.find("AR-23 Liberator")?;
    let in_the_world: Option<ResourceId> = hf.find("AR-23 Liberator")?;
    if let (Some(rifle), Some(in_the_world)) = (rifle, in_the_world) {
        tracing::info!("the Liberator is item {rifle}, and entity {in_the_world}");
    }
    Ok(())
}

#[on(mods_changed)]
fn changed(hf: &Mod<Loader>) -> Result {
    tracing::info!("the mods have changed");
    report(hf)
}

fn report(hf: &Mod<Loader>) -> Result {
    for other in hf.mods()? {
        let kind = match other.kind {
            ModKind::Code => "a DLL",
            ModKind::Stats => "stats files",
            ModKind::Lua => "Lua",
            _ => "something else",
        };
        tracing::info!("{} has {kind}{}", other.id, if other.loaded { "" } else { ", and did not load" });
    }
    let added = hf.added_content()?;
    tracing::info!("they added {} things", added.len());
    for added in added {
        tracing::info!("{} from {}: {:?}", added.name, added.mod_id, added.what);
    }
    Ok(())
}
