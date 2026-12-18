// URP's older path (Compatibility Mode: ScriptableRenderPass.Execute, OnCameraSetup and
// ScriptableRendererFeature.SetupRenderPasses) is obsolete from Unity 6.2 and compiled out of URP
// from Unity 6.3 (URP 17.3), so TerraForge uses it only before Unity 6.3.
#if !UNITY_6000_3_OR_NEWER
#define TF_URP_COMPATIBILITY_PATH
#endif
using UnityEngine;
using UnityEngine.Rendering;
using UnityEngine.Rendering.Universal;
#if UNITY_6000_0_OR_NEWER
using UnityEngine.Rendering.RenderGraphModule;
#endif

namespace TerraForge.Look
{
    /// <summary>
    /// Draws TerraForge's look pass (ink outlines, pen hatching, paper wash and grain, sky as paper)
    /// over the camera's picture, before Unity's own post-processing. Add it once to your URP Renderer
    /// (the Universal Renderer Data asset: Add Renderer Feature, TerraForge Look). It does nothing
    /// until a TerraForgeLook in the scene switches lines, hatching or paper on.
    /// Works with URP 14 (Unity 2022.3) and with URP 17 and later (Unity 6). Unity 6.0 to 6.2 work
    /// with the render graph on or in Compatibility Mode; Unity 6.3 and later with the render graph.
    /// </summary>
    public class TerraForgeLookFeature : ScriptableRendererFeature
    {
        [Tooltip("Also draw the look in the Scene view, not only in Game and camera views.")]
        public bool inSceneView = true;

        [SerializeField, HideInInspector] Shader shader;

        Material material;
        LookPass pass;

        public override void Create()
        {
            if (shader == null) shader = Shader.Find("Hidden/TerraForge/Look");
            pass = new LookPass { renderPassEvent = RenderPassEvent.BeforeRenderingPostProcessing };
#if UNITY_6000_0_OR_NEWER
            // The pass reads the camera picture as a texture, so URP must not draw straight to
            // the screen (matters when the renderer's Intermediate Texture is set to Auto).
            pass.requiresIntermediateTexture = true;
#endif
        }

        public override void AddRenderPasses(ScriptableRenderer renderer, ref RenderingData renderingData)
        {
            if (!TerraForgeLook.NeedsPass || shader == null) return;
            var cam = renderingData.cameraData;
            if (cam.cameraType == CameraType.Preview || cam.cameraType == CameraType.Reflection) return;
            if (cam.cameraType == CameraType.SceneView && !inSceneView) return;
            if (material == null) material = CoreUtils.CreateEngineMaterial(shader);
            pass.material = material;
            // Outlines are found from depth, so ask URP for the camera's depth texture.
            pass.ConfigureInput(ScriptableRenderPassInput.Depth);
            renderer.EnqueuePass(pass);
        }

#if TF_URP_COMPATIBILITY_PATH
        // The second half of LookPass is URP's older path. Unity 6.0 to 6.2 still use it when the
        // project runs in Compatibility Mode (Project Settings > Graphics > Render Graph), which is
        // what a project upgraded from Unity 2022.3 gets.
#pragma warning disable CS0618, CS0672 // Unity 6 marks the Compatibility Mode members obsolete.
        public override void SetupRenderPasses(ScriptableRenderer renderer, in RenderingData renderingData)
        {
#if UNITY_6000_0_OR_NEWER
            if (!CompatibilityMode) return;
#endif
            pass.source = renderer.cameraColorTargetHandle;
        }
#pragma warning restore CS0618, CS0672
#endif

        /// <summary>True when URP draws without the render graph (Compatibility Mode). Always false
        /// from Unity 6.3, where URP has only the render graph.</summary>
        public static bool CompatibilityMode
        {
            get
            {
#if UNITY_6000_0_OR_NEWER && TF_URP_COMPATIBILITY_PATH
#pragma warning disable CS0618
                var settings = GraphicsSettings.GetRenderPipelineSettings<RenderGraphSettings>();
                return settings != null && settings.enableRenderCompatibilityMode;
#pragma warning restore CS0618
#else
                return false;
#endif
            }
        }

        protected override void Dispose(bool disposing)
        {
            pass?.Dispose();
            CoreUtils.Destroy(material);
            material = null;
        }

        class LookPass : ScriptableRenderPass
        {
            public Material material;

#if UNITY_6000_0_OR_NEWER
            class PassData
            {
                public TextureHandle source;
                public Material material;
            }

            public override void RecordRenderGraph(RenderGraph renderGraph, ContextContainer frameData)
            {
                var resources = frameData.Get<UniversalResourceData>();
                if (resources.isActiveTargetBackBuffer) return;
                TextureHandle source = resources.activeColorTexture;
                var desc = renderGraph.GetTextureDesc(source);
                desc.name = "TerraForge look";
                desc.clearBuffer = false;
                TextureHandle target = renderGraph.CreateTexture(desc);

                using (var builder = renderGraph.AddRasterRenderPass<PassData>("TerraForge look", out var data))
                {
                    data.source = source;
                    data.material = material;
                    builder.UseTexture(source);
                    if (resources.cameraDepthTexture.IsValid()) builder.UseTexture(resources.cameraDepthTexture);
                    builder.UseAllGlobalTextures(true);
                    builder.SetRenderAttachment(target, 0);
                    builder.SetRenderFunc((PassData d, RasterGraphContext ctx) =>
                        Blitter.BlitTexture(ctx.cmd, d.source, new Vector4(1f, 1f, 0f, 0f), d.material, 0));
                }
                resources.cameraColor = target;
            }

#endif
#if TF_URP_COMPATIBILITY_PATH
            public RTHandle source;
            RTHandle copy;

#pragma warning disable CS0618, CS0672 // Compatibility Mode members, obsolete in Unity 6.
            public override void OnCameraSetup(CommandBuffer cmd, ref RenderingData renderingData)
            {
                var desc = renderingData.cameraData.cameraTargetDescriptor;
                desc.depthBufferBits = 0;
                desc.msaaSamples = 1;
                RenderingUtils.ReAllocateIfNeeded(ref copy, desc, name: "_TerraForgeLookCopy");
                ConfigureTarget(source);
            }

            public override void Execute(ScriptableRenderContext context, ref RenderingData renderingData)
            {
                if (material == null || source == null) return;
                var cmd = CommandBufferPool.Get("TerraForge look");
                Blitter.BlitCameraTexture(cmd, source, copy);
                Blitter.BlitCameraTexture(cmd, copy, source, material, 0);
                context.ExecuteCommandBuffer(cmd);
                CommandBufferPool.Release(cmd);
            }
#pragma warning restore CS0618, CS0672
#endif

            public void Dispose()
            {
#if TF_URP_COMPATIBILITY_PATH
                copy?.Release();
                copy = null;
#endif
            }
        }
    }
}
