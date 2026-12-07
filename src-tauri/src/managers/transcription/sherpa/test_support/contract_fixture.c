/* Test-only DLL implementing the declared ABI, never speech recognition.
 * Every result is explicit fixture text. No ONNX model is opened or executed.
 */
#include "official_config.h"
#include <stdlib.h>
#include <string.h>
#define EXPORT __declspec(dllexport)

typedef struct { int ready; int stage; } Stream;
static int mode, stats[16], recognizer;
static Stream *active;
static char log_buffer[4096];
static void record(const char *event) {
    if (strlen(log_buffer) + strlen(event) + 2 < sizeof(log_buffer)) {
        strcat(log_buffer, event); strcat(log_buffer, "|");
    }
}
EXPORT void FixtureSetMode(int value) { mode = value; }
EXPORT int FixtureStat(int id) { return stats[id]; }
EXPORT const char *FixtureLog(void) { return log_buffer; }
#include "layout_oracle.inc"

EXPORT const char *SherpaOnnxGetVersionStr(void) {
    return mode == 1 ? "fixture-wrong-version" : mode == 6 ? NULL : "2.0.1";
}
EXPORT const char *SherpaOnnxGetOnnxruntimeVersionStr(void) { return "fixture-only-no-onnxruntime"; }
EXPORT const char *SherpaOnnxGetGitSha1(void) { return "fixture-only-no-upstream-build"; }
EXPORT const void *SherpaOnnxCreateOnlineRecognizer(const SherpaOnnxOnlineRecognizerConfig *config) {
    record("create"); stats[0]++;
    if (config->feat_config.sample_rate != 16000 || config->feat_config.feature_dim != 80 ||
        config->model_config.num_threads != 1 || !config->model_config.transducer.encoder ||
        !config->model_config.transducer.decoder || !config->model_config.transducer.joiner ||
        !config->model_config.tokens || strcmp(config->model_config.provider, "cpu") ||
        strcmp(config->decoding_method, "greedy_search") || !config->enable_endpoint ||
        config->ctc_fst_decoder_config.max_active != 4) stats[9]++;
    return mode == 2 ? NULL : &recognizer;
}
EXPORT void SherpaOnnxDestroyOnlineRecognizer(const void *handle) {
    (void)handle; record("destroy_recognizer"); stats[1]++;
    if (active) stats[10]++;
}
EXPORT const void *SherpaOnnxCreateOnlineStream(const void *handle) {
    (void)handle; record("stream"); stats[2]++;
    if (mode == 3) return NULL;
    active = (Stream *)calloc(1, sizeof(Stream));
    return active;
}
EXPORT void SherpaOnnxDestroyOnlineStream(const void *stream) {
    record("destroy_stream"); stats[3]++;
    if (stream != active) stats[11]++;
    free((void *)stream); active = NULL;
}
EXPORT void SherpaOnnxOnlineStreamAcceptWaveform(const void *handle, int32_t rate, const float *samples, int32_t count) {
    Stream *stream = (Stream *)handle;
    if (stream != active) stats[11]++;
    if (rate != 16000) stats[9]++;
    if (count == 4800) {
        int i; record("silence"); stats[12]++;
        for (i = 0; i < count; ++i) if (samples[i] != 0.0f) stats[13]++;
    } else { record("audio"); stats[4]++; }
    stream->ready = 1;
}
EXPORT int32_t SherpaOnnxIsOnlineStreamReady(const void *recognizer_handle, const void *handle) {
    (void)recognizer_handle; return ((const Stream *)handle)->ready;
}
EXPORT void SherpaOnnxDecodeOnlineStream(const void *recognizer_handle, const void *handle) {
    Stream *stream = (Stream *)handle;
    (void)recognizer_handle; record("decode"); stats[5]++;
    stream->stage++; stream->ready = 0;
}
EXPORT const char *SherpaOnnxGetOnlineStreamResultAsJson(const void *recognizer_handle, const void *handle) {
    const Stream *stream = (const Stream *)handle;
    const char *text;
    char *copy;
    (void)recognizer_handle; record("json");
    if (mode == 5) return NULL;
    text = mode == 4 ? "{invalid fixture JSON" : stream->stage <= 1 ?
        "{\"text\":\"fixture one\"}" : stream->stage == 2 ?
        "{\"text\":\"fixture two\"}" : "{\"text\":\"fixture two tail\"}";
    copy = (char *)malloc(strlen(text) + 1); strcpy(copy, text); stats[6]++;
    return copy;
}
EXPORT void SherpaOnnxDestroyOnlineStreamResultJson(const char *json) {
    record("free_json"); stats[7]++; free((void *)json);
}
EXPORT int32_t SherpaOnnxOnlineStreamIsEndpoint(const void *recognizer_handle, const void *handle) {
    (void)recognizer_handle; return ((const Stream *)handle)->stage == 1;
}
#ifndef OMIT_RESET
EXPORT void SherpaOnnxOnlineStreamReset(const void *recognizer_handle, const void *handle) {
    (void)recognizer_handle; (void)handle; record("reset"); stats[8]++;
}
#endif
EXPORT void SherpaOnnxOnlineStreamInputFinished(const void *handle) {
    (void)handle; record("finished"); stats[14]++;
}
