import 'package:flutter/material.dart';

class PlaybackBar extends StatelessWidget {
  final double currentTime;
  final double duration;
  final bool isPlaying;
  final bool isLooping;
  final String? currentScene;
  final int currentFrame;
  final int totalFrames;
  final double fps;
  final double renderMs;
  final double volume;
  final bool isMuted;
  final VoidCallback onPlayPause;
  final ValueChanged<double> onSeek;
  final ValueChanged<int> onStepFrame;
  final VoidCallback onJumpStart;
  final VoidCallback onJumpEnd;
  final VoidCallback onToggleLoop;
  final ValueChanged<double> onVolumeChanged;
  final VoidCallback onToggleMute;

  const PlaybackBar({
    super.key,
    required this.currentTime,
    required this.duration,
    required this.isPlaying,
    required this.isLooping,
    this.currentScene,
    required this.currentFrame,
    required this.totalFrames,
    required this.fps,
    required this.renderMs,
    this.volume = 1.0,
    this.isMuted = false,
    required this.onPlayPause,
    required this.onSeek,
    required this.onStepFrame,
    required this.onJumpStart,
    required this.onJumpEnd,
    required this.onToggleLoop,
    required this.onVolumeChanged,
    required this.onToggleMute,
  });

  String _formatTimecode(double seconds) {
    if (seconds.isNaN || seconds.isInfinite) return '00:00.00';
    final totalMs = (seconds * 1000).floor();
    final mins = totalMs ~/ 60000;
    final secs = (totalMs % 60000) ~/ 1000;
    final hundredths = (totalMs % 1000) ~/ 10;
    return '${mins.toString().padLeft(2, '0')}:${secs.toString().padLeft(2, '0')}.${hundredths.toString().padLeft(2, '0')}';
  }

  @override
  Widget build(BuildContext context) {
    final validDuration = duration > 0 ? duration : 1.0;

    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 20, vertical: 12),
      decoration: const BoxDecoration(
        color: Color(0xFF16181D),
        border: Border(
          top: BorderSide(color: Color(0xFF262A33), width: 1.5),
        ),
      ),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          // Scrub Slider with Scene Markers
          Row(
            children: [
              Text(
                _formatTimecode(currentTime),
                style: const TextStyle(
                  fontFamily: 'monospace',
                  fontWeight: FontWeight.bold,
                  fontSize: 13,
                  color: Color(0xFF00E5FF),
                ),
              ),
              const SizedBox(width: 12),
              Expanded(
                child: SliderTheme(
                  data: SliderTheme.of(context).copyWith(
                    trackHeight: 4,
                    thumbShape:
                        const RoundSliderThumbShape(enabledThumbRadius: 6),
                    overlayShape:
                        const RoundSliderOverlayShape(overlayRadius: 14),
                    activeTrackColor: const Color(0xFF2979FF),
                    inactiveTrackColor: const Color(0xFF2C3240),
                    thumbColor: const Color(0xFF00E5FF),
                    overlayColor:
                        const Color(0xFF2979FF).withValues(alpha: 0.2),
                  ),
                  child: Slider(
                    value: currentTime.clamp(0.0, validDuration),
                    min: 0.0,
                    max: validDuration,
                    onChanged: (val) => onSeek(val),
                  ),
                ),
              ),
              const SizedBox(width: 12),
              Text(
                _formatTimecode(duration),
                style: const TextStyle(
                  fontFamily: 'monospace',
                  fontSize: 13,
                  color: Color(0xFF8B92A0),
                ),
              ),
            ],
          ),
          const SizedBox(height: 6),

          // Controls & Status Bar
          Row(
            children: [
              // Left: Scene & Frame Info (Flexible, pinned to left)
              Expanded(
                child: Align(
                  alignment: Alignment.centerLeft,
                  child: Row(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      Container(
                        padding: const EdgeInsets.symmetric(
                            horizontal: 8, vertical: 3),
                        decoration: BoxDecoration(
                          color: const Color(0xFF222731),
                          borderRadius: BorderRadius.circular(4),
                          border: Border.all(color: const Color(0xFF333A48)),
                        ),
                        child: Text(
                          currentScene != null
                              ? 'Scene: $currentScene'
                              : 'No Scene',
                          style: const TextStyle(
                            fontSize: 12,
                            fontWeight: FontWeight.w500,
                            color: Color(0xFFD3D8E2),
                          ),
                        ),
                      ),
                      const SizedBox(width: 10),
                      Text(
                        'Frame $currentFrame / $totalFrames',
                        style: const TextStyle(
                          fontFamily: 'monospace',
                          fontSize: 12,
                          color: Color(0xFF7F8796),
                        ),
                      ),
                    ],
                  ),
                ),
              ),

              // Center: Transport Buttons (ALWAYS exactly centered on screen)
              Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  IconButton(
                    icon: const Icon(Icons.first_page_rounded),
                    iconSize: 22,
                    color: const Color(0xFFBAC0CD),
                    tooltip: 'Jump to Start (Home)',
                    onPressed: onJumpStart,
                  ),
                  IconButton(
                    icon: const Icon(Icons.arrow_left_rounded),
                    iconSize: 26,
                    color: const Color(0xFFBAC0CD),
                    tooltip: 'Step Back 1 Frame (Left)',
                    onPressed: () => onStepFrame(-1),
                  ),
                  const SizedBox(width: 4),
                  Container(
                    decoration: BoxDecoration(
                      color: const Color(0xFF2979FF),
                      shape: BoxShape.circle,
                      boxShadow: [
                        BoxShadow(
                          color:
                              const Color(0xFF2979FF).withValues(alpha: 0.4),
                          blurRadius: 10,
                          spreadRadius: 1,
                        ),
                      ],
                    ),
                    child: IconButton(
                      icon: Icon(
                        isPlaying
                            ? Icons.pause_rounded
                            : Icons.play_arrow_rounded,
                      ),
                      iconSize: 28,
                      color: Colors.white,
                      tooltip: 'Play / Pause (Space)',
                      onPressed: onPlayPause,
                    ),
                  ),
                  const SizedBox(width: 4),
                  IconButton(
                    icon: const Icon(Icons.arrow_right_rounded),
                    iconSize: 26,
                    color: const Color(0xFFBAC0CD),
                    tooltip: 'Step Forward 1 Frame (Right)',
                    onPressed: () => onStepFrame(1),
                  ),
                  IconButton(
                    icon: const Icon(Icons.last_page_rounded),
                    iconSize: 22,
                    color: const Color(0xFFBAC0CD),
                    tooltip: 'Jump to End (End)',
                    onPressed: onJumpEnd,
                  ),
                  IconButton(
                    icon: Icon(
                      Icons.repeat_rounded,
                      color: isLooping
                          ? const Color(0xFF00E5FF)
                          : const Color(0xFF555C6B),
                    ),
                    iconSize: 20,
                    tooltip: isLooping ? 'Looping: On' : 'Looping: Off',
                    onPressed: onToggleLoop,
                  ),
                ],
              ),

              // Right: Volume & Fixed-Width Diagnostics (pinned to right)
              Expanded(
                child: Align(
                  alignment: Alignment.centerRight,
                  child: Row(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      // Volume Control
                      IconButton(
                        icon: Icon(
                          isMuted || volume == 0.0
                              ? Icons.volume_off_rounded
                              : volume < 0.5
                                  ? Icons.volume_down_rounded
                                  : Icons.volume_up_rounded,
                          size: 19,
                          color: isMuted
                              ? const Color(0xFFFF5252)
                              : const Color(0xFFBAC0CD),
                        ),
                        tooltip: isMuted ? 'Unmute' : 'Mute',
                        padding: EdgeInsets.zero,
                        constraints: const BoxConstraints(
                            minWidth: 28, minHeight: 28),
                        onPressed: onToggleMute,
                      ),
                      SizedBox(
                        width: 72,
                        child: SliderTheme(
                          data: SliderTheme.of(context).copyWith(
                            trackHeight: 3,
                            thumbShape: const RoundSliderThumbShape(
                                enabledThumbRadius: 5),
                            overlayShape: const RoundSliderOverlayShape(
                                overlayRadius: 10),
                            activeTrackColor: const Color(0xFF00E5FF),
                            inactiveTrackColor: const Color(0xFF2C3240),
                            thumbColor: const Color(0xFF00E5FF),
                          ),
                          child: Slider(
                            value: isMuted ? 0.0 : volume.clamp(0.0, 1.0),
                            min: 0.0,
                            max: 1.0,
                            onChanged: onVolumeChanged,
                          ),
                        ),
                      ),
                      const SizedBox(width: 10),

                      // Diagnostics Badge: Strict Fixed Width to Prevent Jitter
                      Container(
                        width: 124,
                        padding: const EdgeInsets.symmetric(
                            horizontal: 8, vertical: 3),
                        decoration: BoxDecoration(
                          color: const Color(0xFF1E222A),
                          borderRadius: BorderRadius.circular(4),
                          border: Border.all(color: const Color(0xFF2A2E38)),
                        ),
                        child: Row(
                          mainAxisAlignment: MainAxisAlignment.center,
                          children: [
                            const Icon(Icons.speed_rounded,
                                size: 13, color: Color(0xFF00E5FF)),
                            const SizedBox(width: 4),
                            SizedBox(
                              width: 46,
                              child: Text(
                                '${fps.toStringAsFixed(0)} FPS',
                                style: const TextStyle(
                                  fontFamily: 'monospace',
                                  fontSize: 11,
                                  fontWeight: FontWeight.bold,
                                  color: Color(0xFFC0C7D5),
                                ),
                              ),
                            ),
                            SizedBox(
                              width: 50,
                              child: Text(
                                '${renderMs.toStringAsFixed(1)}ms',
                                textAlign: TextAlign.right,
                                style: TextStyle(
                                  fontFamily: 'monospace',
                                  fontSize: 11,
                                  fontWeight: FontWeight.bold,
                                  color: renderMs > 16.6
                                      ? const Color(0xFFFF5252)
                                      : const Color(0xFF69F0AE),
                                ),
                              ),
                            ),
                          ],
                        ),
                      ),
                    ],
                  ),
                ),
              ),
            ],
          ),
        ],
      ),
    );
  }
}
