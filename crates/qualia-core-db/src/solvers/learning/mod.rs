// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Facade over `qualia_solvers::learning` preserving device-policy installation on SVM and k-means entry points.

pub use qualia_solvers::learning::{
    active, dimensionality, experiment, gaussian_process, glm, graphical_models, kg_embedding,
    metrics, multiple_testing, preprocessing, regression, resampling, sampling, sequential,
    splines, survival, trees, variational, LearningError,
};

pub mod classification {
    pub use qualia_solvers::learning::classification::{
        discriminant, knn, naive_bayes, svm_multiclass, GaussianNb, KnnClassifier, LdaModel,
        MulticlassSvm, QdaModel,
    };
    pub use svm::{Kernel, Svm};

    pub mod svm {
        pub use qualia_solvers::learning::classification::svm::{Kernel, Svm};

        #[allow(clippy::too_many_arguments)]
        pub fn fit(
            x: &[f64],
            y: &[bool],
            n: usize,
            p: usize,
            c: f64,
            kernel: Kernel,
            max_passes: usize,
            tol: f64,
        ) -> Result<Svm, super::super::LearningError> {
            #[cfg(all(not(target_arch = "wasm32"), feature = "wgsl-forge"))]
            crate::solvers::ensure_device_policy();
            qualia_solvers::learning::classification::svm::fit(
                x, y, n, p, c, kernel, max_passes, tol,
            )
        }
    }
}

pub mod clustering {
    pub use qualia_solvers::learning::clustering::{
        fit_gmm, gmm, hierarchical, GmmModel, Hierarchical, Linkage,
    };
    pub use kmeans::{fit as fit_kmeans, KMeansModel};

    pub mod kmeans {
        pub use qualia_solvers::learning::clustering::kmeans::KMeansModel;

        pub fn fit(
            x: &[f64],
            n: usize,
            p: usize,
            k: usize,
            max_iter: usize,
            seed: u64,
        ) -> Result<KMeansModel, super::super::LearningError> {
            #[cfg(all(not(target_arch = "wasm32"), feature = "wgsl-forge"))]
            crate::solvers::ensure_device_policy();
            qualia_solvers::learning::clustering::kmeans::fit(x, n, p, k, max_iter, seed)
        }
    }
}
