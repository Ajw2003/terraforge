using System;
using System.Collections.Generic;
using System.Reflection;
using UnityEngine;

namespace TerraForge
{
    /// <summary>
    /// Sits on the root of an effect built from a TerraForge export. It starts the "each time it
    /// touches water" systems when its object dips below <see cref="waterHeight"/>, keeps the water
    /// plane for collisions at that height, asks the water for ripples, and holds the effect still
    /// when Reduce motion is wanted.
    /// </summary>
    [DisallowMultipleComponent]
    public class TerraForgeEffect : MonoBehaviour
    {
        [Tooltip("World height of the water surface. Particles that notice water hit a plane here.")]
        public float waterHeight;

        [Tooltip("The object whose dips into the water start the splash systems. Empty = this object.")]
        public Transform carrier;

        [Tooltip("Reduce motion: show one still moment instead of moving particles.")]
        public bool holdStill;

        [Tooltip("The moment, in seconds, shown while Hold still is on.")]
        public float stillMoment = 0.5f;

        [Tooltip("Systems that start each time the effect touches water. Filled in when the effect is built.")]
        public List<ParticleSystem> touchWaterSystems = new List<ParticleSystem>();

        [Tooltip("Systems whose particles ask for a ripple where they reach the water, with strength and size.")]
        public List<RippleSource> rippleSources = new List<RippleSource>();

        [Tooltip("The collision plane, moved to Water height. Filled in when the effect is built.")]
        public Transform waterPlane;

        /// <summary>
        /// Raised for each ripple the effect asks for: world position, radius (metres), strength.
        /// The TerraForge water (TerraForgeRipples) is called as well when it is in the project.
        /// </summary>
        public static event Action<Vector3, float, float> RippleRequested;

        [Serializable]
        public class RippleSource
        {
            public ParticleSystem system;
            public float strength = 1f;
            public float radius = 0.5f;
            [NonSerialized] public Dictionary<uint, float> lastHeights;
        }

        float lastCarrierY = float.NaN;
        ParticleSystem.Particle[] buffer = new ParticleSystem.Particle[0];
        readonly Dictionary<uint, float> seen = new Dictionary<uint, float>();

        Transform Carrier => carrier != null ? carrier : transform;

        void OnEnable()
        {
            lastCarrierY = float.NaN;
            PlaceWaterPlane();
            if (holdStill)
                ShowStill();
        }

        void LateUpdate()
        {
            PlaceWaterPlane();
            if (holdStill)
                return;

            float y = Carrier.position.y;
            if (!float.IsNaN(lastCarrierY) && lastCarrierY > waterHeight && y <= waterHeight)
            {
                Vector3 at = Carrier.position;
                at.y = waterHeight;
                TouchedWater(at);
            }
            lastCarrierY = y;

            foreach (var source in rippleSources)
                WatchForRipples(source);
        }

        /// <summary>Start every splash system at <paramref name="worldPoint"/>. Call it yourself for a touch the component cannot see.</summary>
        public void TouchedWater(Vector3 worldPoint)
        {
            foreach (var ps in touchWaterSystems)
            {
                if (ps == null)
                    continue;
                ps.transform.position = worldPoint;
                ps.Stop(true, ParticleSystemStopBehavior.StopEmitting);
                ps.Play(true);
            }
        }

        /// <summary>Show one still moment of every system (used for Reduce motion).</summary>
        public void ShowStill()
        {
            foreach (var ps in GetComponentsInChildren<ParticleSystem>())
                if (ps.transform.parent == null || ps.transform.parent.GetComponent<ParticleSystem>() == null)
                    ps.Simulate(stillMoment, true, true);
        }

        /// <summary>Ask for a ripple: tells listeners and the TerraForge water if it is there.</summary>
        public static void RequestRipple(Vector3 worldPoint, float radius, float strength)
        {
            RippleRequested?.Invoke(worldPoint, radius, strength);
            WaterAddImpact(worldPoint, strength);
        }

        void PlaceWaterPlane()
        {
            if (waterPlane == null)
                return;
            Vector3 p = waterPlane.position;
            p.y = waterHeight;
            waterPlane.SetPositionAndRotation(p, Quaternion.identity);
        }

        // A particle that was above the water last frame and is at or below it now asks for a ripple.
        void WatchForRipples(RippleSource source)
        {
            var ps = source.system;
            if (ps == null || source.strength <= 0f)
                return;
            int max = ps.main.maxParticles;
            if (buffer.Length < max)
                buffer = new ParticleSystem.Particle[max];
            int count = ps.GetParticles(buffer);
            bool local = ps.main.simulationSpace == ParticleSystemSimulationSpace.Local;
            var lastHeights = source.lastHeights ??= new Dictionary<uint, float>();
            seen.Clear();
            for (int i = 0; i < count; i++)
            {
                Vector3 at = local ? ps.transform.TransformPoint(buffer[i].position) : buffer[i].position;
                uint seed = buffer[i].randomSeed;
                seen[seed] = at.y;
                if (lastHeights.TryGetValue(seed, out float before) && before > waterHeight && at.y <= waterHeight)
                {
                    at.y = waterHeight;
                    RequestRipple(at, source.radius, source.strength);
                }
            }
            lastHeights.Clear();
            foreach (var kv in seen)
                lastHeights[kv.Key] = kv.Value;
        }

        // The water package (TerraForgeRipples) comes in its own branch, so it is found by name
        // rather than referenced: the effect builds and runs with or without it.
        static MethodInfo addImpact;
        static bool lookedForWater;

        static void WaterAddImpact(Vector3 worldPoint, float strength)
        {
            if (!lookedForWater)
            {
                lookedForWater = true;
                foreach (var assembly in AppDomain.CurrentDomain.GetAssemblies())
                {
                    var type = assembly.GetType("TerraForge.TerraForgeRipples");
                    if (type == null)
                        continue;
                    addImpact = type.GetMethod("AddImpact", BindingFlags.Public | BindingFlags.Static, null,
                        new[] { typeof(Vector3), typeof(float), typeof(float) }, null);
                    break;
                }
            }
            addImpact?.Invoke(null, new object[] { worldPoint, strength, 0f });
        }
    }
}
