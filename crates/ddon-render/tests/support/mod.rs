//! A synthetic glTF document: one quad from (-1, -1, 0) to (1, 1, 0) facing +Z, its normals,
//! texture coordinates and vertex colours in the buffer `mesh.bin`, and the images `red.png`
//! (two by two red pixels) and `broken.png` (bytes that do not decode).

use ddon_render::{Image, Input, Scene, SceneError};

/// The quad's buffer: positions, normals, coordinates, colours, then six `u16` indices.
pub(crate) fn buffer() -> Vec<u8> {
    let positions = [
        [-1.0f32, -1.0, 0.0],
        [1.0, -1.0, 0.0],
        [1.0, 1.0, 0.0],
        [-1.0, 1.0, 0.0],
    ];
    let normals = [[0.0f32, 0.0, 1.0]; 4];
    let uvs = [[0.0f32, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];
    let colors = [[1.0f32, 0.5, 0.25, 1.0]; 4];
    let mut bytes = Vec::new();
    for value in positions
        .iter()
        .flatten()
        .chain(normals.iter().flatten())
        .chain(uvs.iter().flatten())
        .chain(colors.iter().flatten())
    {
        bytes.extend(value.to_le_bytes());
    }
    for index in [0u16, 1, 2, 0, 2, 3] {
        bytes.extend(index.to_le_bytes());
    }
    bytes
}

/// What a test document holds beside the quad.
#[derive(Clone, Copy)]
pub(crate) struct Quad<'a> {
    /// The primitive's attributes beside `POSITION` (accessor 0): `"NORMAL":1`,
    /// `"TEXCOORD_0":2`, `"COLOR_0":3`.
    pub(crate) attributes: &'a str,
    /// The primitive's mode, 4 for triangles.
    pub(crate) mode: u32,
    /// The primitive's material's JSON, `None` for none.
    pub(crate) material: Option<&'a str>,
    /// The node's members beside `mesh`, such as `"translation":[1,0,0]`.
    pub(crate) node: &'a str,
    /// The node's children, each a node's members beside `mesh`.
    pub(crate) children: &'a [&'a str],
    /// The buffer's URI; `None` for the GLB's binary chunk.
    pub(crate) uri: Option<&'a str>,
}

impl Default for Quad<'_> {
    fn default() -> Self {
        Self {
            attributes: r#","NORMAL":1,"TEXCOORD_0":2,"COLOR_0":3"#,
            mode: 4,
            material: None,
            node: "",
            children: &[],
            uri: Some("mesh.bin"),
        }
    }
}

impl Quad<'_> {
    /// The `.gltf` JSON text.
    pub(crate) fn json(&self) -> String {
        let length = buffer().len();
        let uri = self
            .uri
            .map_or_else(String::new, |uri| format!(r#","uri":"{uri}""#));
        let (materials, material) = match self.material {
            Some(json) => (format!(r#","materials":[{json}]"#), r#","material":0"#),
            None => (String::new(), ""),
        };
        let mode = self.mode;
        let attributes = self.attributes;
        let node = self.node;
        let mut nodes = vec![format!(r#"{{"mesh":0{node}}}"#)];
        let children: Vec<String> = (1..=self.children.len()).map(|at| at.to_string()).collect();
        if !self.children.is_empty() {
            nodes[0] = format!(r#"{{"mesh":0{node},"children":[{}]}}"#, children.join(","));
        }
        for child in self.children {
            nodes.push(format!(r#"{{"mesh":0{child}}}"#));
        }
        let nodes = nodes.join(",");
        format!(
            r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[0]}}],
"nodes":[{nodes}],
"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0{attributes}}},"indices":4,"mode":{mode}{material}}}]}}],
"buffers":[{{"byteLength":{length}{uri}}}],
"bufferViews":[
 {{"buffer":0,"byteOffset":0,"byteLength":48}},
 {{"buffer":0,"byteOffset":48,"byteLength":48}},
 {{"buffer":0,"byteOffset":96,"byteLength":32}},
 {{"buffer":0,"byteOffset":128,"byteLength":64}},
 {{"buffer":0,"byteOffset":192,"byteLength":12}}],
"accessors":[
 {{"bufferView":0,"componentType":5126,"count":4,"type":"VEC3","min":[-1,-1,0],"max":[1,1,0]}},
 {{"bufferView":1,"componentType":5126,"count":4,"type":"VEC3"}},
 {{"bufferView":2,"componentType":5126,"count":4,"type":"VEC2"}},
 {{"bufferView":3,"componentType":5126,"count":4,"type":"VEC4"}},
 {{"bufferView":4,"componentType":5123,"count":6,"type":"SCALAR"}}],
"images":[{{"uri":"red.png"}},{{"uri":"broken.png"}},{{"uri":"absent.png"}}],
"samplers":[{{"magFilter":9728,"wrapS":33071,"wrapT":33648}}],
"textures":[{{"source":0}},{{"source":1}},{{"source":2}},{{"source":0,"sampler":0}}],
"skins":[{{"joints":[0]}}]
{materials}}}"#
        )
    }

    /// The document: the `.gltf` text, or without a buffer URI the `.glb` container.
    pub(crate) fn document(&self) -> Vec<u8> {
        if self.uri.is_some() {
            self.json().into_bytes()
        } else {
            self.glb()
        }
    }

    /// The `.glb` container of [`Self::json`] and the buffer.
    fn glb(&self) -> Vec<u8> {
        let mut json = self.json().into_bytes();
        json.resize(json.len().next_multiple_of(4), b' ');
        let mut bin = buffer();
        bin.resize(bin.len().next_multiple_of(4), 0);
        let total = 12 + 8 + json.len() + 8 + bin.len();
        let word = |value: usize| u32::try_from(value).unwrap_or(u32::MAX).to_le_bytes();
        let mut glb = Vec::new();
        glb.extend(b"glTF");
        glb.extend(2u32.to_le_bytes());
        glb.extend(word(total));
        glb.extend(word(json.len()));
        glb.extend(b"JSON");
        glb.extend(json);
        glb.extend(word(bin.len()));
        glb.extend(b"BIN\0");
        glb.extend(bin);
        glb
    }
}

/// The bytes of the files a test document names.
pub(crate) fn file(uri: &str) -> Result<Vec<u8>, SceneError> {
    match uri {
        "mesh.bin" => Ok(buffer()),
        "red.png" => Ok(b"red".to_vec()),
        "broken.png" => Ok(b"broken".to_vec()),
        other => Err(SceneError::Resource {
            uri: other.to_owned(),
            reason: "no such file".to_owned(),
        }),
    }
}

/// The test images: `red.png`'s bytes as two by two red pixels.
pub(crate) fn decode(bytes: &[u8]) -> Result<Image, SceneError> {
    match bytes {
        b"red" => Ok(Image {
            width: 2,
            height: 2,
            pixels: [255, 0, 0, 255].repeat(4),
        }),
        _ => Err(SceneError::ImageDecode("not an image".to_owned())),
    }
}

/// The scene of `document`.
pub(crate) fn read(document: &[u8]) -> Result<Scene, SceneError> {
    Scene::read(&Input {
        document,
        file: &file,
        decode: &decode,
    })
}
