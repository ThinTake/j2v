import 'dart:async';
import 'dart:ui' as ui;
import 'package:file_picker/file_picker.dart';
import 'package:flutter/material.dart';
import 'package:flutter/scheduler.dart';
import 'package:flutter/services.dart';

import 'src/bridge/j2v_bridge.dart';
import 'src/canvas/video_canvas.dart';
import 'src/transport/playback_bar.dart';

void main() {
  WidgetsFlutterBinding.ensureInitialized();
  runApp(const J2vStudioApp());
}

class J2vStudioApp extends StatelessWidget {
  const J2vStudioApp({super.key});

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      title: 'J2V Video Studio',
      debugShowCheckedModeBanner: false,
      theme: ThemeData(
        brightness: Brightness.dark,
        scaffoldBackgroundColor: const Color(0xFF101216),
        colorScheme: const ColorScheme.dark(
          primary: Color(0xFF2979FF),
          secondary: Color(0xFF00E5FF),
          surface: Color(0xFF16181D),
        ),
        fontFamily: 'Segoe UI',
      ),
      home: const EditorHomeScreen(),
    );
  }
}

class EditorHomeScreen extends StatefulWidget {
  const EditorHomeScreen({super.key});

  @override
  State<EditorHomeScreen> createState() => _EditorHomeScreenState();
}

class _EditorHomeScreenState extends State<EditorHomeScreen>
    with SingleTickerProviderStateMixin {
  J2vSession? _session;
  ui.Image? _currentFrameImage;

  double _currentTime = 0.0;
  bool _isPlaying = false;
  bool _isLooping = true;
  double _lastRenderMs = 0.0;
  String? _currentSceneName;
  int _currentFrameNumber = 0;
  bool _isRenderingFrame = false;

  final TransformationController _transformController =
      TransformationController();
  final FocusNode _keyboardFocusNode = FocusNode();
  Ticker? _playbackTicker;
  DateTime? _lastTickTime;

  @override
  void initState() {
    super.initState();
    _playbackTicker = createTicker(_onPlaybackTick);
  }

  @override
  void dispose() {
    _playbackTicker?.dispose();
    _session?.dispose();
    _currentFrameImage?.dispose();
    _keyboardFocusNode.dispose();
    super.dispose();
  }

  Future<void> _openProjectFile([String? explicitPath]) async {
    String? path = explicitPath;
    if (path == null) {
      final result = await FilePicker.platform.pickFiles(
        dialogTitle: 'Select J2V Project JSON',
        type: FileType.custom,
        allowedExtensions: ['json'],
      );
      if (result == null || result.files.isEmpty) return;
      path = result.files.single.path;
    }
    if (path == null) return;

    try {
      _playbackTicker?.stop();
      _isPlaying = false;

      final newSession = J2vSession.open(path);
      _session?.dispose();
      _currentFrameImage?.dispose();

      setState(() {
        _session = newSession;
        _currentTime = 0.0;
        _currentFrameImage = null;
      });

      _resetZoomToFit();
      await _seekAndRender(0.0);
    } catch (e) {
      if (mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(
            content: Text('Failed to load project: $e'),
            backgroundColor: Colors.redAccent,
          ),
        );
      }
    }
  }

  void _resetZoomToFit() {
    _transformController.value = Matrix4.identity();
  }

  void _setZoomLevel(double scale) {
    final matrix = Matrix4.identity()
      ..scaleByDouble(scale, scale, 1.0, 1.0);
    _transformController.value = matrix;
  }

  Future<void> _seekAndRender(double targetTime) async {
    final session = _session;
    if (session == null || _isRenderingFrame) return;

    final duration = session.metadata.duration;
    final clamped = targetTime.clamp(0.0, duration > 0 ? duration : 0.0);

    _isRenderingFrame = true;
    try {
      final frameInfo = session.getFrameInfo(clamped);
      final renderResult = await session.renderFrameImage(clamped);

      if (mounted) {
        final oldImage = _currentFrameImage;
        setState(() {
          _currentTime = clamped;
          _currentFrameImage = renderResult.image;
          _lastRenderMs = renderResult.renderMs;
          _currentSceneName = frameInfo.primarySceneId;
          _currentFrameNumber = frameInfo.frameNumber;
        });
        oldImage?.dispose();
      }
    } catch (e) {
      debugPrint('Render frame error: $e');
    } finally {
      _isRenderingFrame = false;
    }
  }

  void _togglePlayPause() {
    if (_session == null) return;
    setState(() {
      _isPlaying = !_isPlaying;
    });

    if (_isPlaying) {
      _lastTickTime = DateTime.now();
      _playbackTicker?.start();
    } else {
      _playbackTicker?.stop();
    }
  }

  void _onPlaybackTick(Duration elapsed) {
    if (!_isPlaying || _session == null) return;

    final now = DateTime.now();
    final dt = _lastTickTime != null
        ? now.difference(_lastTickTime!).inMicroseconds / 1000000.0
        : 1.0 / _session!.metadata.fps;
    _lastTickTime = now;

    var nextTime = _currentTime + dt;
    final duration = _session!.metadata.duration;

    if (nextTime >= duration) {
      if (_isLooping) {
        nextTime = 0.0;
      } else {
        nextTime = duration;
        _togglePlayPause();
      }
    }

    _seekAndRender(nextTime);
  }

  void _stepFrame(int deltaFrames) {
    if (_session == null) return;
    final fps = _session!.metadata.fps;
    final dt = deltaFrames / fps;
    _seekAndRender(_currentTime + dt);
  }

  void _handleKeyEvent(KeyEvent event) {
    if (event is! KeyDownEvent) return;

    switch (event.logicalKey) {
      case LogicalKeyboardKey.space:
        _togglePlayPause();
        break;
      case LogicalKeyboardKey.arrowLeft:
        _stepFrame(-1);
        break;
      case LogicalKeyboardKey.arrowRight:
        _stepFrame(1);
        break;
      case LogicalKeyboardKey.home:
        _seekAndRender(0.0);
        break;
      case LogicalKeyboardKey.end:
        if (_session != null) _seekAndRender(_session!.metadata.duration);
        break;
    }
  }

  @override
  Widget build(BuildContext context) {
    final meta = _session?.metadata;

    return KeyboardListener(
      focusNode: _keyboardFocusNode,
      autofocus: true,
      onKeyEvent: _handleKeyEvent,
      child: Scaffold(
        body: Column(
          children: [
            // Top Navigation / Controls Bar
            Container(
              height: 52,
              padding: const EdgeInsets.symmetric(horizontal: 16),
              decoration: const BoxDecoration(
                color: Color(0xFF16181D),
                border: Border(
                  bottom: BorderSide(color: Color(0xFF262A33), width: 1.5),
                ),
              ),
              child: Row(
                children: [
                  // Logo
                  Row(
                    children: [
                      Container(
                        padding: const EdgeInsets.all(6),
                        decoration: BoxDecoration(
                          gradient: const LinearGradient(
                            colors: [Color(0xFF2979FF), Color(0xFF00E5FF)],
                          ),
                          borderRadius: BorderRadius.circular(6),
                        ),
                        child: const Icon(
                          Icons.play_circle_fill_rounded,
                          size: 18,
                          color: Colors.white,
                        ),
                      ),
                      const SizedBox(width: 10),
                      const Text(
                        'J2V STUDIO',
                        style: TextStyle(
                          fontWeight: FontWeight.w900,
                          fontSize: 14,
                          letterSpacing: 1.2,
                          color: Colors.white,
                        ),
                      ),
                    ],
                  ),
                  const SizedBox(width: 24),

                  // Open Project Button
                  OutlinedButton.icon(
                    onPressed: () => _openProjectFile(),
                    icon: const Icon(Icons.folder_open_rounded, size: 16),
                    label: const Text('Open Project'),
                    style: OutlinedButton.styleFrom(
                      foregroundColor: const Color(0xFFD6DBE6),
                      side: const BorderSide(color: Color(0xFF383E4C)),
                      padding: const EdgeInsets.symmetric(
                          horizontal: 14, vertical: 10),
                      shape: RoundedRectangleBorder(
                        borderRadius: BorderRadius.circular(6),
                      ),
                    ),
                  ),

                  const SizedBox(width: 16),

                  // Quick Load Demo Button
                  TextButton.icon(
                    onPressed: () => _openProjectFile(
                        r'examples\text-showcase-test.json'),
                    icon: const Icon(Icons.flash_on_rounded,
                        size: 16, color: Color(0xFF00E5FF)),
                    label: const Text('Demo: Text Showcase'),
                    style: TextButton.styleFrom(
                      foregroundColor: const Color(0xFFBAC0CD),
                    ),
                  ),
                  TextButton.icon(
                    onPressed: () =>
                        _openProjectFile(r'examples\narrator-demo.json'),
                    icon: const Icon(Icons.record_voice_over_rounded,
                        size: 16, color: Color(0xFF69F0AE)),
                    label: const Text('Demo: Narration'),
                    style: TextButton.styleFrom(
                      foregroundColor: const Color(0xFFBAC0CD),
                    ),
                  ),

                  const Spacer(),

                  // Project Specs Pill
                  if (meta != null)
                    Container(
                      padding: const EdgeInsets.symmetric(
                          horizontal: 10, vertical: 4),
                      decoration: BoxDecoration(
                        color: const Color(0xFF222731),
                        borderRadius: BorderRadius.circular(6),
                        border: Border.all(color: const Color(0xFF303644)),
                      ),
                      child: Text(
                        '${meta.width} × ${meta.height}  @  ${meta.fps.toInt()} FPS',
                        style: const TextStyle(
                          fontFamily: 'monospace',
                          fontSize: 12,
                          fontWeight: FontWeight.w600,
                          color: Color(0xFF00E5FF),
                        ),
                      ),
                    ),

                  const SizedBox(width: 12),

                  // Zoom Controls
                  IconButton(
                    icon: const Icon(Icons.fit_screen_rounded),
                    iconSize: 18,
                    tooltip: 'Fit to Window (100%)',
                    color: const Color(0xFFBAC0CD),
                    onPressed: _resetZoomToFit,
                  ),
                  PopupMenuButton<double>(
                    tooltip: 'Zoom Level',
                    color: const Color(0xFF222731),
                    icon: const Icon(Icons.zoom_in_rounded,
                        size: 20, color: Color(0xFFBAC0CD)),
                    onSelected: _setZoomLevel,
                    itemBuilder: (context) => [
                      const PopupMenuItem(value: 0.25, child: Text('25%')),
                      const PopupMenuItem(value: 0.50, child: Text('50%')),
                      const PopupMenuItem(value: 1.00, child: Text('100%')),
                      const PopupMenuItem(value: 1.50, child: Text('150%')),
                      const PopupMenuItem(value: 2.00, child: Text('200%')),
                    ],
                  ),
                ],
              ),
            ),

            // Center Interactive Video Canvas
            Expanded(
              child: VideoCanvas(
                image: _currentFrameImage,
                projectWidth: meta?.width ?? 1920,
                projectHeight: meta?.height ?? 1080,
                onOpenProject: () => _openProjectFile(),
                transformationController: _transformController,
              ),
            ),

            // Bottom Transport Bar
            if (meta != null)
              PlaybackBar(
                currentTime: _currentTime,
                duration: meta.duration,
                isPlaying: _isPlaying,
                isLooping: _isLooping,
                currentScene: _currentSceneName,
                currentFrame: _currentFrameNumber,
                totalFrames: meta.totalFrames,
                fps: meta.fps,
                renderMs: _lastRenderMs,
                onPlayPause: _togglePlayPause,
                onSeek: (time) => _seekAndRender(time),
                onStepFrame: _stepFrame,
                onJumpStart: () => _seekAndRender(0.0),
                onJumpEnd: () => _seekAndRender(meta.duration),
                onToggleLoop: () {
                  setState(() {
                    _isLooping = !_isLooping;
                  });
                },
              ),
          ],
        ),
      ),
    );
  }
}
