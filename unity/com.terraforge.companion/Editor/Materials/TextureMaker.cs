using UnityEngine;

namespace TerraForge.EditorTools
{
    /// <summary>The ready-made textures of TerraForge's texture presets (tf_texture presets).</summary>
    public enum TexturePreset { Stone, Wood, Grass, Sand, PaintedPaper, Bricks, Blank }

    /// <summary>
    /// Paints TerraForge's preset textures as small pictures that repeat without seams, so a new
    /// material looks like stone, wood or grass straight away. In the app these are node graphs;
    /// here they are the finished picture, which Unity's Lit shader can use as it is.
    /// </summary>
    public static class TextureMaker
    {
        public static string Label(TexturePreset p) => p == TexturePreset.PaintedPaper ? "Painted paper" : p.ToString();

        public static string Help(TexturePreset p)
        {
            switch (p)
            {
                case TexturePreset.Stone: return "Rounded cobblestones with dirt between them.";
                case TexturePreset.Wood: return "Wooden floor boards with grain.";
                case TexturePreset.Grass: return "Short grass seen from above, with lighter and darker patches.";
                case TexturePreset.Sand: return "Fine sand with wind ripples.";
                case TexturePreset.PaintedPaper: return "Warm paper with fibres and soft watercolour blotches, for an ink-on-paper look.";
                case TexturePreset.Bricks: return "Red bricks in mortar.";
                default: return "A plain colour, to build from nothing.";
            }
        }

        /// <summary>How rough the surface is (1 = fully matte), as the preset's material starts.</summary>
        public static float Roughness(TexturePreset p)
        {
            switch (p)
            {
                case TexturePreset.Wood: return 0.65f;
                case TexturePreset.Stone: return 0.8f;
                case TexturePreset.Blank: return 0.5f;
                default: return 0.9f;
            }
        }

        static uint Hash(int x, int y, uint seed)
        {
            unchecked
            {
                uint h = (uint)x * 0x27d4eb2du ^ (uint)y * 0x165667b1u ^ seed * 0x9e3779b9u;
                h ^= h >> 15; h *= 0x85ebca6bu; h ^= h >> 13; h *= 0xc2b2ae35u; h ^= h >> 16;
                return h;
            }
        }

        static float Rand(int x, int y, uint seed) => (Hash(x, y, seed) & 0xffffff) / (float)0xffffff;

        static int Wrap(int v, int p) => ((v % p) + p) % p;

        /// <summary>Smooth noise that repeats every <paramref name="period"/> cells across the picture.</summary>
        static float Noise(float u, float v, int period, uint seed)
        {
            float x = u * period, y = v * period;
            int ix = Mathf.FloorToInt(x), iy = Mathf.FloorToInt(y);
            float fx = x - ix, fy = y - iy;
            fx = fx * fx * (3f - 2f * fx); fy = fy * fy * (3f - 2f * fy);
            float a = Rand(Wrap(ix, period), Wrap(iy, period), seed), b = Rand(Wrap(ix + 1, period), Wrap(iy, period), seed);
            float c = Rand(Wrap(ix, period), Wrap(iy + 1, period), seed), d = Rand(Wrap(ix + 1, period), Wrap(iy + 1, period), seed);
            return Mathf.Lerp(Mathf.Lerp(a, b, fx), Mathf.Lerp(c, d, fx), fy);
        }

        static float Fbm(float u, float v, int period, int octaves, uint seed)
        {
            float sum = 0f, amp = 0.5f, total = 0f;
            for (int o = 0; o < octaves; o++)
            {
                sum += Noise(u, v, period << o, seed + (uint)o * 101u) * amp;
                total += amp;
                amp *= 0.5f;
            }
            return sum / total;
        }

        static Color Hex(string hex) => ColorUtility.TryParseHtmlString("#" + hex, out var c) ? c : Color.magenta;

        /// <summary>The preset as a square picture of <paramref name="size"/> pixels, in sRGB colours. Null for Blank.</summary>
        public static Texture2D Make(TexturePreset preset, int size = 512, uint seed = 7)
        {
            if (preset == TexturePreset.Blank) return null;
            var tex = new Texture2D(size, size, TextureFormat.RGBA32, true) { wrapMode = TextureWrapMode.Repeat, name = Label(preset) };
            var px = new Color32[size * size];
            for (int y = 0; y < size; y++)
                for (int x = 0; x < size; x++)
                {
                    float u = (x + 0.5f) / size, v = (y + 0.5f) / size;
                    Color c;
                    switch (preset)
                    {
                        case TexturePreset.Stone: c = Stone(u, v, seed); break;
                        case TexturePreset.Wood: c = Wood(u, v, seed); break;
                        case TexturePreset.Grass: c = Grass(u, v, seed); break;
                        case TexturePreset.Sand: c = Sand(u, v, seed); break;
                        case TexturePreset.PaintedPaper: c = Paper(u, v, seed); break;
                        default: c = Bricks(u, v, seed); break;
                    }
                    c.a = 1f;
                    px[y * size + x] = c;
                }
            tex.SetPixels32(px);
            tex.Apply(true);
            return tex;
        }

        static Color Stone(float u, float v, uint seed)
        {
            const int cells = 6;
            float x = u * cells, y = v * cells;
            int ix = Mathf.FloorToInt(x), iy = Mathf.FloorToInt(y);
            float f1 = 9f, f2 = 9f;
            int best = 0;
            for (int dy = -1; dy <= 1; dy++)
                for (int dx = -1; dx <= 1; dx++)
                {
                    int cx = ix + dx, cy = iy + dy;
                    int wx = Wrap(cx, cells), wy = Wrap(cy, cells);
                    float px = cx + 0.15f + 0.7f * Rand(wx, wy, seed), py = cy + 0.15f + 0.7f * Rand(wx, wy, seed + 1);
                    float d = Mathf.Sqrt((px - x) * (px - x) + (py - y) * (py - y));
                    if (d < f1) { f2 = f1; f1 = d; best = wy * cells + wx; }
                    else if (d < f2) f2 = d;
                }
            float edge = Mathf.SmoothStep(0f, 1f, Mathf.InverseLerp(0.02f, 0.14f, f2 - f1));
            float tone = Rand(best, 3, seed);
            float grain = Fbm(u, v, 16, 3, seed + 9);
            Color stone = Color.Lerp(Hex("8d8a84"), Hex("b2aea5"), tone) * (0.85f + 0.3f * grain);
            float dome = 1f - Mathf.Clamp01(f1 * 1.3f) * 0.25f;
            Color dirt = Color.Lerp(Hex("4a3f33"), Hex("6b5a46"), Fbm(u, v, 24, 2, seed + 5));
            return Color.Lerp(dirt, stone * dome, edge);
        }

        static Color Wood(float u, float v, uint seed)
        {
            const int boards = 4;
            float x = u * boards;
            int board = Mathf.FloorToInt(x);
            float across = x - board;
            float shift = Rand(board, 0, seed);
            float along = v + shift;
            float wobble = Fbm(across / boards, along, 4, 3, seed + (uint)board) * 6f;
            float grain = 0.5f + 0.5f * Mathf.Sin((across * 9f + wobble) * Mathf.PI * 2f);
            float fine = Fbm(across / boards, along, 64, 2, seed + 3);
            Color light = Color.Lerp(Hex("a87a4d"), Hex("b98b5a"), Rand(board, 1, seed));
            Color dark = Hex("7a5130");
            Color c = Color.Lerp(dark, light, 0.55f + 0.35f * grain) * (0.9f + 0.2f * fine);
            float seam = Mathf.Min(across, 1f - across);
            c *= Mathf.Lerp(0.45f, 1f, Mathf.SmoothStep(0f, 1f, Mathf.InverseLerp(0f, 0.03f, seam)));
            // Board ends: one short gap along each board.
            float end = Mathf.Repeat(along, 1f);
            c *= Mathf.Lerp(0.5f, 1f, Mathf.SmoothStep(0f, 1f, Mathf.InverseLerp(0f, 0.012f, Mathf.Min(end, 1f - end))));
            return c;
        }

        static Color Grass(float u, float v, uint seed)
        {
            float patches = Fbm(u, v, 3, 3, seed);
            float blades = Fbm(u, v, 96, 2, seed + 7);
            Color c = Color.Lerp(Hex("4f7a36"), Hex("7ea24a"), patches);
            return c * (0.75f + 0.45f * blades);
        }

        static Color Sand(float u, float v, uint seed)
        {
            float warp = Fbm(u, v, 4, 3, seed) * 2.5f;
            float ripple = 0.5f + 0.5f * Mathf.Sin((v * 12f + warp) * Mathf.PI * 2f);
            float speck = Rand(Mathf.FloorToInt(u * 512f), Mathf.FloorToInt(v * 512f), seed + 3);
            Color c = Color.Lerp(Hex("c9b07e"), Hex("e0cc9c"), ripple * 0.7f + Fbm(u, v, 8, 2, seed + 1) * 0.3f);
            return c * (0.94f + 0.12f * speck);
        }

        static Color Paper(float u, float v, uint seed)
        {
            float blotch = Fbm(u, v, 3, 4, seed);
            float fibre = Fbm(u * 0.25f, v, 64, 2, seed + 4);
            Color c = Color.Lerp(Hex("efe6d2"), Hex("e3d4b4"), Mathf.SmoothStep(0f, 1f, Mathf.InverseLerp(0.35f, 0.75f, blotch)));
            return c * (0.96f + 0.06f * fibre);
        }

        static Color Bricks(float u, float v, uint seed)
        {
            const int rows = 8, perRow = 4;
            float y = v * rows;
            int row = Mathf.FloorToInt(y);
            float x = u * perRow + (row % 2 == 0 ? 0f : 0.5f);
            int col = Mathf.FloorToInt(x);
            float fx = x - col, fy = y - row;
            float mortarW = 0.06f;
            float m = Mathf.Min(Mathf.Min(fx, 1f - fx) * 2f, Mathf.Min(fy, 1f - fy));
            float brick = Mathf.SmoothStep(0f, 1f, Mathf.InverseLerp(mortarW * 0.5f, mortarW, m));
            int id = Wrap(col, perRow) + row * perRow;
            Color red = Color.Lerp(Hex("8e3b2a"), Hex("b0573c"), Rand(id, 2, seed)) * (0.85f + 0.3f * Fbm(u, v, 32, 3, seed + 2));
            Color mortar = Hex("b8b0a2") * (0.9f + 0.15f * Fbm(u, v, 48, 2, seed + 6));
            return Color.Lerp(mortar, red, brick);
        }
    }
}
