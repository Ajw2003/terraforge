using System;
using System.Collections.Generic;
using UnityEngine;
using UnityEngine.Rendering;

namespace TerraForge
{
    /// <summary>
    /// Builds Unity Particle Systems from a TerraForge effect export. One child GameObject per
    /// TerraForge emitter; emitters started by another emitter sit under it as sub-emitters.
    /// Loading pictures, shapes and named materials is left to the caller, so this works in the
    /// editor (from the AssetDatabase) and in a game (from Resources or your own loader).
    /// </summary>
    public class EffectBuilder
    {
        public Func<string, Texture2D> loadTexture = _ => null;
        public Func<string, Mesh> loadMesh = _ => null;
        /// <summary>Find a material made in TerraForge's Materials mode, by name. Null = use the plain look.</summary>
        public Func<string, Material> findMaterial = _ => null;

        /// <summary>Materials made by the last build. Save them as assets before saving a prefab.</summary>
        public readonly List<Material> madeMaterials = new List<Material>();
        /// <summary>Things the last build could not do, in plain words.</summary>
        public readonly List<string> problems = new List<string>();

        const float NoLimit = 100000f;

        public GameObject Build(EffectFile effect)
        {
            madeMaterials.Clear();
            problems.Clear();

            var root = new GameObject(string.IsNullOrEmpty(effect.name) ? "Effect" : effect.name);
            var component = root.AddComponent<TerraForgeEffect>();

            var plane = new GameObject("Water level").transform;
            plane.SetParent(root.transform, false);
            component.waterPlane = plane;

            // The effect's own turn goes on a holder, so the water plane stays level.
            var holder = new GameObject("Emitters").transform;
            holder.SetParent(root.transform, false);
            holder.localRotation = effect.Rotation;

            int n = effect.systems.Length;
            var made = new ParticleSystem[n];
            for (int i = 0; i < n; i++)
            {
                var go = new GameObject(string.IsNullOrEmpty(effect.systems[i].name) ? $"Emitter {i + 1}" : effect.systems[i].name);
                made[i] = go.AddComponent<ParticleSystem>();
                made[i].Stop(true, ParticleSystemStopBehavior.StopEmittingAndClear);
            }
            for (int i = 0; i < n; i++)
            {
                int parent = effect.systems[i].parent;
                Transform under = parent >= 0 && parent < n && parent != i ? made[parent].transform : holder;
                made[i].transform.SetParent(under, false);
            }
            for (int i = 0; i < n; i++)
                Setup(effect.systems[i], made[i], made, plane, component);

            return root;
        }

        void Setup(EffectSystem s, ParticleSystem ps, ParticleSystem[] all, Transform waterPlane, TerraForgeEffect component)
        {
            var main = ps.main;
            main.duration = Mathf.Max(0.05f, s.duration);
            main.loop = s.looping;
            main.playOnAwake = s.enabled && s.startOn == "Always";
            main.startLifetime = Range(s.startLifetime, 1f);
            main.startSpeed = Range(s.startSpeed, 0f);
            main.startSize = Range(s.startSize, 0.1f);
            if (s.rotation3d)
            {
                main.startRotation3D = true;
                var r = Range(s.startRotation, 0f);
                main.startRotationX = r;
                main.startRotationY = r;
                main.startRotationZ = r;
            }
            else
            {
                main.startRotation = Range(s.startRotation, 0f);
            }
            main.startColor = new ParticleSystem.MinMaxGradient(Colour(s.startColorA), Colour(s.startColorB));
            main.gravityModifier = s.gravityModifier;
            main.simulationSpace = s.worldSpace ? ParticleSystemSimulationSpace.World : ParticleSystemSimulationSpace.Local;
            main.scalingMode = ParticleSystemScalingMode.Hierarchy;
            main.maxParticles = Mathf.Max(1, s.maxParticles);
            if (!s.enabled)
                ps.gameObject.SetActive(false);

            var emission = ps.emission;
            emission.enabled = true;
            emission.rateOverTime = s.rateOverTime;
            emission.rateOverDistance = s.rateOverDistance;
            var bursts = new ParticleSystem.Burst[s.bursts.Length];
            for (int i = 0; i < bursts.Length; i++)
            {
                var b = s.bursts[i];
                bursts[i] = new ParticleSystem.Burst(b.time, (short)Mathf.Clamp(b.minCount, 0, short.MaxValue),
                    (short)Mathf.Clamp(b.maxCount, 0, short.MaxValue), Mathf.Max(0, b.cycleCount), Mathf.Max(0.01f, b.repeatInterval));
            }
            emission.SetBursts(bursts);

            var shape = ps.shape;
            shape.enabled = true;
            shape.shapeType = ShapeType(s.shapeType);
            shape.radius = Mathf.Max(0.0001f, s.radius);
            shape.radiusThickness = Mathf.Clamp01(s.radiusThickness);
            shape.angle = s.angle;
            shape.scale = Vec(s.boxSize, Vector3.one);
            shape.rotation = Vec(s.shapeRotation, Vector3.zero);

            if (s.drag > 0f)
            {
                var limit = ps.limitVelocityOverLifetime;
                limit.enabled = true;
                limit.limit = NoLimit;
                limit.dampen = 0f;
                limit.drag = s.drag;
                limit.multiplyDragByParticleSize = false;
                limit.multiplyDragByParticleVelocity = false;
            }

            if (s.noiseStrength > 0f)
            {
                var noise = ps.noise;
                noise.enabled = true;
                noise.strength = s.noiseStrength;
                noise.frequency = Mathf.Max(0.01f, s.noiseFrequency);
                noise.quality = ParticleSystemNoiseQuality.Medium;
            }

            if (s.orbitalY != 0f)
            {
                var velocity = ps.velocityOverLifetime;
                velocity.enabled = true;
                velocity.space = ParticleSystemSimulationSpace.Local;
                velocity.orbitalY = s.orbitalY;
            }

            if (s.windMultiplier != 0f || s.hasForceField)
            {
                var external = ps.externalForces;
                external.enabled = true;
                // One multiplier covers wind and the pull; with a pull only, it stays at 1.
                external.multiplier = s.windMultiplier != 0f ? s.windMultiplier : 1f;
                if (s.hasForceField)
                {
                    var field = new GameObject("Pull").AddComponent<ParticleSystemForceField>();
                    field.transform.SetParent(ps.transform, false);
                    field.transform.localPosition = Vec(s.forceFieldPosition, Vector3.zero);
                    field.shape = ParticleSystemForceFieldShape.Sphere;
                    field.startRange = 0f;
                    field.endRange = s.forceFieldRange;
                    field.gravity = s.forceFieldGravity;
                    field.gravityFocus = 0f;
                    // Only this emitter's own pull moves it, not every force field in the scene.
                    external.influenceFilter = ParticleSystemGameObjectFilter.List;
                    external.AddInfluence(field);
                    if (s.windMultiplier != 0f)
                        problems.Add($"{ps.name}: wind and the pull share one strength setting in Unity, so the pull is {s.windMultiplier:0.##} times as strong.");
                }
            }

            if (s.colorKeys.Length > 0)
            {
                var colour = ps.colorOverLifetime;
                colour.enabled = true;
                colour.color = Gradient(s.colorKeys);
            }

            if (s.sizeKeys.Length > 0)
            {
                var size = ps.sizeOverLifetime;
                size.enabled = true;
                size.size = new ParticleSystem.MinMaxCurve(1f, Curve(s.sizeKeys));
            }

            if (HasSpin(s.spinMinKeys) || HasSpin(s.spinMaxKeys))
            {
                var spin = ps.rotationOverLifetime;
                spin.enabled = true;
                var curve = new ParticleSystem.MinMaxCurve(1f, Curve(s.spinMinKeys), Curve(s.spinMaxKeys));
                if (s.rotation3d)
                {
                    spin.separateAxes = true;
                    spin.x = curve;
                    spin.y = curve;
                }
                spin.z = curve;
            }

            if (s.sheetEnabled && s.tilesX * s.tilesY > 1)
            {
                var sheet = ps.textureSheetAnimation;
                sheet.enabled = true;
                sheet.mode = ParticleSystemAnimationMode.Grid;
                sheet.numTilesX = Mathf.Max(1, s.tilesX);
                sheet.numTilesY = Mathf.Max(1, s.tilesY);
                sheet.animation = ParticleSystemAnimationType.WholeSheet;
                int frames = sheet.numTilesX * sheet.numTilesY;
                if (s.sheetCycles <= 0f)
                    sheet.frameOverTime = new ParticleSystem.MinMaxCurve(0f); // one picture for the whole life
                else
                    sheet.cycleCount = Mathf.Max(1, Mathf.RoundToInt(s.sheetCycles));
                if (s.randomStartFrame)
                    sheet.startFrame = new ParticleSystem.MinMaxCurve(0f, frames - 1);
            }

            if (s.collisionEnabled)
            {
                var collision = ps.collision;
                collision.enabled = true;
                collision.type = ParticleSystemCollisionType.Planes;
                collision.SetPlane(0, waterPlane);
                collision.bounce = s.collisionBounce;
                collision.dampen = 0f;
                collision.lifetimeLoss = Mathf.Clamp01(s.collisionLifetimeLoss);
                collision.radiusScale = 0.01f;
            }

            foreach (var sub in s.subEmitters)
            {
                if (sub.system < 0 || sub.system >= all.Length || all[sub.system] == ps)
                    continue;
                var subs = ps.subEmitters;
                subs.enabled = true;
                subs.AddSubEmitter(all[sub.system], SubType(sub.type), ParticleSystemSubEmitterProperties.InheritNothing,
                    Mathf.Clamp01(sub.probability));
                if (s.inheritVelocity > 0f)
                {
                    var inherit = all[sub.system].inheritVelocity;
                    inherit.enabled = true;
                    inherit.mode = ParticleSystemInheritVelocityMode.Initial;
                    inherit.curve = s.inheritVelocity;
                }
            }

            if (s.trailsEnabled)
            {
                var trails = ps.trails;
                trails.enabled = true;
                trails.mode = ParticleSystemTrailMode.PerParticle;
                trails.ratio = 1f;
                trails.lifetime = Mathf.Clamp01(s.trailRatio);
                trails.minVertexDistance = Mathf.Max(0.001f, s.trailMinVertexDistance);
                trails.worldSpace = s.worldSpace;
                trails.sizeAffectsWidth = false;
                trails.widthOverTrail = Mathf.Max(0.001f, s.trailWidth);
                trails.inheritParticleColor = true;
                if (s.trailKeys.Length > 0)
                    trails.colorOverTrail = Gradient(s.trailKeys);
            }

            var renderer = ps.GetComponent<ParticleSystemRenderer>();
            renderer.renderMode = RenderMode(s.renderMode);
            if (renderer.renderMode == ParticleSystemRenderMode.Stretch)
            {
                renderer.velocityScale = s.velocityScale;
                renderer.lengthScale = s.lengthScale;
            }
            if (renderer.renderMode == ParticleSystemRenderMode.Mesh)
            {
                var mesh = string.IsNullOrEmpty(s.mesh) ? null : loadMesh(s.mesh);
                if (mesh == null)
                    problems.Add($"{ps.name}: the shape {s.mesh} was not found, so it shows as squares.");
                renderer.renderMode = mesh != null ? ParticleSystemRenderMode.Mesh : ParticleSystemRenderMode.Billboard;
                renderer.mesh = mesh;
            }
            renderer.sharedMaterial = MaterialFor(s, ps.name, renderer.renderMode == ParticleSystemRenderMode.Mesh);
            if (s.trailsEnabled)
                renderer.trailMaterial = PlainMaterial($"{ps.name} trail", null, s.blend, false);

            if (s.startOn == "TouchWater")
                component.touchWaterSystems.Add(ps);
            if (s.rippleStrength > 0f)
                component.rippleSources.Add(new TerraForgeEffect.RippleSource
                {
                    system = ps,
                    strength = s.rippleStrength,
                    radius = s.rippleRadius,
                });
        }

        Material MaterialFor(EffectSystem s, string emitter, bool mesh)
        {
            if (!string.IsNullOrEmpty(s.material))
            {
                var named = findMaterial(s.material);
                if (named != null)
                    return named;
                problems.Add($"{emitter}: no Unity material named \"{s.material}\" was found, so it uses the plain look. Import the material from TerraForge's Materials mode, then build again.");
            }
            Texture2D picture = null;
            if (!string.IsNullOrEmpty(s.texture))
            {
                picture = loadTexture(s.texture);
                if (picture == null)
                    problems.Add($"{emitter}: the picture {s.texture} was not found.");
            }
            return PlainMaterial(emitter, picture, s.blend, mesh);
        }

        /// <summary>A URP particle material: see-through (or solid shapes), soft or glowing.</summary>
        Material PlainMaterial(string name, Texture2D picture, string blend, bool solidShape)
        {
            bool glow = blend == "Additive";
            bool solid = solidShape && !glow;
            var shader = Shader.Find(solid ? "Universal Render Pipeline/Particles/Simple Lit" : "Universal Render Pipeline/Particles/Unlit")
                ?? Shader.Find("Universal Render Pipeline/Particles/Unlit");
            if (shader == null)
            {
                problems.Add("The URP particle shaders were not found. Is the Universal Render Pipeline installed?");
                shader = Shader.Find("Sprites/Default");
            }
            var m = new Material(shader) { name = name };
            if (picture != null)
            {
                m.SetTexture("_BaseMap", picture);
                m.mainTexture = picture;
            }
            if (solid)
            {
                m.SetFloat("_Surface", 0f);
                m.SetOverrideTag("RenderType", "Opaque");
                m.renderQueue = (int)RenderQueue.Geometry;
            }
            else
            {
                // URP's own values: _Surface 1 = Transparent; _Blend 0 = Alpha, 2 = Additive.
                m.SetFloat("_Surface", 1f);
                m.SetFloat("_Blend", glow ? 2f : 0f);
                m.SetFloat("_SrcBlend", (float)BlendMode.SrcAlpha);
                m.SetFloat("_DstBlend", (float)(glow ? BlendMode.One : BlendMode.OneMinusSrcAlpha));
                m.SetFloat("_ZWrite", 0f);
                m.EnableKeyword("_SURFACE_TYPE_TRANSPARENT");
                m.SetOverrideTag("RenderType", "Transparent");
                m.renderQueue = (int)RenderQueue.Transparent;
            }
            madeMaterials.Add(m);
            return m;
        }

        static ParticleSystem.MinMaxCurve Range(float[] v, float fallback)
        {
            if (v == null || v.Length == 0)
                return new ParticleSystem.MinMaxCurve(fallback);
            float a = v[0], b = v.Length > 1 ? v[1] : v[0];
            return Mathf.Approximately(a, b) ? new ParticleSystem.MinMaxCurve(a) : new ParticleSystem.MinMaxCurve(Mathf.Min(a, b), Mathf.Max(a, b));
        }

        static Color Colour(float[] c) =>
            c != null && c.Length >= 4 ? new Color(c[0], c[1], c[2], c[3]) : Color.white;

        static Vector3 Vec(float[] v, Vector3 fallback) =>
            v != null && v.Length >= 3 ? new Vector3(v[0], v[1], v[2]) : fallback;

        // Unity gradients take at most eight colour keys and eight alpha keys.
        static Gradient Gradient(EffectColorKey[] keys)
        {
            int count = Mathf.Min(keys.Length, 8);
            var colours = new GradientColorKey[count];
            var alphas = new GradientAlphaKey[count];
            for (int i = 0; i < count; i++)
            {
                Color c = Colour(keys[i].color);
                colours[i] = new GradientColorKey(new Color(c.r, c.g, c.b), keys[i].time);
                alphas[i] = new GradientAlphaKey(c.a, keys[i].time);
            }
            var g = new Gradient();
            g.SetKeys(colours, alphas);
            return g;
        }

        static AnimationCurve Curve(EffectCurveKey[] keys)
        {
            if (keys == null || keys.Length == 0)
                return AnimationCurve.Constant(0f, 1f, 0f);
            var frames = new Keyframe[keys.Length];
            for (int i = 0; i < keys.Length; i++)
                frames[i] = new Keyframe(keys[i].time, keys[i].value, keys[i].inTangent, keys[i].outTangent);
            return new AnimationCurve(frames);
        }

        static bool HasSpin(EffectCurveKey[] keys)
        {
            foreach (var k in keys)
                if (k.value != 0f)
                    return true;
            return false;
        }

        static ParticleSystemShapeType ShapeType(string name) => name switch
        {
            "Hemisphere" => ParticleSystemShapeType.Hemisphere,
            "Cone" => ParticleSystemShapeType.Cone,
            "Box" => ParticleSystemShapeType.Box,
            "Circle" => ParticleSystemShapeType.Circle,
            "SingleSidedEdge" => ParticleSystemShapeType.SingleSidedEdge,
            _ => ParticleSystemShapeType.Sphere,
        };

        static ParticleSystemRenderMode RenderMode(string name) => name switch
        {
            "HorizontalBillboard" => ParticleSystemRenderMode.HorizontalBillboard,
            "Stretch" => ParticleSystemRenderMode.Stretch,
            "Mesh" => ParticleSystemRenderMode.Mesh,
            _ => ParticleSystemRenderMode.Billboard,
        };

        static ParticleSystemSubEmitterType SubType(string name) => name switch
        {
            "Death" => ParticleSystemSubEmitterType.Death,
            "Collision" => ParticleSystemSubEmitterType.Collision,
            _ => ParticleSystemSubEmitterType.Birth,
        };
    }
}
