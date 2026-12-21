"""Screen a USB take for timing gaps and the observed iOS magenta arena failure."""
import json
from pathlib import Path
import subprocess
import sys


def magenta(frame):
    # A large affected area distinguishes the arena failure from an ability or portrait.
    pixels = len(frame) // 3
    return sum(r > 165 and r - g > 75 and b - g > 65
               for r, g, b in zip(frame[::3], frame[1::3], frame[2::3])) > pixels * 0.30


def pink_text(frame):
    # Missing menu glyphs appeared as solid pink rectangles on repeated launches.
    # They occupied ~0.4% of a 160 x 74 frame, well below the arena threshold.
    pink = sum(r > 200 and g < 65 and b > 190
               for r, g, b in zip(frame[::3], frame[1::3], frame[2::3]))
    return pink > 0.002 * (len(frame) // 3)


def river_visible(frame):
    # This specific arena has a bright turquoise river at mid lane.
    water = sum(r < 40 and g > 110 and b > 110 and abs(g - b) < 45
                for r, g, b in zip(frame[::3], frame[1::3], frame[2::3]))
    return water > 0.035 * (len(frame) // 3)


def check(movie):
    streams = json.loads(subprocess.check_output([
        "ffprobe", "-v", "error", "-show_streams", "-of", "json", movie,
    ]))["streams"]
    video = next((s for s in streams if s["codec_type"] == "video"), None)
    audio = next((s for s in streams if s["codec_type"] == "audio"), None)
    if not video or not audio or (video["width"], video["height"]) != (2622, 1206):
        raise ValueError("Expected a full landscape screen recording with device audio.")
    duration = float(video["duration"])
    if duration < 40 or int(video["nb_frames"]) / duration < 15:
        raise ValueError("Short or low frame rate take.")
    end = lambda track: float(track["start_time"]) + float(track["duration"])
    if abs(end(video) - end(audio)) > 0.75:
        raise ValueError("Audio and video end times differ by more than 750 ms.")
    frames = subprocess.check_output([
        "ffmpeg", "-v", "error", "-xerror", "-i", movie, "-vf", "fps=2,scale=160:74",
        "-pix_fmt", "rgb24", "-f", "rawvideo", "-",
    ])
    size = 160 * 74 * 3
    if abs(len(frames) / size / 2 - duration) > 1:
        raise ValueError("Decoded frame count disagrees with duration.")
    bad = [i / 2 for i in range(len(frames) // size)
           if magenta(frames[i * size:(i + 1) * size])]
    if bad:
        raise ValueError(f"Magenta frames detected at {bad[0]:.1f}–{bad[-1]:.1f}s. Inspect the take.")
    streak = 0
    for i in range(0, len(frames), size):
        streak = streak + 1 if pink_text(frames[i:i + size]) else 0
        if streak >= 3:
            raise ValueError(f"Sustained pink pixels near {i / size / 2:.1f}s. Inspect text and textures.")
    if sum(river_visible(frames[i:i + size]) for i in range(0, len(frames), size)) < 4:
        raise ValueError("No sustained view of the river. Check whether the hero reached mid lane.")
    print(f"Checked {duration:.1f}s of landscape video with playback audio.")


if __name__ == "__main__":
    check(Path(sys.argv[1]))
