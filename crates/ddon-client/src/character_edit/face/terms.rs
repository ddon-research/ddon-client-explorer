//! The face sliders' terms: each a constraint's translation or scale component moved by a
//! slider times a factor, and each a rotation of a constraint by a slider times an angle in
//! degrees, grouped by the function that applies them, each with the address of its statement.

use super::{Axis, Input, Member, Term, Turn};

use Axis::{X, Y, Z};
use Member::{Scale, Trans};

/// A term on a slider's value.
const fn v(cns: u8, member: Member, axis: Axis, value: &'static str, factor: f32) -> Term {
    Term {
        cns,
        member,
        axis,
        input: Input::Value(value),
        factor,
    }
}

/// A term on `mMabisasijyouge` as `cpCharacterEdit::calcMemoto` reads it: half its negation
/// at or under 0, its negation above.
const fn depth(cns: u8, member: Member, axis: Axis, factor: f32) -> Term {
    Term {
        cns,
        member,
        axis,
        input: Input::BrowDepth,
        factor,
    }
}

/// The translation and scale terms, in the order `cpCharacterEdit::calcFacialEdit` applies them.
#[rustfmt::skip]
pub(super) const TERMS: [Term; 306] = [
    // cpCharacterEdit::calcFacialEdit (0x45f630)
    v(110, Scale, X, "mSokutoubu", 0.4), // 0x45ffb6
    v(111, Trans, Z, "mHitai", 2.172), // 0x45ffe9
    v(111, Scale, X, "mSokutoubu", 0.2), // 0x460009
    v(69, Trans, Y, "mMayukaiten", -0.02), // 0x460058
    v(70, Trans, Y, "mMayukaiten", -0.5), // 0x46007c
    v(71, Trans, Y, "mMayukaiten", 0.2), // 0x4600a0
    v(72, Trans, Y, "mMayukaiten", 0.2), // 0x4600c4
    v(73, Trans, Y, "mMayukaiten", -0.5), // 0x4600e8
    v(74, Trans, Y, "mMayukaiten", 0.2), // 0x46010c
    v(75, Trans, Y, "mMayukaiten", 0.2), // 0x460130
    v(120, Trans, Y, "mMikentakasa", -0.6), // 0x460177
    v(120, Scale, X, "mMikenhaba", 0.78), // 0x46018f
    v(121, Trans, Y, "mMikentakasa", -0.3), // 0x4601b3
    v(121, Scale, X, "mMikenhaba", 0.17), // 0x4601cb
    v(124, Trans, Y, "mMikenhaba", -0.35), // 0x4601ef
    v(125, Trans, X, "mMikenhaba", 0.35), // 0x460213
    // cpCharacterEdit::calcMemoto (0x461300)
    v(69, Trans, Y, "mMimijyouge", 0.6), // 0x461367
    v(69, Trans, Y, "mMabisasijyouge", 1.1), // 0x461367
    depth(69, Trans, Z, 1.45), // 0x46137f
    v(69, Scale, X, "mKannkaku", 0.2), // 0x461397
    v(70, Trans, X, "mKannkaku", -0.5), // 0x4613bb
    v(70, Trans, Y, "mMimijyouge", 0.6), // 0x4613df
    v(70, Trans, Y, "mMabisasijyouge", 1.25), // 0x4613df
    depth(70, Trans, Z, 1.2), // 0x4613f7
    v(71, Trans, X, "mKannkaku", -0.5), // 0x46141b
    v(71, Trans, Y, "mMimijyouge", 0.6), // 0x461437
    v(71, Trans, Y, "mMabisasijyouge", 1.0), // 0x461437
    depth(71, Trans, Z, 0.0), // 0x46144f
    v(72, Trans, X, "mKannkaku", -0.5), // 0x461473
    v(72, Trans, Y, "mMimijyouge", 0.6), // 0x461497
    v(72, Trans, Y, "mMabisasijyouge", 0.8), // 0x461497
    depth(72, Trans, Z, 0.0), // 0x4614af
    v(73, Trans, X, "mKannkaku", 0.5), // 0x4614d3
    v(73, Trans, Y, "mMimijyouge", 0.6), // 0x4614f7
    v(73, Trans, Y, "mMabisasijyouge", 1.25), // 0x4614f7
    depth(73, Trans, Z, 1.2), // 0x46150f
    v(74, Trans, X, "mKannkaku", 0.5), // 0x461533
    v(74, Trans, Y, "mMimijyouge", 0.6), // 0x46154f
    v(74, Trans, Y, "mMabisasijyouge", 1.0), // 0x46154f
    depth(74, Trans, Z, 0.0), // 0x461567
    v(75, Trans, X, "mKannkaku", 0.5), // 0x46158b
    v(75, Trans, Y, "mMimijyouge", 0.6), // 0x4615af
    v(75, Trans, Y, "mMabisasijyouge", 0.8), // 0x4615af
    depth(75, Trans, Z, 0.0), // 0x4615c7
    v(76, Trans, X, "mKannkaku", -0.6), // 0x4615eb
    v(76, Trans, Y, "mMimijyouge", 0.6), // 0x461603
    v(77, Trans, X, "mKannkaku", -0.6), // 0x461627
    v(77, Trans, Y, "mMimijyouge", 0.6), // 0x46163f
    v(78, Trans, X, "mKannkaku", -0.6), // 0x461663
    v(78, Trans, Y, "mMimijyouge", 0.6), // 0x46167b
    v(79, Trans, X, "mKannkaku", -0.6), // 0x46169f
    v(79, Trans, Y, "mMimijyouge", 0.6), // 0x4616b7
    v(80, Trans, X, "mKannkaku", -0.6), // 0x4616db
    v(80, Trans, Y, "mMimijyouge", 0.6), // 0x4616f3
    v(81, Trans, X, "mKannkaku", -0.6), // 0x461717
    v(81, Trans, Y, "mMimijyouge", 0.6), // 0x46172f
    v(82, Trans, X, "mKannkaku", -0.6), // 0x461753
    v(82, Trans, Y, "mMimijyouge", 0.6), // 0x46176b
    v(83, Trans, X, "mKannkaku", 0.6), // 0x461793
    v(83, Trans, Y, "mMimijyouge", 0.6), // 0x4617a7
    v(84, Trans, X, "mKannkaku", 0.6), // 0x4617cf
    v(84, Trans, Y, "mMimijyouge", 0.6), // 0x4617e3
    v(85, Trans, X, "mKannkaku", 0.6), // 0x46180b
    v(85, Trans, Y, "mMimijyouge", 0.6), // 0x46181f
    v(86, Trans, X, "mKannkaku", 0.6), // 0x461847
    v(86, Trans, Y, "mMimijyouge", 0.6), // 0x46185b
    v(87, Trans, X, "mKannkaku", 0.6), // 0x461883
    v(87, Trans, Y, "mMimijyouge", 0.6), // 0x461897
    v(88, Trans, X, "mKannkaku", 0.6), // 0x4618bf
    v(88, Trans, Y, "mMimijyouge", 0.6), // 0x4618d3
    v(89, Trans, X, "mKannkaku", 0.6), // 0x4618fb
    v(89, Trans, Y, "mMimijyouge", 0.6), // 0x46190f
    v(92, Trans, X, "mKannkaku", -0.95), // 0x461933
    v(92, Trans, Y, "mMimijyouge", 0.89), // 0x46194b
    v(93, Trans, X, "mKannkaku", 0.95), // 0x46196f
    v(93, Trans, Y, "mMimijyouge", 0.89), // 0x461987
    v(110, Scale, X, "mKannkaku", 0.15), // 0x4619ab
    v(111, Trans, Y, "mMimijyouge", 0.2), // 0x4619db
    v(111, Trans, Y, "mMabisasijyouge", 0.8), // 0x4619db
    depth(111, Trans, Z, 1.2), // 0x4619f3
    v(111, Scale, X, "mKannkaku", 0.1), // 0x461a0b
    v(112, Trans, X, "mKannkaku", -0.2), // 0x461a2f
    v(112, Trans, Y, "mMimijyouge", 0.6), // 0x461a47
    v(113, Trans, X, "mKannkaku", 0.2), // 0x461a6b
    v(113, Trans, Y, "mMimijyouge", 0.6), // 0x461a83
    v(116, Trans, X, "mKannkaku", -0.6), // 0x461aa7
    v(116, Trans, Y, "mMimijyouge", 0.6), // 0x461abf
    v(117, Trans, X, "mKannkaku", 0.6), // 0x461ae7
    v(117, Trans, Y, "mMimijyouge", 0.6), // 0x461afb
    v(120, Trans, Y, "mMimijyouge", 0.6), // 0x461b2b
    v(120, Trans, Y, "mMabisasijyouge", 0.4), // 0x461b2b
    depth(120, Trans, Z, 1.5), // 0x461b43
    v(120, Scale, X, "mKannkaku", 0.1), // 0x461b5b
    v(121, Trans, Y, "mMimijyouge", 0.18), // 0x461b7f
    depth(121, Trans, Z, 0.6), // 0x461b97
    v(121, Scale, X, "mKannkaku", 0.1), // 0x461baf
    v(124, Trans, X, "mKannkaku", -0.37), // 0x461bd3
    v(124, Trans, Y, "mMimijyouge", 0.6), // 0x461beb
    v(125, Trans, X, "mKannkaku", 0.37), // 0x461c0f
    v(125, Trans, Y, "mMimijyouge", 0.6), // 0x461c27
    // cpCharacterEdit::calcHoho (0x461c30)
    v(90, Trans, Y, "mHanakuchijyouge", -1.08), // 0x461c77
    v(90, Trans, Z, "mAgozengo", 0.5), // 0x461c8f
    v(91, Trans, Y, "mHanakuchijyouge", -1.08), // 0x461cb3
    v(91, Trans, Z, "mAgozengo", 0.5), // 0x461ccb
    v(92, Trans, Y, "mHanakuchijyouge", -0.14), // 0x461cef
    v(92, Trans, Z, "mAgozengo", 0.1), // 0x461d07
    v(93, Trans, Y, "mHanakuchijyouge", -0.14), // 0x461d3b
    v(93, Trans, Z, "mAgozengo", 0.1), // 0x461d53
    v(94, Trans, Y, "mHanakuchijyouge", -1.08), // 0x461d77
    v(94, Trans, Z, "mAgozengo", 1.4), // 0x461d8f
    v(95, Trans, Y, "mHanakuchijyouge", -1.08), // 0x461dbf
    v(95, Trans, Y, "mAgosakijyouge", -1.4), // 0x461dbf
    v(95, Trans, Z, "mAgozengo", 1.4), // 0x461de3
    v(95, Trans, Z, "mAgosakijyouge", -0.03), // 0x461de3
    v(96, Trans, Y, "mHanakuchijyouge", -1.08), // 0x461e07
    v(96, Trans, Z, "mAgozengo", 1.25), // 0x461e1f
    v(97, Trans, Y, "mHanakuchijyouge", -1.08), // 0x461e43
    v(97, Trans, Z, "mAgozengo", 1.25), // 0x461e5b
    v(98, Trans, Y, "mHanakuchijyouge", -1.08), // 0x461e7f
    v(98, Trans, Z, "mAgozengo", 1.25), // 0x461e97
    v(121, Trans, Z, "mAgozengo", 0.1), // 0x461ebb
    v(122, Trans, Y, "mHanakuchijyouge", -1.08), // 0x461edf
    v(122, Trans, Z, "mAgozengo", 0.5), // 0x461ef7
    v(123, Trans, Y, "mHanakuchijyouge", -1.08), // 0x461f1b
    v(123, Trans, Z, "mAgozengo", 0.9), // 0x461f33
    v(124, Trans, Y, "mHanakuchijyouge", -0.14), // 0x461f57
    v(124, Trans, Z, "mAgozengo", 0.2), // 0x461f6f
    v(125, Trans, Y, "mHanakuchijyouge", -0.14), // 0x461f93
    v(125, Trans, Z, "mAgozengo", 0.2), // 0x461fab
    v(126, Trans, Y, "mHanakuchijyouge", -1.08), // 0x461fcf
    v(126, Trans, Z, "mAgozengo", 0.9), // 0x461fe7
    v(127, Trans, Y, "mHanakuchijyouge", -1.08), // 0x46200b
    v(127, Trans, Z, "mAgozengo", 0.9), // 0x462023
    v(128, Trans, Y, "mHanakuchijyouge", -1.08), // 0x462047
    v(128, Trans, Z, "mAgozengo", 0.7), // 0x46205f
    v(129, Trans, Y, "mHanakuchijyouge", -1.08), // 0x462083
    v(129, Trans, Z, "mAgozengo", 0.7), // 0x46209b
    v(131, Trans, Y, "mAgosakijyouge", -2.28), // 0x4620bf
    v(131, Trans, Z, "mAgosakijyouge", 1.36), // 0x4620d7
    v(131, Scale, X, "mAgosakihaba", 0.67), // 0x4620ef
    v(132, Trans, Y, "mHanakuchijyouge", -1.08), // 0x462113
    v(132, Trans, Z, "mAgozengo", 1.25), // 0x46212b
    // cpCharacterEdit::calcMe (0x462140)
    v(76, Trans, X, "mMeookisa", -0.04), // 0x4621c4
    v(76, Trans, Y, "mMeookisa", 0.02), // 0x4621dc
    v(76, Trans, Z, "mMeookisa", -0.36), // 0x4621f4
    v(76, Scale, X, "mMeookisa", 0.23), // 0x46220c
    v(76, Scale, Y, "mMeookisa", 0.23), // 0x46221c
    v(76, Scale, Z, "mMeookisa", 0.23), // 0x46222c
    v(77, Trans, X, "mMeookisa", 0.3), // 0x462264
    v(77, Trans, Y, "mMeookisa", -0.1), // 0x46227c
    v(77, Trans, Z, "mMeookisa", -0.04), // 0x462294
    v(78, Trans, X, "mMekaiten", 0.09), // 0x4623cf
    v(78, Trans, X, "mMeookisa", 0.13), // 0x4623cf
    v(78, Trans, Y, "mMekaiten", -0.13), // 0x4623f3
    v(78, Trans, Y, "mMeookisa", 0.1), // 0x4623f3
    v(78, Trans, Z, "mMeookisa", 0.03), // 0x46240b
    v(79, Trans, X, "mMekaiten", 0.1), // 0x46253e
    v(79, Trans, X, "mMeookisa", -0.15), // 0x46253e
    v(79, Trans, Y, "mMekaiten", 0.15), // 0x462556
    v(79, Trans, Z, "mMeookisa", 0.07), // 0x46256e
    v(80, Trans, X, "mMekaiten", 0.05), // 0x4626a1
    v(80, Trans, X, "mMeookisa", -0.3), // 0x4626a1
    v(80, Trans, Y, "mMekaiten", 0.37), // 0x4626b9
    v(80, Trans, Z, "mMeookisa", -0.18), // 0x4626d1
    v(81, Trans, X, "mMekaiten", -0.09), // 0x462804
    v(81, Trans, X, "mMeookisa", -0.11), // 0x462804
    v(81, Trans, Y, "mMekaiten", 0.15), // 0x462828
    v(81, Trans, Y, "mMeookisa", -0.1), // 0x462828
    v(81, Trans, Z, "mMeookisa", -0.01), // 0x462840
    v(82, Trans, X, "mMekaiten", -0.15), // 0x462973
    v(82, Trans, X, "mMeookisa", 0.1), // 0x462973
    v(82, Trans, Y, "mMekaiten", -0.13), // 0x462997
    v(82, Trans, Y, "mMeookisa", -0.1), // 0x462997
    v(82, Trans, Z, "mMeookisa", 0.01), // 0x4629af
    v(83, Trans, X, "mMeookisa", 0.04), // 0x462ace
    v(83, Trans, Y, "mMeookisa", 0.02), // 0x462ae6
    v(83, Trans, Z, "mMeookisa", -0.36), // 0x462afe
    v(83, Scale, X, "mMeookisa", 0.23), // 0x462b16
    v(83, Scale, Y, "mMeookisa", 0.23), // 0x462b26
    v(83, Scale, Z, "mMeookisa", 0.23), // 0x462b36
    v(84, Trans, X, "mMeookisa", -0.3), // 0x462b5e
    v(84, Trans, Y, "mMeookisa", -0.1), // 0x462b76
    v(84, Trans, Z, "mMeookisa", -0.04), // 0x462b8e
    v(85, Trans, X, "mMekaiten", -0.09), // 0x462cdc
    v(85, Trans, X, "mMeookisa", -0.13), // 0x462cdc
    v(85, Trans, Y, "mMekaiten", -0.13), // 0x462cfc
    v(85, Trans, Y, "mMeookisa", 0.1), // 0x462cfc
    v(85, Trans, Z, "mMeookisa", 0.03), // 0x462d14
    v(86, Trans, X, "mMekaiten", -0.1), // 0x462e5a
    v(86, Trans, X, "mMeookisa", 0.15), // 0x462e5a
    v(86, Trans, Y, "mMekaiten", 0.15), // 0x462e6e
    v(86, Trans, Z, "mMeookisa", 0.07), // 0x462e86
    v(87, Trans, X, "mMekaiten", -0.05), // 0x462fc8
    v(87, Trans, X, "mMeookisa", 0.3), // 0x462fc8
    v(87, Trans, Y, "mMekaiten", 0.37), // 0x462fe0
    v(87, Trans, Z, "mMeookisa", -0.18), // 0x462ff8
    v(88, Trans, X, "mMekaiten", 0.09), // 0x46313a
    v(88, Trans, X, "mMeookisa", 0.11), // 0x46313a
    v(88, Trans, Y, "mMekaiten", 0.15), // 0x46315e
    v(88, Trans, Y, "mMeookisa", -0.1), // 0x46315e
    v(88, Trans, Z, "mMeookisa", -0.01), // 0x463176
    v(89, Trans, X, "mMekaiten", 0.15), // 0x4632b8
    v(89, Trans, X, "mMeookisa", -0.1), // 0x4632b8
    v(89, Trans, Y, "mMekaiten", -0.13), // 0x4632d4
    v(89, Trans, Y, "mMeookisa", -0.1), // 0x4632d4
    v(89, Trans, Z, "mMeookisa", 0.01), // 0x4632ec
    v(116, Trans, Z, "mMeookisa", -0.2), // 0x46341a
    v(116, Scale, X, "mMeookisa", 0.14), // 0x463540
    v(116, Scale, Y, "mMeookisa", 0.14), // 0x463550
    v(116, Scale, Z, "mMeookisa", 0.14), // 0x463560
    v(117, Trans, Z, "mMeookisa", -0.2), // 0x463588
    v(117, Scale, X, "mMeookisa", 0.14), // 0x4636ae
    v(117, Scale, Y, "mMeookisa", 0.14), // 0x4636be
    v(117, Scale, Z, "mMeookisa", 0.14), // 0x4636ce
    v(118, Scale, X, "mHitomiookisa", 0.3), // 0x463706
    v(118, Scale, X, "mMeookisa", 0.23), // 0x463706
    v(118, Scale, Y, "mHitomiookisa", 0.3), // 0x46371a
    v(118, Scale, Y, "mMeookisa", 0.23), // 0x46371a
    v(118, Scale, Z, "mHitomiookisa", 0.3), // 0x46372e
    v(118, Scale, Z, "mMeookisa", 0.23), // 0x46372e
    v(119, Scale, X, "mHitomiookisa", 0.3), // 0x46375e
    v(119, Scale, X, "mMeookisa", 0.23), // 0x46375e
    v(119, Scale, Y, "mHitomiookisa", 0.3), // 0x463772
    v(119, Scale, Y, "mMeookisa", 0.23), // 0x463772
    v(119, Scale, Z, "mHitomiookisa", 0.3), // 0x463786
    v(119, Scale, Z, "mMeookisa", 0.23), // 0x463786
    // cpCharacterEdit::calcMimi (0x4637b0)
    v(112, Scale, X, "mMimiookisa", 0.3), // 0x463881
    v(112, Scale, Y, "mMimiookisa", 0.3), // 0x463891
    v(112, Scale, Z, "mMimiookisa", 0.3), // 0x4638a6
    v(113, Scale, X, "mMimiookisa", 0.3), // 0x463944
    v(113, Scale, Y, "mMimiookisa", 0.3), // 0x463954
    v(113, Scale, Z, "mMimiookisa", 0.3), // 0x463964
    v(114, Trans, X, "mElfmimi", -3.05), // 0x46398d
    v(114, Trans, Y, "mElfmimi", 2.83), // 0x4639a5
    v(114, Trans, Z, "mElfmimi", -3.98), // 0x4639bd
    v(115, Trans, X, "mElfmimi", 3.05), // 0x4639e1
    v(115, Trans, Y, "mElfmimi", 2.83), // 0x4639f9
    v(115, Trans, Z, "mElfmimi", -3.98), // 0x463a11
    // cpCharacterEdit::calcUehoho (0x463a40)
    v(92, Trans, X, "mHohoboneryou", -2.71), // 0x463a77
    v(92, Trans, Y, "mHohobonejyouge", -1.24), // 0x463a8f
    v(92, Trans, Z, "mHohoboneryou", 1.22), // 0x463aa7
    v(93, Trans, X, "mHohoboneryou", 2.71), // 0x463acb
    v(93, Trans, Y, "mHohobonejyouge", -1.24), // 0x463ae3
    v(93, Trans, Z, "mHohoboneryou", 1.22), // 0x463afb
    v(124, Trans, Y, "mHohobonejyouge", -0.556), // 0x463b1f
    v(124, Trans, Z, "mHohoboneryou", 0.39), // 0x463b37
    v(125, Trans, Y, "mHohobonejyouge", -0.556), // 0x463b5b
    v(125, Trans, Z, "mHohoboneryou", 0.39), // 0x463b73
    // cpCharacterEdit::calcShitahoho (0x463b80)
    v(126, Trans, X, "mHohoniku", -0.6), // 0x463bbf
    v(126, Trans, Y, "mHohoniku", -0.24), // 0x463be3
    v(126, Trans, Y, "mErahonejyouge", -0.4), // 0x463be3
    v(126, Trans, Z, "mHohoniku", 1.0), // 0x463bf7
    v(126, Trans, Z, "mHohoniku", 1.0), // 0x463bf7
    v(127, Trans, X, "mHohoniku", 0.6), // 0x463c1b
    v(127, Trans, Y, "mHohoniku", -0.24), // 0x463c3f
    v(127, Trans, Y, "mErahonejyouge", -0.4), // 0x463c3f
    v(127, Trans, Z, "mHohoniku", 1.0), // 0x463c53
    v(127, Trans, Z, "mHohoniku", 1.0), // 0x463c53
    v(128, Trans, X, "mHohoniku", -3.17), // 0x463c77
    v(128, Trans, Y, "mHohoniku", -1.95), // 0x463c9b
    v(128, Trans, Y, "mErahonejyouge", -0.4), // 0x463c9b
    v(128, Trans, Z, "mHohoniku", 1.8), // 0x463cb3
    v(129, Trans, X, "mHohoniku", 3.17), // 0x463cd7
    v(129, Trans, Y, "mHohoniku", -1.95), // 0x463cfb
    v(129, Trans, Y, "mErahonejyouge", -0.4), // 0x463cfb
    v(129, Trans, Z, "mHohoniku", 1.8), // 0x463d13
    v(130, Trans, Y, "mErahonejyouge", -2.85), // 0x463d37
    v(130, Scale, X, "mErahonehaba", 0.4), // 0x463d4f
    // cpCharacterEdit::calcHana (0x463d60)
    v(90, Trans, X, "mHanahaba", -0.6), // 0x463dce
    v(90, Trans, Y, "mHanajyouge", 0.69), // 0x463df7
    v(90, Trans, Y, "mHanakakudo", -0.03), // 0x463df7
    v(91, Trans, X, "mHanahaba", 0.6), // 0x463f1f
    v(91, Trans, Y, "mHanajyouge", 0.69), // 0x463f48
    v(91, Trans, Y, "mHanakakudo", -0.03), // 0x463f48
    v(120, Trans, Z, "mHanatakasa", 0.7), // 0x464071
    v(121, Trans, Z, "mHanatakasa", 0.8), // 0x46409e
    v(121, Scale, X, "mHanahaba", 0.3), // 0x4641bb
    v(122, Trans, Y, "mHanajyouge", 0.69), // 0x4641f4
    v(122, Trans, Y, "mHanakakudo", 0.75), // 0x4641f4
    v(122, Trans, Z, "mHanatakasa", 1.04), // 0x464211
    v(122, Scale, X, "mHanahaba", 0.4), // 0x464329
    v(123, Trans, Y, "mHanajyouge", 0.69), // 0x464351
    v(123, Trans, Z, "mHanatakasa", 0.2), // 0x46436e
    v(123, Scale, X, "mHanahaba", 0.3), // 0x464477
    v(124, Trans, X, "mHanahaba", -0.5), // 0x46449b
    v(125, Trans, X, "mHanahaba", 0.5), // 0x4644bf
    // cpCharacterEdit::calcKuchi (0x4644f0)
    v(96, Trans, X, "mKuchihaba", -0.54), // 0x464527
    v(97, Scale, X, "mKuchihaba", 0.32), // 0x46454b
    v(98, Trans, X, "mKuchihaba", 0.54), // 0x46456f
    v(99, Trans, Y, "mKuchiatsusa", 0.48), // 0x464593
    v(100, Trans, Y, "mKuchiatsusa", 0.48), // 0x4645b7
    v(100, Scale, X, "mKuchihaba", 0.32), // 0x4645cf
    v(101, Trans, Y, "mKuchiatsusa", 0.48), // 0x4645f3
    v(102, Trans, X, "mKuchihaba", -0.78), // 0x464617
    v(103, Trans, X, "mKuchihaba", 0.78), // 0x46463b
    v(104, Trans, X, "mKuchihaba", -0.27), // 0x46465f
    v(105, Scale, X, "mKuchihaba", 0.28), // 0x464683
    v(106, Trans, X, "mKuchihaba", 0.27), // 0x4646a7
    v(107, Trans, Y, "mKuchiatsusa", -0.57), // 0x4646cb
    v(108, Trans, Y, "mKuchiatsusa", -0.57), // 0x4646ef
    v(108, Scale, X, "mKuchihaba", 0.28), // 0x464707
    v(109, Trans, Y, "mKuchiatsusa", -0.57), // 0x46472b
    v(126, Trans, X, "mKuchihaba", -0.45), // 0x46474f
    v(127, Trans, X, "mKuchihaba", 0.45), // 0x464773
    v(132, Scale, X, "mKuchihaba", 0.16), // 0x464797
    v(133, Scale, X, "mKuchihaba", 0.11), // 0x4647bb
];

/// The rotations: `mQuat` times the rotation about the axis by the slider times the degrees
/// (`nDDOMath::calcQuaternionFromRotationX` 0x5b2f50, `Z` 0x5b3000; the ears' about `Y`).
#[rustfmt::skip]
pub(super) const TURNS: [Turn; 21] = [
    // cpCharacterEdit::calcMe (0x462140)
    Turn { cns: 77, axis: Z, value: "mMekaiten", degrees: -10.0 }, // 0x4622c0
    Turn { cns: 78, axis: Z, value: "mMekaiten", degrees: -16.5 }, // 0x46242f
    Turn { cns: 79, axis: Z, value: "mMekaiten", degrees: -16.5 }, // 0x462592
    Turn { cns: 80, axis: Z, value: "mMekaiten", degrees: -16.5 }, // 0x4626f5
    Turn { cns: 81, axis: Z, value: "mMekaiten", degrees: -16.5 }, // 0x462864
    Turn { cns: 82, axis: Z, value: "mMekaiten", degrees: -16.5 }, // 0x4629d3
    Turn { cns: 84, axis: Z, value: "mMekaiten", degrees: 10.0 }, // 0x462bbd
    Turn { cns: 85, axis: Z, value: "mMekaiten", degrees: 16.5 }, // 0x462d3b
    Turn { cns: 86, axis: Z, value: "mMekaiten", degrees: 16.5 }, // 0x462ead
    Turn { cns: 87, axis: Z, value: "mMekaiten", degrees: 16.5 }, // 0x46301f
    Turn { cns: 88, axis: Z, value: "mMekaiten", degrees: 16.5 }, // 0x46319d
    Turn { cns: 89, axis: Z, value: "mMekaiten", degrees: 16.5 }, // 0x463313
    Turn { cns: 116, axis: Z, value: "mMekaiten", degrees: -6.0 }, // 0x463449
    Turn { cns: 117, axis: Z, value: "mMekaiten", degrees: 6.0 }, // 0x4635b7
    // cpCharacterEdit::calcMimi (0x4637b0)
    Turn { cns: 112, axis: Y, value: "mMimimuki", degrees: 35.0 }, // 0x463806
    Turn { cns: 113, axis: Y, value: "mMimimuki", degrees: -35.0 }, // 0x4638d3
    // cpCharacterEdit::calcHana (0x463d60)
    Turn { cns: 90, axis: X, value: "mHanakakudo", degrees: -15.12 }, // 0x463e1d
    Turn { cns: 91, axis: X, value: "mHanakakudo", degrees: -15.12 }, // 0x463f6e
    Turn { cns: 121, axis: X, value: "mHanakakudo", degrees: -7.7 }, // 0x4640c9
    Turn { cns: 122, axis: X, value: "mHanakakudo", degrees: -18.83 }, // 0x464237
    Turn { cns: 123, axis: X, value: "mHanakakudo", degrees: -20.15 }, // 0x46438f
];
