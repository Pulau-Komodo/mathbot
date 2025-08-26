#[tokio::main]
async fn main() {
	if std::env::args().nth(1).as_deref() == Some("--child") {
		rink_sandbox::become_child::<MathService, _>(&GLOBAL)
	}

	let discord_token = std::fs::read_to_string("./token.txt").expect("Could not read token file");
	let mut client =
		serenity::Client::builder(&discord_token, serenity::all::GatewayIntents::empty())
			.event_handler(DiscordEventHandler {
				rink_context: std::sync::Arc::new(std::sync::RwLock::new(
					rink_core::simple_context().unwrap(),
				)),
			})
			.await
			.unwrap();
	client.start().await.unwrap();
}

#[global_allocator]
pub(crate) static GLOBAL: rink_sandbox::Alloc = rink_sandbox::Alloc::new(10_000_000);

pub struct DiscordEventHandler {
	rink_context: std::sync::Arc<std::sync::RwLock<rink_core::Context>>,
}

#[serenity::async_trait]
impl serenity::all::EventHandler for DiscordEventHandler {
	async fn interaction_create(
		&self,
		context: serenity::all::Context,
		interaction: serenity::all::Interaction,
	) {
		let serenity::all::Interaction::Command(interaction) = interaction else {
			return;
		};
		let (output, _ephemeral) = match handle_math_command(&interaction) {
			Ok(output) => (output, false),
			Err(output) => (output, true),
		};
		if let Err(e) = interaction
			.create_response(
				&context,
				serenity::all::CreateInteractionResponse::Message(
					serenity::all::CreateInteractionResponseMessage::new()
						.content(output)
						.ephemeral(false),
				),
			)
			.await
		{
			println!("{e:?}");
		}
	}
	async fn ready(&self, context: serenity::prelude::Context, _ready: serenity::all::Ready) {
		if std::env::args().nth(1).as_deref() == Some("register") {
			let command = serenity::all::CreateCommand::new("math")
				.description("Evaluate a mathematical expression.")
				.add_option(
					serenity::all::CreateCommandOption::new(
						serenity::all::CommandOptionType::String,
						"expression",
						"The expression to be evaluated.",
					)
					.required(true),
				)
				.contexts(Vec::from([
					serenity::all::InteractionContext::BotDm,
					serenity::all::InteractionContext::Guild,
					serenity::all::InteractionContext::PrivateChannel,
				]))
				.add_integration_type(serenity::all::InstallationContext::User);
			match serenity::all::Command::set_global_commands(&context.http, Vec::from([command]))
				.await
			{
				Ok(_commands) => println!("Registered command globally."),
				Err(error) => println!("Error registering commands globally: {error:?}"),
			};
		}
	}
}

struct MathService;

impl rink_sandbox::Service for MathService {
	type Req = String;
	type Res = Result<String, String>;
	type Config = ();

	fn args(_config: &Self::Config) -> Vec<std::ffi::OsString> {
		vec!["--child".into()]
	}

	fn timeout(_config: &Self::Config) -> std::time::Duration {
		std::time::Duration::from_secs(2)
	}

	fn create(_config: Self::Config) -> Result<Self, std::io::Error> {
		Ok(MathService)
	}

	fn handle(&self, input: Self::Req) -> Self::Res {
		let mut rink_context = rink_core::simple_context().unwrap();
		rink_core::eval(&mut rink_context, &input)
			.map(|reply| reply.to_string())
			.map_err(|e| e.to_string())
	}
}

fn handle_math_command(
	//_rink_context: &std::sync::Arc<std::sync::RwLock<rink_core::Context>>,
	interaction: &serenity::all::CommandInteraction,
) -> Result<String, String> {
	if interaction.data.name.as_str() != "math" {
		panic!();
	}
	let Some(arg) = interaction
		.data
		.options
		.first()
		.and_then(|v| v.value.as_str())
	else {
		panic!();
	};

	// let Ok(mut rink_context) = rink_context.write() else {
	// 	return;
	// };
	let mut sandbox = rink_sandbox::Sandbox::<MathService>::new(()).unwrap();
	let response = match sandbox.execute(arg.to_string()) {
		Ok(response) => response,
		Err(e) => {
			println!("Sandbox gave up: {e:?}");
			return Err(
				"Probably took too long or went over the memory limit or something.".to_string(),
			);
		}
	};
	response
		.result
		.map(|reply| reply.to_string())
		.map_err(|error| error.to_string())
}
