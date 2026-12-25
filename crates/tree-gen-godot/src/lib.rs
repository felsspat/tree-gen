//! Meshes, materials and batches of trees for Godot. Which trees stand where, and which batches
//! are worth showing, is up to the game: every level's shader hides the trees that belong to
//! another level, so batches only have to cover at least the level's reach.

use basics_godot::arrays::ordered;
use godot::classes::geometry_instance_3d::ShadowCastingSetting;
use godot::classes::mesh::{ArrayCustomFormat, ArrayFormat, ArrayType, PrimitiveType};
use godot::classes::multi_mesh::TransformFormat;
use godot::classes::{
    ArrayMesh, Image, ImageTexture, MultiMesh, MultiMeshInstance3D, Shader, ShaderMaterial,
};
use godot::obj::EngineEnum;
use godot::prelude::*;
use tree_gen::grown::{LEVELS, VARIANTS, grown};
use tree_gen::shape::Shape;
use tree_gen::{BARKS, FAR_REACH, Kind, Reach, STRIDE, TWIGS, Tree};

/// A picture with mipmaps, compressed on the graphics card's side by Godot if it can.
fn picture(bytes: &[u8], png: bool) -> Gd<ImageTexture> {
    let mut image = Image::new_gd();
    let data = PackedByteArray::from(bytes);
    let read = if png {
        image.load_png_from_buffer(&data)
    } else {
        image.load_jpg_from_buffer(&data)
    };
    if read != godot::global::Error::OK {
        godot_error!("tree-gen: a picture cannot be read");
        return ImageTexture::new_gd();
    }
    image.generate_mipmaps();
    ImageTexture::create_from_image(&image).unwrap_or_else(ImageTexture::new_gd)
}

fn material(code: &str) -> Gd<ShaderMaterial> {
    let mut shader = Shader::new_gd();
    shader.set_code(code);
    let mut out = ShaderMaterial::new_gd();
    out.set_shader(&shader);
    out
}

fn arrays(slots: &[(ArrayType, Variant)]) -> VarArray {
    let mut out = VarArray::new();
    out.resize(ArrayType::MAX.ord() as usize, &Variant::nil());
    for (slot, value) in slots {
        out.set(slot.ord() as usize, value);
    }
    out
}

fn mesh(shape: &Shape, look: &Gd<ShaderMaterial>) -> Gd<ArrayMesh> {
    let three = |a: &[[f32; 3]]| -> PackedVector3Array {
        a.iter().map(|p| Vector3::from_array(*p)).collect()
    };
    let two = |a: &[[f32; 2]]| -> PackedVector2Array {
        a.iter().map(|u| Vector2::new(u[0], u[1])).collect()
    };
    let morphs: PackedFloat32Array = shape.morphs.iter().flatten().copied().collect();
    let data = arrays(&[
        (ArrayType::VERTEX, three(&shape.positions).to_variant()),
        (ArrayType::NORMAL, three(&shape.normals).to_variant()),
        (ArrayType::TEX_UV, two(&shape.uvs).to_variant()),
        (ArrayType::TEX_UV2, two(&shape.uv2s).to_variant()),
        (ArrayType::CUSTOM0, morphs.to_variant()),
    ]);
    let format = ArrayFormat::try_from_ord(
        (ArrayCustomFormat::RGBA_FLOAT.ord() as u64) << ArrayFormat::CUSTOM0_SHIFT.ord(),
    )
    .unwrap_or_default();
    let mut out = ArrayMesh::new_gd();
    out.add_surface_from_arrays_ex(PrimitiveType::TRIANGLES, &ordered(&data))
        .flags(format)
        .done();
    out.surface_set_material(0, look);
    out
}

/// The far level's quad: its points only give the box Godot culls by, the shader places the
/// corners by UV.
fn far_quad(cone: bool) -> (Gd<ArrayMesh>, Gd<ShaderMaterial>) {
    let r = FAR_REACH;
    let points = [[-r, 0.0, -r], [r, 0.0, r], [-r, r, r], [r, r, -r]].map(Vector3::from_array);
    let corners = [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)];
    let uvs: PackedVector2Array = corners.iter().map(|(x, y)| Vector2::new(*x, *y)).collect();
    let data = arrays(&[
        (
            ArrayType::VERTEX,
            PackedVector3Array::from(points.as_slice()).to_variant(),
        ),
        (ArrayType::TEX_UV, uvs.to_variant()),
        // Clockwise on the screen.
        (
            ArrayType::INDEX,
            PackedInt32Array::from(&[0, 2, 1, 1, 2, 3]).to_variant(),
        ),
    ]);
    let look = material(&tree_gen::far_shader(cone));
    let mut out = ArrayMesh::new_gd();
    out.add_surface_from_arrays(PrimitiveType::TRIANGLES, &data);
    out.surface_set_material(0, &look);
    (out, look)
}

/// All kinds of trees on the graphics card.
pub struct Trees {
    pub reach: Reach,
    /// Per level, kind (order of [`Kind::ALL`]) and variant.
    levels: Vec<Gd<ArrayMesh>>,
    /// Round crowns, cones.
    far: [Gd<ArrayMesh>; 2],
    looks: Vec<Gd<ShaderMaterial>>,
}

impl Trees {
    pub fn new(reach: Reach) -> Self {
        let twigs = picture(TWIGS, true).to_variant();
        let barks = BARKS.map(|b| picture(b, false).to_variant());
        let mut looks = Vec::new();
        for level in 0..LEVELS {
            let code = tree_gen::shader(level);
            for bark in &barks {
                let mut look = material(&code);
                look.set_shader_parameter("leaves", &twigs);
                look.set_shader_parameter("bark", bark);
                looks.push(look);
            }
        }
        let mut levels = Vec::new();
        for level in 0..LEVELS {
            for kind in Kind::ALL {
                let look = &looks[2 * level + usize::from(kind == Kind::Conifer)];
                levels.extend((0..VARIANTS).map(|v| mesh(&grown(kind, v, level), look)));
            }
        }
        let far = [far_quad(false), far_quad(true)].map(|(mesh, look)| {
            looks.push(look);
            mesh
        });
        let mut out = Self {
            reach,
            levels,
            far,
            looks,
        };
        let r = Vector4::new(reach.closest, reach.near, reach.middle, reach.far);
        out.set("reach", &r.to_variant());
        out
    }

    /// Sets a value of all shaders: `metres`, `wind`, `haze`, `cover`, `covered`.
    pub fn set(&mut self, name: &str, value: &Variant) {
        for look in &mut self.looks {
            look.set_shader_parameter(name, value);
        }
    }

    /// Batches of trees in one of [`LEVELS`] levels of detail.
    pub fn level<'a>(
        &self,
        level: usize,
        trees: impl IntoIterator<Item = &'a Tree>,
    ) -> Vec<Gd<MultiMeshInstance3D>> {
        let mut buffers = vec![Vec::new(); Kind::ALL.len() * VARIANTS];
        for tree in trees {
            tree.write(&mut buffers[tree.kind as usize * VARIANTS + tree.variant()]);
        }
        let first = level * buffers.len();
        let batches = buffers.iter().zip(&self.levels[first..]);
        batches
            .filter(|(buffer, _)| !buffer.is_empty())
            .map(|(buffer, mesh)| batch(mesh, buffer, level == 0))
            .collect()
    }

    /// Batches of trees as single quads.
    pub fn far<'a>(
        &self,
        trees: impl IntoIterator<Item = &'a Tree>,
    ) -> Vec<Gd<MultiMeshInstance3D>> {
        let mut buffers = [Vec::new(), Vec::new()];
        for tree in trees {
            tree.write(&mut buffers[usize::from(tree.kind == Kind::Conifer)]);
        }
        let batches = buffers.iter().zip(&self.far);
        batches
            .filter(|(buffer, _)| !buffer.is_empty())
            .map(|(buffer, mesh)| batch(mesh, buffer, false))
            .collect()
    }
}

fn batch(mesh: &Gd<ArrayMesh>, buffer: &[f32], shadow: bool) -> Gd<MultiMeshInstance3D> {
    let mut many = MultiMesh::new_gd();
    many.set_transform_format(TransformFormat::TRANSFORM_3D);
    many.set_use_colors(true);
    many.set_use_custom_data(true);
    many.set_mesh(mesh);
    many.set_instance_count((buffer.len() / STRIDE) as i32);
    many.set_buffer(&PackedFloat32Array::from(buffer));
    let mut node = MultiMeshInstance3D::new_alloc();
    node.set_multimesh(&many);
    node.set_cast_shadows_setting(if shadow {
        ShadowCastingSetting::ON
    } else {
        ShadowCastingSetting::OFF
    });
    node
}
