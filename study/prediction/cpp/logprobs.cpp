// CPU logprob and greedy-generation driver for the prediction-cost study.
// Links llama.cpp. The grammar analysis lives in the Rust `forced` tool.
#include "llama.h"

#include <algorithm>
#include <cmath>
#include <cstdint>
#include <fstream>
#include <iostream>
#include <sstream>
#include <stdexcept>
#include <string>
#include <vector>

static void usage() {
    std::cerr << "usage:\n"
              << "  logprobs score --model M --text F [--prefix P] --out O [--threads N] [--ctx N]\n"
              << "  logprobs vocab --model M --out O\n"
              << "  logprobs template --model M\n"
              << "  logprobs serve --model M [--threads N] [--ctx N]\n";
}

static std::string json_escape(const std::string & in) {
    std::string out;
    out.reserve(in.size() + 8);
    for (unsigned char c : in) {
        switch (c) {
            case '"': out += "\\\""; break;
            case '\\': out += "\\\\"; break;
            case '\n': out += "\\n"; break;
            case '\r': out += "\\r"; break;
            case '\t': out += "\\t"; break;
            default:
                if (c < 0x20 || c >= 0x80) {
                    // Tokenizer pieces are bytes. JSON has to be UTF-8, so a
                    // byte that is not a complete UTF-8 sequence is escaped.
                    // Valid UTF-8 is copied through below.
                    char buf[8];
                    std::snprintf(buf, sizeof(buf), "\\u%04x", c);
                    out += buf;
                } else {
                    out += static_cast<char>(c);
                }
        }
    }
    return out;
}

static std::string read_file(const std::string & path) {
    std::ifstream in(path, std::ios::binary);
    if (!in) {
        throw std::runtime_error("cannot read " + path);
    }
    std::ostringstream ss;
    ss << in.rdbuf();
    return ss.str();
}

static void write_file(const std::string & path, const std::string & body) {
    std::ofstream out(path, std::ios::binary);
    if (!out) {
        throw std::runtime_error("cannot write " + path);
    }
    out << body;
}

struct Args {
    std::string model;
    std::string text;
    std::string prefix;
    std::string out;
    int threads = 4;
    int ctx = 4096;
};

static Args parse_args(int argc, char ** argv, int start) {
    Args a;
    for (int i = start; i < argc; i++) {
        std::string k = argv[i];
        auto need = [&](const char * name) -> std::string {
            if (i + 1 >= argc) {
                throw std::runtime_error(std::string("missing value for ") + name);
            }
            return argv[++i];
        };
        if (k == "--model") a.model = need("--model");
        else if (k == "--text") a.text = need("--text");
        else if (k == "--prefix") a.prefix = need("--prefix");
        else if (k == "--out") a.out = need("--out");
        else if (k == "--threads") a.threads = std::stoi(need("--threads"));
        else if (k == "--ctx") a.ctx = std::stoi(need("--ctx"));
        else throw std::runtime_error("unknown arg " + k);
    }
    if (a.model.empty()) {
        throw std::runtime_error("--model is required");
    }
    return a;
}

struct Engine {
    llama_model * model = nullptr;
    llama_context * ctx = nullptr;
    const llama_vocab * vocab = nullptr;
    llama_batch_ext * batch = nullptr;
    int n_vocab = 0;
    int n_ctx = 0;
    std::vector<llama_token> history;
    bool decoded = false;

    Engine(const std::string & path, int n_ctx_in, int threads) {
        llama_backend_init();
        llama_model_params mp = llama_model_default_params();
        mp.n_gpu_layers = 0;
        model = llama_model_load_from_file(path.c_str(), mp);
        if (!model) {
            throw std::runtime_error("unable to load model");
        }
        vocab = llama_model_get_vocab(model);
        n_vocab = llama_vocab_n_tokens(vocab);
        llama_context_params cp = llama_context_default_params();
        n_ctx = n_ctx_in;
        cp.n_ctx = n_ctx;
        cp.n_batch = 512;
        cp.n_ubatch = 512;
        cp.n_outputs_max = 512;
        cp.n_threads = threads;
        cp.n_threads_batch = threads;
        ctx = llama_init_from_model(model, cp);
        if (!ctx) {
            throw std::runtime_error("unable to create context");
        }
        batch = llama_batch_ext_init(ctx);
        if (!batch) {
            throw std::runtime_error("unable to create batch");
        }
    }

    ~Engine() {
        if (batch) llama_batch_ext_free(batch);
        if (ctx) llama_free(ctx);
        if (model) llama_model_free(model);
        llama_backend_free();
    }

    std::vector<llama_token> tokenize(const std::string & text, bool add_special) const {
        int n = -llama_tokenize(vocab, text.c_str(), (int) text.size(), nullptr, 0, add_special, true);
        if (n < 0) {
            throw std::runtime_error("tokenize size failed");
        }
        std::vector<llama_token> tokens(n);
        if (n > 0 && llama_tokenize(vocab, text.c_str(), (int) text.size(), tokens.data(), n, add_special, true) < 0) {
            throw std::runtime_error("tokenize failed");
        }
        return tokens;
    }

    std::string piece(llama_token id) const {
        char buf[512];
        int n = llama_token_to_piece(vocab, id, buf, (int) sizeof(buf), 0, true);
        if (n < 0) {
            std::string big((size_t) -n, '\0');
            n = llama_token_to_piece(vocab, id, big.data(), (int) big.size(), 0, true);
            if (n < 0) {
                return "";
            }
            big.resize(n);
            return big;
        }
        return std::string(buf, buf + n);
    }

    void decode(const llama_token * tokens, int n, llama_pos pos0, bool all_logits) {
        if (n <= 0) {
            return;
        }
        if (pos0 + n > n_ctx) {
            throw std::runtime_error("context exceeded");
        }
        const int chunk = 512;
        for (int off = 0; off < n; off += chunk) {
            int m = std::min(chunk, n - off);
            llama_batch_ext_clear(batch);
            for (int i = 0; i < m; i++) {
                int idx = llama_batch_ext_add_token(batch, 0, tokens[off + i]);
                if (idx < 0) {
                    throw std::runtime_error("batch full");
                }
                llama_pos pos = pos0 + off + i;
                if (!llama_batch_ext_set_pos(batch, idx, &pos)) {
                    throw std::runtime_error("set_pos failed");
                }
                bool want = all_logits || i == m - 1;
                if (!llama_batch_ext_set_output_logits(batch, idx, want)) {
                    throw std::runtime_error("set_logits failed");
                }
            }
            int rc = llama_process(ctx, LLAMA_PROCESS_TYPE_DECODE, batch);
            if (rc != 0) {
                throw std::runtime_error("llama_process failed: " + std::to_string(rc));
            }
            decoded = true;
        }
    }

    void reset() {
        if (!decoded) {
            history.clear();
            return;
        }
        llama_memory_clear(llama_get_memory(ctx), true);
        history.clear();
        decoded = false;
    }
};

static double logprob_of(const float * logits, int n_vocab, int token) {
    float mx = logits[0];
    for (int i = 1; i < n_vocab; i++) {
        if (logits[i] > mx) {
            mx = logits[i];
        }
    }
    double sum = 0.0;
    for (int i = 0; i < n_vocab; i++) {
        sum += std::exp((double) logits[i] - (double) mx);
    }
    return (double) logits[token] - (double) mx - std::log(sum);
}

static void score_with(Engine & eng, const std::string & body, const std::string & prefix, const std::string & out_path, const std::string & model_name) {
    eng.reset();
    std::string full = prefix + body;
    auto tokens = eng.tokenize(full, true);
    if ((int) tokens.size() + 8 > eng.n_ctx) {
        throw std::runtime_error("text does not fit in context");
    }
    int body0 = 0;
    std::string boundary = prefix.empty() ? "full" : "unaligned";
    if (!prefix.empty()) {
        auto pref = eng.tokenize(prefix, true);
        if (tokens.size() >= pref.size() && std::equal(pref.begin(), pref.end(), tokens.begin())) {
            body0 = (int) pref.size();
            boundary = "aligned";
        } else {
            std::string rebuilt;
            for (int i = 0; i < (int) tokens.size(); i++) {
                rebuilt += eng.piece(tokens[i]);
                if ((int) rebuilt.size() >= (int) prefix.size()) {
                    body0 = i + 1;
                    break;
                }
            }
            boundary = "byte";
        }
    }
    const int64_t t0 = llama_time_us();
    // Logits for every token except we still request them all; score token i from logits i-1.
    const int chunk = 256;
    std::vector<double> bits(tokens.size(), 0.0);
    std::vector<char> scored(tokens.size(), 0);
    for (int pos = 0; pos < (int) tokens.size(); pos += chunk) {
        int m = std::min(chunk, (int) tokens.size() - pos);
        eng.decode(tokens.data() + pos, m, pos, true);
        for (int j = 0; j < m; j++) {
            int next = pos + j + 1;
            if (next >= (int) tokens.size()) {
                break;
            }
            float * logits = llama_get_logits_ith(eng.ctx, j);
            if (!logits) {
                throw std::runtime_error("missing logits");
            }
            double lp = logprob_of(logits, eng.n_vocab, tokens[next]);
            bits[next] = -lp / std::log(2.0);
            scored[next] = 1;
        }
    }
    const int64_t t1 = llama_time_us();
    int n_scored = 0;
    double sum = 0.0;
    std::ostringstream items;
    items << "[";
    bool first = true;
    for (int i = 0; i < (int) tokens.size(); i++) {
        if (!scored[i] || i < body0) {
            continue;
        }
        n_scored++;
        sum += bits[i];
        if (!first) {
            items << ",";
        }
        first = false;
        items << "{\"i\":" << i
              << ",\"id\":" << tokens[i]
              << ",\"text\":\"" << json_escape(eng.piece(tokens[i])) << "\""
              << ",\"bits\":" << bits[i] << "}";
    }
    items << "]";
    double mean = n_scored ? sum / n_scored : 0.0;
    double ppl = std::exp2(mean);
    std::ostringstream out;
    out << "{\n"
        << "  \"model\": \"" << json_escape(model_name) << "\",\n"
        << "  \"n_params\": " << llama_model_n_params(eng.model) << ",\n"
        << "  \"model_bytes\": " << llama_model_size(eng.model) << ",\n"
        << "  \"n_tokens\": " << tokens.size() << ",\n"
        << "  \"first_id\": " << (tokens.empty() ? -1 : tokens[0]) << ",\n"
        << "  \"bos_id\": " << llama_vocab_bos(eng.vocab) << ",\n"
        << "  \"body_start\": " << body0 << ",\n"
        << "  \"boundary\": \"" << boundary << "\",\n"
        << "  \"n_scored\": " << n_scored << ",\n"
        << "  \"bits_per_token\": " << mean << ",\n"
        << "  \"perplexity\": " << ppl << ",\n"
        << "  \"seconds\": " << (t1 - t0) / 1e6 << ",\n"
        << "  \"tokens\": " << items.str() << "\n}\n";
    write_file(out_path, out.str());
    std::cerr << "scored " << n_scored << " tokens, bits/token " << mean
              << ", ppl " << ppl << ", " << (t1 - t0) / 1e6 << "s\n";
}

static void cmd_score(const Args & a) {
    if (a.text.empty() || a.out.empty()) {
        throw std::runtime_error("score needs --text and --out");
    }
    std::string body = read_file(a.text);
    std::string prefix = a.prefix.empty() ? std::string() : read_file(a.prefix);
    Engine eng(a.model, std::max(a.ctx, (int) (body.size() + prefix.size()) / 2 + 512), a.threads);
    score_with(eng, body, prefix, a.out, a.model);
}

static void cmd_vocab(const Args & a) {
    if (a.out.empty()) {
        throw std::runtime_error("vocab needs --out");
    }
    Engine eng(a.model, 512, a.threads);
    std::ostringstream out;
    out << "{\"n_vocab\":" << eng.n_vocab << ",\"eos\":[";
    bool first = true;
    for (int i = 0; i < eng.n_vocab; i++) {
        if (llama_vocab_is_eog(eng.vocab, i)) {
            if (!first) out << ",";
            first = false;
            out << i;
        }
    }
    out << "],\"pieces\":[";
    for (int i = 0; i < eng.n_vocab; i++) {
        if (i) out << ",";
        out << "\"" << json_escape(eng.piece(i)) << "\"";
    }
    out << "]}\n";
    write_file(a.out, out.str());
    std::cerr << "vocab " << eng.n_vocab << "\n";
}

static void cmd_template(const Args & a) {
    llama_backend_init();
    llama_model_params mp = llama_model_default_params();
    mp.n_gpu_layers = 0;
    llama_model * model = llama_model_load_from_file(a.model.c_str(), mp);
    if (!model) {
        throw std::runtime_error("unable to load model");
    }
    const char * tmpl = llama_model_chat_template(model, nullptr);
    std::cout << (tmpl ? tmpl : "") << "\n";
    llama_model_free(model);
    llama_backend_free();
}

static int argmax_masked(const float * logits, int n_vocab, const std::vector<char> * mask) {
    int best = -1;
    float bestv = -1e30f;
    for (int i = 0; i < n_vocab; i++) {
        if (mask && (i >= (int) mask->size() || !(*mask)[i])) {
            continue;
        }
        if (logits[i] > bestv) {
            bestv = logits[i];
            best = i;
        }
    }
    return best;
}

static std::vector<char> read_mask(const std::string & path, int n_vocab) {
    std::string bytes = read_file(path);
    std::vector<char> mask(n_vocab, 0);
    for (int i = 0; i < n_vocab; i++) {
        size_t byte = (size_t) i / 8;
        int bit = i % 8;
        if (byte < bytes.size() && (bytes[byte] & (1 << bit))) {
            mask[i] = 1;
        }
    }
    return mask;
}

static void cmd_serve(const Args & a) {
    Engine eng(a.model, a.ctx, a.threads);
    std::cerr << "ready n_vocab=" << eng.n_vocab
              << " n_params=" << llama_model_n_params(eng.model)
              << " bytes=" << llama_model_size(eng.model) << "\n";
    std::string line;
    bool have_logits = false;
    while (std::getline(std::cin, line)) {
        if (line.empty()) {
            continue;
        }
        try {
            std::istringstream ls(line);
            std::string cmd, path;
            ls >> cmd;
            std::getline(ls, path);
            if (!path.empty() && path[0] == ' ') {
                path.erase(path.begin());
            }
            if (cmd == "SCORE") {
                std::istringstream ps(path);
                std::string text_path, prefix_path, out_path;
                ps >> text_path >> prefix_path >> out_path;
                std::string prefix = prefix_path == "-" ? std::string() : read_file(prefix_path);
                const int64_t t0 = llama_time_us();
                score_with(eng, read_file(text_path), prefix, out_path, a.model);
                have_logits = false;
                const int64_t t1 = llama_time_us();
                std::cout << "{\"ok\":true,\"us\":" << (t1 - t0) << "}\n" << std::flush;
                continue;
            }
            if (cmd == "COUNT") {
                std::ifstream in(path);
                if (!in) {
                    throw std::runtime_error("cannot read " + path);
                }
                std::ostringstream arr;
                arr << "[";
                std::string word;
                bool firstw = true;
                while (std::getline(in, word)) {
                    if (word.empty()) continue;
                    auto toks = eng.tokenize(word, false);
                    if (!firstw) arr << ",";
                    firstw = false;
                    arr << "{\"word\":\"" << json_escape(word) << "\",\"n\":" << toks.size() << ",\"pieces\":[";
                    for (size_t i = 0; i < toks.size(); i++) {
                        if (i) arr << ",";
                        arr << "\"" << json_escape(eng.piece(toks[i])) << "\"";
                    }
                    arr << "]}";
                }
                arr << "]";
                std::cout << "{\"ok\":true,\"words\":" << arr.str() << "}\n" << std::flush;
                continue;
            }
            if (cmd == "GEN") {
                int max_tokens = std::stoi(path);
                if (!have_logits) {
                    throw std::runtime_error("no logits");
                }
                const int64_t t0 = llama_time_us();
                int64_t first_us = 0;
                std::string text;
                int n = 0;
                bool eog = false;
                while (n < max_tokens) {
                    float * logits = llama_get_logits_ith(eng.ctx, -1);
                    if (!logits) throw std::runtime_error("missing logits");
                    int id = argmax_masked(logits, eng.n_vocab, nullptr);
                    if (id < 0 || llama_vocab_is_eog(eng.vocab, id)) {
                        eog = true;
                        break;
                    }
                    if (n == 0) first_us = llama_time_us() - t0;
                    llama_token tok = id;
                    eng.decode(&tok, 1, (llama_pos) eng.history.size(), false);
                    eng.history.push_back(tok);
                    text += eng.piece(tok);
                    n++;
                }
                const int64_t t1 = llama_time_us();
                std::cout << "{\"ok\":true,\"n\":" << n
                          << ",\"eog\":" << (eog ? "true" : "false")
                          << ",\"first_us\":" << first_us
                          << ",\"us\":" << (t1 - t0)
                          << ",\"text\":\"" << json_escape(text) << "\"}\n" << std::flush;
                have_logits = n > 0 || have_logits;
                continue;
            }
            if (cmd == "PROMPT") {
                std::string user = read_file(path);
                llama_chat_message msg;
                msg.role = "user";
                msg.content = user.c_str();
                const char * tmpl = llama_model_chat_template(eng.model, nullptr);
                std::string buf(1 << 16, '\0');
                int32_t n = llama_chat_apply_template(tmpl, &msg, 1, true, buf.data(), (int32_t) buf.size());
                if (n < 0 || n > (int32_t) buf.size()) {
                    throw std::runtime_error("chat template did not render");
                }
                buf.resize(n);
                std::cout << "{\"ok\":true,\"template\":\"" << json_escape(tmpl ? tmpl : "")
                          << "\",\"prompt\":\"" << json_escape(buf) << "\"}\n" << std::flush;
                continue;
            }
            if (cmd == "VOCAB") {
                std::ostringstream out;
                out << "{\"n_vocab\":" << eng.n_vocab << ",\"eos\":[";
                bool first = true;
                for (int i = 0; i < eng.n_vocab; i++) {
                    if (llama_vocab_is_eog(eng.vocab, i)) {
                        if (!first) out << ",";
                        first = false;
                        out << i;
                    }
                }
                out << "],\"pieces\":[";
                for (int i = 0; i < eng.n_vocab; i++) {
                    if (i) out << ",";
                    out << "\"" << json_escape(eng.piece(i)) << "\"";
                }
                out << "]}";
                write_file(path, out.str());
                std::cout << "{\"ok\":true,\"n_vocab\":" << eng.n_vocab << "}\n" << std::flush;
                continue;
            }
            if (cmd == "QUIT") {
                std::cout << "{\"ok\":true}\n" << std::flush;
                break;
            }
            if (cmd == "RESET" || cmd == "PREFILL") {
                eng.reset();
                have_logits = false;
            }
            if (cmd == "RESET") {
                std::cout << "{\"ok\":true}\n" << std::flush;
                continue;
            }
            if (cmd == "PREFILL") {
                const int64_t t0 = llama_time_us();
                auto tokens = eng.tokenize(read_file(path), true);
                eng.decode(tokens.data(), (int) tokens.size(), 0, false);
                eng.history = tokens;
                have_logits = true;
                const int64_t t1 = llama_time_us();
                std::cout << "{\"ok\":true,\"n\":" << tokens.size()
                          << ",\"us\":" << (t1 - t0) << "}\n" << std::flush;
                continue;
            }
            if (cmd == "SAMPLE") {
                if (!have_logits) {
                    throw std::runtime_error("no logits");
                }
                const int64_t t0 = llama_time_us();
                float * logits = llama_get_logits_ith(eng.ctx, -1);
                if (!logits) {
                    throw std::runtime_error("missing logits");
                }
                std::vector<char> mask_store;
                const std::vector<char> * mask = nullptr;
                if (path != "-") {
                    mask_store = read_mask(path, eng.n_vocab);
                    mask = &mask_store;
                }
                int id = argmax_masked(logits, eng.n_vocab, mask);
                if (id < 0) {
                    throw std::runtime_error("mask allowed nothing");
                }
                bool eog = llama_vocab_is_eog(eng.vocab, id);
                std::string text = eng.piece(id);
                if (!eog) {
                    llama_token tok = id;
                    eng.decode(&tok, 1, (llama_pos) eng.history.size(), false);
                    eng.history.push_back(tok);
                }
                const int64_t t1 = llama_time_us();
                std::cout << "{\"ok\":true,\"id\":" << id
                          << ",\"eog\":" << (eog ? "true" : "false")
                          << ",\"text\":\"" << json_escape(text) << "\""
                          << ",\"us\":" << (t1 - t0) << "}\n" << std::flush;
                continue;
            }
            if (cmd == "ADVANCE") {
                const int64_t t0 = llama_time_us();
                auto tokens = eng.tokenize(read_file(path), false);
                if (!tokens.empty()) {
                    eng.decode(tokens.data(), (int) tokens.size(), (llama_pos) eng.history.size(), false);
                    eng.history.insert(eng.history.end(), tokens.begin(), tokens.end());
                    have_logits = true;
                }
                const int64_t t1 = llama_time_us();
                std::cout << "{\"ok\":true,\"n\":" << tokens.size()
                          << ",\"us\":" << (t1 - t0) << "}\n" << std::flush;
                continue;
            }
            std::cout << "{\"ok\":false,\"error\":\"unknown command\"}\n" << std::flush;
        } catch (const std::exception & ex) {
            std::cout << "{\"ok\":false,\"error\":\"" << json_escape(ex.what()) << "\"}\n" << std::flush;
        }
    }
}

static void quiet_log(enum ggml_log_level, const char *, void *) {}

int main(int argc, char ** argv) {
    try {
        llama_log_set(quiet_log, nullptr);
        if (argc < 2) {
            usage();
            return 2;
        }
        std::string cmd = argv[1];
        Args a = parse_args(argc, argv, 2);
        if (cmd == "score") cmd_score(a);
        else if (cmd == "vocab") cmd_vocab(a);
        else if (cmd == "template") cmd_template(a);
        else if (cmd == "serve") cmd_serve(a);
        else {
            usage();
            return 2;
        }
        return 0;
    } catch (const std::exception & ex) {
        std::cerr << "logprobs: " << ex.what() << "\n";
        return 1;
    }
}
