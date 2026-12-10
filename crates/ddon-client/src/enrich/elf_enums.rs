//! Out-of-closure enum tables from the client binary whose fields are proved by their readers.
//!
//! Each entry holds `(enum, [(value, enumerator)])` in declaration order.

pub(crate) const ENUMS: [(&str, &[(i64, &str)]); 3] = [
    (
        "PW_ACT_SW_TYPE",
        &[
            (0, "PW_ACT_SW_TYPE_MOVE_WALK"),
            (1, "PW_ACT_SW_TYPE_MOVE_RUN"),
            (2, "PW_ACT_SW_TYPE_DRAWN_WEAPON"),
            (3, "PW_ACT_SW_TYPE_PAY_WEAPON"),
            (4, "PW_ACT_SW_TYPE_ACTION"),
            (5, "PW_ACT_SW_TYPE_NO_WAIT"),
            (6, "PW_ACT_SW_TYPE_NUM"),
        ],
    ),
    (
        "SCENARIO_CHECK_ENUM",
        &[
            (0, "SCENARIO_CHECK_OR"),
            (1, "SCENARIO_CHECK_AND"),
            (2, "SCENARIO_CHECK_EACH"),
        ],
    ),
    (
        "SCENARIO_STATUS_FLAG",
        &[
            (0, "SCENARIO_STATUS_NONE"),
            (1, "SCENARIO_STATUS_HIT"),
            (2, "SCENARIO_STATUS_DEAD"),
            (4, "SCENARIO_STATUS_SLEEP"),
            (8, "SCENARIO_STATUS_DONE"),
            (16, "SCENARIO_STATUS_DO"),
            (32, "SCENARIO_STATUS_BURIAL"),
            (64, "SCENARIO_STATUS_DEL_EV_START"),
            (128, "SCENARIO_STATUS_INIT"),
            (256, "SCENARIO_STATUS_GAME_STOP"),
        ],
    ),
];
