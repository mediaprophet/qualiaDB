// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

mod cli;
mod handlers;
mod sparql;

pub mod bench;
mod benchmark_env;
pub mod compress;
pub mod daemon;
pub mod evaluate;
pub mod ingest;
mod llm_lifecycle;
mod llm_raw_bench;
mod llm_testing;
pub mod mcp;
pub mod mesh;
pub mod qpu;
pub mod query;
mod qwen_testing;
pub mod resources;
pub mod science;
mod service;
pub mod shader;
pub mod solve;
pub mod telemetry_server;

use clap::Parser;
use cli::{Cli, Commands};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::var_os("QUALIA_DEVICE_BENCHMARK_OUTPUT").is_some() {
        qualia_core_db::platform::device_benchmark::run_worker_from_env()
            .map_err(std::io::Error::other)?;
        return Ok(());
    }
    let cli = Cli::parse();

    let log_level = match cli.verbose {
        0 => "info",
        1 => "debug",
        _ => "trace",
    };
    std::env::set_var("RUST_LOG", log_level);
    let _ = env_logger::try_init();

    if cli.verbose >= 1 {
        llm_lifecycle::init_log_stream(true);
    }

    match &cli.command {
        Commands::InferencePolicy { profile, action } => {
            handlers::inference_policy::handle(profile, action)?;
        }
        Commands::App { action } => {
            handlers::app::handle(action)?;
        }
        Commands::Llm { action } => {
            handlers::llm::handle(action).await?;
        }
        Commands::Shader { action } => {
            shader::run(action)?;
        }
        Commands::MeshProbe { action } => {
            mesh::run(action)?;
        }
        Commands::Capabilities { list } => {
            handlers::misc::handle_capabilities(*list);
        }
        Commands::Shacl { action } => {
            handlers::misc::handle_shacl(action);
        }
        Commands::Vault { init } => {
            handlers::misc::handle_vault(*init);
        }
        Commands::Migrate { action } => {
            handlers::misc::handle_migrate(action)?;
        }
        Commands::Mem { inspect } => {
            handlers::misc::handle_mem(*inspect);
        }
        Commands::Inspect { file_path } => {
            handlers::misc::handle_inspect(file_path)?;
        }
        Commands::Q42 { action } => {
            handlers::misc::handle_q42(action)?;
        }
        Commands::Hmc { action } => {
            handlers::misc::handle_hmc(action)?;
        }
        Commands::Dump { out_path } => {
            handlers::misc::handle_dump(out_path)?;
        }
        Commands::Daemon { action, opts } => {
            let resolved = action.clone().unwrap_or(daemon::DaemonAction::Serve {
                service_child: false,
            });
            daemon::handle(&resolved, opts).await;
        }
        Commands::Mcp { action } => {
            mcp::handle(action, cli.enable_qpu).await;
        }
        Commands::Service { action } => {
            service::handle(action, cli.enable_qpu).await;
        }
        Commands::ExportSolid { input, output } => {
            handlers::misc::handle_export_solid(input, output);
        }
        Commands::Solid { action } => {
            handlers::solid::handle(action.clone()).await;
        }
        Commands::Ingest { format } => {
            handlers::misc::handle_ingest(format);
        }
        Commands::VerifyIntegrity { input, dataset } => {
            handlers::misc::handle_verify_integrity(input, dataset);
        }
        Commands::VerifyGraph {
            input,
            dataset,
            memory_mib,
            temp_gib,
            encoder,
            omit_predicates,
            omit_preset,
            require_isomorphism,
        } => {
            handlers::misc::handle_verify_graph(
                input,
                dataset,
                *memory_mib,
                *temp_gib,
                encoder,
                omit_predicates.as_deref(),
                omit_preset.as_deref(),
                *require_isomorphism,
            )?;
        }
        Commands::Import {
            input,
            output,
            strip_literals,
            segment_mib,
            progress,
            url,
            job_dir,
            resume,
            omit_predicates,
            omit_preset,
        } => {
            handlers::misc::handle_import(
                input.as_ref(),
                output.as_ref(),
                *strip_literals,
                *segment_mib,
                *progress,
                cli.verbose,
                url.as_deref(),
                job_dir.as_ref(),
                *resume,
                omit_predicates.as_deref(),
                omit_preset.as_deref(),
            );
        }
        Commands::IngestJob { action } => {
            handlers::misc::handle_ingest_job(action)?;
        }
        Commands::Query { dialect } => {
            handlers::misc::handle_query(dialect);
        }
        Commands::Compress { input, output } => {
            handlers::misc::handle_compress(input, output);
        }
        Commands::Resources { subcommand, arg } => {
            resources::handle(subcommand, arg.as_deref()).await;
        }
        Commands::Profile { action } => {
            handlers::misc::handle_profile(action);
        }
        Commands::Benchmark { action } => {
            handlers::bench::handle_benchmark(action).await;
        }
        Commands::Bench { suite } => {
            handlers::bench::handle_bench(suite).await?;
        }
        Commands::Webizen { action } => {
            handlers::webizen::handle(action).await?;
        }
        Commands::Qpu { action } => {
            handlers::qpu::handle(action, cli.enable_qpu);
        }
        Commands::Extension { action } => {
            handlers::misc::handle_extension(action);
        }
        Commands::Evaluate { modality } => {
            handlers::evaluate::handle(modality);
        }
        Commands::Solve { action } => {
            handlers::solve::handle(action);
        }
        Commands::Science { action } => {
            handlers::science::handle(action);
        }
        Commands::Governance { action } => {
            handlers::misc::handle_governance(action);
        }
        Commands::Compile { action } => {
            handlers::misc::handle_compile(action);
        }
        Commands::EntityCompile(args) => {
            handlers::entity_compile::handle(args)?;
        }
        Commands::TwinCompile(args) => {
            handlers::twin_compile::handle(args)?;
        }
        Commands::EntityVerify(args) => {
            handlers::entity_verify::handle(args)?;
        }
        Commands::TwinVerify(args) => {
            handlers::twin_verify::handle(args)?;
        }
        Commands::VerifyAssurance {
            bundle,
            trusted_steward_pk,
            trusted_steward_pk_hex,
            trusted_fiduciary_pk,
            trusted_fiduciary_pk_hex,
            hmc_bundle,
        } => {
            handlers::v22_instruments::handle_verify_assurance(
                bundle,
                trusted_steward_pk.as_deref(),
                trusted_steward_pk_hex.as_deref(),
                trusted_fiduciary_pk.as_deref(),
                trusted_fiduciary_pk_hex.as_deref(),
                hmc_bundle.as_deref(),
            )?;
        }
        Commands::CompileInstrument {
            input,
            output,
            fiscal_seal,
            effective_from,
            effective_to,
            seed_hex_env,
            seed_file,
        } => {
            handlers::v22_instruments::handle_compile_instrument(
                input,
                output,
                fiscal_seal,
                *effective_from,
                *effective_to,
                seed_hex_env,
                seed_file,
            )?;
        }
        Commands::ScoreRollout {
            stdin_json,
            trunk_rules,
            domain_rules,
            input,
        } => {
            if *stdin_json {
                handlers::p64_rollout::handle_score_rollout_stdin_json()?;
            } else {
                let (tr, dr, inp) = match (trunk_rules.as_deref(), domain_rules.as_deref(), input.as_deref()) {
                    (Some(tr), Some(dr), Some(inp)) => (tr, dr, inp),
                    _ => return Err("score-rollout requires --stdin-json or all of --trunk-rules, --domain-rules, --input".into()),
                };
                handlers::p64_rollout::handle_score_rollout(tr, dr, inp)?;
            }
        }
        Commands::PackP64 {
            input,
            output,
            matryoshka_lods,
            host_arch,
            modality,
            host_sha256_hex,
            cartridge_uri,
            param_tier,
            knowledge_q42_sha256_hex,
            rules_q42_sha256_hex,
            forge_energy_mwh,
            seed_hex_env,
            seed_file,
        } => {
            let meta = handlers::p64_rollout::PackP64Metadata {
                knowledge_q42_sha256_hex: Some(knowledge_q42_sha256_hex.as_str()),
                rules_q42_sha256_hex: Some(rules_q42_sha256_hex.as_str()),
                forge_energy_mwh: Some(*forge_energy_mwh),
                cartridge_uri: Some(cartridge_uri.as_str()),
                param_tier: Some(*param_tier),
            };
            handlers::p64_rollout::handle_pack_p64_with_metadata(
                input,
                output,
                matryoshka_lods,
                host_arch,
                modality,
                host_sha256_hex.as_deref(),
                seed_hex_env.as_deref(),
                seed_file.as_deref(),
                meta,
            )?;
        }
    }

    Ok(())
}
