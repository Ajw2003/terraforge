using UnityEngine;
using UnityEngine.UIElements;

namespace TerraForge.EditorTools
{
    /// <summary>Every icon the window paints. The first eleven are the section kinds, drawn as in the app.</summary>
    public enum TfIcon
    {
        Start, Play, Parts, Amount, Shape, Motion, Look, World, Links, Files, More,
        Home, Import, Sky, Tree, Grass, Brush, Sparkle, Picture, Books, Gear, Glossary, Keys, Focus,
        Terrain, Cube, Sphere, Person, Diamond, Tick, Cross, Circle, Search, Arrow, Speaker,
    }

    /// <summary>
    /// A painted icon (no image files, no emoji font), so it is sharp at any size and takes the
    /// theme's colours. Always shown with its word next to it.
    /// </summary>
    public class TfIconElement : VisualElement
    {
        TfIcon icon;
        Color colour;

        public TfIconElement(TfIcon icon, Color colour, float size = 18f)
        {
            this.icon = icon;
            this.colour = colour;
            style.width = size;
            style.height = size;
            style.flexShrink = 0;
            pickingMode = PickingMode.Ignore;
            generateVisualContent += Draw;
        }

        public void Set(TfIcon icon, Color colour)
        {
            this.icon = icon;
            this.colour = colour;
            MarkDirtyRepaint();
        }

        public void SetColour(Color colour)
        {
            this.colour = colour;
            MarkDirtyRepaint();
        }

        public static TfIcon ForKind(TfKind kind) => (TfIcon)(int)kind;

        void Draw(MeshGenerationContext ctx)
        {
            Rect rect = contentRect;
            if (rect.width < 2f || rect.height < 2f) return;
            float r = Mathf.Min(rect.width, rect.height) * 0.5f;
            Vector2 c = rect.center;
            var p = ctx.painter2D;
            p.strokeColor = colour;
            p.fillColor = colour;
            p.lineWidth = Mathf.Max(1.4f, r * 0.18f);
            p.lineCap = LineCap.Round;
            p.lineJoin = LineJoin.Round;
            Vector2 At(float x, float y) => new Vector2(c.x + x * r, c.y + y * r);

            void Line(params Vector2[] pts)
            {
                p.BeginPath();
                p.MoveTo(pts[0]);
                for (int i = 1; i < pts.Length; i++) p.LineTo(pts[i]);
                p.Stroke();
            }
            void Closed(bool fill, params Vector2[] pts)
            {
                p.BeginPath();
                p.MoveTo(pts[0]);
                for (int i = 1; i < pts.Length; i++) p.LineTo(pts[i]);
                p.ClosePath();
                if (fill) p.Fill(); else p.Stroke();
            }
            void Ring(float x, float y, float radius, bool fill)
            {
                p.BeginPath();
                p.Arc(At(x, y), radius * r, new Angle(0f, AngleUnit.Degree), new Angle(360f, AngleUnit.Degree));
                p.ClosePath();
                if (fill) p.Fill(); else p.Stroke();
            }
            void Arc(float x, float y, float radius, float from, float to)
            {
                p.BeginPath();
                p.Arc(At(x, y), radius * r, new Angle(from, AngleUnit.Degree), new Angle(to, AngleUnit.Degree));
                p.Stroke();
            }

            switch (icon)
            {
                case TfIcon.Start:
                {
                    var pts = new Vector2[10];
                    for (int i = 0; i < 10; i++)
                    {
                        float a = Mathf.PI * i / 5f - Mathf.PI / 2f;
                        float len = i % 2 == 0 ? 0.95f : 0.42f;
                        pts[i] = At(Mathf.Cos(a) * len, Mathf.Sin(a) * len + 0.08f);
                    }
                    Closed(false, pts);
                    break;
                }
                case TfIcon.Play:
                    Closed(true, At(-0.55f, -0.75f), At(0.8f, 0f), At(-0.55f, 0.75f));
                    break;
                case TfIcon.Parts:
                    foreach (float y in new[] { -0.6f, 0f, 0.6f })
                    {
                        Ring(-0.7f, y, 0.14f, true);
                        Line(At(-0.35f, y), At(0.85f, y));
                    }
                    break;
                case TfIcon.Amount:
                    for (int i = 0; i < 3; i++)
                    {
                        float h = 0.6f + i * 0.5f, x = -0.8f + i * 0.6f;
                        Closed(true, At(x, 0.85f - h), At(x + 0.42f, 0.85f - h), At(x + 0.42f, 0.85f), At(x, 0.85f));
                    }
                    break;
                case TfIcon.Shape:
                case TfIcon.Cube:
                {
                    var hex = new Vector2[6];
                    for (int i = 0; i < 6; i++)
                    {
                        float a = Mathf.PI / 3f * i + Mathf.PI / 6f;
                        hex[i] = At(Mathf.Cos(a) * 0.9f, Mathf.Sin(a) * 0.9f);
                    }
                    Closed(false, hex);
                    Line(At(0f, 0f), At(0f, 0.9f));
                    Line(At(0f, 0f), At(-0.78f, -0.45f));
                    Line(At(0f, 0f), At(0.78f, -0.45f));
                    break;
                }
                case TfIcon.Motion:
                    Line(At(-0.2f, -0.45f), At(0.75f, -0.45f));
                    Line(At(0.4f, -0.8f), At(0.75f, -0.45f), At(0.4f, -0.1f));
                    Line(At(-0.85f, 0.2f), At(0.45f, 0.2f));
                    Line(At(-0.55f, 0.7f), At(0.2f, 0.7f));
                    break;
                case TfIcon.Look:
                    Ring(0f, 0f, 0.85f, false);
                    Ring(-0.35f, -0.3f, 0.17f, true);
                    Ring(0.3f, -0.35f, 0.17f, true);
                    Ring(0.35f, 0.3f, 0.17f, true);
                    break;
                case TfIcon.World:
                {
                    var pts = new Vector2[14];
                    pts[0] = At(0f, -0.95f);
                    for (int i = 0; i <= 12; i++)
                    {
                        float a = (-25f + 230f * i / 12f) * Mathf.Deg2Rad;
                        pts[i + 1] = At(0.6f * Mathf.Cos(a), 0.28f + 0.6f * Mathf.Sin(a));
                    }
                    Closed(true, pts);
                    break;
                }
                case TfIcon.Links:
                    Ring(-0.32f, 0f, 0.5f, false);
                    Ring(0.32f, 0f, 0.5f, false);
                    break;
                case TfIcon.Files:
                    Closed(false, At(-0.9f, -0.6f), At(-0.3f, -0.6f), At(-0.1f, -0.35f), At(0.9f, -0.35f), At(0.9f, 0.75f), At(-0.9f, 0.75f));
                    break;
                case TfIcon.More:
                    Ring(-0.6f, 0f, 0.17f, true);
                    Ring(0f, 0f, 0.17f, true);
                    Ring(0.6f, 0f, 0.17f, true);
                    break;
                case TfIcon.Home:
                    Closed(false, At(-0.85f, -0.05f), At(0f, -0.85f), At(0.85f, -0.05f));
                    Line(At(-0.6f, -0.2f), At(-0.6f, 0.8f), At(0.6f, 0.8f), At(0.6f, -0.2f));
                    Line(At(-0.15f, 0.8f), At(-0.15f, 0.3f), At(0.15f, 0.3f), At(0.15f, 0.8f));
                    break;
                case TfIcon.Import:
                    Line(At(0f, -0.9f), At(0f, 0.25f));
                    Line(At(-0.4f, -0.15f), At(0f, 0.25f), At(0.4f, -0.15f));
                    Line(At(-0.85f, 0.25f), At(-0.85f, 0.8f), At(0.85f, 0.8f), At(0.85f, 0.25f));
                    break;
                case TfIcon.Sky:
                    Ring(-0.3f, -0.3f, 0.38f, false);
                    foreach (float a in new[] { 180f, 225f, 270f, 315f })
                    {
                        float rad = a * Mathf.Deg2Rad;
                        Line(At(-0.3f + Mathf.Cos(rad) * 0.55f, -0.3f + Mathf.Sin(rad) * 0.55f), At(-0.3f + Mathf.Cos(rad) * 0.75f, -0.3f + Mathf.Sin(rad) * 0.75f));
                    }
                    Arc(0.05f, 0.35f, 0.3f, 180f, 270f);
                    Arc(0.4f, 0.25f, 0.35f, 215f, 360f);
                    Line(At(-0.25f, 0.7f), At(0.85f, 0.7f));
                    Arc(0.6f, 0.45f, 0.25f, 300f, 450f);
                    Arc(-0.2f, 0.5f, 0.2f, 90f, 200f);
                    break;
                case TfIcon.Tree:
                    Closed(false, At(0f, -0.9f), At(0.6f, 0.35f), At(-0.6f, 0.35f));
                    Line(At(0f, 0.35f), At(0f, 0.9f));
                    break;
                case TfIcon.Grass:
                    Line(At(-0.6f, 0.85f), At(-0.75f, -0.2f));
                    Line(At(-0.15f, 0.85f), At(-0.2f, -0.8f));
                    Line(At(0.3f, 0.85f), At(0.45f, -0.45f));
                    Line(At(0.75f, 0.85f), At(0.85f, 0.15f));
                    Line(At(-0.9f, 0.85f), At(0.95f, 0.85f));
                    break;
                case TfIcon.Brush:
                    Line(At(0.85f, -0.85f), At(-0.05f, 0.05f));
                    Closed(true, At(-0.05f, -0.15f), At(0.15f, 0.05f), At(-0.25f, 0.6f), At(-0.75f, 0.8f), At(-0.6f, 0.25f));
                    break;
                case TfIcon.Sparkle:
                    Closed(true, At(0f, -0.9f), At(0.18f, -0.18f), At(0.9f, 0f), At(0.18f, 0.18f), At(0f, 0.9f), At(-0.18f, 0.18f), At(-0.9f, 0f), At(-0.18f, -0.18f));
                    Ring(0.65f, -0.65f, 0.12f, true);
                    break;
                case TfIcon.Picture:
                    Closed(false, At(-0.9f, -0.7f), At(0.9f, -0.7f), At(0.9f, 0.7f), At(-0.9f, 0.7f));
                    Line(At(-0.7f, 0.5f), At(-0.2f, -0.1f), At(0.15f, 0.25f), At(0.4f, 0f), At(0.7f, 0.5f));
                    Ring(0.45f, -0.35f, 0.13f, true);
                    break;
                case TfIcon.Books:
                    Closed(false, At(-0.85f, -0.75f), At(-0.4f, -0.75f), At(-0.4f, 0.8f), At(-0.85f, 0.8f));
                    Closed(false, At(-0.25f, -0.55f), At(0.15f, -0.55f), At(0.15f, 0.8f), At(-0.25f, 0.8f));
                    Closed(false, At(0.3f, -0.6f), At(0.62f, -0.7f), At(0.95f, 0.72f), At(0.62f, 0.8f));
                    break;
                case TfIcon.Gear:
                    Ring(0f, 0f, 0.32f, false);
                    for (int i = 0; i < 8; i++)
                    {
                        float a = i * Mathf.PI / 4f;
                        Line(At(Mathf.Cos(a) * 0.55f, Mathf.Sin(a) * 0.55f), At(Mathf.Cos(a) * 0.88f, Mathf.Sin(a) * 0.88f));
                    }
                    break;
                case TfIcon.Glossary:
                    Closed(false, At(-0.75f, -0.85f), At(0.75f, -0.85f), At(0.75f, 0.85f), At(-0.75f, 0.85f));
                    Arc(0f, -0.2f, 0.28f, 180f, 405f);
                    Line(At(0.2f, 0f), At(0f, 0.15f), At(0f, 0.3f));
                    Ring(0f, 0.58f, 0.09f, true);
                    break;
                case TfIcon.Keys:
                    Closed(false, At(-0.95f, -0.55f), At(0.95f, -0.55f), At(0.95f, 0.55f), At(-0.95f, 0.55f));
                    foreach (float x in new[] { -0.6f, -0.2f, 0.2f, 0.6f })
                        Ring(x, -0.18f, 0.08f, true);
                    Line(At(-0.45f, 0.22f), At(0.45f, 0.22f));
                    break;
                case TfIcon.Focus:
                    Line(At(-0.85f, -0.35f), At(-0.85f, -0.85f), At(-0.35f, -0.85f));
                    Line(At(0.35f, -0.85f), At(0.85f, -0.85f), At(0.85f, -0.35f));
                    Line(At(0.85f, 0.35f), At(0.85f, 0.85f), At(0.35f, 0.85f));
                    Line(At(-0.35f, 0.85f), At(-0.85f, 0.85f), At(-0.85f, 0.35f));
                    Ring(0f, 0f, 0.2f, true);
                    break;
                case TfIcon.Terrain:
                    Line(At(-0.95f, 0.7f), At(-0.4f, -0.2f), At(-0.1f, 0.2f), At(0.35f, -0.65f), At(0.95f, 0.7f));
                    Line(At(-0.95f, 0.7f), At(0.95f, 0.7f));
                    break;
                case TfIcon.Sphere:
                    Ring(0f, 0f, 0.85f, false);
                    Arc(-0.25f, -0.25f, 0.35f, 190f, 270f);
                    break;
                case TfIcon.Person:
                    Ring(0f, -0.62f, 0.25f, false);
                    Line(At(0f, -0.35f), At(0f, 0.3f));
                    Line(At(-0.55f, -0.1f), At(0f, -0.2f), At(0.55f, -0.1f));
                    Line(At(-0.4f, 0.9f), At(0f, 0.3f), At(0.4f, 0.9f));
                    break;
                case TfIcon.Diamond:
                    Line(At(-0.95f, 0f), At(0.95f, 0f));
                    Closed(true, At(0f, -0.5f), At(0.5f, 0f), At(0f, 0.5f), At(-0.5f, 0f));
                    break;
                case TfIcon.Tick:
                    Line(At(-0.7f, 0.05f), At(-0.2f, 0.55f), At(0.75f, -0.5f));
                    break;
                case TfIcon.Cross:
                    Line(At(-0.6f, -0.6f), At(0.6f, 0.6f));
                    Line(At(0.6f, -0.6f), At(-0.6f, 0.6f));
                    break;
                case TfIcon.Circle:
                    Ring(0f, 0f, 0.6f, false);
                    break;
                case TfIcon.Search:
                    Ring(-0.15f, -0.15f, 0.55f, false);
                    Line(At(0.25f, 0.25f), At(0.85f, 0.85f));
                    break;
                case TfIcon.Arrow:
                    Line(At(-0.3f, -0.7f), At(0.4f, 0f), At(-0.3f, 0.7f));
                    break;
                case TfIcon.Speaker:
                    // A speaker box and cone, with two sound waves.
                    Closed(true, At(-0.9f, -0.3f), At(-0.55f, -0.3f), At(-0.1f, -0.75f), At(-0.1f, 0.75f), At(-0.55f, 0.3f), At(-0.9f, 0.3f));
                    Arc(-0.1f, 0f, 0.45f, -45f, 45f);
                    Arc(-0.1f, 0f, 0.85f, -45f, 45f);
                    break;
            }
        }
    }
}
