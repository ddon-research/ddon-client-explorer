# ddon-client-api

The ports of Dragon's Dogma Online's client storage. A `ByteSource` reads a byte range of an
archive or a loose file by its name, or gives the range as a stream (`io::Read`) that reads in
chunks and stops when it is dropped. A `ResourceIndex` maps a resource's key to the records
that hold it, and carries the client build it indexes. Archives are named by their path under
the client's `rom` folder as a string, so an archive read from disk and one held in memory have
one name.

The implementations are `ddon-client`'s (`MemorySource`, the archive index) and
`ddon-client-fs`'s (`FsSource`, the client folder on disk). The crate reads no file and starts
no process.

The repository: <https://github.com/ddon-research/ddon-client-explorer>.

## Licence

MIT (`LICENSE`).
