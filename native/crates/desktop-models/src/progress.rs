#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProgressStep {
    pub value: f64,
    pub title: Option<String>,
    pub description: Option<String>,
}

impl ProgressStep {
    #[must_use]
    pub fn clamped(mut self, minimum: f64, maximum: f64) -> Self {
        self.value = minimum + self.value * (maximum - minimum);
        self
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct CheckoutProgress {
    pub step: ProgressStep,
    pub target: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FetchProgress {
    pub step: ProgressStep,
    pub remote: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PullProgress {
    pub step: ProgressStep,
    pub remote: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PushProgress {
    pub step: ProgressStep,
    pub remote: String,
    pub branch: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CloneProgress {
    pub step: ProgressStep,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RevertProgress {
    pub step: ProgressStep,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MultiCommitOperationProgress {
    pub step: ProgressStep,
    pub current_commit_summary: String,
    pub position: usize,
    pub total_commit_count: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Progress {
    Generic(ProgressStep),
    Checkout(CheckoutProgress),
    Fetch(FetchProgress),
    Pull(PullProgress),
    Push(PushProgress),
    Clone(CloneProgress),
    Revert(RevertProgress),
    MultiCommitOperation(MultiCommitOperationProgress),
}

impl Progress {
    pub const fn step(&self) -> &ProgressStep {
        match self {
            Self::Generic(step) => step,
            Self::Checkout(progress) => &progress.step,
            Self::Fetch(progress) => &progress.step,
            Self::Pull(progress) => &progress.step,
            Self::Push(progress) => &progress.step,
            Self::Clone(progress) => &progress.step,
            Self::Revert(progress) => &progress.step,
            Self::MultiCommitOperation(progress) => &progress.step,
        }
    }
}
