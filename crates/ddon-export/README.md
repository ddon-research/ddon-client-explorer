# ddon-export

Dragon's Dogma Online client files exported for a reader. Each format is a feature, none on by
default:

- `document`: a resource's values as a JSON or YAML document, and the file back from one, with
  the values' names from the client's files (`enriched`) beside them.

The crate reads the client through `ddon-client`, so a file held in memory exports as one on
disk does. It reads no file, starts no process and takes no path.

The repository: <https://github.com/ddon-research/ddon-client-explorer>.

## Licence

MIT (`LICENSE`).
