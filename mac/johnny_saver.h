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

/// The user's date and time, not UTC's: the holidays and the time of day both
/// hang off it.
typedef struct {
    int32_t year;
    uint32_t month;  // 1..12
    uint32_t day;    // 1..31
    uint32_t hour;   // 0..23
    uint32_t minute; // 0..59
} JCLocalTime;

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
bool jc_step(JCSaver *saver, uint64_t now_ms, JCLocalTime local);

/// JC_WIDTH * JC_HEIGHT pixels, 0x00RRGGBB, top row first; NULL if there is
/// no engine. Good until the next call to `jc_step` or `jc_close`.
const uint32_t *jc_picture(const JCSaver *saver);

/// The .WAV the last step wants played in place of whatever is playing, or
/// NULL. Asking takes it. The bytes are good until `jc_close`.
const uint8_t *jc_take_sound(JCSaver *saver, size_t *length);

/// Read and write the user's half of the settings file. Saving leaves the
/// story as the file has it; false if the file could not be written.
JCOptions jc_load_options(const char *config);
bool jc_save_options(const char *config, JCOptions options);

#endif
