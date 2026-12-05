# ddon-export

Dragon's Dogma Online client files exported for a reader. Each format is a feature, none on by
default:

- `document`: a resource's values as a JSON or YAML document, and the file back from one, with
  the values' names from the client's files (`enriched`) beside them.
- `font`: a GUI or browser font as an AngelCode BMFont with PNG pages, and back; its pages as
  RGBA with their glyphs' rectangles.
- `model`: a model as a glTF document with its textures as PNG images and a sidecar of what
  glTF has no place for, and the model back from them; motion lists, camera lists and
  collision files as glTF; a character's parts assembled into one scene. A model's material
  file, montage and textures are found through the client's routes one reference at a time,
  its whole dependency tree only when asked for.
- `sound`: a sound's samples as 16-bit PCM, whole or block by block from a reader, a `.sngw`
  file's Ogg stream read through its transform as it is read.
- `texture`: an rTexture's pixels as a DDS file, RGBA images per mip level and array layer, or
  PNG files, and a texture with its pixels from a DDS file or PNG images.

The crate reads the client through `ddon-client`, so a file held in memory exports as one on
disk does. It reads no file, starts no process and takes no path: an export's files go to a
sink, a folder its caller writes or memory (`sink::MemorySink`).

The repository: <https://github.com/ddon-research/ddon-client-explorer>.

## Licence

MIT (`LICENSE`).
