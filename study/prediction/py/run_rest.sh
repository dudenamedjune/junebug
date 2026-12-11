#!/bin/bash
# Waits for the reading matrix, then generation, the agent benchmark, and decoding.
set -u
cd /agent/repos/junebug
PY=/tmp/pred-venv/bin/python
LOG=study/prediction/out/rest.log
mkdir -p study/prediction/out
exec > >(tee -a "$LOG") 2>&1
echo "REST waiting $(date -u +%H:%M:%S)"
while pgrep -f "study/prediction/py/run_read.py" >/dev/null; do
  sleep 20
done
echo "REST reads finished $(date -u +%H:%M:%S)"
MODELS=(
  "/tmp/prediction-models/qwen2.5-coder-7b-instruct-q6_k.gguf|/tmp/prediction-models/qwen2.5-coder-0.5b-instruct-q8_0.gguf|8091"
  "/tmp/prediction-models/Meta-Llama-3-8B-Instruct-Q6_K.gguf|/tmp/prediction-models/Llama-3.2-1B-Instruct-Q6_K.gguf|8092"
  "/tmp/prediction-models/deepseek-coder-6.7b-instruct.Q6_K.gguf|/tmp/prediction-models/deepseek-coder-1.3b-instruct.Q6_K.gguf|8093"
)
for spec in "${MODELS[@]}"; do
  IFS='|' read -r model draft port <<<"$spec"
  echo "WRITE $model"
  $PY study/prediction/py/run_write.py "$model" || echo "WRITE_FAIL $model"
done
for spec in "${MODELS[@]}"; do
  IFS='|' read -r model draft port <<<"$spec"
  echo "BENCH $model"
  $PY study/prediction/py/run_bench.py "$model" || echo "BENCH_FAIL $model"
done
for spec in "${MODELS[@]}"; do
  IFS='|' read -r model draft port <<<"$spec"
  echo "GREEDY $model"
  $PY study/prediction/py/run_decode.py greedy "$model" 200 || echo "GREEDY_FAIL $model"
  echo "GRAMMAR $model"
  $PY study/prediction/py/run_decode.py grammar "$model" 160 || echo "GRAMMAR_FAIL $model"
  echo "SPEC $model"
  $PY study/prediction/py/run_decode.py spec "$model" "$draft" "$port" || echo "SPEC_FAIL $model"
done
echo "REST_DONE $(date -u +%H:%M:%S)"
