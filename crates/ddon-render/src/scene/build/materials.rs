//! Conversion of glTF materials, textures, samplers, and images into [`Scene`] records.

use super::super::{
    Alpha, DecodedImage, Image, Material, Sampler, SceneError, Texture, UvTransform, Wrap,
};
use super::{Builder, extras};
use ddon_render_api::MaterialTextureSlot as Slot;
use gltf::texture::{MagFilter, WrappingMode};

impl Builder<'_> {
    /// The index in the scene of `material`, converting it on first use.
    pub(super) fn material(&mut self, material: &gltf::Material<'_>) -> usize {
        if let Some(index) = self.materials.get(&material.index()) {
            return *index;
        }
        let pbr = material.pbr_metallic_roughness();
        let base_color = pbr.base_color_factor();
        let texture = pbr
            .base_color_texture()
            .and_then(|info| self.texture(material, &info, "base colour"));
        let normal = material.normal_texture();
        let normal_scale = normal
            .as_ref()
            .map_or(1.0, gltf::material::NormalTexture::scale);
        let normal_texture = normal.and_then(|nt| {
            self.texture_from(material, &nt.texture(), UvTransform::IDENTITY, "normal")
        });
        let specular = material.specular();
        let specular_color = specular
            .as_ref()
            .map_or([0.04; 3], gltf::material::Specular::specular_color_factor);
        let specular_texture = specular
            .and_then(|spec| spec.specular_texture())
            .and_then(|info| self.texture(material, &info, "specular"));
        let emissive_factor = material.emissive_factor();
        let emissive_texture = material
            .emissive_texture()
            .and_then(|info| self.texture(material, &info, "emissive"));
        let alpha = match material.alpha_mode() {
            gltf::material::AlphaMode::Opaque => Alpha::Opaque,
            gltf::material::AlphaMode::Mask => Alpha::Mask(material.alpha_cutoff().unwrap_or(0.5)),
            gltf::material::AlphaMode::Blend => Alpha::Blend,
        };
        let mut parsed = extras::parse_material_extras(material, base_color, alpha);
        let mut slot_tex = |slots: &[Slot], label: &str| -> Option<Texture> {
            let (tex_idx, _) = slots
                .iter()
                .find_map(|slot| parsed.slot_textures.get(slot).copied())?;
            let gltf_tex = self.document.textures().nth(tex_idx)?;
            self.texture_from(material, &gltf_tex, UvTransform::IDENTITY, label)
        };
        let ext = &mut parsed.extended;
        ext.albedo_ex_texture = slot_tex(
            &[Slot::DdMaterialAlbedoMapEx, Slot::AlbedoMap2],
            "albedo_ex",
        );
        ext.normal_ex_texture = slot_tex(
            &[Slot::DdMaterialNormalMapEx, Slot::NormalMap2],
            "normal_ex",
        );
        ext.albedo_blend_texture = slot_tex(&[Slot::AlbedoBlendMap], "albedo_blend");
        ext.lightmap_texture = slot_tex(&[Slot::LightMap], "lightmap");
        let converted = Material {
            name: material.name().map(str::to_owned),
            base_color,
            texture,
            normal_texture,
            normal_scale,
            specular_color,
            specular_texture,
            roughness: pbr.roughness_factor(),
            emissive_factor,
            emissive_texture,
            alpha,
            double_sided: material.double_sided(),
            is_helper: parsed.is_helper,
            technique: parsed.technique,
            technique_kind: parsed.technique_kind,
            technique_family: parsed.technique_family,
            blend_mode: parsed.blend_mode,
            blend_equation: parsed.blend_equation,
            alpha_blend_equation: parsed.alpha_blend_equation,
            depth: parsed.depth,
            draw_pass: parsed.draw_pass,
            role: parsed.role,
            extended: parsed.extended,
            native_shader: None,
        };
        let index = self.scene.materials.len();
        self.scene.materials.push(converted);
        self.materials.insert(material.index(), index);
        index
    }

    /// A material's texture; `None`, with a note, when its image is missing.
    fn texture(
        &mut self,
        material: &gltf::Material<'_>,
        info: &gltf::texture::Info<'_>,
        slot: &str,
    ) -> Option<Texture> {
        let transform = info
            .texture_transform()
            .map_or(UvTransform::IDENTITY, |transform| {
                UvTransform::new(transform.offset(), transform.rotation(), transform.scale())
            });
        self.texture_from(material, &info.texture(), transform, slot)
    }

    fn texture_from(
        &mut self,
        material: &gltf::Material<'_>,
        texture: &gltf::Texture<'_>,
        transform: UvTransform,
        slot: &str,
    ) -> Option<Texture> {
        let image = self.image(&texture.source());
        if image.is_none() {
            let name = material.name().unwrap_or("(unnamed)");
            self.scene.notes.push(format!(
                "material {name}: its {slot} texture is drawn without its image"
            ));
        }
        let sampler = texture.sampler();
        Some(Texture {
            image: image?,
            sampler: Sampler {
                wrap_u: wrap(sampler.wrap_s()),
                wrap_v: wrap(sampler.wrap_t()),
                linear: !matches!(sampler.mag_filter(), Some(MagFilter::Nearest)),
            },
            transform,
        })
    }

    /// The index in the scene of `image`, decoding it on first use; `None`, with a note, when
    /// it cannot be had or decoded.
    fn image(&mut self, image: &gltf::Image<'_>) -> Option<usize> {
        if let Some(index) = self.images.get(&image.index()) {
            return *index;
        }
        let decoded = match image.source() {
            gltf::image::Source::Uri { uri, .. } => (self.decode_image)(Some(uri), None),
            gltf::image::Source::View { view, .. } => {
                let bytes = self
                    .buffers
                    .0
                    .get(view.buffer().index())
                    .ok_or(SceneError::MissingImageBuffer)
                    .and_then(|buffer| {
                        buffer
                            .get(view.offset()..view.offset() + view.length())
                            .ok_or(SceneError::ImageBufferViewOutOfBounds)
                    });
                bytes.and_then(|slice| (self.decode_image)(None, Some(slice)))
            }
        };
        let index = match decoded {
            Ok(DecodedImage::Rgba8(rgba)) => {
                self.scene.images.push(rgba);
                self.scene.compressed_images.push(None);
                Some(self.scene.images.len() - 1)
            }
            Ok(DecodedImage::Compressed(comp)) => {
                self.scene.images.push(Image {
                    width: comp.width,
                    height: comp.height,
                    pixels: Vec::new(),
                });
                self.scene.compressed_images.push(Some(comp));
                Some(self.scene.images.len() - 1)
            }
            Err(why) => {
                self.scene
                    .notes
                    .push(format!("image {}: {why}", image.index()));
                None
            }
        };
        self.images.insert(image.index(), index);
        index
    }
}

fn wrap(mode: WrappingMode) -> Wrap {
    match mode {
        WrappingMode::Repeat => Wrap::Repeat,
        WrappingMode::MirroredRepeat => Wrap::MirroredRepeat,
        WrappingMode::ClampToEdge => Wrap::ClampToEdge,
    }
}
