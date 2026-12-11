use super::*;
use std::f64::consts::PI;

fn bell_circuit() -> QuantumCircuit {
    QuantumCircuit {
        qubits: 2,
        depth: 2,
        gates: vec![
            QuantumGate {
                gate_type: "h".to_string(),
                target_qubits: vec![0],
                parameters: None,
                control_qubits: None,
            },
            QuantumGate {
                gate_type: "cx".to_string(),
                target_qubits: vec![1],
                parameters: None,
                control_qubits: Some(vec![0]),
            },
        ],
        measurements: vec![
            QuantumMeasurement {
                qubit: 0,
                basis: "computational".to_string(),
            },
            QuantumMeasurement {
                qubit: 1,
                basis: "computational".to_string(),
            },
        ],
    }
}

#[tokio::test]
async fn test_qpu_extension_creation() {
    let extension = QpuExtension::new();
    let capability = extension.capability();

    assert_eq!(capability.name, "qpu");
    assert_eq!(capability.version, "1.0.0");
    assert!(capability
        .supported_operations
        .contains(&"execute_circuit".to_string()));
    assert!(capability
        .supported_operations
        .contains(&"optimize_circuit".to_string()));
    assert!(capability
        .supported_operations
        .contains(&"estimate_cost".to_string()));
    assert!(capability.required_resources.requires_network);
}

#[tokio::test]
async fn test_simple_circuit_execution_local_and_commons_cache() {
    let extension = QpuExtension::new();
    assert_eq!(extension.commons_cache().record_count(), 0);

    let params = QpuJobParams {
        circuit: bell_circuit(),
        shots: 1000,
        provider: None, // defaults to LocalSimulator
        optimization_level: 1,
        timeout_seconds: 60,
    };

    // First execution: cache miss -> simulated locally & stored in Permissive Commons
    let first = extension.execute_circuit(params.clone()).await.unwrap();
    assert_eq!(first.shots_executed, 1000);
    assert_eq!(first.provider, "local_statevector");
    assert!(!first.cached_from_permissive_commons);
    assert!(first.fidelity.unwrap() > 0.99);
    assert_eq!(extension.commons_cache().record_count(), 1);
    let total_counts: u32 = first.counts.values().sum();
    assert_eq!(total_counts, 1000);
    // Bell state only has |00> and |11>
    assert!(first.probabilities.get("00").copied().unwrap_or(0.0) > 0.49);
    assert!(first.probabilities.get("11").copied().unwrap_or(0.0) > 0.49);
    assert!(first.probabilities.get("01").is_none());
    assert!(first.probabilities.get("10").is_none());

    // Second execution: Permissive Commons cache hit at zero QPU cost
    let second = extension.execute_circuit(params).await.unwrap();
    assert!(second.cached_from_permissive_commons);
    assert_eq!(second.execution_time_ms, 0);
    assert_eq!(second.problem_digest, first.problem_digest);

    // Verify NQuin provenance emitted for cache hit
    let quins = QpuExtension::result_to_quins(&second, "bell-cached-job");
    assert!(quins
        .iter()
        .any(|q| q.predicate == crate::q_hash("q42:reusedFromPermissiveCommons")));
    for q in &quins {
        assert_eq!(q.parity, q.subject ^ q.predicate ^ q.object ^ q.context);
    }
}

#[tokio::test]
async fn test_optional_remote_qpu_fails_closed_when_unconfigured() {
    let mut extension = QpuExtension::new();
    let params = QpuJobParams {
        circuit: bell_circuit(),
        shots: 256,
        provider: Some("ibm".to_string()),
        optimization_level: 1,
        timeout_seconds: 60,
    };

    // Unconfigured optional remote provider MUST fail closed (never mock counts)
    let err = extension.execute_circuit(params.clone()).await.unwrap_err();
    let msg = err.to_string();
    assert!(
        msg.contains("RemoteQpuNotConfigured"),
        "expected RemoteQpuNotConfigured, got: {}",
        msg
    );

    // Even when explicitly configured with credentials + endpoint, offline transport fails closed
    extension
        .configure_remote_provider(
            "ibm",
            "https://api.quantum.ibm.com".to_string(),
            "test-token".to_string(),
            true,
        )
        .unwrap();
    let err2 = extension.execute_circuit(params.clone()).await.unwrap_err();
    assert!(
        err2.to_string().contains("RemoteQpuUnavailable"),
        "expected RemoteQpuUnavailable, got: {}",
        err2
    );

    // With explicit allow_local_fallback on an unconfigured remote provider, falls back locally
    let fallback_ext = QpuExtension::new().with_local_fallback(true);
    let google_params = QpuJobParams {
        circuit: bell_circuit(),
        shots: 128,
        provider: Some("google".to_string()),
        optimization_level: 1,
        timeout_seconds: 60,
    };
    let res = fallback_ext.execute_circuit(google_params).await.unwrap();
    assert_eq!(res.provider, "local_statevector");
}

#[test]
fn test_validate_openqasm_bounds_and_gates() {
    let ext = QpuExtension::new();

    // 0 qubits rejected
    let zero_q = QuantumCircuit {
        qubits: 0,
        depth: 0,
        gates: vec![],
        measurements: vec![],
    };
    assert!(ext.validate_openqasm(&zero_q).is_err());

    // Target qubit out of bounds
    let bad_target = QuantumCircuit {
        qubits: 2,
        depth: 1,
        gates: vec![QuantumGate {
            gate_type: "h".to_string(),
            target_qubits: vec![2],
            parameters: None,
            control_qubits: None,
        }],
        measurements: vec![],
    };
    assert!(ext.validate_openqasm(&bad_target).is_err());

    // Control qubit out of bounds
    let bad_ctrl = QuantumCircuit {
        qubits: 2,
        depth: 1,
        gates: vec![QuantumGate {
            gate_type: "cx".to_string(),
            target_qubits: vec![0],
            parameters: None,
            control_qubits: Some(vec![3]),
        }],
        measurements: vec![],
    };
    assert!(ext.validate_openqasm(&bad_ctrl).is_err());

    // Unrecognized gate name rejected
    let bad_gate = QuantumCircuit {
        qubits: 1,
        depth: 1,
        gates: vec![QuantumGate {
            gate_type: "magic_gate".to_string(),
            target_qubits: vec![0],
            parameters: None,
            control_qubits: None,
        }],
        measurements: vec![],
    };
    assert!(ext.validate_openqasm(&bad_gate).is_err());

    // Valid Bell circuit passes
    assert!(ext.validate_openqasm(&bell_circuit()).is_ok());
}

#[tokio::test]
async fn test_simulate_local_extended_gates_and_qubit_limit() {
    let ext = QpuExtension::new();

    // Test x, y, z, rx, ry, rz, cz, swap:
    // Start |00> -> rx(pi) on q0 => -i|01> -> swap(0,1) => -i|10> -> cz(0,1) => -i|10> -> ry(pi) on q0 => -i|11>
    let circuit = QuantumCircuit {
        qubits: 2,
        depth: 6,
        gates: vec![
            QuantumGate {
                gate_type: "rx".to_string(),
                target_qubits: vec![0],
                parameters: Some(vec![PI]),
                control_qubits: None,
            },
            QuantumGate {
                gate_type: "swap".to_string(),
                target_qubits: vec![0, 1],
                parameters: None,
                control_qubits: None,
            },
            QuantumGate {
                gate_type: "cz".to_string(),
                target_qubits: vec![1],
                parameters: None,
                control_qubits: Some(vec![0]),
            },
            QuantumGate {
                gate_type: "ry".to_string(),
                target_qubits: vec![0],
                parameters: Some(vec![PI]),
                control_qubits: None,
            },
            QuantumGate {
                gate_type: "rz".to_string(),
                target_qubits: vec![1],
                parameters: Some(vec![PI / 2.0]),
                control_qubits: None,
            },
            QuantumGate {
                gate_type: "z".to_string(),
                target_qubits: vec![0],
                parameters: None,
                control_qubits: None,
            },
            QuantumGate {
                gate_type: "y".to_string(),
                target_qubits: vec![1],
                parameters: None,
                control_qubits: None,
            },
            QuantumGate {
                gate_type: "x".to_string(),
                target_qubits: vec![1],
                parameters: None,
                control_qubits: None,
            },
        ],
        measurements: vec![],
    };

    // After y then x on q1, bit 1 is flipped twice (stays 1), so final state is |11> with probability 1.0
    let res = ext.simulate_local(&circuit, 100).await.unwrap();
    assert!((res.probabilities.get("11").copied().unwrap_or(0.0) - 1.0).abs() < 1e-10);
    assert_eq!(res.counts.get("11").copied().unwrap_or(0), 100);

    // Exceeding MAX_LOCAL_SIM_QUBITS must fail safely
    let too_big = QuantumCircuit {
        qubits: MAX_LOCAL_SIM_QUBITS + 1,
        depth: 1,
        gates: vec![],
        measurements: vec![],
    };
    let err = ext.simulate_local(&too_big, 10).await.unwrap_err();
    assert!(err.to_string().contains("QubitLimitExceeded"));
}

#[tokio::test]
async fn test_optimize_circuit_and_estimate_cost_operations() {
    let extension = QpuExtension::new();

    // Circuit with redundant H-H and mergeable RZ(pi/4)+RZ(pi/4)
    let redundant_circuit = QuantumCircuit {
        qubits: 2,
        depth: 5,
        gates: vec![
            QuantumGate {
                gate_type: "h".to_string(),
                target_qubits: vec![0],
                parameters: None,
                control_qubits: None,
            },
            QuantumGate {
                gate_type: "h".to_string(),
                target_qubits: vec![0],
                parameters: None,
                control_qubits: None,
            },
            QuantumGate {
                gate_type: "rz".to_string(),
                target_qubits: vec![1],
                parameters: Some(vec![PI / 4.0]),
                control_qubits: None,
            },
            QuantumGate {
                gate_type: "rz".to_string(),
                target_qubits: vec![1],
                parameters: Some(vec![PI / 4.0]),
                control_qubits: None,
            },
            QuantumGate {
                gate_type: "x".to_string(),
                target_qubits: vec![0],
                parameters: None,
                control_qubits: None,
            },
        ],
        measurements: vec![],
    };

    let params = QpuJobParams {
        circuit: redundant_circuit,
        shots: 500,
        provider: Some("google".to_string()),
        optimization_level: 2,
        timeout_seconds: 30,
    };

    let mut opt_map = HashMap::new();
    opt_map.insert(
        "circuit_params".to_string(),
        serde_json::to_value(&params).unwrap(),
    );
    let opt_res = extension
        .execute(ExtensionJob {
            job_id: "opt-1".to_string(),
            extension_name: "qpu".to_string(),
            operation: "optimize_circuit".to_string(),
            parameters: opt_map.clone(),
            boundary_conditions: vec![],
        })
        .await
        .unwrap();
    assert!(opt_res.success);
    assert_eq!(opt_res.metadata.get("original_gate_count").unwrap(), "5");
    assert_eq!(opt_res.metadata.get("optimized_gate_count").unwrap(), "2");
    assert_eq!(opt_res.metadata.get("gates_removed").unwrap(), "3");

    // Estimate cost before caching on GoogleQuantumAI ($0.01/shot * 500 = $5.00)
    let cost_res = extension
        .execute(ExtensionJob {
            job_id: "cost-1".to_string(),
            extension_name: "qpu".to_string(),
            operation: "estimate_cost".to_string(),
            parameters: opt_map.clone(),
            boundary_conditions: vec![],
        })
        .await
        .unwrap();
    assert!(cost_res.success);
    assert_eq!(cost_res.metadata.get("cache_hit").unwrap(), "false");
    assert_eq!(cost_res.metadata.get("estimated_cost_usd").unwrap(), "5.000000");

    // Solve locally once to populate Permissive Commons cache, then estimate_cost is $0.00
    let mut local_params = params.clone();
    local_params.provider = None;
    extension.execute_circuit(local_params).await.unwrap();

    let cached_cost_res = extension
        .execute(ExtensionJob {
            job_id: "cost-2".to_string(),
            extension_name: "qpu".to_string(),
            operation: "estimate_cost".to_string(),
            parameters: opt_map,
            boundary_conditions: vec![],
        })
        .await
        .unwrap();
    assert_eq!(cached_cost_res.metadata.get("cache_hit").unwrap(), "true");
    assert_eq!(
        cached_cost_res.metadata.get("estimated_cost_usd").unwrap(),
        "0.000000"
    );
}

#[tokio::test]
async fn test_extension_job_execution() {
    let extension = QpuExtension::new();

    let job = ExtensionJob {
        job_id: "test-job-123".to_string(),
        extension_name: "qpu".to_string(),
        operation: "get_provider_info".to_string(),
        parameters: HashMap::new(),
        boundary_conditions: vec![],
    };

    let result = extension.execute(job).await.unwrap();
    assert!(result.success);
    assert!(result.metadata.contains_key("providers"));
}

#[test]
fn test_dqc_scheduler_qgroup_heuristic() {
    let mut jobs = vec![
        QpuJobParams {
            circuit: QuantumCircuit {
                qubits: 2,
                depth: 10,
                gates: vec![],
                measurements: vec![],
            },
            shots: 1000,
            provider: None,
            optimization_level: 1,
            timeout_seconds: 60,
        },
        QpuJobParams {
            circuit: QuantumCircuit {
                qubits: 4,
                depth: 5,
                gates: vec![],
                measurements: vec![],
            },
            shots: 500,
            provider: None,
            optimization_level: 1,
            timeout_seconds: 60,
        },
        QpuJobParams {
            circuit: QuantumCircuit {
                qubits: 2,
                depth: 5,
                gates: vec![],
                measurements: vec![],
            },
            shots: 1000,
            provider: None,
            optimization_level: 1,
            timeout_seconds: 60,
        },
    ];

    DqcScheduler::schedule_vqe_jobs(&mut jobs);

    assert_eq!(jobs[0].circuit.depth, 5);
    assert_eq!(jobs[0].shots, 500);
    assert_eq!(jobs[1].circuit.depth, 5);
    assert_eq!(jobs[1].shots, 1000);
    assert_eq!(jobs[2].circuit.depth, 10);
    assert_eq!(jobs[2].shots, 1000);
}

#[test]
fn test_statevector_to_deterministic_nquin_topological_pointers() {
    let inv_sqrt2 = 1.0 / (2.0f64).sqrt();
    let bell_statevector = vec![
        (inv_sqrt2, 0.0),
        (0.0, 0.0),
        (0.0, 0.0),
        (inv_sqrt2, 0.0),
    ];

    let mut counts = HashMap::new();
    counts.insert("00".to_string(), 512);
    counts.insert("11".to_string(), 488);

    let execution_result = QpuExecutionResult {
        counts,
        probabilities: HashMap::new(),
        shots_executed: 1000,
        execution_time_ms: 42,
        provider: "qualia-q-forge-sim".to_string(),
        fidelity: Some(0.999),
        statevector: Some(bell_statevector),
        cached_from_permissive_commons: false,
        problem_digest: Some("bell-digest".to_string()),
    };

    let job_id = "test-bell-state-42";
    let quins = QpuExtension::result_to_quins(&execution_result, job_id);

    for quin in &quins {
        let expected_parity = quin.subject ^ quin.predicate ^ quin.object ^ quin.context;
        assert_eq!(quin.parity, expected_parity, "Quin parity check failed");
    }

    let amplitude_quins: Vec<&NQuin> = quins
        .iter()
        .filter(|q| q.predicate == crate::q_hash("q42:hasStateAmplitude"))
        .collect();

    assert_eq!(amplitude_quins.len(), 2);

    for amp_quin in &amplitude_quins {
        assert_ne!(amp_quin.object & (1u64 << 63), 0);
        assert_eq!(amp_quin.context, crate::q_hash("quantum:statevector"));

        let re_bits = (amp_quin.metadata >> 32) as u32;
        let im_bits = (amp_quin.metadata & 0xFFFF_FFFF) as u32;
        let re = f32::from_bits(re_bits);
        let im = f32::from_bits(im_bits);

        assert!((re - inv_sqrt2 as f32).abs() < 1e-6);
        assert_eq!(im, 0.0);
    }
}
