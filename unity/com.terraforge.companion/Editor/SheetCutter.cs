#if TERRAFORGE_2D_SPRITE
using System.Collections.Generic;
using UnityEditor;
using UnityEditor.U2D.Sprites;
using UnityEngine;

namespace TerraForge.EditorTools
{
    /// <summary>
    /// Cuts TerraForge sprite sheets into one sprite per frame. This file only builds when the
    /// 2D Sprite package (com.unity.2d.sprite) is installed (TERRAFORGE_2D_SPRITE, set by the asmdef);
    /// without it sheets come in as one sprite.
    /// </summary>
    [InitializeOnLoad]
    static class SheetCutter
    {
        static SheetCutter()
        {
            ImageImporter.CutSheet = Cut;
        }

        static string Cut(TextureImporter importer, IList<ImageImporter.Frame> frames, Vector2 pivot)
        {
            var factory = new SpriteDataProviderFactories();
            factory.Init();
            ISpriteEditorDataProvider data = factory.GetSpriteEditorDataProviderFromObject(importer);
            if (data == null)
                return "Unity gave no sprite editor data for this picture.";
            data.InitSpriteEditorDataProvider();

            // Keep each frame's sprite id when the sheet is cut again, so animations that use it keep working.
            var old = new Dictionary<string, GUID>();
            foreach (SpriteRect r in data.GetSpriteRects())
                old[r.name] = r.spriteID;

            var rects = new List<SpriteRect>();
            var names = new List<SpriteNameFileIdPair>();
            foreach (var f in frames)
            {
                var id = old.TryGetValue(f.name, out GUID kept) ? kept : GUID.Generate();
                rects.Add(new SpriteRect
                {
                    name = f.name,
                    rect = f.rect,
                    alignment = SpriteAlignment.Custom,
                    pivot = pivot,
                    spriteID = id,
                });
                names.Add(new SpriteNameFileIdPair(f.name, id));
            }
            data.SetSpriteRects(rects.ToArray());
            data.GetDataProvider<ISpriteNameFileIdDataProvider>()?.SetNameFileIdPairs(names);
            data.Apply();
            return null;
        }
    }
}
#endif
