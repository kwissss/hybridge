# A container image is the only release artifact

The project publishes one signed OCI image to GHCR, with an SBOM. The image is amd64 only until a user asks for arm64. It does not publish binaries, install scripts, Windows batch files, `git pull` start loops, or package manager installs. Each extra install method adds support load, and each one encourages features such as auto-updaters and file logging that a container runtime already provides. The docs include an example Docker Compose file and plain Kubernetes manifests. A Helm chart is out of scope for now.

> [!NOTE]
> Since this decision, a Helm chart in `charts/hybridge` came into scope. Each release publishes it to GHCR beside the image, and it takes the place of the plain Kubernetes manifests.
