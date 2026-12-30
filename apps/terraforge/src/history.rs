use crate::biomes_ui::{BiomeState, BiomeUndo};
use crate::characters::{CharacterDoc, CharacterView};
use crate::material_uses::MaterialUses;
use crate::materials::MaterialEntry;
use crate::modeling::ModelDoc;
use crate::physics_ui::PhysicsMap;
use crate::textures::TextureEntry;
use tf_assets::Catalog;
use tf_foliage::{FoliageCache, FoliageDiff, FoliageMap};
use tf_fx::Effect;
use tf_logic::Behaviours;
use tf_logic::input::Controls;
use tf_look::LookSettings;
use tf_paint::{PaintDoc, PaintUndo};
use tf_physics::Layers;
use tf_scatter::{Placements, Pool};
use tf_select::{Clipboard, Selection};
use tf_sound::SceneSound;
use tf_terrain::{Heightmap, PaintLayers, TerrainPatch};
use tf_terrain_graph::TerrainGraphDoc;
use tf_timeline::Sequence;
use tf_water::WaterDoc;
use tf_weather::WeatherSettings;

const MAX_STEPS: usize = 50;
/// History drops its oldest steps once the terrain data it holds passes this.
const MAX_TERRAIN_BYTES: usize = 1 << 30;

/// The parts of the scene a change touched, as they were before it.
/// Only what changed is kept, so paint strokes do not store heights and
/// object strokes do not store the terrain.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    pub heights: Option<Heightmap>,
    pub paint: Option<PaintLayers>,
    /// Heights and paint of only the chunks a stroke or paste changed. A
    /// snapshot holds this or whole heights and paint, never both.
    pub terrain: Option<TerrainPatch>,
    /// Placed objects (trees, rocks, your models).
    pub objects: Option<Placements>,
    /// The scatter brush's saved pools.
    pub pools: Option<Vec<Pool>>,
    /// Characters mode. The model itself is shared (`Arc`), so a pose
    /// change does not copy the mesh.
    pub characters: Option<Box<CharacterDoc>>,
    /// Characters mode's body type choice and the clip on show (kept when
    /// bringing in a character replaces them).
    pub character_view: Option<CharacterView>,
    /// Sky and weather settings.
    pub weather: Option<WeatherSettings>,
    /// The scene look (Ink on paper, Soft toon...).
    pub look: Option<LookSettings>,
    /// Performance budgets: the targets and which one is picked.
    pub budgets: Option<tf_budget::Budgets>,
    /// The Build tab's settings.
    pub build: Option<crate::build_game::BuildSettings>,
    /// The player: how it plays and every value it plays with.
    pub player: Option<crate::player::PlayerDoc>,
    /// Painted plants: only the cells a stroke changed, with their old values.
    pub plants: Option<FoliageDiff>,
    /// The whole material library (materials are small).
    pub materials: Option<Vec<MaterialEntry>>,
    /// Library folders, tags, favourites, detail levels and clean-up steps.
    pub library: Option<Catalog>,
    /// The whole texture library (graphs only; maps are worked out again).
    pub textures: Option<Vec<TextureEntry>>,
    /// Which library object uses which material (object key to material file stem).
    pub material_uses: Option<MaterialUses>,
    /// What was selected.
    pub selection: Option<Selection>,
    /// What Copy held (`Some(None)`: nothing had been copied).
    pub clipboard: Option<Option<Clipboard>>,
    /// The effect open in Effects mode.
    pub effect: Option<Box<Effect>>,
    /// Animate mode: the whole sequence (keys and clips are small).
    pub timeline: Option<Box<Sequence>>,
    /// Lakes and rivers.
    pub water: Option<WaterDoc>,
    /// Model mode: models, what is picked and what Copy holds there.
    pub models: Option<Box<ModelDoc>>,
    /// Texture painting: a whole paint document, or the tiles one brush
    /// stroke changed.
    pub painting: Option<PaintUndo>,
    /// Physics settings of objects and models.
    pub physics: Option<PhysicsMap>,
    /// Game rules: every behaviour in the scene, the game's own controls
    /// and its layers.
    pub logic: Option<(Behaviours, Controls, Layers)>,
    /// Game UI: the screens made in Menus and HUD.
    pub ui: Option<Box<tf_ui::UiDoc>>,
    /// Biomes: their rules (when they changed) and the record of what the
    /// rules made in the chunks a step changed.
    pub biomes: Option<BiomeUndo>,
    /// Placed sounds, weather sound and the sound maker's sound.
    pub sound: Option<Box<SceneSound>>,
    /// The Terrain graph (its steps and links, not their pictures).
    pub terrain_graph: Option<Box<TerrainGraphDoc>>,
}

impl Snapshot {
    #[cfg(test)]
    pub fn heights(h: Heightmap) -> Self {
        Self {
            heights: Some(h),
            ..Default::default()
        }
    }

    pub fn paint(p: PaintLayers) -> Self {
        Self {
            paint: Some(p),
            ..Default::default()
        }
    }

    /// Only the chunks a stroke or paste changed.
    pub fn terrain_patch(p: TerrainPatch) -> Self {
        Self {
            terrain: Some(p),
            ..Default::default()
        }
    }

    /// Bytes of terrain data held: whole heights, whole paint and patches.
    pub fn terrain_bytes(&self) -> usize {
        self.heights.as_ref().map_or(0, |h| h.heights().len() * 4)
            + self
                .paint
                .as_ref()
                .map_or(0, |p| p.width() * p.depth() * 2 * p.layers().len())
            + self.terrain.as_ref().map_or(0, TerrainPatch::bytes)
    }

    pub fn objects(o: Placements) -> Self {
        Self {
            objects: Some(o),
            ..Default::default()
        }
    }

    pub fn pools(p: Vec<Pool>) -> Self {
        Self {
            pools: Some(p),
            ..Default::default()
        }
    }

    pub fn weather(w: WeatherSettings) -> Self {
        Self {
            weather: Some(w),
            ..Default::default()
        }
    }

    pub fn look(l: LookSettings) -> Self {
        Self {
            look: Some(l),
            ..Default::default()
        }
    }

    pub fn budgets(b: tf_budget::Budgets) -> Self {
        Self {
            budgets: Some(b),
            ..Default::default()
        }
    }

    pub fn player(p: crate::player::PlayerDoc) -> Self {
        Self {
            player: Some(p),
            ..Default::default()
        }
    }

    pub fn build(b: crate::build_game::BuildSettings) -> Self {
        Self {
            build: Some(b),
            ..Default::default()
        }
    }

    pub fn plants(diff: FoliageDiff) -> Self {
        Self {
            plants: Some(diff),
            ..Default::default()
        }
    }

    pub fn materials(m: Vec<MaterialEntry>) -> Self {
        Self {
            materials: Some(m),
            ..Default::default()
        }
    }

    pub fn textures(t: Vec<TextureEntry>) -> Self {
        Self {
            textures: Some(t),
            ..Default::default()
        }
    }

    pub fn material_uses(u: MaterialUses) -> Self {
        Self {
            material_uses: Some(u),
            ..Default::default()
        }
    }

    pub fn selection(s: Selection) -> Self {
        Self {
            selection: Some(s),
            ..Default::default()
        }
    }

    pub fn clipboard(c: Option<Clipboard>) -> Self {
        Self {
            clipboard: Some(c),
            ..Default::default()
        }
    }

    pub fn library(c: Catalog) -> Self {
        Self {
            library: Some(c),
            ..Default::default()
        }
    }

    pub fn effect(e: Effect) -> Self {
        Self {
            effect: Some(Box::new(e)),
            ..Default::default()
        }
    }

    pub fn models(doc: ModelDoc) -> Self {
        Self {
            models: Some(Box::new(doc)),
            ..Default::default()
        }
    }

    pub fn physics(m: PhysicsMap) -> Self {
        Self {
            physics: Some(m),
            ..Default::default()
        }
    }

    pub fn ui(d: tf_ui::UiDoc) -> Self {
        Self {
            ui: Some(Box::new(d)),
            ..Default::default()
        }
    }

    pub fn logic(b: Behaviours, c: Controls, l: Layers) -> Self {
        Self {
            logic: Some((b, c, l)),
            ..Default::default()
        }
    }

    pub fn painting(undo: PaintUndo) -> Self {
        Self {
            painting: Some(undo),
            ..Default::default()
        }
    }

    pub fn timeline(seq: Sequence) -> Self {
        Self {
            timeline: Some(Box::new(seq)),
            ..Default::default()
        }
    }

    pub fn sound(s: SceneSound) -> Self {
        Self {
            sound: Some(Box::new(s)),
            ..Default::default()
        }
    }

    pub fn terrain_graph(doc: TerrainGraphDoc) -> Self {
        Self {
            terrain_graph: Some(Box::new(doc)),
            ..Default::default()
        }
    }

    pub fn water(w: WaterDoc) -> Self {
        Self {
            water: Some(w),
            ..Default::default()
        }
    }

    pub fn characters(doc: CharacterDoc) -> Self {
        Self {
            characters: Some(Box::new(doc)),
            ..Default::default()
        }
    }

    /// Whether [`Snapshot::joined`] can make one step of `self` (the older
    /// step's "before") and `newer`. Parts kept as changed cells only
    /// (terrain patches, plants, painting tiles, biome records) can't be
    /// joined when both steps hold them, nor whole terrain with a patch.
    pub fn joins(&self, newer: &Snapshot) -> bool {
        let both = (self.terrain.is_some() && newer.terrain.is_some())
            || (self.plants.is_some() && newer.plants.is_some())
            || (self.painting.is_some() && newer.painting.is_some())
            || (self.biomes.is_some() && newer.biomes.is_some());
        let whole = |s: &Snapshot| s.heights.is_some() || s.paint.is_some();
        !both
            && !(whole(self) && newer.terrain.is_some())
            && !(self.terrain.is_some() && whole(newer))
    }

    /// Two steps as one, when [`Snapshot::joins`] says they can be: each
    /// part keeps its oldest "before", so undo puts back the scene as it
    /// was before both.
    pub fn joined(self, newer: Snapshot) -> Snapshot {
        // Every part named, so a new part must say how it joins.
        let Snapshot {
            heights,
            paint,
            terrain,
            objects,
            pools,
            characters,
            character_view,
            weather,
            look,
            budgets,
            build,
            player,
            plants,
            materials,
            library,
            textures,
            material_uses,
            selection,
            clipboard,
            effect,
            timeline,
            water,
            models,
            painting,
            physics,
            logic,
            ui,
            biomes,
            sound,
            terrain_graph,
        } = self;
        let n = newer;
        Snapshot {
            heights: heights.or(n.heights),
            paint: paint.or(n.paint),
            terrain: terrain.or(n.terrain),
            objects: objects.or(n.objects),
            pools: pools.or(n.pools),
            characters: characters.or(n.characters),
            character_view: character_view.or(n.character_view),
            weather: weather.or(n.weather),
            look: look.or(n.look),
            budgets: budgets.or(n.budgets),
            build: build.or(n.build),
            player: player.or(n.player),
            plants: plants.or(n.plants),
            materials: materials.or(n.materials),
            library: library.or(n.library),
            textures: textures.or(n.textures),
            material_uses: material_uses.or(n.material_uses),
            selection: selection.or(n.selection),
            clipboard: clipboard.or(n.clipboard),
            effect: effect.or(n.effect),
            timeline: timeline.or(n.timeline),
            water: water.or(n.water),
            models: models.or(n.models),
            painting: painting.or(n.painting),
            physics: physics.or(n.physics),
            logic: logic.or(n.logic),
            ui: ui.or(n.ui),
            biomes: biomes.or(n.biomes),
            sound: sound.or(n.sound),
            terrain_graph: terrain_graph.or(n.terrain_graph),
        }
    }

    #[cfg(test)]
    pub fn both(h: Heightmap, p: PaintLayers) -> Self {
        Self {
            heights: Some(h),
            paint: Some(p),
            ..Default::default()
        }
    }

    /// Which parts this snapshot holds.
    fn parts(&self) -> Changed {
        let patch = self.terrain.as_ref();
        Changed {
            heights: self.heights.is_some() || patch.is_some_and(TerrainPatch::holds_heights),
            paint: self.paint.is_some() || patch.is_some_and(TerrainPatch::holds_paint),
            terrain_area: if self.heights.is_none() && self.paint.is_none() {
                patch.and_then(TerrainPatch::area)
            } else {
                None
            },
            objects: self.objects.is_some(),
            pools: self.pools.is_some(),
            characters: self.characters.is_some(),
            character_view: self.character_view.is_some(),
            weather: self.weather.is_some(),
            look: self.look.is_some(),
            budgets: self.budgets.is_some(),
            build: self.build.is_some(),
            player: self.player.is_some(),
            plants: self.plants.is_some(),
            materials: self.materials.is_some(),
            library: self.library.is_some(),
            textures: self.textures.is_some(),
            material_uses: self.material_uses.is_some(),
            selection: self.selection.is_some(),
            clipboard: self.clipboard.is_some(),
            effect: self.effect.is_some(),
            timeline: self.timeline.is_some(),
            water: self.water.is_some(),
            models: self.models.is_some(),
            painting: self.painting.is_some(),
            physics: self.physics.is_some(),
            logic: self.logic.is_some(),
            ui: self.ui.is_some(),
            biomes: self.biomes.is_some(),
            sound: self.sound.is_some(),
            terrain_graph: self.terrain_graph.is_some(),
        }
    }

    /// Put this snapshot into the scene and return what it replaced.
    fn swap_into(self, scene: &mut SceneParts<'_>) -> Self {
        Self {
            heights: self.heights.map(|h| std::mem::replace(scene.heights, h)),
            paint: self.paint.map(|p| std::mem::replace(scene.paint, p)),
            terrain: self.terrain.map(|t| t.swap(scene.heights, scene.paint)),
            objects: self.objects.map(|o| {
                let old = std::mem::replace(scene.objects, o);
                // Ids only go up, so an object added after an undo never reuses one.
                scene.objects.keep_ids_from(old.next_id());
                old
            }),
            pools: self.pools.map(|p| std::mem::replace(scene.pools, p)),
            characters: self
                .characters
                .map(|c| Box::new(std::mem::replace(scene.characters, *c))),
            character_view: self
                .character_view
                .map(|v| std::mem::replace(scene.character_view, v)),
            weather: self.weather.map(|w| std::mem::replace(scene.weather, w)),
            look: self.look.map(|l| std::mem::replace(scene.look, l)),
            budgets: self.budgets.map(|b| std::mem::replace(scene.budgets, b)),
            build: self.build.map(|b| std::mem::replace(scene.build, b)),
            player: self.player.map(|p| std::mem::replace(scene.player, p)),
            plants: self.plants.map(|diff| {
                if let Some((lo, hi)) = diff.bounds() {
                    scene.plant_tiles.mark_rect(lo, hi);
                }
                scene.plants.swap(diff)
            }),
            materials: self
                .materials
                .map(|m| std::mem::replace(scene.materials, m)),
            library: self.library.map(|c| std::mem::replace(scene.library, c)),
            textures: self.textures.map(|t| std::mem::replace(scene.textures, t)),
            material_uses: self
                .material_uses
                .map(|u| std::mem::replace(scene.material_uses, u)),
            selection: self
                .selection
                .map(|x| std::mem::replace(scene.selection, x)),
            clipboard: self
                .clipboard
                .map(|c| std::mem::replace(scene.clipboard, c)),
            effect: self
                .effect
                .map(|e| Box::new(std::mem::replace(scene.effect, *e))),
            timeline: self
                .timeline
                .map(|t| Box::new(std::mem::replace(scene.timeline, *t))),
            water: self.water.map(|w| {
                let old = std::mem::replace(scene.water, w);
                // As with objects: ids only go up.
                scene.water.keep_ids_from(old.next_id());
                old
            }),
            models: self
                .models
                .map(|m| Box::new(std::mem::replace(scene.models, *m))),
            painting: self.painting.map(|u| u.swap(scene.painting)),
            physics: self.physics.map(|p| std::mem::replace(scene.physics, p)),
            logic: self.logic.map(|(b, c, l)| {
                (
                    std::mem::replace(scene.logic, b),
                    std::mem::replace(scene.controls, c),
                    std::mem::replace(scene.layers, l),
                )
            }),
            ui: self.ui.map(|d| Box::new(std::mem::replace(scene.ui, *d))),
            biomes: self.biomes.map(|b| b.swap(scene.biomes)),
            sound: self
                .sound
                .map(|s| Box::new(std::mem::replace(scene.sound, *s))),
            terrain_graph: self
                .terrain_graph
                .map(|g| Box::new(std::mem::replace(scene.terrain_graph, *g))),
        }
    }
}

/// Everything undo and redo can change.
pub struct SceneParts<'a> {
    pub heights: &'a mut Heightmap,
    pub paint: &'a mut PaintLayers,
    pub objects: &'a mut Placements,
    pub pools: &'a mut Vec<Pool>,
    pub characters: &'a mut CharacterDoc,
    pub character_view: &'a mut CharacterView,
    pub weather: &'a mut WeatherSettings,
    pub look: &'a mut LookSettings,
    pub budgets: &'a mut tf_budget::Budgets,
    pub build: &'a mut crate::build_game::BuildSettings,
    pub player: &'a mut crate::player::PlayerDoc,
    pub plants: &'a mut FoliageMap,
    /// Plants worked out from `plants`; undo marks the tiles it changed.
    pub plant_tiles: &'a mut FoliageCache,
    pub materials: &'a mut Vec<MaterialEntry>,
    pub library: &'a mut Catalog,
    pub textures: &'a mut Vec<TextureEntry>,
    pub material_uses: &'a mut MaterialUses,
    pub selection: &'a mut Selection,
    pub clipboard: &'a mut Option<Clipboard>,
    pub effect: &'a mut Effect,
    pub timeline: &'a mut Sequence,
    pub water: &'a mut WaterDoc,
    pub models: &'a mut ModelDoc,
    pub painting: &'a mut PaintDoc,
    pub physics: &'a mut PhysicsMap,
    pub logic: &'a mut Behaviours,
    pub controls: &'a mut Controls,
    pub layers: &'a mut Layers,
    pub ui: &'a mut tf_ui::UiDoc,
    pub biomes: &'a mut BiomeState,
    pub sound: &'a mut SceneSound,
    pub terrain_graph: &'a mut TerrainGraphDoc,
}

/// Which parts an undo or redo changed, so the editor refreshes only those.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Changed {
    pub heights: bool,
    pub paint: bool,
    /// Where a terrain step changed the ground, when it stored only some
    /// chunks. None: the whole terrain (or nothing).
    pub terrain_area: Option<(usize, usize, usize, usize)>,
    pub objects: bool,
    pub pools: bool,
    /// Characters mode changed.
    pub characters: bool,
    /// Characters mode's body type choice or clip on show changed.
    pub character_view: bool,
    /// Sky and weather changed.
    pub weather: bool,
    /// The scene look changed.
    pub look: bool,
    /// Performance budgets changed.
    pub budgets: bool,
    /// The Build tab's settings changed.
    pub build: bool,
    /// The player's settings changed.
    pub player: bool,
    /// Painted plants changed (their tiles are already marked for rebuilding).
    pub plants: bool,
    /// The material library changed.
    pub materials: bool,
    /// Library folders, tags, detail levels or clean-up changed.
    pub library: bool,
    /// The texture library changed.
    pub textures: bool,
    /// Which objects use which material changed.
    pub material_uses: bool,
    pub selection: bool,
    pub clipboard: bool,
    /// The effect in Effects mode changed.
    pub effect: bool,
    /// The Timeline (Animate mode) changed.
    pub timeline: bool,
    /// Lakes and rivers changed.
    pub water: bool,
    /// Model mode changed.
    pub models: bool,
    /// Texture painting changed.
    pub painting: bool,
    /// Physics settings changed.
    pub physics: bool,
    /// Game rules changed.
    pub logic: bool,
    /// Game UI changed.
    pub ui: bool,
    /// Biomes or the record of what they made changed.
    pub biomes: bool,
    /// Placed sounds, weather sound or the sound maker changed.
    pub sound: bool,
    /// The Terrain graph changed.
    pub terrain_graph: bool,
}

impl Changed {
    /// Every part of a scene: after a whole scene is opened.
    pub fn all() -> Self {
        Self {
            heights: true,
            paint: true,
            terrain_area: None,
            objects: true,
            pools: true,
            characters: true,
            // What Characters mode shows is not part of a scene.
            character_view: false,
            weather: true,
            look: true,
            budgets: true,
            build: true,
            player: true,
            plants: true,
            materials: true,
            // Library folders and tags are not part of a scene.
            library: false,
            textures: true,
            material_uses: true,
            selection: true,
            clipboard: true,
            effect: true,
            timeline: true,
            water: true,
            models: true,
            painting: true,
            physics: true,
            logic: true,
            ui: true,
            biomes: true,
            sound: true,
            terrain_graph: true,
        }
    }
}

/// Undo/redo of scene changes. Each entry keeps the parts of the scene
/// a change touched as they were before it, plus a plain name for the change.
///
/// Every entry also has a number that is never reused, so [`History::state`]
/// can tell whether the scene is the one that was saved: undoing back to
/// the saved point counts as saved again.
pub struct History {
    undo: Vec<(String, Snapshot, u64)>,
    redo: Vec<(String, Snapshot, u64)>,
    /// Number of the newest entry dropped off the bottom of the list.
    floor: u64,
    next: u64,
    /// Most terrain data (bytes) kept before the oldest steps are dropped.
    terrain_cap: usize,
}

impl Default for History {
    fn default() -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
            floor: 0,
            next: 0,
            terrain_cap: MAX_TERRAIN_BYTES,
        }
    }
}

impl History {
    /// Record a change. `before` is the scene before it happened.
    pub fn push(&mut self, label: impl Into<String>, before: Snapshot) {
        self.next += 1;
        self.undo.push((label.into(), before, self.next));
        self.redo.clear();
        if self.undo.len() > MAX_STEPS {
            self.floor = self.undo.remove(0).2;
        }
        // Big terrains: keep history's terrain data under the cap, but
        // always keep the newest step.
        while self.undo.len() > 1 && self.terrain_bytes() > self.terrain_cap {
            self.floor = self.undo.remove(0).2;
        }
    }

    /// Give the newest step a new History line, when a step grew into more
    /// than its first label says (its "before" stays as it was).
    pub fn relabel_last(&mut self, label: impl Into<String>) {
        if let Some(last) = self.undo.last_mut() {
            last.0 = label.into();
        }
    }

    /// Make every step recorded after change `id` one step called `label`,
    /// so one Ctrl+Z takes back all of it (the MCP connector: one tool call
    /// is one step). Steps that can't be joined (see [`Snapshot::joined`])
    /// stay apart. Returns whether there was anything to name.
    pub fn join_since(&mut self, id: u64, label: impl Into<String>) -> bool {
        let Some(start) = self.undo.iter().position(|e| e.2 > id) else {
            return false;
        };
        let mut tail = self.undo.split_off(start);
        let mut joined = tail.remove(0);
        for next in tail {
            if joined.1.joins(&next.1) {
                joined = (joined.0, joined.1.joined(next.1), next.2);
            } else {
                self.undo.push(joined);
                joined = next;
            }
        }
        joined.0 = label.into();
        self.undo.push(joined);
        true
    }

    /// Bytes of terrain data held by undo and redo steps.
    pub fn terrain_bytes(&self) -> usize {
        self.undo
            .iter()
            .chain(&self.redo)
            .map(|e| e.1.terrain_bytes())
            .sum()
    }

    /// Step back. Returns the name of the undone change and what it changed.
    pub fn undo(&mut self, mut scene: SceneParts<'_>) -> Option<(String, Changed)> {
        let (label, before, id) = self.undo.pop()?;
        let changed = before.parts();
        let after = before.swap_into(&mut scene);
        self.redo.push((label.clone(), after, id));
        Some((label, changed))
    }

    /// Step forward again. Returns the name of the redone change and what it changed.
    pub fn redo(&mut self, mut scene: SceneParts<'_>) -> Option<(String, Changed)> {
        let (label, after, id) = self.redo.pop()?;
        let changed = after.parts();
        let before = after.swap_into(&mut scene);
        self.undo.push((label.clone(), before, id));
        Some((label, changed))
    }

    /// A number for the scene as it is now. It changes with every change,
    /// undo and redo, and comes back when undo or redo return to the same
    /// point. Saving remembers it.
    pub fn state(&self) -> u64 {
        self.undo.last().map_or(self.floor, |e| e.2)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Names of past changes, newest first.
    pub fn recent(&self) -> impl Iterator<Item = &str> {
        self.undo.iter().rev().map(|(l, _, _)| l.as_str())
    }

    /// Names of undone changes that can be redone, next one first.
    pub fn upcoming(&self) -> impl Iterator<Item = &str> {
        self.redo.iter().rev().map(|(l, _, _)| l.as_str())
    }

    /// The number the newest change got. Guides keep it when a step
    /// begins, to see the changes made after.
    pub fn newest_id(&self) -> u64 {
        self.next
    }

    /// The changes still in the undo list that came after change `id`:
    /// their names and the parts they touched.
    pub fn changes_after(&self, id: u64) -> impl Iterator<Item = (&str, Changed)> {
        self.undo
            .iter()
            .filter(move |e| e.2 > id)
            .map(|(l, s, _)| (l.as_str(), s.parts()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tf_scatter::{Instance, PoolEntry};

    fn hm(h: f32) -> Heightmap {
        let mut m = Heightmap::flat(2, 2, 1.0);
        m.set(0, 0, h);
        m
    }

    fn paint(layer: usize) -> PaintLayers {
        let mut p = PaintLayers::for_heightmap(&hm(0.0));
        p.fill(layer);
        p
    }

    fn tree(x: f32) -> Instance {
        Instance {
            id: 0,
            object: 0,
            x,
            z: 0.0,
            sink: 0.0,
            yaw: 0.0,
            follow_slope: 0.0,
            scale: 1.0,
        }
    }

    /// A whole scene owned by the test.
    struct Scene {
        h: Heightmap,
        p: PaintLayers,
        o: Placements,
        pools: Vec<Pool>,
        c: CharacterDoc,
        cv: CharacterView,
        w: WeatherSettings,
        look: LookSettings,
        budgets: tf_budget::Budgets,
        build: crate::build_game::BuildSettings,
        player: crate::player::PlayerDoc,
        plants: FoliageMap,
        tiles: FoliageCache,
        m: Vec<MaterialEntry>,
        uses: MaterialUses,
        sel: Selection,
        tex: Vec<TextureEntry>,
        clip: Option<Clipboard>,
        lib: Catalog,
        fx: Effect,
        t: Sequence,
        water: WaterDoc,
        models: ModelDoc,
        painting: PaintDoc,
        physics: PhysicsMap,
        logic: Behaviours,
        controls: Controls,
        layers: Layers,
        ui: tf_ui::UiDoc,
        biomes: BiomeState,
        sound: SceneSound,
        graph: TerrainGraphDoc,
    }

    impl Scene {
        fn new(h: f32) -> Self {
            Self {
                h: hm(h),
                p: paint(0),
                o: Placements::default(),
                pools: Vec::new(),
                c: CharacterDoc::default(),
                cv: CharacterView::default(),
                w: WeatherSettings::default(),
                look: LookSettings::default(),
                budgets: tf_budget::Budgets::default(),
                build: Default::default(),
                player: Default::default(),
                plants: FoliageMap::default(),
                tiles: FoliageCache::default(),
                m: vec![MaterialEntry::new_in(std::path::Path::new("m"), "Bark")],
                tex: Vec::new(),
                uses: MaterialUses::new(),
                sel: Selection::default(),
                clip: None,
                lib: Catalog::default(),
                fx: Effect::default(),
                t: Sequence::default(),
                water: WaterDoc::default(),
                models: ModelDoc::default(),
                painting: PaintDoc::default(),
                physics: PhysicsMap::new(),
                logic: Behaviours::new(),
                controls: Controls::new(),
                layers: Layers::default(),
                ui: tf_ui::UiDoc::default(),
                biomes: BiomeState::default(),
                sound: SceneSound::default(),
                graph: TerrainGraphDoc::default(),
            }
        }

        fn parts(&mut self) -> SceneParts<'_> {
            SceneParts {
                heights: &mut self.h,
                paint: &mut self.p,
                objects: &mut self.o,
                pools: &mut self.pools,
                characters: &mut self.c,
                character_view: &mut self.cv,
                weather: &mut self.w,
                look: &mut self.look,
                budgets: &mut self.budgets,
                build: &mut self.build,
                player: &mut self.player,
                plants: &mut self.plants,
                plant_tiles: &mut self.tiles,
                materials: &mut self.m,
                library: &mut self.lib,
                textures: &mut self.tex,
                material_uses: &mut self.uses,
                selection: &mut self.sel,
                clipboard: &mut self.clip,
                effect: &mut self.fx,
                timeline: &mut self.t,
                water: &mut self.water,
                models: &mut self.models,
                painting: &mut self.painting,
                physics: &mut self.physics,
                logic: &mut self.logic,
                controls: &mut self.controls,
                layers: &mut self.layers,
                ui: &mut self.ui,
                biomes: &mut self.biomes,
                sound: &mut self.sound,
                terrain_graph: &mut self.graph,
            }
        }
    }

    #[test]
    fn terrain_and_selection_share_one_list() {
        let mut h = History::default();
        let mut s = Scene::new(0.0);
        h.push("Raised ground", Snapshot::heights(s.h.clone()));
        s.h = hm(4.0);
        h.push("Selected ground", Snapshot::selection(s.sel.clone()));
        s.sel.ground = Some(tf_select::GroundArea::rect(0, 0, 2, 2, 1.0));
        assert_eq!(
            h.recent().collect::<Vec<_>>(),
            ["Selected ground", "Raised ground"]
        );
        let (label, changed) = h.undo(s.parts()).unwrap();
        assert_eq!(label, "Selected ground");
        assert!(changed.selection && !changed.heights);
        assert!(s.sel.is_empty());
        assert_eq!(s.h, hm(4.0));
        assert_eq!(h.undo(s.parts()).unwrap().0, "Raised ground");
        assert_eq!(s.h, hm(0.0));
    }

    #[test]
    fn state_comes_back_when_undo_returns_to_it() {
        let mut h = History::default();
        let mut s = Scene::new(0.0);
        let fresh = h.state();
        h.push("Raised ground", Snapshot::heights(s.h.clone()));
        s.h = hm(1.0);
        let saved = h.state();
        assert_ne!(saved, fresh);
        h.push("Raised ground", Snapshot::heights(s.h.clone()));
        s.h = hm(2.0);
        assert_ne!(h.state(), saved);
        h.undo(s.parts());
        assert_eq!(h.state(), saved, "undo back to the saved point");
        h.undo(s.parts());
        assert_eq!(h.state(), fresh);
        h.redo(s.parts());
        assert_eq!(h.state(), saved, "redo back to it too");
        // A new change after undo is a new state, never an old number.
        h.undo(s.parts());
        h.push("Lowered ground", Snapshot::heights(s.h.clone()));
        assert_ne!(h.state(), saved);
        assert_ne!(h.state(), fresh);
        // Dropping old steps off the bottom keeps the number of the scene.
        for _ in 0..MAX_STEPS + 5 {
            h.push("Raised ground", Snapshot::heights(s.h.clone()));
        }
        let top = h.state();
        for _ in 0..MAX_STEPS {
            h.undo(s.parts());
        }
        assert_ne!(h.state(), top);
        assert_ne!(h.state(), fresh);
    }

    #[test]
    fn a_paste_is_one_step() {
        let mut h = History::default();
        let mut s = Scene::new(0.0);
        // A paste changes the ground, the objects and the selection at once.
        h.push(
            "Pasted 1 object and ground",
            Snapshot {
                selection: Some(s.sel.clone()),
                objects: Some(s.o.clone()),
                ..Snapshot::both(s.h.clone(), s.p.clone())
            },
        );
        s.h = hm(3.0);
        s.o.paste(&[(tf_core::glam::Vec2::new(1.0, 0.0), tree(1.0))]);
        s.sel.ground = Some(tf_select::GroundArea::rect(0, 0, 2, 2, 1.0));
        let (_, changed) = h.undo(s.parts()).unwrap();
        assert!(changed.heights && changed.objects && changed.selection);
        assert_eq!(s.h, hm(0.0));
        assert!(s.o.is_empty());
        assert!(s.sel.is_empty());
    }

    #[test]
    fn a_river_and_its_dug_bed_undo_together() {
        use tf_core::glam::Vec2;
        use tf_water::{River, WaterLook, WaterShape};
        let mut h = History::default();
        let mut s = Scene::new(0.0);
        let before = Snapshot {
            heights: Some(s.h.clone()),
            water: Some(s.water.clone()),
            ..Default::default()
        };
        s.h = hm(-1.0);
        let river = River::fit(&[Vec2::ZERO, Vec2::ONE], 1.0, 0.5, &s.h);
        let id = s.water.add(WaterShape::River(river), WaterLook::default());
        h.push("Added River 1", before);
        let (_, changed) = h.undo(s.parts()).unwrap();
        assert!(changed.water && changed.heights);
        assert!(s.water.bodies.is_empty());
        assert_eq!(s.h, hm(0.0));
        h.redo(s.parts()).unwrap();
        assert_eq!(s.water.get(id).unwrap().name, "River 1");
        // Undo the river, then add a lake: it gets a new id, not the river's.
        h.undo(s.parts()).unwrap();
        let lake = s.water.add(
            WaterShape::Lake(tf_water::Lake {
                level: 1.0,
                seed: Vec2::ZERO,
            }),
            WaterLook::default(),
        );
        assert_ne!(lake, id);
    }

    #[test]
    fn terrain_and_weather_share_one_list() {
        let mut h = History::default();
        let mut s = Scene::new(0.0);
        h.push("Raised ground", Snapshot::heights(s.h.clone()));
        h.push("Changed fog to 40 %", Snapshot::weather(s.w));
        s.h = hm(4.0);
        s.w.fog = 0.4;
        assert_eq!(
            h.recent().collect::<Vec<_>>(),
            ["Changed fog to 40 %", "Raised ground"]
        );
        let (label, changed) = h.undo(s.parts()).unwrap();
        assert_eq!(label, "Changed fog to 40 %");
        assert!(changed.weather && !changed.heights);
        assert_eq!(s.w, WeatherSettings::default());
        assert_eq!(s.h, hm(4.0), "weather undo leaves the ground alone");
        assert_eq!(h.undo(s.parts()).unwrap().0, "Raised ground");
        assert_eq!(s.h, hm(0.0));
    }

    #[test]
    fn a_physics_change_is_one_step() {
        let mut h = History::default();
        let mut s = Scene::new(0.0);
        h.push(
            "Changed physics for every boulder",
            Snapshot::physics(s.physics.clone()),
        );
        s.physics.insert(
            "builtin:boulder".into(),
            tf_physics::Settings::for_plant(false),
        );
        let (_, changed) = h.undo(s.parts()).unwrap();
        assert!(changed.physics && !changed.objects);
        assert!(s.physics.is_empty());
        h.redo(s.parts()).unwrap();
        assert!(!s.physics["builtin:boulder"].solid);
    }

    #[test]
    fn a_look_change_is_one_step_and_leaves_the_weather_alone() {
        let mut h = History::default();
        let mut s = Scene::new(0.0);
        h.push("Changed fog to 40 %", Snapshot::weather(s.w));
        s.w.fog = 0.4;
        let ink = tf_look::LookPreset::InkOnPaper.settings();
        let label = ink.describe_change(&s.look).unwrap();
        h.push(label, Snapshot::look(s.look.clone()));
        s.look = ink.clone();
        assert_eq!(h.recent().next(), Some("Look: Ink on paper"));
        let (_, changed) = h.undo(s.parts()).unwrap();
        assert!(changed.look && !changed.weather);
        assert_eq!(s.look, LookSettings::default());
        assert_eq!(s.w.fog, 0.4, "look undo leaves the weather alone");
        h.redo(s.parts()).unwrap();
        assert_eq!(s.look, ink);
    }

    #[test]
    fn character_steps_leave_the_terrain_alone() {
        use crate::characters::RigStep;
        let mut h = History::default();
        let mut s = Scene::new(4.0);
        s.p = paint(1);
        h.push("Posed", Snapshot::characters(s.c.clone()));
        s.c.step = RigStep::Play;
        let (label, changed) = h.undo(s.parts()).unwrap();
        assert_eq!(label, "Posed");
        assert!(changed.characters && !changed.heights && !changed.paint && !changed.objects);
        assert_eq!(s.c.step, CharacterDoc::default().step);
        assert_eq!((s.h.clone(), s.p.clone()), (hm(4.0), paint(1)));
        assert_eq!(h.redo(s.parts()).unwrap().0, "Posed");
        assert_eq!(s.c.step, RigStep::Play);
    }

    #[test]
    fn material_undo_leaves_terrain_alone() {
        let mut h = History::default();
        let mut s = Scene::new(1.0);
        h.push("Added node", Snapshot::materials(s.m.clone()));
        s.m[0].material.name = "Moss".into();
        let (label, changed) = h.undo(s.parts()).unwrap();
        assert_eq!(label, "Added node");
        assert!(changed.materials && !changed.heights && !changed.paint);
        assert_eq!(s.m[0].material.name, "Bark");
        assert_eq!(s.h, hm(1.0));
        h.redo(s.parts());
        assert_eq!(s.m[0].material.name, "Moss");
    }

    #[test]
    fn material_use_undo_touches_only_uses() {
        let mut h = History::default();
        let mut s = Scene::new(1.0);
        h.push("Used Bark on Rock", Snapshot::material_uses(s.uses.clone()));
        s.uses.insert("builtin:rock".into(), "Bark".into());
        let (_, changed) = h.undo(s.parts()).unwrap();
        assert!(changed.material_uses && !changed.materials && !changed.objects);
        assert!(s.uses.is_empty());
        h.redo(s.parts());
        assert_eq!(s.uses["builtin:rock"], "Bark");
    }

    #[test]
    fn undo_then_redo_round_trips() {
        let mut h = History::default();
        let mut s = Scene::new(1.0);
        h.push("Raise", Snapshot::heights(s.h.clone()));
        s.h = hm(2.0);
        let (label, changed) = h.undo(s.parts()).unwrap();
        assert_eq!(label, "Raise");
        assert!(changed.heights && !changed.paint && !changed.objects);
        assert_eq!(s.h, hm(1.0));
        assert_eq!(h.redo(s.parts()).unwrap().0, "Raise");
        assert_eq!(s.h, hm(2.0));
        assert!(!h.can_redo());
    }

    #[test]
    fn paint_undo_leaves_heights_alone() {
        let mut h = History::default();
        let mut s = Scene::new(5.0);
        h.push("Painted Rock", Snapshot::paint(s.p.clone()));
        s.p = paint(2);
        h.undo(s.parts());
        assert_eq!(s.p, paint(0));
        assert_eq!(s.h, hm(5.0));
        h.redo(s.parts());
        assert_eq!(s.p, paint(2));
    }

    #[test]
    fn both_parts_swap_together() {
        let mut h = History::default();
        let mut s = Scene::new(1.0);
        h.push("Imported", Snapshot::both(s.h.clone(), s.p.clone()));
        (s.h, s.p) = (hm(9.0), paint(3));
        h.undo(s.parts());
        assert_eq!((s.h.clone(), s.p.clone()), (hm(1.0), paint(0)));
        h.redo(s.parts());
        assert_eq!((s.h, s.p), (hm(9.0), paint(3)));
    }

    #[test]
    fn objects_and_terrain_undo_separately() {
        let mut h = History::default();
        let mut s = Scene::new(0.0);
        h.push("Raise", Snapshot::heights(s.h.clone()));
        s.h = hm(3.0);
        h.push("Scattered 1 object", Snapshot::objects(s.o.clone()));
        s.o.extend([tree(1.0)]);
        let (_, changed) = h.undo(s.parts()).unwrap();
        assert!(changed.objects && !changed.heights);
        assert!(s.o.is_empty());
        assert_eq!(s.h, hm(3.0));
        h.undo(s.parts());
        assert_eq!(s.h, hm(0.0));
        h.redo(s.parts());
        h.redo(s.parts());
        assert_eq!(s.o.len(), 1);
    }

    #[test]
    fn ids_stay_unique_across_undo() {
        let mut h = History::default();
        let mut s = Scene::new(0.0);
        h.push("Scattered", Snapshot::objects(s.o.clone()));
        s.o.extend([tree(1.0)]);
        h.undo(s.parts());
        assert_eq!(s.o.extend([tree(2.0)]), vec![2]);
    }

    #[test]
    fn pools_undo() {
        let mut h = History::default();
        let mut s = Scene::new(0.0);
        h.push("Added pool", Snapshot::pools(s.pools.clone()));
        s.pools.push(Pool {
            name: "Rocks".into(),
            entries: vec![PoolEntry {
                object: 1,
                chance: 50.0,
            }],
        });
        let (_, changed) = h.undo(s.parts()).unwrap();
        assert!(changed.pools);
        assert!(s.pools.is_empty());
    }

    #[test]
    fn timeline_steps_leave_everything_else_alone() {
        let mut h = History::default();
        let mut s = Scene::new(4.0);
        h.push("Made the shot longer", Snapshot::timeline(s.t.clone()));
        s.t.length = 20.0;
        let (label, changed) = h.undo(s.parts()).unwrap();
        assert_eq!(label, "Made the shot longer");
        assert!(changed.timeline && !changed.heights && !changed.characters && !changed.weather);
        assert_eq!(s.t.length, 10.0);
        h.redo(s.parts());
        assert_eq!(s.t.length, 20.0);
        assert_eq!(s.h, hm(4.0));
    }

    #[test]
    fn new_change_clears_redo() {
        let mut h = History::default();
        let mut s = Scene::new(0.0);
        h.push("A", Snapshot::heights(s.h.clone()));
        h.undo(s.parts());
        h.push("B", Snapshot::heights(s.h.clone()));
        assert!(!h.can_redo());
    }

    #[test]
    fn keeps_at_most_max_steps() {
        let mut h = History::default();
        for i in 0..MAX_STEPS + 10 {
            h.push(format!("{i}"), Snapshot::heights(hm(0.0)));
        }
        assert_eq!(h.recent().count(), MAX_STEPS);
        assert_eq!(h.recent().next(), Some("59"));
    }

    #[test]
    fn empty_history_does_nothing() {
        let mut h = History::default();
        let mut s = Scene::new(3.0);
        assert_eq!(h.undo(s.parts()), None);
        assert_eq!(s.h, hm(3.0));
    }

    #[test]
    fn library_changes_undo_on_their_own() {
        let mut h = History::default();
        let mut s = Scene::new(1.0);
        h.push("Tagged Pine tree: pirate", Snapshot::library(s.lib.clone()));
        s.lib.add_tag("builtin:pine_tree", "pirate");
        let (label, changed) = h.undo(s.parts()).unwrap();
        assert_eq!(label, "Tagged Pine tree: pirate");
        assert!(changed.library && !changed.heights && !changed.objects);
        assert!(s.lib.get("builtin:pine_tree").is_none());
        h.redo(s.parts());
        assert!(s.lib.info("builtin:pine_tree").has_tag("pirate"));
        assert_eq!(s.h, hm(1.0));
    }

    #[test]
    fn effect_changes_undo_and_redo() {
        let mut scene = Scene::new(0.0);
        let mut history = History::default();
        let before = scene.fx.clone();
        scene.fx.name = "Sparks".into();
        history.push("Renamed the effect", Snapshot::effect(before));
        let (_, changed) = history.undo(scene.parts()).unwrap();
        assert!(changed.effect && !changed.heights);
        assert_eq!(scene.fx.name, "New effect");
        history.redo(scene.parts()).unwrap();
        assert_eq!(scene.fx.name, "Sparks");
    }

    #[test]
    fn model_changes_undo_and_redo() {
        let mut h = History::default();
        let mut s = Scene::new(0.0);
        h.push("Added a cube", Snapshot::models(s.models.clone()));
        s.models.list.add(tf_model::Model::new(
            "Cube",
            tf_model::Primitive::Cube { size: 2.0 }.build(),
        ));
        let (_, changed) = h.undo(s.parts()).unwrap();
        assert!(changed.models && !changed.heights);
        assert!(s.models.list.models.is_empty());
        h.redo(s.parts()).unwrap();
        assert_eq!(s.models.list.names(), ["Cube"]);
    }

    #[test]
    fn painting_changes_undo_and_redo() {
        let mut h = History::default();
        let mut s = Scene::new(0.0);
        h.push(
            "Started painting Cube",
            Snapshot::painting(PaintUndo::Whole(Box::new(s.painting.clone()))),
        );
        s.painting.projects.insert(7, tf_paint::Project::new(64));
        let (_, changed) = h.undo(s.parts()).unwrap();
        assert!(changed.painting && !changed.models);
        assert!(s.painting.projects.is_empty());
        h.redo(s.parts()).unwrap();
        assert_eq!(s.painting.projects[&7].resolution, 64);
    }

    #[test]
    fn history_drops_oldest_steps_past_terrain_cap() {
        let mut h = History {
            terrain_cap: 1000,
            ..Default::default()
        };
        let mut s = Scene::new(0.0);
        let ten = |v: f32| {
            let mut m = Heightmap::flat(10, 10, 1.0);
            m.set(0, 0, v);
            m
        };
        let fresh = h.state();
        for v in 1..=3 {
            h.push("Raised ground", Snapshot::heights(ten(v as f32)));
        }
        assert_eq!(h.undo.len(), 2, "1200 bytes is over the cap");
        assert!(h.terrain_bytes() <= 1000);
        let saved = h.state();
        assert_ne!(saved, fresh);
        h.push("Raised ground", Snapshot::heights(ten(4.0)));
        assert_eq!(h.undo.len(), 2);
        assert_ne!(h.state(), saved);
        h.undo(s.parts());
        assert_eq!(h.state(), saved, "undo back to the saved point");
        h.redo(s.parts());
        // One step bigger than the cap is still kept, on its own.
        h.push(
            "Raised ground",
            Snapshot::heights(Heightmap::flat(25, 20, 1.0)),
        );
        assert_eq!(h.undo.len(), 1);
        assert!(h.redo.is_empty());
        assert_eq!(h.terrain_bytes(), 2000);
        assert_ne!(h.state(), saved);
        assert_ne!(h.state(), fresh);
    }

    #[test]
    fn patch_step_reports_its_area() {
        let mut h = History::default();
        let mut s = Scene::new(0.0);
        let mut patch = TerrainPatch::new(&s.h, &s.p);
        patch.capture_heights(&s.h, (0, 0, 1, 1));
        let area = patch.area();
        assert!(area.is_some());
        h.push("Raised ground", Snapshot::terrain_patch(patch));
        s.h = hm(3.0);
        let (_, changed) = h.undo(s.parts()).unwrap();
        assert!(changed.heights && !changed.paint);
        assert_eq!(changed.terrain_area, area);
        assert_eq!(s.h, hm(0.0));

        h.push("Raised ground", Snapshot::heights(s.h.clone()));
        let (_, changed) = h.undo(s.parts()).unwrap();
        assert!(changed.heights);
        assert_eq!(changed.terrain_area, None);
    }
}
