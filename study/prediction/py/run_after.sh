#!/bin/bash
# DeepSeek's GGUF has no chat template. The reading scores do not use one.
# Generation and the benchmark are rerun with the instruct card's
# ### Instruction / ### Response wrapper. Then the decoding experiments.
set -u
cd /agent/repos/junebug
PY=/tmp/pred-venv/bin/python
LOG=study/prediction/out/rest.log
exec >> "$LOG" 2>&1
echo "RERUN $(date -u +%H:%M:%S)"
DS=/tmp/prediction-models/deepseek-coder-6.7b-instruct.Q6_K.gguf
echo "WRITE $DS"
$PY study/prediction/py/run_write.py "$DS" || echo "WRITE_FAIL $DS"
echo "BENCH $DS"
$PY study/prediction/py/run_bench.py "$DS" || echo "BENCH_FAIL $DS"
MODELS=(
  "/tmp/prediction-models/qwen2.5-coder-7b-instruct-q6_k.gguf|/tmp/prediction-models/qwen2.5-coder-0.5b-instruct-q8_0.gguf|8091"
  "/tmp/prediction-models/Meta-Llama-3-8B-Instruct-Q6_K.gguf|/tmp/prediction-models/Llama-3.2-1B-Instruct-Q6_K.gguf|8092"
  "/tmp/prediction-models/deepseek-coder-6.7b-instruct.Q6_K.gguf|/tmp/prediction-models/deepseek-coder-1.3b-instruct.Q6_K.gguf|8093"
)
for spec in "${MODELS[@]}"; do
  IFS='|' read -r model draft port <<<"$spec"
  echo "GREEDY $model"
  $PY study/prediction/py/run_decode.py greedy "$model" 200 || echo "GREEDY_FAIL $model"
  echo "GRAMMAR $model"
  $PY study/prediction/py/run_decode.py grammar "$model" 160 || echo "GRAMMAR_FAIL $model"
  echo "SPEC $model"
  $PY study/prediction/py/run_decode.py spec "$model" "$draft" "$port" || echo "SPEC_FAIL $model"
done
echo "RERUN_DONE $(date -u +%H:%M:%S)"
