use std::{any::Any, sync::Arc};

use crystal_data::{Block, entity::EntityType};
use crystal_inventory::screen_handler::ClickType;
use crystal_protocol::java::server::play::ActionType;
use crystal_util::{
    GameMode, Hand,
    math::{position::BlockPos, vector3::Vector3},
};
use wasmtime::component::Resource;

use crate::crystal;
use crystal_core::{
    entity::player::Player,
    plugin::{BoxFuture, EventRoHandler, EventRwHandler, Payload},
    server::Server,
    world::World,
};
use crystal_wasm_host_common::{plugin::WasmPlugin, state::PluginHostState};

pub mod block;
pub mod cleanup;
pub mod dialog;
pub mod enchantment;
pub mod entity;
pub mod hanging;
pub mod inventory;
pub mod player;
pub mod raid;
pub mod server;
pub mod vehicle;
pub mod world;

pub use cleanup::*;

impl crystal::plugin::event::Host for PluginHostState {}

pub struct WasmPluginEventHandler {
    pub handler_id: u32,
    pub plugin: Arc<WasmPlugin>,
}

pub trait ToFromWasmEvent {
    fn to_wasm_event(&self, state: &mut PluginHostState) -> crate::crystal::plugin::event::Event;

    fn from_wasm_event(
        event: crate::crystal::plugin::event::Event,
        state: &mut PluginHostState,
    ) -> Self;

    fn apply_wasm_event(
        &mut self,
        event: crate::crystal::plugin::event::Event,
        state: &mut PluginHostState,
    ) where
        Self: Sized,
    {
        *self = Self::from_wasm_event(event, state);
    }
}

pub(super) const fn to_wasm_position(position: Vector3<f64>) -> crystal::plugin::common::Position {
    (position.x, position.y, position.z)
}

pub(super) const fn from_wasm_position(
    position: crystal::plugin::common::Position,
) -> Vector3<f64> {
    Vector3::new(position.0, position.1, position.2)
}

pub(super) const fn to_wasm_block_position(
    position: BlockPos,
) -> crystal::plugin::common::BlockPos {
    crystal::plugin::common::BlockPos {
        x: position.0.x,
        y: position.0.y,
        z: position.0.z,
    }
}

pub(super) const fn from_wasm_block_position(
    position: crystal::plugin::common::BlockPos,
) -> BlockPos {
    BlockPos::new(position.x, position.y, position.z)
}

pub(super) fn to_wasm_block_name(block: &'static Block) -> String {
    format!("minecraft:{}", block.name)
}

pub(super) fn from_wasm_block_name(block_name: &str) -> &'static Block {
    Block::from_registry_key(block_name.strip_prefix("minecraft:").unwrap_or(block_name))
        .unwrap_or(&Block::AIR)
}

pub(super) fn to_wasm_entity_type(entity_type: &'static EntityType) -> String {
    format!("minecraft:{}", entity_type.resource_name)
}

pub(super) fn from_wasm_entity_type(entity_type: &str) -> &'static EntityType {
    EntityType::from_name(
        entity_type
            .strip_prefix("minecraft:")
            .unwrap_or(entity_type),
    )
    .unwrap_or(&EntityType::PLAYER)
}

pub(super) const fn to_wasm_hand(hand: Hand) -> crystal::plugin::common::Hand {
    match hand {
        Hand::Left => crystal::plugin::common::Hand::Left,
        Hand::Right => crystal::plugin::common::Hand::Right,
    }
}

pub(super) const fn from_wasm_hand(hand: crystal::plugin::common::Hand) -> Hand {
    match hand {
        crystal::plugin::common::Hand::Left => Hand::Left,
        crystal::plugin::common::Hand::Right => Hand::Right,
    }
}

pub(super) const fn to_wasm_entity_interaction_action(
    action: ActionType,
) -> crystal::plugin::event::EntityInteractionAction {
    match action {
        ActionType::Interact => crystal::plugin::event::EntityInteractionAction::Interact,
        ActionType::Attack => crystal::plugin::event::EntityInteractionAction::Attack,
        ActionType::InteractAt => crystal::plugin::event::EntityInteractionAction::InteractAt,
    }
}

pub(super) const fn from_wasm_entity_interaction_action(
    action: crystal::plugin::event::EntityInteractionAction,
) -> ActionType {
    match action {
        crystal::plugin::event::EntityInteractionAction::Interact => ActionType::Interact,
        crystal::plugin::event::EntityInteractionAction::Attack => ActionType::Attack,
        crystal::plugin::event::EntityInteractionAction::InteractAt => ActionType::InteractAt,
    }
}

pub(super) const fn to_wasm_game_mode(game_mode: GameMode) -> crystal::plugin::common::GameMode {
    match game_mode {
        GameMode::Survival => crystal::plugin::common::GameMode::Survival,
        GameMode::Creative => crystal::plugin::common::GameMode::Creative,
        GameMode::Adventure => crystal::plugin::common::GameMode::Adventure,
        GameMode::Spectator => crystal::plugin::common::GameMode::Spectator,
    }
}

pub(super) const fn from_wasm_game_mode(game_mode: crystal::plugin::common::GameMode) -> GameMode {
    match game_mode {
        crystal::plugin::common::GameMode::Survival => GameMode::Survival,
        crystal::plugin::common::GameMode::Creative => GameMode::Creative,
        crystal::plugin::common::GameMode::Adventure => GameMode::Adventure,
        crystal::plugin::common::GameMode::Spectator => GameMode::Spectator,
    }
}

pub(super) const fn to_wasm_click_type(click_type: ClickType) -> crystal::plugin::gui::ClickType {
    match click_type {
        ClickType::Left => crystal::plugin::gui::ClickType::Left,
        ClickType::Right => crystal::plugin::gui::ClickType::Right,
        ClickType::ShiftLeft => crystal::plugin::gui::ClickType::ShiftLeft,
        ClickType::ShiftRight => crystal::plugin::gui::ClickType::ShiftRight,
        ClickType::Middle => crystal::plugin::gui::ClickType::Middle,
        ClickType::Drop => crystal::plugin::gui::ClickType::Drop,
        ClickType::ControlDrop => crystal::plugin::gui::ClickType::ControlDrop,
        ClickType::DoubleClick => crystal::plugin::gui::ClickType::DoubleClick,
        ClickType::NumberKey(_) => crystal::plugin::gui::ClickType::NumberKey,
        ClickType::Unknown => crystal::plugin::gui::ClickType::Unknown,
    }
}

pub(super) const fn from_wasm_click_type(click_type: crystal::plugin::gui::ClickType) -> ClickType {
    match click_type {
        crystal::plugin::gui::ClickType::Left => ClickType::Left,
        crystal::plugin::gui::ClickType::Right => ClickType::Right,
        crystal::plugin::gui::ClickType::ShiftLeft => ClickType::ShiftLeft,
        crystal::plugin::gui::ClickType::ShiftRight => ClickType::ShiftRight,
        crystal::plugin::gui::ClickType::Middle => ClickType::Middle,
        crystal::plugin::gui::ClickType::Drop => ClickType::Drop,
        crystal::plugin::gui::ClickType::ControlDrop => ClickType::ControlDrop,
        crystal::plugin::gui::ClickType::DoubleClick => ClickType::DoubleClick,
        crystal::plugin::gui::ClickType::NumberKey => ClickType::NumberKey(0), // Default to 0
        crystal::plugin::gui::ClickType::Unknown => ClickType::Unknown,
    }
}

pub(super) fn consume_player(
    state: &mut PluginHostState,
    player: &Resource<crystal::plugin::player::Player>,
) -> Arc<Player> {
    state
        .resource_table
        .delete::<Arc<Player>>(Resource::new_own(player.rep()))
        .expect("invalid player resource handle")
}

pub(super) fn consume_text_component(
    state: &mut PluginHostState,
    text_component: &Resource<crystal::plugin::text::TextComponent>,
) -> crystal_util::text::TextComponent {
    state
        .resource_table
        .delete::<crystal_util::text::TextComponent>(Resource::new_own(text_component.rep()))
        .expect("invalid text-component resource handle")
}

pub(super) fn consume_world(
    state: &mut PluginHostState,
    world: &Resource<crystal::plugin::world::World>,
) -> Arc<World> {
    state
        .resource_table
        .delete::<Arc<World>>(Resource::new_own(world.rep()))
        .expect("invalid world resource handle")
}

type WasmEvent = crate::crystal::plugin::event::Event;

/// An event crossing into a guest handler and back, with its type erased.
pub(crate) trait PendingWasmEvent: Send {
    fn to_wasm(&self, state: &mut PluginHostState) -> WasmEvent;

    fn from_wasm(
        self: Box<Self>,
        returned_event: WasmEvent,
        state: &mut PluginHostState,
    ) -> Box<dyn Any + Send>;
}

pub(crate) struct NotifiedEvent<E>(pub(crate) E);

impl<E: ToFromWasmEvent + Send> PendingWasmEvent for NotifiedEvent<E> {
    fn to_wasm(&self, state: &mut PluginHostState) -> WasmEvent {
        self.0.to_wasm_event(state)
    }

    fn from_wasm(
        self: Box<Self>,
        returned_event: WasmEvent,
        state: &mut PluginHostState,
    ) -> Box<dyn Any + Send> {
        cleanup_event(&returned_event, state);
        Box::new(())
    }
}

pub(crate) struct BlockingEvent<E>(pub(crate) E);

impl<E: ToFromWasmEvent + Send + 'static> PendingWasmEvent for BlockingEvent<E> {
    fn to_wasm(&self, state: &mut PluginHostState) -> WasmEvent {
        self.0.to_wasm_event(state)
    }

    fn from_wasm(
        self: Box<Self>,
        returned_event: WasmEvent,
        state: &mut PluginHostState,
    ) -> Box<dyn Any + Send> {
        let mut updated_event = self.0;
        updated_event.apply_wasm_event(returned_event, state);
        Box::new(updated_event)
    }
}

impl WasmPluginEventHandler {
    // Kept non-generic over the event type so the guest round trip is compiled once, not
    // once per event (~27% of the crystal crate's LLVM IR before this was split out).
    pub(crate) async fn dispatch(
        &self,
        server: Arc<Server>,
        event: Box<dyn PendingWasmEvent>,
    ) -> wasmtime::Result<Box<dyn Any + Send>> {
        let handler_id = self.handler_id;
        let function = *self
            .plugin
            .instance::<crate::Plugin>()
            .func_handle_event()
            .func();
        self.plugin
            .store
            .call_guest(move |mut guest| {
                Box::pin(async move {
                    let (wasm_event, server_res) = guest.with(|mut store| {
                        let wasm_event = event.to_wasm(store.data_mut());
                        match store.data_mut().add(server) {
                            Ok(resource) => Ok((wasm_event, resource)),
                            Err(error) => {
                                cleanup_event(&wasm_event, store.data_mut());
                                Err(error)
                            }
                        }
                    })?;
                    // Lowering transfers these resources to the guest. Only a
                    // successfully returned event is owned by the host again.
                    let (returned_event,) = guest
                        .call_func::<(
                            u32,
                            Resource<crate::crystal::plugin::server::Server>,
                            WasmEvent,
                        ), (WasmEvent,)>(
                            function, (handler_id, server_res, wasm_event)
                        )
                        .await?;
                    Ok(guest.with(|mut store| event.from_wasm(returned_event, store.data_mut())))
                })
            })
            .await
    }
}

impl<E: Payload + ToFromWasmEvent + Clone + 'static> EventRoHandler<E> for WasmPluginEventHandler {
    fn handle<'a>(&'a self, server: &'a Arc<Server>, event: &'a E) -> BoxFuture<'a, ()> {
        Box::pin(async {
            let pending = Box::new(NotifiedEvent(event.clone()));
            if let Err(error) = self.dispatch(server.clone(), pending).await {
                tracing::error!(handler_id = self.handler_id, %error, "Wasm event handler failed");
            }
        })
    }
}

impl<E: Payload + ToFromWasmEvent + Clone + 'static> EventRwHandler<E> for WasmPluginEventHandler {
    fn handle<'a>(&'a self, server: &'a Arc<Server>, event: &'a mut E) -> BoxFuture<'a, ()> {
        Box::pin(async {
            let pending = Box::new(BlockingEvent(event.clone()));
            match self.dispatch(server.clone(), pending).await {
                Ok(updated_event) => {
                    if let Ok(updated_event) = updated_event.downcast::<E>() {
                        *event = *updated_event;
                    }
                }
                Err(error) => {
                    tracing::error!(
                        handler_id = self.handler_id,
                        %error,
                        "Blocking Wasm event handler failed"
                    );
                }
            }
        })
    }
}
