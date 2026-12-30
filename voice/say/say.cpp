// Speaks for `voice` (voice/src/speech.rs) with RHVoice: say DATA_DIR VOICE
//
// Each line of stdin is "FILE<tab>TEXT"; once FILE is there, a WAV, "FILE<tab>SECONDS" goes to
// stdout. The voice stays loaded, so that all but the first line take a fifth of their length.
// Built by scripts/voice-speech.sh.
#include <RHVoice.h>

#include <cstdint>
#include <cstdio>
#include <fstream>
#include <iostream>
#include <string>
#include <vector>

struct Speech {
  int rate = 0;
  std::vector<int16_t> samples;
};

static int set_rate(int rate, void* p) {
  static_cast<Speech*>(p)->rate = rate;
  return 1;
}

static int play(const short* samples, unsigned int count, void* p) {
  auto& all = static_cast<Speech*>(p)->samples;
  all.insert(all.end(), samples, samples + count);
  return 1;
}

static bool write_wav(const std::string& path, const Speech& x) {
  std::ofstream f(path, std::ios::binary);
  auto number = [&](uint32_t v, int bytes) { f.write(reinterpret_cast<const char*>(&v), bytes); };
  uint32_t size = x.samples.size() * 2;
  f << "RIFF";
  number(36 + size, 4);
  f << "WAVEfmt ";
  number(16, 4);
  number(1, 2);
  number(1, 2);
  number(x.rate, 4);
  number(x.rate * 2, 4);
  number(2, 2);
  number(16, 2);
  f << "data";
  number(size, 4);
  f.write(reinterpret_cast<const char*>(x.samples.data()), size);
  return bool(f.flush());
}

int main(int argc, char** argv) {
  if (argc != 3) {
    std::cerr << "usage: say DATA_DIR VOICE\n";
    return 2;
  }
  RHVoice_init_params init{};
  init.data_path = init.config_path = argv[1];
  init.callbacks.set_sample_rate = set_rate;
  init.callbacks.play_speech = play;
  init.options = RHVoice_preload_voices;
  RHVoice_tts_engine engine = RHVoice_new_tts_engine(&init);
  if (!engine) {
    std::cerr << "say: no voice in " << argv[1] << "\n";
    return 1;
  }
  RHVoice_synth_params how{};
  how.voice_profile = argv[2];
  how.relative_rate = how.relative_pitch = how.relative_volume = 1;
  for (std::string line; std::getline(std::cin, line);) {
    size_t tab = line.find('\t');
    if (tab == std::string::npos) continue;
    std::string file = line.substr(0, tab), text = line.substr(tab + 1);
    Speech speech;
    RHVoice_message message = RHVoice_new_message(engine, text.data(), text.size(), RHVoice_message_text, &how, &speech);
    bool said = message && RHVoice_speak(message);
    if (message) RHVoice_delete_message(message);
    if (!said || !speech.rate || !write_wav(file, speech)) {
      std::cerr << "say: a line failed\n";
      continue;
    }
    std::cout << file << '\t' << double(speech.samples.size()) / speech.rate << std::endl;
  }
  RHVoice_delete_tts_engine(engine);
}
