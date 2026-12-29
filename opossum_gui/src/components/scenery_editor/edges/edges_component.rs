use crate::{
    CONNECTIONS_PLACING_BY_DISTANCE, NODE_PLACEMENTS,
    components::scenery_editor::{
        EditorStateStoreExt, GraphState, NodeElement,
        constants::{PORT_HEIGHT, PORT_WIDTH},
        edges::{edge_component::EdgeComponent, edge_path},
        graph_workspace::{GraphStateStoreExt, GraphStoreStoreExt},
    },
};
use dioxus::{html::geometry::euclid::default::Point2D, prelude::*};
use opossum_core::prelude::*;
use std::collections::HashMap;
use uuid::Uuid;

const SNAP_RADIUS_PX: f64 = 16.0;
const SNAP_RELEASE_MARGIN_PX: f64 = 6.0;

#[derive(Clone, Debug, PartialEq)]
pub struct NewEdgeCreationStart {
    pub src_node: Uuid,
    pub src_port: String,
    pub src_port_type: PortType,
    pub start_pos: Point2D<f64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EdgePort {
    pub node_id: Uuid,
    pub port_name: String,
    pub port_type: PortType,
}

#[derive(Clone, PartialEq, Debug)]
pub struct EdgeCreation {
    start_port: EdgePort,
    end_port: Option<EdgePort>,
    start: Point2D<f64>,
    end: Point2D<f64>,
}

impl EdgeCreation {
    #[must_use]
    pub const fn new(
        src_node: Uuid,
        src_port: String,
        src_port_type: PortType,
        start: Point2D<f64>,
    ) -> Self {
        Self {
            start_port: EdgePort {
                node_id: src_node,
                port_name: src_port,
                port_type: src_port_type,
            },
            end_port: None,
            start,
            end: start,
        }
    }
    pub fn update_end(
        &mut self,
        pointer: Point2D<f64>,
        zoom: f64,
        nodes: &HashMap<Uuid, NodeElement>,
        mapped_ports: &PortMap,
    ) {
        if let Some((port, position)) = self.nearest_snap_target(pointer, zoom, nodes, mapped_ports)
        {
            self.end_port = Some(port);
            self.end = position;
        } else {
            self.end_port = None;
            self.end = pointer;
        }
    }

    fn nearest_snap_target(
        &self,
        pointer: Point2D<f64>,
        zoom: f64,
        nodes: &HashMap<Uuid, NodeElement>,
        mapped_ports: &PortMap,
    ) -> Option<(EdgePort, Point2D<f64>)> {
        let target_type = self.start_port.port_type.opposite();
        // Keep the entire port inside the capture radius, including when zoomed in.
        let capture_radius = (SNAP_RADIUS_PX / zoom).max(PORT_WIDTH.hypot(PORT_HEIGHT) / 2.0);
        let release_radius = capture_radius + SNAP_RELEASE_MARGIN_PX / zoom;

        nodes
            .values()
            .filter(|node| node.id() != self.start_port.node_id)
            .flat_map(|node| {
                let ports = match target_type {
                    PortType::Input => node.input_ports(),
                    PortType::Output => node.output_ports(),
                };
                ports.iter().map(move |name| (node, name))
            })
            .filter_map(|(node, name)| {
                let position = node.abs_port_position(target_type, name);
                let distance_sq = (position - pointer).square_length();
                let is_current_target = self
                    .end_port
                    .as_ref()
                    .is_some_and(|port| port.node_id == node.id() && port.port_name == *name);
                let radius = if is_current_target {
                    release_radius
                } else {
                    capture_radius
                };

                (distance_sq <= radius * radius
                    && !mapped_ports.contains_port_of_node(node.id(), name))
                .then_some((distance_sq, node.id(), name, position))
            })
            .min_by(|(left, ..), (right, ..)| left.total_cmp(right))
            .map(|(_, node_id, name, position)| {
                let port = EdgePort {
                    node_id,
                    port_name: name.clone(),
                    port_type: target_type,
                };
                (port, position)
            })
    }

    pub const fn start_port(&self) -> &EdgePort {
        &self.start_port
    }
    pub const fn end_port(&self) -> Option<&EdgePort> {
        self.end_port.as_ref()
    }
}
/// Draw the connections of the graph.
///
/// A connection offers its distance where the distance places something: where the last
/// positioning of the model placed a node by it (see [`CONNECTIONS_PLACING_BY_DISTANCE`]), or where
/// the node it leads into is not placed, so that the distance may still place it, as behind a stop
/// of the positioning. A connection into a node placed otherwise - by an earlier pass, as a
/// reference taking the placement of the node it refers to, or absolutely - offers none. Whether a
/// distance places a node depends on the whole model, not on the connection alone; while there is
/// no answer, every connection offers its distance.
#[component]
pub fn EdgesComponent() -> Element {
    let graph_state = use_context::<ReadStore<GraphState>>();
    let graph_store = graph_state.graph_store();
    rsx! {
        for edge in graph_store.edges().iter() {
            EdgeComponent {
                key: "{edge.read().src_uuid()}-{edge.read().src_port()}-{edge.read().target_uuid()}-{edge.read().target_port()}",
                distance_offered: CONNECTIONS_PLACING_BY_DISTANCE
                    .read()
                    .as_ref()
                    .is_none_or(|placing| {
                        placing
                            .contains(&(edge.read().src_uuid(), edge.read().src_port().to_owned()))
                            || !NODE_PLACEMENTS.read().contains_key(&edge.read().target_uuid())
                    }),
                edge,
            }
        }
    }
}
#[component]
pub fn EdgeCreationComponent() -> Element {
    let graph_state = use_context::<ReadStore<GraphState>>();
    let editor_status = graph_state.editor_state();
    editor_status.edge_in_creation().read().clone().map_or_else(
        || rsx! {},
        |edge| {
            // A drag from an input port ends at the output the connection will come from.
            let new_path = if edge.start_port.port_type == PortType::Input {
                edge_path(edge.end, edge.start)
            } else {
                edge_path(edge.start, edge.end)
            };
            rsx! {
                path {
                    "data-testid": "connection-preview",
                    d: new_path,
                    stroke: "black",
                    fill: "transparent",
                    stroke_width: format!("{}", 2.),
                }
            }
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::scenery_editor::{NodeType, ports::ports_component::Ports};
    use dioxus::html::geometry::euclid::default::Vector2D;

    #[test]
    fn snaps_and_releases_at_screen_distances_across_zoom_levels() {
        let target_id = Uuid::from_u128(2);
        let target = NodeElement::new(
            "target".into(),
            NodeType::Optical("dummy".into()),
            target_id,
            Point2D::new(100.0, 100.0),
            Ports::new(vec!["input".into()], vec![]),
            false,
            0,
        );
        let port_position = target.abs_port_position(PortType::Input, "input");
        let nodes = HashMap::from([(target_id, target)]);
        let mapped_ports = PortMap::default();

        for zoom in [0.5, 1.0, 1.5] {
            let at_distance = |px| port_position - Vector2D::new(px / zoom, 0.0);
            let mut edge = EdgeCreation::new(
                Uuid::from_u128(1),
                "output".into(),
                PortType::Output,
                Point2D::zero(),
            );

            edge.update_end(at_distance(19.0), zoom, &nodes, &mapped_ports);
            assert!(edge.end_port().is_none());

            edge.update_end(at_distance(12.0), zoom, &nodes, &mapped_ports);
            assert_eq!(edge.end_port().map(|port| port.node_id), Some(target_id));
            assert_eq!(edge.end, port_position);

            edge.update_end(at_distance(19.0), zoom, &nodes, &mapped_ports);
            assert_eq!(edge.end, port_position);

            let outside = at_distance(28.0);
            edge.update_end(outside, zoom, &nodes, &mapped_ports);
            assert!(edge.end_port().is_none());
            assert_eq!(edge.end, outside);
        }
    }
}
