using System;
using System.Collections.Generic;
using UnityEngine;

namespace TerraForge.EditorTools
{
    /// <summary>What a stroke or a layer changes, like TerraForge's paint channels.</summary>
    [Flags]
    public enum PaintChannels
    {
        None = 0,
        BaseColour = 1,
        Roughness = 2,
        Metal = 4,
        Height = 8,
        Glow = 16,
        Colour = BaseColour | Roughness | Metal,
        All = BaseColour | Roughness | Metal | Height | Glow,
    }

    /// <summary>How a layer mixes with the layers under it.</summary>
    public enum PaintBlend { Normal, Multiply, Screen, Overlay }

    /// <summary>What a layer's mask starts from, before any painting on the mask.</summary>
    public enum PaintMaskBase { ShowAll, HideAll, WornEdges, DirtInGaps, Shadowed, FacingUp, FromTheBottom }

    /// <summary>The brush tools of TerraForge's Paint texture tool that Unity has.</summary>
    public enum ModelBrushTool { Paint, Erase, Project }

    /// <summary>The values a brush or a fill puts down. Colours are as the colour picker shows them.</summary>
    [Serializable]
    public struct PaintValues
    {
        public Color baseColour;
        public float roughness;
        public float metal;
        public float height;
        public Color glow;

        public static PaintValues Default => new PaintValues
        {
            baseColour = Lin(0.8f, 0.2f, 0.15f),
            roughness = 0.5f,
            metal = 0f,
            height = 0.5f,
            glow = Color.black,
        };

        /// <summary>A colour given in TerraForge's linear values, as the colour picker shows it.</summary>
        public static Color Lin(float r, float g, float b) => new Color(r, g, b, 1f).gamma;

        public static PaintValues Surface(Color c, float roughness, float metal)
        {
            var v = Default;
            v.baseColour = c;
            v.roughness = roughness;
            v.metal = metal;
            return v;
        }
    }

    /// <summary>Everything about a layer except its pictures. Saved as JSON beside the pictures.</summary>
    [Serializable]
    public class PaintLayerSettings
    {
        public string name = "Paint";
        public bool shown = true;
        public float opacity = 1f;
        public PaintBlend blend = PaintBlend.Normal;
        public bool fill;
        public int channels = (int)PaintChannels.All;
        public PaintValues values = PaintValues.Default;
        /// <summary>A texture preset for a fill (TexturePreset), or -1 for a plain colour or a picture.</summary>
        public int fillPreset = -1;
        /// <summary>A picture in the project for a fill, by asset path.</summary>
        public string fillPicture = "";
        public float repeat = 1f;
        public bool hasMask;
        public PaintMaskBase mask = PaintMaskBase.ShowAll;
        public float amount = 0.5f;
        public float softness = 0.3f;
        public float breakup = 0.3f;
        public float breakupSize = 0.25f;
        public int seed = 1;
        public bool invert;

        public PaintLayerSettings Clone() => (PaintLayerSettings)MemberwiseClone();

        public bool Changes(PaintChannels c) => (channels & (int)c) != 0;
    }

    /// <summary>
    /// One layer: its settings, and for a paint layer what was painted on each channel (value and
    /// how much it covers). A mask that was painted on has its own picture. Pictures are laid out
    /// like the model's textures, bottom row first.
    /// </summary>
    public class PaintLayer
    {
        public PaintLayerSettings s = new PaintLayerSettings();
        /// <summary>Base colour and how much of it covers (alpha).</summary>
        public Color32[] colour;
        /// <summary>Roughness, metal and height values.</summary>
        public Color32[] surface;
        /// <summary>How much roughness, metal and height cover.</summary>
        public Color32[] cover;
        /// <summary>Glow colour and how much of it covers (alpha).</summary>
        public Color32[] glow;
        /// <summary>Painting on the mask: white shows, black hides (red), and how much the painting overrides the mask's base (alpha).</summary>
        public Color32[] maskPaint;

        /// <summary>The mask's base for every texel, worked out when its settings change.</summary>
        public float[] maskBase;
        public bool maskDirty = true;

        /// <summary>The fill picture's pixels, read once.</summary>
        public Color32[] fillPixels;
        public int fillW, fillH;
        public string fillKey;

        public void MakePaint(int count)
        {
            colour = new Color32[count];
            surface = new Color32[count];
            cover = new Color32[count];
            glow = new Color32[count];
        }
    }

    /// <summary>A ready-made brush: TerraForge's brush presets (tf_paint presets).</summary>
    public struct PaintBrushPreset
    {
        public string name, help;
        public float hardness, flow, spacing;
        public PaintChannels channels;
        public PaintValues? values;
    }

    /// <summary>A ready-made stack of layers that reacts to the model's shape: TerraForge's smart materials.</summary>
    public struct PaintSmartMaterial
    {
        public string name, help;
        public List<PaintLayerSettings> layers;
    }

    public static class PaintPresets
    {
        public static readonly Color Ink = PaintValues.Lin(0.012f, 0.014f, 0.043f);
        public static readonly Color Paper = PaintValues.Lin(1f, 0.922f, 0.776f);
        public static readonly Color Card = PaintValues.Lin(0.947f, 0.776f, 0.545f);

        public static string Label(PaintChannels c)
        {
            switch (c)
            {
                case PaintChannels.BaseColour: return "Base colour";
                case PaintChannels.Roughness: return "Roughness";
                case PaintChannels.Metal: return "Metal";
                case PaintChannels.Height: return "Height";
                case PaintChannels.Glow: return "Glow";
                default: return c.ToString();
            }
        }

        public static string Help(PaintChannels c)
        {
            switch (c)
            {
                case PaintChannels.BaseColour: return "The colour of the surface with no light or shadow on it.";
                case PaintChannels.Roughness: return "How rough the surface is: 0 is a sharp mirror shine, 1 is fully matte.";
                case PaintChannels.Metal: return "Whether the surface is bare metal (1) or not (0).";
                case PaintChannels.Height: return "Small bumps and dents. 0.5 leaves the surface flat. Unity reads it through the normal map.";
                case PaintChannels.Glow: return "Light the surface gives off by itself (emission).";
                default: return "";
            }
        }

        public static readonly PaintChannels[] Channels =
            { PaintChannels.BaseColour, PaintChannels.Roughness, PaintChannels.Metal, PaintChannels.Height, PaintChannels.Glow };

        public static string Label(PaintBlend b) => b.ToString();

        public static string Help(PaintBlend b)
        {
            switch (b)
            {
                case PaintBlend.Multiply: return "Darkens what is under it, like grime.";
                case PaintBlend.Screen: return "Lightens what is under it, like dust or a highlight.";
                case PaintBlend.Overlay: return "Adds contrast: darkens the dark parts and lightens the light parts.";
                default: return "Covers what is under it.";
            }
        }

        public static string Label(PaintMaskBase m)
        {
            switch (m)
            {
                case PaintMaskBase.ShowAll: return "Show all";
                case PaintMaskBase.HideAll: return "Hide all";
                case PaintMaskBase.WornEdges: return "Worn edges";
                case PaintMaskBase.DirtInGaps: return "Dirt in gaps";
                case PaintMaskBase.Shadowed: return "Shadowed";
                case PaintMaskBase.FacingUp: return "Facing up";
                default: return "From the bottom";
            }
        }

        public static string Help(PaintMaskBase m)
        {
            switch (m)
            {
                case PaintMaskBase.ShowAll: return "Shows the whole layer. Paint on the mask with Shift to hide parts.";
                case PaintMaskBase.HideAll: return "Hides the whole layer. Paint on the mask to show parts.";
                case PaintMaskBase.WornEdges: return "Sharp outside edges and bumps, where paint wears off first.";
                case PaintMaskBase.DirtInGaps: return "Inside corners, gaps and creases, where dirt gathers.";
                case PaintMaskBase.Shadowed: return "Places light hardly reaches (ambient occlusion).";
                case PaintMaskBase.FacingUp: return "Surfaces facing the sky, where dust, moss or snow settles.";
                default: return "From the bottom of the model up, like splashed mud or a water line.";
            }
        }

        public static bool IsSmart(PaintMaskBase m) => m != PaintMaskBase.ShowAll && m != PaintMaskBase.HideAll;

        public static string Label(ModelBrushTool t)
        {
            switch (t)
            {
                case ModelBrushTool.Erase: return "Erase";
                case ModelBrushTool.Project: return "Project a picture";
                default: return "Paint";
            }
        }

        public static string Help(ModelBrushTool t)
        {
            switch (t)
            {
                case ModelBrushTool.Erase: return "Takes paint away from the chosen layer, so the layers under it show again.";
                case ModelBrushTool.Project: return "Lay a picture onto the model as you see it in the Scene view, like a decal or a photo. Place it, then press Project.";
                default: return "Paints the ticked channels with the brush values.";
            }
        }

        public static List<PaintBrushPreset> Brushes()
        {
            var surfaceValues = PaintValues.Default;
            surfaceValues.baseColour = Ink;
            surfaceValues.roughness = 0.9f;
            var raise = PaintValues.Default;
            raise.height = 1f;
            var carve = PaintValues.Default;
            carve.height = 0f;
            var glow = PaintValues.Default;
            glow.glow = PaintValues.Lin(1f, 0.6f, 0.2f);
            return new List<PaintBrushPreset>
            {
                new PaintBrushPreset { name = "Soft round", help = "A soft-edged brush for colour and shading.", hardness = 0.2f, flow = 0.5f, spacing = 0.2f, channels = PaintChannels.Colour },
                new PaintBrushPreset { name = "Hard round", help = "A crisp brush for clean shapes and decals.", hardness = 0.9f, flow = 1f, spacing = 0.15f, channels = PaintChannels.Colour },
                new PaintBrushPreset { name = "Ink pen", help = "Thin dark lines for the ink-on-paper look.", hardness = 0.85f, flow = 1f, spacing = 0.1f, channels = PaintChannels.BaseColour | PaintChannels.Roughness, values = surfaceValues },
                new PaintBrushPreset { name = "Dry brush", help = "Light, patchy colour for wear and highlights.", hardness = 0.4f, flow = 0.15f, spacing = 0.35f, channels = PaintChannels.BaseColour },
                new PaintBrushPreset { name = "Raise", help = "Paints bumps that catch the light (height only).", hardness = 0.3f, flow = 0.4f, spacing = 0.2f, channels = PaintChannels.Height, values = raise },
                new PaintBrushPreset { name = "Carve", help = "Paints dents and scratches (height only).", hardness = 0.6f, flow = 0.6f, spacing = 0.15f, channels = PaintChannels.Height, values = carve },
                new PaintBrushPreset { name = "Glow", help = "Paints light that shines by itself (emission).", hardness = 0.5f, flow = 0.8f, spacing = 0.2f, channels = PaintChannels.Glow, values = glow },
            };
        }

        public static PaintLayerSettings Fill(string name, Color c, float roughness, float metal)
        {
            return new PaintLayerSettings
            {
                name = name,
                fill = true,
                channels = (int)PaintChannels.Colour,
                values = PaintValues.Surface(c, roughness, metal),
            };
        }

        static PaintLayerSettings Smart(PaintLayerSettings s, PaintMaskBase kind, float amount, float softness, float breakup, bool invert = false, PaintBlend blend = PaintBlend.Normal)
        {
            s.hasMask = true;
            s.mask = kind;
            s.amount = amount;
            s.softness = softness;
            s.breakup = breakup;
            s.invert = invert;
            s.blend = blend;
            return s;
        }

        static PaintLayerSettings PaintOnly(string name) => new PaintLayerSettings { name = name };

        public static List<PaintSmartMaterial> SmartMaterials()
        {
            var stone = Fill("Stone", PaintValues.Lin(0.4f, 0.38f, 0.35f), 0.85f, 0f);
            stone.fillPreset = (int)TexturePreset.Stone;
            stone.repeat = 2f;
            stone.values.baseColour = Color.white;
            return new List<PaintSmartMaterial>
            {
                new PaintSmartMaterial { name = "Ink on paper", help = "Cream paper with card-coloured shading in the hollows and dark ink on the edges.", layers = new List<PaintLayerSettings>
                {
                    Fill("Paper", Paper, 0.92f, 0f),
                    Smart(Fill("Card shading", Card, 0.9f, 0f), PaintMaskBase.Shadowed, 0.45f, 0.5f, 0.2f),
                    Smart(Fill("Ink edges", Ink, 0.85f, 0f), PaintMaskBase.WornEdges, 0.35f, 0.15f, 0.25f),
                    PaintOnly("Ink lines"),
                } },
                new PaintSmartMaterial { name = "Worn paint on metal", help = "Painted metal with bare steel showing on the edges.", layers = new List<PaintLayerSettings>
                {
                    Fill("Steel", PaintValues.Lin(0.56f, 0.57f, 0.58f), 0.35f, 1f),
                    Smart(Fill("Paint", PaintValues.Lin(0.35f, 0.05f, 0.04f), 0.55f, 0f), PaintMaskBase.WornEdges, 0.4f, 0.2f, 0.5f, invert: true),
                    PaintOnly("Paint touch-ups"),
                } },
                new PaintSmartMaterial { name = "Rusty iron", help = "Dark iron with rust gathering in gaps and underneath.", layers = new List<PaintLayerSettings>
                {
                    Fill("Iron", PaintValues.Lin(0.22f, 0.21f, 0.2f), 0.5f, 1f),
                    Smart(Fill("Rust", PaintValues.Lin(0.3f, 0.09f, 0.03f), 0.9f, 0f), PaintMaskBase.DirtInGaps, 0.55f, 0.4f, 0.6f),
                    Smart(Fill("Rust from below", PaintValues.Lin(0.25f, 0.07f, 0.02f), 0.95f, 0f), PaintMaskBase.FromTheBottom, 0.35f, 0.5f, 0.5f),
                } },
                new PaintSmartMaterial { name = "Dusty stone", help = "Stone from the texture maker with dust on top and dirt in the cracks.", layers = new List<PaintLayerSettings>
                {
                    stone,
                    Smart(Fill("Dirt", PaintValues.Lin(0.35f, 0.3f, 0.25f), 0.95f, 0f), PaintMaskBase.DirtInGaps, 0.5f, 0.4f, 0.4f, blend: PaintBlend.Multiply),
                    Smart(Fill("Dust", PaintValues.Lin(0.62f, 0.58f, 0.5f), 1f, 0f), PaintMaskBase.FacingUp, 0.3f, 0.5f, 0.5f),
                } },
                new PaintSmartMaterial { name = "Mossy rock", help = "Grey rock with moss growing on the tops.", layers = new List<PaintLayerSettings>
                {
                    Fill("Rock", PaintValues.Lin(0.3f, 0.3f, 0.29f), 0.85f, 0f),
                    Smart(Fill("Moss", PaintValues.Lin(0.11f, 0.2f, 0.04f), 0.95f, 0f), PaintMaskBase.FacingUp, 0.45f, 0.4f, 0.7f),
                } },
                new PaintSmartMaterial { name = "Old wood", help = "Brown wood, darker in the gaps and paler on worn edges.", layers = new List<PaintLayerSettings>
                {
                    Fill("Wood", PaintValues.Lin(0.25f, 0.13f, 0.06f), 0.75f, 0f),
                    Smart(Fill("Grime", PaintValues.Lin(0.5f, 0.42f, 0.35f), 0.9f, 0f), PaintMaskBase.DirtInGaps, 0.5f, 0.4f, 0.3f, blend: PaintBlend.Multiply),
                    Smart(Fill("Worn edges", PaintValues.Lin(0.45f, 0.3f, 0.18f), 0.7f, 0f), PaintMaskBase.WornEdges, 0.35f, 0.2f, 0.4f),
                } },
            };
        }
    }
}
