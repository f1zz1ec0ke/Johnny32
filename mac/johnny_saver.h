// The engine as the macOS screensaver sees it. The other side is src/lib.rs.
//
// Nothing here is thread-safe: make every call for one saver from one thread.

#ifndef JOHNNY_SAVER_H
#define JOHNNY_SAVER_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

enum { JC_WIDTH = 640, JC_HEIGHT = 480 };

typedef struct JCSaver JCSaver;

/// The settings a person changes. The rest of johnny.ini is the story's.
typedef struct {
    bool sounds;
    bool clouds;
    bool waves;
    uint16_t start_time; // when Johnny's day begins, HHMM
    uint32_t speed;      // percent, 10..400
} JCOptions;

/// Open the data in `data_dir` with the settings in the file `config`. Never
/// NULL: if the data could not be read, `jc_error` says why. A preview makes
/// no sound and leaves the story alone.
JCSaver *jc_open(const char *data_dir, const char *config, uint64_t seed, bool preview);
void jc_close(JCSaver *saver);

/// What went wrong, in words for the user, or NULL. Good until the next call.
const char *jc_error(const JCSaver *saver);

/// Seconds between calls to `jc_step` that keep the engine's pace.
double jc_interval(const JCSaver *saver);

/// Run a pass if one is due at `now_ms`, which can count from anywhere but
/// must not go backwards. True if the picture changed.
bool jc_step(JCSaver *saver, uint64_t now_ms);

/// JC_WIDTH * JC_HEIGHT pixels, 0x00RRGGBB, top row first; NULL if there is
/// no engine. Good until the next call to `jc_step` or `jc_close`.
const uint32_t *jc_picture(const JCSaver *saver);

/// Makes pictures of that size into ones of `width` by `height`, with every dot
/// the same size. It belongs to no saver.
typedef struct JCEnlarger JCEnlarger;
JCEnlarger *jc_enlarger_new(size_t width, size_t height);
void jc_enlarger_free(JCEnlarger *enlarger);

/// `width` * `height` pixels, laid out like the picture. Good until the next
/// call for this enlarger. `lines` lines from `first` on may have changed since
/// the last call, and no others.
const uint32_t *jc_enlarge(JCEnlarger *enlarger, const uint32_t *picture, size_t *first,
                           size_t *lines);

/// The .WAV the last step wants played in place of whatever is playing, or
/// NULL. Asking takes it. The bytes are good until `jc_close`.
const uint8_t *jc_take_sound(JCSaver *saver, size_t *length);

/// Read and write the user's half of the settings file. Saving leaves the
/// story as the file has it; false if the file could not be written.
JCOptions jc_load_options(const char *config);
bool jc_save_options(const char *config, JCOptions options);

#endif
