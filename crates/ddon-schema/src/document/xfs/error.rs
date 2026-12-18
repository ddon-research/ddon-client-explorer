use crate::xfs::ScalarBytesError;

/// Why a standalone XFS document could not be converted between its model and readable forms.
#[derive(Debug, thiserror::Error)]
pub enum XfsDocumentError {
    /// A JSON value failed to serialize or deserialize.
    #[error("{0}")]
    Json(#[from] serde_json::Error),
    /// A named field or path failed to deserialize.
    #[error("{field}: {source}")]
    FieldDeserialize {
        /// Field or path name.
        field: String,
        /// Underlying JSON error.
        #[source]
        source: serde_json::Error,
    },
    /// A required field on the XFS graph was absent.
    #[error("the graph has no `{0}`")]
    MissingGraphField(String),
    /// The graph database has duplicate type or property names.
    #[error("the readable form names each type and property once, but the graph has a {name}")]
    NonUniqueReadableNames {
        /// Kind of duplicate name.
        name: &'static str,
    },
    /// The object count exceeded `u32::MAX`.
    #[error("too many objects")]
    TooManyObjects,
    /// A `$ref` id had no matching object in the graph.
    #[error("$ref: no object of the graph has the id {0}")]
    UnknownRefId(u16),
    /// An object node was not a map, `null`, or a `$ref` wrapper.
    #[error("{at}: an object is a map, `null` or `{{\"$ref\": id}}`")]
    ExpectedObject {
        /// Path to the node.
        at: String,
    },
    /// A node at `at` failed to deserialize.
    #[error("{at}: {source}")]
    AtDeserialize {
        /// Path to the node.
        at: String,
        /// Underlying JSON error.
        #[source]
        source: serde_json::Error,
    },
    /// An object had no `$class` field.
    #[error("{at}: an object names its `$class`")]
    MissingClassName {
        /// Path to the node.
        at: String,
    },
    /// An object's `$class` was not present in the graph's type table.
    #[error("{at}: no type of the graph is the class `{class}`")]
    UnknownClassName {
        /// Path to the node.
        at: String,
        /// Missing class name.
        class: String,
    },
    /// The type index exceeded `u16::MAX`.
    #[error("{at}: too many types")]
    TooManyTypes {
        /// Path to the node.
        at: String,
    },
    /// The object index exceeded `u16::MAX`.
    #[error("{at}: too many objects")]
    TooManyObjectsAt {
        /// Path to the node.
        at: String,
    },
    /// A graph with an explicit `max_object_id` omitted `$id` on an object.
    #[error("{at}: a graph with `max_object_id` gives each object its `$id`")]
    MissingObjectId {
        /// Path to the node.
        at: String,
    },
    /// An object's `$id` did not match its write-order index.
    #[error("{at}.$id: {id} is not the object's place in the write order, {place}")]
    UnexpectedObjectId {
        /// Path to the node.
        at: String,
        /// Explicit id given.
        id: u16,
        /// Expected write-order id.
        place: u16,
    },
    /// A resolved type index had no corresponding entry in the object table.
    #[error("{at}: no type {index}")]
    MissingObjectType {
        /// Path to the node.
        at: String,
        /// Missing type index.
        index: usize,
    },
    /// An object contained unexpected property keys.
    #[error("{at}: `{class}` has no property {unknown:?}")]
    UnknownProperties {
        /// Path to the node.
        at: String,
        /// Object's class name.
        class: String,
        /// Unknown property keys.
        unknown: Vec<String>,
    },
    /// A required property key was absent from an object.
    #[error("{at}: `{class}` holds its property `{property}`")]
    MissingProperty {
        /// Path to the node.
        at: String,
        /// Object's class name.
        class: String,
        /// Missing property key.
        property: String,
    },
    /// A repeated property key did not contain the expected number of values.
    #[error(
        "{at}.{key}: the file holds `{key}` {count} times, at fixed places; its list keeps {count} values"
    )]
    SharedPropertyCount {
        /// Path to the node.
        at: String,
        /// Repeated property key.
        key: String,
        /// Expected count.
        count: usize,
    },
    /// A repeated property list ran out of values.
    #[error("{at}.{key}: too few values")]
    TooFewSharedValues {
        /// Path to the node.
        at: String,
        /// Repeated property key.
        key: String,
    },
    /// A property reference list lacked a `$properties` wrapper.
    #[error("{at}: a property reference list is `{{\"$properties\": […]}}`")]
    ExpectedPropertiesWrapper {
        /// Path to the property value.
        at: String,
    },
    /// A custom value list lacked a `$custom` wrapper.
    #[error("{at}: a custom value list is `{{\"$custom\": […]}}`")]
    ExpectedCustomWrapper {
        /// Path to the property value.
        at: String,
    },
    /// A `$raw` value's `type` differed from the property's type.
    #[error("{at}.$raw.type: {given} is not the property's type, {expected}")]
    RawTypeMismatch {
        /// Path to the property value.
        at: String,
        /// Given type code.
        given: u8,
        /// Expected type code.
        expected: u8,
    },
    /// An unmapped property type was not written as `$raw`.
    #[error("{at}: a value of the type {kind} is `{{\"$raw\": …}}`")]
    ExpectedRawWrapper {
        /// Path to the property value.
        at: String,
        /// Property type code.
        kind: u8,
    },
    /// Encoding an element value at `at` failed.
    #[error("{at}: {source}")]
    ElementAt {
        /// Path to the property value.
        at: String,
        /// Underlying element error.
        #[source]
        source: Box<Self>,
    },
    /// Converting element item `index` from JSON failed.
    #[error("[{index}]: {source}")]
    ElementItem {
        /// Item index.
        index: usize,
        /// Underlying element error.
        #[source]
        source: Box<Self>,
    },
    /// Encoding element item `index` to bytes failed.
    #[error("[{index}]: {source}")]
    ElementItemBytes {
        /// Item index.
        index: usize,
        /// Underlying scalar encoding error.
        #[source]
        source: ScalarBytesError,
    },
    /// An element array exceeded `u32::MAX` items.
    #[error("too many values")]
    TooManyValues,
    /// Expected a JSON boolean.
    #[error("a bool is `true` or `false`")]
    ExpectedBool,
    /// Expected a JSON unsigned integer.
    #[error("an unsigned integer")]
    ExpectedUnsigned,
    /// Expected a JSON signed integer.
    #[error("an integer")]
    ExpectedSigned,
    /// Expected a JSON number.
    #[error("a number")]
    ExpectedNumber,
    /// Expected a `#rrggbbaa` color string.
    #[error("a colour is `\"#rrggbbaa\"`")]
    ExpectedColor,
    /// Parsing a hex color integer failed.
    #[error("{0}")]
    ParseInt(#[from] std::num::ParseIntError),
    /// Expected a float vector of a fixed length.
    #[error("a vector of {count} floats")]
    FloatVectorLength {
        /// Required float count.
        count: usize,
    },
    /// Expected a JSON object for a struct value.
    #[error("a struct is a map of its fields")]
    ExpectedStructMap,
    /// A struct object had the wrong number of fields.
    #[error("a struct holds the fields {fields:?}")]
    StructFieldCount {
        /// Expected field names.
        fields: Vec<&'static str>,
    },
    /// A struct object omitted an expected field.
    #[error("the struct holds its field `{field}`")]
    MissingStructField {
        /// Missing field name.
        field: &'static str,
    },
    /// A struct field did not contain the expected number of floats.
    #[error("`{field}` holds {count} floats")]
    StructFieldFloatCount {
        /// Field name.
        field: &'static str,
        /// Required float count.
        count: usize,
    },
}
