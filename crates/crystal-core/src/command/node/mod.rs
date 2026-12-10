use crate::command::context::command_context::CommandContext;
use crate::command::context::command_source::CommandSource;

pub use crystal_command::node::*;

pub mod attached {
    pub use crystal_command::node::attached::*;
    pub type AttachedNode =
        crystal_command::node::attached::AttachedNode<crate::command::CommandSource>;
    pub type RootAttachedNode =
        crystal_command::node::attached::RootAttachedNode<crate::command::CommandSource>;
    pub type LiteralAttachedNode =
        crystal_command::node::attached::LiteralAttachedNode<crate::command::CommandSource>;
    pub type CommandAttachedNode =
        crystal_command::node::attached::CommandAttachedNode<crate::command::CommandSource>;
    pub type ArgumentAttachedNode =
        crystal_command::node::attached::ArgumentAttachedNode<crate::command::CommandSource>;
}

pub mod detached {
    pub use crystal_command::node::detached::*;
    pub type DetachedNode =
        crystal_command::node::detached::DetachedNode<crate::command::CommandSource>;
    pub type LiteralDetachedNode =
        crystal_command::node::detached::LiteralDetachedNode<crate::command::CommandSource>;
    pub type CommandDetachedNode =
        crystal_command::node::detached::CommandDetachedNode<crate::command::CommandSource>;
    pub type ArgumentDetachedNode =
        crystal_command::node::detached::ArgumentDetachedNode<crate::command::CommandSource>;
}

pub mod tree {
    pub use crystal_command::node::tree::*;
    pub type Tree = crystal_command::node::tree::Tree<crate::command::CommandSource>;
}

pub mod dispatcher {
    pub use crystal_command::dispatcher::*;
    pub type CommandDispatcher =
        crystal_command::dispatcher::CommandDispatcher<crate::command::CommandSource>;
}

pub type Command = crystal_command::node::Command<CommandSource>;
pub type Requirement = crystal_command::node::Requirement<CommandSource>;
pub type Requirements = crystal_command::node::Requirements<CommandSource>;
pub type RedirectModifier = crystal_command::node::RedirectModifier<CommandSource>;
pub type RedirectModifierResult = crystal_command::node::RedirectModifierResult<CommandSource>;
pub type RedirectModifierExecutor = crystal_command::node::RedirectModifierExecutor<CommandSource>;

/// A struct implementing this trait is able to run with a given context.
pub trait CommandExecutor: Sync + Send {
    /// Executes this executor for a command.
    fn execute(&self, context: &CommandContext) -> crystal_command::node::CommandExecutorResult;
}

pub struct CommandExecutorAdapter<T>(pub T);

impl<T: CommandExecutor> crystal_command::node::CommandExecutor<CommandSource>
    for CommandExecutorAdapter<T>
{
    fn execute(
        &self,
        context: &crystal_command::context::command_context::CommandContext<'_, CommandSource>,
    ) -> crystal_command::node::CommandExecutorResult {
        self.0.execute(context)
    }
}

pub struct ArcCommandExecutorAdapter(pub std::sync::Arc<dyn CommandExecutor>);

impl crystal_command::node::CommandExecutor<CommandSource> for ArcCommandExecutorAdapter {
    fn execute(
        &self,
        context: &crystal_command::context::command_context::CommandContext<'_, CommandSource>,
    ) -> crystal_command::node::CommandExecutorResult {
        self.0.execute(context)
    }
}
