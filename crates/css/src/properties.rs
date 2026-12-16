//! # CSS Properties & Computed Style Engine
//!
//! Normative computation of property values per CSS Cascading and Inheritance Level 4,
//! CSS Values and Units Level 4, and CSS Box Model Level 3.
//!
//! The implementation lives in cohesive submodules (`values`, `computed`, `parse` and
//! `calc`); this file keeps the module's public surface and the in-file unit tests.

mod calc;
mod computed;
mod declarations;
mod mask;
mod parse;
pub(crate) mod values;

pub use computed::ComputedStyle;
pub use parse::{MAX_BOX_SHADOWS, MAX_TEXT_SHADOWS};
pub use values::{
    AspectRatio, BackgroundAttachment, BackgroundClip, BackgroundLayer, BackgroundOrigin,
    BackgroundPosition, BackgroundRepeat, BackgroundRepeatAxis, BackgroundSize, BorderCollapse,
    BorderRadii, BorderStyle, BoxShadow, BoxSizing, CalcLengths, CaptionSide, Clear, Color,
    ConicGradient, ContainerType, Content, ContentItem, Direction, Display, EmptyCells,
    FilterFunction, Float, FontStyle, Gradient, GradientKind, GradientStop, InterpolationSpace,
    Length, LinearDirection, LinearGradient, ListStyleType, MAX_FILTER_FUNCTIONS,
    MAX_GRADIENT_STOPS, MAX_GRADIENTS, MaskLayer, MixBlendMode, ObjectFit, Overflow, Position,
    RadialExtent, RadialGradient, RadialShape, Radius, RectEdges, TableLayout, TextAlign,
    TextDecoration, TextOverflow, TextShadow, TextTransform, UnicodeBidi, VerticalAlign,
    Visibility, WhiteSpace, WritingMode,
};

// Crate-internal helpers other modules rely on.
pub(crate) use computed::find_declaration;
pub(crate) use declarations::Declarations;
pub(crate) use parse::{
    normalize_outline_value, parse_background_shorthand_layers, parse_border_width,
    parse_box_shadows, parse_text_shadows, split_border_radius_value, split_components,
    split_top_level_commas,
};

// Servo Book: style/properties
// Servo keeps one metadata list for every CSS property and lets the stylist
// organize rules by origin/pseudo/priority. Megi mirrors the metadata half:
// the JS `style` surface, the parser and the serializer read the same
// `(js_name, dashed_name)` pairs instead of per-subsystem name tables.

/// Metadata for one CSS property exposed through the JS `style` object.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StyleProperty {
    /// Accessor name on the JS `style` object (`marginTop`, `cssFloat`, ...).
    pub js_name: &'static str,
    /// Canonical dashed name written into the `style` content attribute.
    pub dashed_name: &'static str,
}

// BEGIN GENERATED: CSS property metadata (tools/gen_css_properties.py)
/// Canonical CSS property metadata shared by the CSS engine and the JS
/// `style` object.
///
/// The first [`NATIVE_STYLE_PROPERTY_COUNT`] entries back the id-addressed
/// JS accessors: getter id `800 + index`, setter id `1000 + index`
/// (`crates/js/src/vm/dom_web_apis.rs`). Later entries are aliases reachable
/// through the dynamic `style` path only, so appending metadata never
/// renumbers a native id.
///
/// Regenerate with `python3 tools/gen_css_properties.py`; never edit the
/// table by hand.
pub const STYLE_PROPERTIES: &[StyleProperty] = &[
    StyleProperty {
        js_name: "marginTop",
        dashed_name: "margin-top",
    },
    StyleProperty {
        js_name: "marginRight",
        dashed_name: "margin-right",
    },
    StyleProperty {
        js_name: "marginBottom",
        dashed_name: "margin-bottom",
    },
    StyleProperty {
        js_name: "marginLeft",
        dashed_name: "margin-left",
    },
    StyleProperty {
        js_name: "paddingTop",
        dashed_name: "padding-top",
    },
    StyleProperty {
        js_name: "paddingRight",
        dashed_name: "padding-right",
    },
    StyleProperty {
        js_name: "paddingBottom",
        dashed_name: "padding-bottom",
    },
    StyleProperty {
        js_name: "paddingLeft",
        dashed_name: "padding-left",
    },
    StyleProperty {
        js_name: "fontSize",
        dashed_name: "font-size",
    },
    StyleProperty {
        js_name: "fontWeight",
        dashed_name: "font-weight",
    },
    StyleProperty {
        js_name: "fontStyle",
        dashed_name: "font-style",
    },
    StyleProperty {
        js_name: "fontFamily",
        dashed_name: "font-family",
    },
    StyleProperty {
        js_name: "lineHeight",
        dashed_name: "line-height",
    },
    StyleProperty {
        js_name: "letterSpacing",
        dashed_name: "letter-spacing",
    },
    StyleProperty {
        js_name: "textAlign",
        dashed_name: "text-align",
    },
    StyleProperty {
        js_name: "textDecoration",
        dashed_name: "text-decoration",
    },
    StyleProperty {
        js_name: "textTransform",
        dashed_name: "text-transform",
    },
    StyleProperty {
        js_name: "verticalAlign",
        dashed_name: "vertical-align",
    },
    StyleProperty {
        js_name: "position",
        dashed_name: "position",
    },
    StyleProperty {
        js_name: "top",
        dashed_name: "top",
    },
    StyleProperty {
        js_name: "right",
        dashed_name: "right",
    },
    StyleProperty {
        js_name: "bottom",
        dashed_name: "bottom",
    },
    StyleProperty {
        js_name: "left",
        dashed_name: "left",
    },
    StyleProperty {
        js_name: "visibility",
        dashed_name: "visibility",
    },
    StyleProperty {
        js_name: "zIndex",
        dashed_name: "z-index",
    },
    StyleProperty {
        js_name: "overflow",
        dashed_name: "overflow",
    },
    StyleProperty {
        js_name: "overflowX",
        dashed_name: "overflow-x",
    },
    StyleProperty {
        js_name: "overflowY",
        dashed_name: "overflow-y",
    },
    StyleProperty {
        js_name: "float",
        dashed_name: "float",
    },
    StyleProperty {
        js_name: "clear",
        dashed_name: "clear",
    },
    StyleProperty {
        js_name: "cursor",
        dashed_name: "cursor",
    },
    StyleProperty {
        js_name: "pointerEvents",
        dashed_name: "pointer-events",
    },
    StyleProperty {
        js_name: "userSelect",
        dashed_name: "user-select",
    },
    StyleProperty {
        js_name: "whiteSpace",
        dashed_name: "white-space",
    },
    StyleProperty {
        js_name: "wordBreak",
        dashed_name: "word-break",
    },
    StyleProperty {
        js_name: "boxSizing",
        dashed_name: "box-sizing",
    },
    StyleProperty {
        js_name: "maxWidth",
        dashed_name: "max-width",
    },
    StyleProperty {
        js_name: "maxHeight",
        dashed_name: "max-height",
    },
    StyleProperty {
        js_name: "minWidth",
        dashed_name: "min-width",
    },
    StyleProperty {
        js_name: "minHeight",
        dashed_name: "min-height",
    },
    StyleProperty {
        js_name: "background",
        dashed_name: "background",
    },
    StyleProperty {
        js_name: "backgroundImage",
        dashed_name: "background-image",
    },
    StyleProperty {
        js_name: "border",
        dashed_name: "border",
    },
    StyleProperty {
        js_name: "borderRadius",
        dashed_name: "border-radius",
    },
    StyleProperty {
        js_name: "borderWidth",
        dashed_name: "border-width",
    },
    StyleProperty {
        js_name: "borderColor",
        dashed_name: "border-color",
    },
    StyleProperty {
        js_name: "boxShadow",
        dashed_name: "box-shadow",
    },
    StyleProperty {
        js_name: "transform",
        dashed_name: "transform",
    },
    StyleProperty {
        js_name: "transition",
        dashed_name: "transition",
    },
    StyleProperty {
        js_name: "animation",
        dashed_name: "animation",
    },
    StyleProperty {
        js_name: "flex",
        dashed_name: "flex",
    },
    StyleProperty {
        js_name: "flexDirection",
        dashed_name: "flex-direction",
    },
    StyleProperty {
        js_name: "flexWrap",
        dashed_name: "flex-wrap",
    },
    StyleProperty {
        js_name: "justifyContent",
        dashed_name: "justify-content",
    },
    StyleProperty {
        js_name: "alignItems",
        dashed_name: "align-items",
    },
    StyleProperty {
        js_name: "alignContent",
        dashed_name: "align-content",
    },
    StyleProperty {
        js_name: "alignSelf",
        dashed_name: "align-self",
    },
    StyleProperty {
        js_name: "gap",
        dashed_name: "gap",
    },
    StyleProperty {
        js_name: "gridTemplateColumns",
        dashed_name: "grid-template-columns",
    },
    StyleProperty {
        js_name: "gridTemplateRows",
        dashed_name: "grid-template-rows",
    },
    StyleProperty {
        js_name: "objectFit",
        dashed_name: "object-fit",
    },
    StyleProperty {
        js_name: "outline",
        dashed_name: "outline",
    },
    StyleProperty {
        js_name: "cssFloat",
        dashed_name: "float",
    },
    StyleProperty {
        js_name: "webkitMaskImage",
        dashed_name: "-webkit-mask-image",
    },
    StyleProperty {
        js_name: "borderTopLeftRadius",
        dashed_name: "border-top-left-radius",
    },
];

/// Number of leading [`STYLE_PROPERTIES`] entries with native accessor ids.
pub const NATIVE_STYLE_PROPERTY_COUNT: usize = 62;
// END GENERATED: CSS property metadata (tools/gen_css_properties.py)

/// Canonical dashed name for a JS (`marginTop`) or dashed (`margin-top`)
/// property name, when the property is in [`STYLE_PROPERTIES`].
pub fn style_property_for(name: &str) -> Option<&'static str> {
    STYLE_PROPERTIES
        .iter()
        .find(|property| property.js_name == name || property.dashed_name == name)
        .map(|property| property.dashed_name)
}

// Imports used only by the unit tests at the bottom of this file.
#[cfg(test)]
use crate::rule::Declaration;
#[cfg(test)]
pub(crate) use calc::expand_calc_four;
#[cfg(test)]
pub(crate) use parse::{parse_angle_degrees, parse_number_or_percent};

#[cfg(test)]
mod unicode_boundary_tests {
    use super::*;

    #[test]
    fn expand_calc_four_returns_none_for_empty_input() {
        assert_eq!(expand_calc_four::<i32>(&[]), None);
        assert_eq!(expand_calc_four(&[1]), Some([1, 1, 1, 1]));
        assert_eq!(expand_calc_four(&[1, 2]), Some([1, 2, 1, 2]));
        assert_eq!(expand_calc_four(&[1, 2, 3]), Some([1, 2, 3, 2]));
        assert_eq!(expand_calc_four(&[1, 2, 3, 4]), Some([1, 2, 3, 4]));
    }

    #[test]
    fn color_parse_does_not_panic_on_non_ascii() {
        // "aééx" has byte 4 (and 5) inside a multi-byte code point; the old byte
        // slices panicked before the ASCII prefix comparison ran.
        assert_eq!(Color::parse("aééx"), None);
        assert_eq!(Color::parse("rgbé(1,2,3)"), None);
        assert_eq!(Color::parse("rgbaé(1,2,3,1)"), None);
        assert_eq!(Color::parse("rgb(1,2,3)"), Some(Color::new(1, 2, 3, 255)));
    }

    #[test]
    fn non_finite_numeric_values_are_rejected() {
        assert_eq!(parse_angle_degrees("1e400deg"), None);
        assert_eq!(parse_angle_degrees("1e400turn"), None);
        assert_eq!(parse_angle_degrees("90deg"), Some(90.0));
        assert_eq!(parse_number_or_percent("1e400"), None);
        assert_eq!(parse_number_or_percent("1e400%"), None);
        assert_eq!(parse_number_or_percent("50%"), Some(0.5));
    }

    #[test]
    fn background_position_rejects_two_keywords_on_one_axis() {
        assert_eq!(BackgroundPosition::parse("left right", 16.0, 16.0), None);
        assert_eq!(BackgroundPosition::parse("top bottom", 16.0, 16.0), None);
        assert_eq!(BackgroundPosition::parse("left left", 16.0, 16.0), None);
        assert_eq!(BackgroundPosition::parse("center left", 16.0, 16.0), None);
        assert!(BackgroundPosition::parse("left center", 16.0, 16.0).is_some());
        assert!(BackgroundPosition::parse("center center", 16.0, 16.0).is_some());
        assert!(BackgroundPosition::parse("left 10px", 16.0, 16.0).is_some());
    }
}

#[cfg(test)]
mod animation_property_tests {
    use super::*;
    use crate::parser::parse_list_of_declarations;
    use std::collections::HashMap;

    fn compute_inline(source: &str) -> ComputedStyle {
        let declarations = parse_list_of_declarations(source);
        let mut cascaded: HashMap<String, &Declaration> = HashMap::new();
        for declaration in &declarations {
            cascaded.insert(declaration.name.clone(), declaration);
        }
        ComputedStyle::compute(&cascaded, None, None)
    }

    #[test]
    fn animation_and_transition_longhands_reach_the_computed_style() {
        let style = compute_inline(
            "animation-name: fade, slide; animation-duration: 2s; \
             animation-delay: 100ms; animation-iteration-count: infinite; \
             animation-direction: alternate; animation-timing-function: linear; \
             transition-property: opacity, transform; transition-duration: 300ms; \
             transition-timing-function: ease-out; transition-delay: 50ms;",
        );
        assert_eq!(style.animations.len(), 2);
        assert_eq!(style.animations[0].name, "fade");
        assert_eq!(style.animations[1].name, "slide");
        assert_eq!(style.animations[0].duration_ms, 2000.0);
        assert_eq!(style.animations[1].duration_ms, 2000.0, "lists cycle");
        assert_eq!(style.animations[0].delay_ms, 100.0);
        assert_eq!(
            style.animations[0].iteration_count,
            crate::animation::IterationCount::Infinite
        );
        assert_eq!(
            style.animations[0].direction,
            crate::animation::AnimationDirection::Alternate
        );
        assert_eq!(
            style.animations[0].timing,
            crate::animation::TimingFunction::Linear
        );
        assert_eq!(style.transitions.len(), 2);
        assert_eq!(style.transitions[0].duration_ms, 300.0);
        assert_eq!(style.transitions[0].delay_ms, 50.0);
        assert_eq!(
            style.transitions[0].property,
            crate::animation::TransitionProperty::Property("opacity".into())
        );
    }

    #[test]
    fn animation_properties_are_not_inherited() {
        let declarations =
            parse_list_of_declarations("animation-name: fade; animation-duration: 1s;");
        let mut cascaded: HashMap<String, &Declaration> = HashMap::new();
        for declaration in &declarations {
            cascaded.insert(declaration.name.clone(), declaration);
        }
        let parent = ComputedStyle::compute(&cascaded, None, None);
        let child = ComputedStyle::compute(&HashMap::new(), Some(&parent), None);
        assert_eq!(parent.animations.len(), 1);
        assert!(
            child.animations.is_empty(),
            "CSS Animations properties are not inherited"
        );
    }
}
