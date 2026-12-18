# ddon-render-api

Pure rendering shader-binding descriptors shared between format exporters and GPU renderers.

This crate defines plain-data descriptors for Direct3D 9 shader-package register assignments,
vertex stream layouts and scalar channel packing transforms, sampler semantic roles, and color
target output encodings. It depends only on the Rust standard library and performs no file I/O or
GPU work.

The repository: <https://github.com/ddon-research/ddon-client-explorer>.

## Licence

MIT (`LICENSE`).
