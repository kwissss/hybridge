#!/usr/bin/env bash
# Install the chart as a Deployment and as a StatefulSet in a kind cluster, with the image hybridge:test.
set -euo pipefail

cluster=hybridge-chart-test
chart=charts/hybridge
kubectl=(kubectl --context "kind-$cluster")

cleanup() {
  local code=$?
  if [ "$code" != 0 ]; then
    "${kubectl[@]}" get pods,pvc --all-namespaces || true
    for namespace in deployment statefulset; do
      "${kubectl[@]}" --namespace "$namespace" describe pods || true
      "${kubectl[@]}" --namespace "$namespace" logs --all-containers --selector app.kubernetes.io/instance=hybridge || true
    done
  fi
  kind delete cluster --name "$cluster" >/dev/null 2>&1 || true
}
kind delete cluster --name "$cluster" >/dev/null 2>&1 || true
trap cleanup EXIT
kind create cluster --name "$cluster" --wait 120s
kind load docker-image hybridge:test --name "$cluster"

for kind in deployment statefulset; do
  "${kubectl[@]}" create namespace "$kind"
  # A fake token keeps the bridge running without a Discord connection, as in the image test.
  "${kubectl[@]}" --namespace "$kind" create secret generic hybridge-discord \
    --from-literal=HYBRIDGE__DISCORD__TOKEN=test
  helm --kube-context "kind-$cluster" install hybridge "$chart" --namespace "$kind" \
    --set discord.existingSecret=hybridge-discord \
    --set controller.type="$kind" \
    --set image.repository=hybridge --set image.tag=test --set image.pullPolicy=Never
done

declare -A claims=([deployment]=hybridge [statefulset]=data-hybridge-0)
for kind in deployment statefulset; do
  # The startup probe passes only after the bridge opened its database on the PVC.
  "${kubectl[@]}" --namespace "$kind" wait pod --selector app.kubernetes.io/instance=hybridge \
    --for=jsonpath='{.status.containerStatuses[0].started}'=true --timeout 180s
  "${kubectl[@]}" --namespace "$kind" wait "pvc/${claims[$kind]}" \
    --for=jsonpath='{.status.phase}'=Bound --timeout 60s
done

# A crash after the first probe would show as a restart.
sleep 10
for kind in deployment statefulset; do
  restarts=$("${kubectl[@]}" --namespace "$kind" get pods --selector app.kubernetes.io/instance=hybridge \
    --output jsonpath='{.items[0].status.containerStatuses[0].restartCount}')
  if [ "$restarts" != 0 ]; then
    echo "the $kind pod restarted $restarts times, want 0" >&2
    exit 1
  fi
  # kind's local-path provisioner keeps each volume in a directory named after its namespace and claim.
  if ! docker exec "$cluster-control-plane" sh -c \
    "ls /var/local-path-provisioner/*_${kind}_${claims[$kind]}/hybridge.db" >/dev/null; then
    echo "the $kind install wrote no hybridge.db to its PVC" >&2
    exit 1
  fi
done

helm --kube-context "kind-$cluster" uninstall hybridge --namespace statefulset --wait
if ! "${kubectl[@]}" --namespace statefulset get pvc data-hybridge-0 >/dev/null; then
  echo "helm uninstall deleted the StatefulSet's PVC" >&2
  exit 1
fi
echo "The chart installs as a Deployment and as a StatefulSet."
