//! A glTF document read as the specification allows it.
//!
//! A scene may hold no nodes, and its `nodes` member is then absent; Blender writes such a scene
//! for each scene of the file it holds nothing of, as when a document of several scenes was
//! imported into one. The `gltf` crate takes `nodes` as required, so a JSON document it refuses
//! for that is read again with each such scene given an empty `nodes`.

/// The glTF document or GLB container `bytes`.
pub(crate) fn from_slice(bytes: &[u8]) -> Result<gltf::Gltf, gltf::Error> {
    let error = match gltf::Gltf::from_slice(bytes) {
        Ok(gltf) => return Ok(gltf),
        Err(error) => error,
    };
    let Ok(mut json) = serde_json::from_slice::<serde_json::Value>(bytes) else {
        return Err(error);
    };
    let mut changed = false;
    for scene in json
        .get_mut("scenes")
        .and_then(serde_json::Value::as_array_mut)
        .into_iter()
        .flatten()
    {
        if let Some(scene) = scene.as_object_mut()
            && !scene.contains_key("nodes")
        {
            scene.insert("nodes".to_owned(), serde_json::Value::Array(Vec::new()));
            changed = true;
        }
    }
    if !changed {
        return Err(error);
    }
    let again = serde_json::to_vec(&json).map_err(|_| error)?;
    gltf::Gltf::from_slice(&again)
}
