// SPDX-License-Identifier: Apache-2.0
use std::collections::BTreeMap;
use std::f64::consts::PI;

use cadmpeg_ir::scalar::FiniteReal;

use super::super::lane_objects::DECLARATION_PREFIX;
use super::*;
use crate::records::{
    FeatureInputClass, FeatureInputName, FeatureInputScalar, FeatureInputScalarRole, FeatureSource,
    ObjectId,
};

const HEM: u32 = 1;
const SKETCH: u32 = 2;
const BEND: u32 = 3;
const NEXT: u32 = 4;
const FLANGE: u32 = 108;
const STAMP: u32 = 0x6b2a_b35a;
const SKETCH_AT: usize = 40;
const BEND_AT: usize = 80;
const SCALARS_AT: usize = 90;
const CHAIN_AT: usize = 140;
const ELEMENT_AT: usize = 164;
const MARKER_AT: usize = 300;
const END: usize = 600;
const RADIUS: f64 = 0.0005;

fn feature(id: &str, source: u32, class: Option<&str>) -> Feature {
    Feature {
        id: id.into(),
        parent: "history".into(),
        xml_tag: "Feature".into(),
        tree_parent: None,
        source_id: FeatureSource::from_value(source),
        ordinal: source,
        name: id.into(),
        kind: "Feature".into(),
        input_class: class.map(Into::into),
        suppressed: false,
        parameters: BTreeMap::new(),
        dimension_properties: BTreeMap::new(),
        properties: BTreeMap::new(),
        text: None,
        content: Vec::new(),
    }
}

fn history(bend_class: Option<&str>) -> FeatureHistory {
    FeatureHistory {
        id: "history".into(),
        part_name: None,
        properties: BTreeMap::new(),
        content: Vec::new(),
        configurations: Vec::new(),
        features: vec![
            feature("hem", HEM, Some(HEM_CLASS)),
            feature("sketch", SKETCH, Some("moProfileFeature_c")),
            feature("bend", BEND, bend_class),
            feature("next", NEXT, Some("moTemplateFlatPattern_c")),
        ],
    }
}

fn put(payload: &mut [u8], at: usize, bytes: &[u8]) {
    payload[at..at + bytes.len()].copy_from_slice(bytes);
}

/// A lane of a hem with a chain of `count` elements, whose first element
/// names an edge by four faces of the feature `FLANGE`.
fn lane(count: u16) -> FeatureInputLane {
    let mut payload = vec![7; END + 100];
    put(
        &mut payload,
        CHAIN_AT + DECLARATION_PREFIX + CHAIN_CLASS.len(),
        &count.to_le_bytes(),
    );
    put(&mut payload, MARKER_AT - 12, &4_u32.to_le_bytes());
    put(&mut payload, MARKER_AT - 8, &[0, 2, 0, 0]);
    put(&mut payload, MARKER_AT, &COMPACT_EDGE_VECTOR_MARKER);
    put(&mut payload, MARKER_AT + 16, &[0, 0]);
    let mut at = MARKER_AT + 18;
    for (instance, local) in [(0x821c_u16, 3_u32), (0x80b7, 0), (0x821c, 2), (0x821c, 4)] {
        put(&mut payload, at, &instance.to_le_bytes());
        put(&mut payload, at + 2, &[0, 0, 0xb0, 0x80, 0xb3, 0]);
        put(&mut payload, at + 8, &FLANGE.to_le_bytes());
        put(&mut payload, at + 12, &STAMP.to_le_bytes());
        put(&mut payload, at + 16, &local.to_le_bytes());
        put(&mut payload, at + 20, &[0; 4]);
        at += 24;
    }
    let name = |id: String, offset: usize, object: Option<u32>, value: &str| FeatureInputName {
        id,
        parent: "lane".into(),
        ordinal: 0,
        offset: u64::try_from(offset).unwrap(),
        object_id: object.and_then(ObjectId::from_value),
        value: value.into(),
    };
    let mut names = [(HEM, 0), (SKETCH, SKETCH_AT), (BEND, BEND_AT), (NEXT, END)]
        .map(|(source, offset)| name(format!("name:{source}"), offset, Some(source), "object"))
        .to_vec();
    let mut scalars = Vec::new();
    let values = [("D1", RADIUS), ("D4", PI), ("D1", 0.0)];
    for (index, (value_name, value)) in values.into_iter().enumerate() {
        names.push(name(
            format!("scalar-name:{index}"),
            SCALARS_AT + index,
            None,
            value_name,
        ));
        scalars.push(FeatureInputScalar {
            id: format!("scalar:{index}"),
            parent: "lane".into(),
            feature_ref: Some("bend".into()),
            ordinal: 0,
            offset: u64::try_from(SCALARS_AT + index).unwrap(),
            object_id: Some(BEND),
            name: format!("scalar-name:{index}"),
            value: Some(FiniteReal::new(value).unwrap()),
            role: FeatureInputScalarRole::Native,
            operands: Vec::new(),
            archive_class: None,
            archive_object_id: None,
        });
    }
    let class = |name: &str, offset: usize| FeatureInputClass {
        id: format!("class:{offset}"),
        parent: "lane".into(),
        ordinal: 0,
        offset: u64::try_from(offset).unwrap(),
        name: name.into(),
    };
    FeatureInputLane {
        id: "lane".into(),
        configuration: None,
        native_payload: payload.into(),
        classes: vec![
            class(CHAIN_CLASS, CHAIN_AT),
            class(ELEMENT_CLASS, ELEMENT_AT),
        ],
        names,
        scalars,
        relation_bindings: Vec::new(),
        relation_instances: Vec::new(),
        body_selections: Vec::new(),
        edge_selections: Vec::new(),
        surface_selections: Vec::new(),
        generated_surface_identities: Vec::new(),
        references: Vec::new(),
        sketch_entities: Vec::new(),
    }
}

fn only(bend_class: Option<&str>, lanes: &[FeatureInputLane]) -> Hem {
    let mut hems = read(&[history(bend_class)], lanes);
    assert_eq!(hems.len(), 1);
    hems.remove(0)
}

#[test]
fn a_hem_states_the_fold_of_its_bend_with_or_without_a_class() {
    for class in [None, Some(BEND_CLASS)] {
        let hem = only(class, &[lane(1)]);
        assert_eq!(hem.feature, "hem");
        assert_eq!(
            hem.fold,
            Some(Fold {
                bend: "bend".into(),
                source: BEND,
                radius: RADIUS,
                angle: PI,
            })
        );
    }
}

#[test]
fn an_object_of_another_class_is_no_fold() {
    assert_eq!(only(Some("moFillet_c"), &[lane(1)]).fold, None);
}

#[test]
fn the_one_chain_element_states_the_faces_beside_the_edge() {
    let edge = only(None, &[lane(1)]).edge.expect("an edge");
    let face = |local| MadeFace {
        producer: FLANGE,
        stamp: STAMP,
        local,
    };
    assert_eq!(edge.faces, [face(3), face(0)]);
    assert!(edge.path.ends_with(":3,0,2,4"), "{}", edge.path);
}

#[test]
fn a_chain_of_two_elements_states_no_edge() {
    let hem = only(None, &[lane(2)]);
    assert_eq!(hem.edge, None);
    assert!(hem.fold.is_some());
}

#[test]
fn a_reference_with_fewer_faces_than_its_count_states_no_edge() {
    let mut lane = lane(1);
    let mut payload = lane.native_payload.to_vec();
    put(&mut payload, MARKER_AT - 12, &5_u32.to_le_bytes());
    lane.native_payload = payload.into();
    assert_eq!(only(None, &[lane]).edge, None);
}

#[test]
fn a_chain_without_a_declaration_states_no_edge() {
    let mut lane = lane(1);
    lane.classes.clear();
    assert_eq!(only(None, &[lane]).edge, None);
}

#[test]
fn lanes_that_differ_in_the_edge_do_not_state_it() {
    let hem = only(None, &[lane(1), lane(2)]);
    assert_eq!(hem.edge, None);
    assert!(hem.fold.is_some());
}
