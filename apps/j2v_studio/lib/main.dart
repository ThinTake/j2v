import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:ui' as ui;
import 'package:file_picker/file_picker.dart';
import 'package:flutter/material.dart';
import 'package:flutter/scheduler.dart';
import 'package:flutter/services.dart';

import 'src/assets/asset_palette_view.dart';
import 'src/bridge/j2v_bridge.dart';
import 'src/canvas/video_canvas.dart';
import 'src/code/code_editor_view.dart';
import 'src/export/project_bundle_dialog.dart';
import 'src/export/render_dialog.dart';
import 'src/inspector/inspector_view.dart';
import 'src/outliner/outliner_view.dart';
import 'src/services/services_config.dart';
import 'src/services/services_dialog.dart';
import 'src/timeline/timeline_view.dart';
import 'src/transport/playback_bar.dart';

enum LeftSidebarMode {
  outliner,
  assets,
}

enum StudioWorkbenchMode {
  visual,
  split,
  code,
}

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
  String? _currentProjectPath;
  ServicesConfig _servicesConfig = ServicesConfig.defaults();
  ui.Image? _currentFrameImage;

  // Timeline & Inspection data
  ProjectTimelineData? _timelineData;
  List<NodeBoundsInfo> _currentVisibleBounds = [];
  String? _selectedNodeId;
  ComputedNodeDetails? _selectedNodeDetails;
  NodeBoundsInfo? _selectedBounds;
  NodeBoundsInfo? _hoveredBounds;

  // Panel Docking State
  bool _showOutliner = true;
  bool _showInspector = true;
  bool _showTimeline = true;
  double _outlinerWidth = 260.0;
  double _inspectorWidth = 310.0;
  double _timelineHeight = 220.0;
  double _codePaneWidth = 520.0;
  LeftSidebarMode _leftSidebarMode = LeftSidebarMode.outliner;
  StudioWorkbenchMode _workbenchMode = StudioWorkbenchMode.visual;

  double _currentTime = 0.0;
  bool _isPlaying = false;
  bool _isLooping = true;
  double _lastRenderMs = 0.0;
  String? _currentSceneName;
  int _currentFrameNumber = 0;
  bool _isRenderingFrame = false;
  double _volume = 1.0;
  double _preMuteVolume = 1.0;
  bool _isMuted = false;
  bool _showCheckerboard = true;
  double _previewQuality = 1.0;
  bool _isLoadingProject = false;
  String _loadingStage = '';
  double _loadingProgress = 0.0;
  String? _loadingFilename;

  final TransformationController _transformController =
      TransformationController();
  final FocusNode _keyboardFocusNode = FocusNode();
  Ticker? _playbackTicker;
  DateTime? _lastTickTime;

  @override
  void initState() {
    super.initState();
    _playbackTicker = createTicker(_onPlaybackTick);
    ServicesConfig.loadFromDisk().then((cfg) {
      if (mounted) {
        setState(() {
          _servicesConfig = cfg;
        });
      }
    });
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

    _currentProjectPath = path;
    final fileName = path.split(RegExp(r'[/\\]')).last;
    setState(() {
      _isLoadingProject = true;
      _loadingFilename = fileName;
      _loadingStage = 'Parsing project and expanding templates...';
      _loadingProgress = 0.05;
    });

    try {
      _playbackTicker?.stop();
      _session?.audioPause();
      _isPlaying = false;

      final newSession = await J2vSession.open(
        path,
        optionsJson: _servicesConfig.toJsonString(),
        onProgress: (stage, progress) {
          if (mounted) {
            setState(() {
              _loadingStage = stage;
              _loadingProgress = progress;
            });
          }
        },
      );
      newSession.audioSetVolume(_isMuted ? 0.0 : _volume);
      newSession.setRenderScale(_previewQuality);

      final timelineData = newSession.getTimelineData();
      final bounds = newSession.getNodeBounds(0.0);

      _session?.dispose();
      _currentFrameImage?.dispose();

      setState(() {
        _session = newSession;
        _timelineData = timelineData;
        _currentVisibleBounds = bounds;
        _selectedNodeId = null;
        _selectedNodeDetails = null;
        _selectedBounds = null;
        _hoveredBounds = null;
        _currentTime = 0.0;
        _currentFrameImage = null;
        _isLoadingProject = false;
      });

      _resetZoomToFit();
      await _seekAndRender(0.0, syncAudio: true);
    } catch (e) {
      if (mounted) {
        setState(() {
          _isLoadingProject = false;
        });
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(
            content: Text('Failed to load project: $e'),
            backgroundColor: Colors.redAccent,
          ),
        );
      }
    }
  }

  Future<void> _openServicesDialog() async {
    final updated = await ServicesDialog.show(context, _servicesConfig);
    if (updated != null) {
      setState(() {
        _servicesConfig = updated;
      });
      if (_currentProjectPath != null && mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(
            backgroundColor: const Color(0xFF222731),
            content: const Text(
              'Services configuration updated. Reload project with new settings?',
              style: TextStyle(color: Colors.white),
            ),
            action: SnackBarAction(
              label: 'Reload',
              textColor: const Color(0xFF00E5FF),
              onPressed: () => _openProjectFile(_currentProjectPath),
            ),
            duration: const Duration(seconds: 6),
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

  void _setPreviewQuality(double scale) {
    if (_session == null) return;
    setState(() {
      _previewQuality = scale;
    });
    _session!.setRenderScale(scale);
    _seekAndRender(_currentTime, syncAudio: false);
  }

  void _selectNode(String? nodeId) {
    if (_session == null || nodeId == null) {
      setState(() {
        _selectedNodeId = null;
        _selectedNodeDetails = null;
        _selectedBounds = null;
      });
      return;
    }

    NodeBoundsInfo? bounds;
    for (final b in _currentVisibleBounds) {
      if (b.nodeId == nodeId) {
        bounds = b;
        break;
      }
    }
    final details = _session!.getNodeDetails(nodeId, _currentTime);

    setState(() {
      _selectedNodeId = nodeId;
      _selectedBounds = bounds;
      _selectedNodeDetails = details;
    });
  }

  void _onCanvasTap(double px, double py) {
    final session = _session;
    if (session == null) return;

    final hitNode = session.hitTest(_currentTime, px, py);
    _selectNode(hitNode);
  }

  void _onCanvasHover(double px, double py) {
    if (_currentVisibleBounds.isEmpty) return;

    NodeBoundsInfo? hit;
    for (int i = _currentVisibleBounds.length - 1; i >= 0; i--) {
      final b = _currentVisibleBounds[i];
      if (px >= b.x && px <= b.x + b.width && py >= b.y && py <= b.y + b.height) {
        hit = b;
        break;
      }
    }

    if (_hoveredBounds?.nodeId != hit?.nodeId) {
      setState(() {
        _hoveredBounds = hit;
      });
    }
  }

  Future<void> _seekAndRender(double targetTime, {bool syncAudio = false}) async {
    final session = _session;
    if (session == null || _isRenderingFrame) return;

    final duration = session.metadata.duration;
    final clamped = targetTime.clamp(0.0, duration > 0 ? duration : 0.0);

    _isRenderingFrame = true;
    try {
      final frameInfo = session.seek(clamped);
      final bounds = session.getNodeBounds(clamped);

      NodeBoundsInfo? selectedBounds;
      ComputedNodeDetails? selectedDetails = _selectedNodeDetails;
      if (_selectedNodeId != null) {
        for (final b in bounds) {
          if (b.nodeId == _selectedNodeId) {
            selectedBounds = b;
            break;
          }
        }
        selectedDetails = session.getNodeDetails(_selectedNodeId!, clamped);
      }

      final img = await session.renderFrameImage(
        clamped,
        onLatency: (latency) {
          if (mounted) {
            setState(() {
              _lastRenderMs = latency;
            });
          }
        },
      );

      if (syncAudio) {
        session.audioSeek(clamped);
      }

      if (mounted) {
        final old = _currentFrameImage;
        setState(() {
          _currentTime = clamped;
          _currentFrameImage = img;
          _currentSceneName = frameInfo.primarySceneId;
          _currentFrameNumber = frameInfo.frameNumber.toInt();
          _currentVisibleBounds = bounds;
          _selectedBounds = selectedBounds;
          _selectedNodeDetails = selectedDetails;
        });
        old?.dispose();
      } else {
        img.dispose();
      }
    } finally {
      _isRenderingFrame = false;
    }
  }

  void _onPlaybackTick(Duration elapsed) {
    final session = _session;
    if (session == null || !_isPlaying) return;

    final now = DateTime.now();
    if (_lastTickTime == null) {
      _lastTickTime = now;
      return;
    }

    final dt = now.difference(_lastTickTime!).inMicroseconds / 1000000.0;
    _lastTickTime = now;

    final duration = session.metadata.duration;
    double nextTime = _currentTime + dt;

    if (nextTime >= duration) {
      if (_isLooping) {
        nextTime = 0.0;
        session.audioSeek(0.0);
      } else {
        nextTime = duration;
        _togglePlayPause();
        return;
      }
    }

    _seekAndRender(nextTime, syncAudio: false);
  }

  void _togglePlayPause() {
    final session = _session;
    if (session == null) return;

    setState(() {
      _isPlaying = !_isPlaying;
    });

    if (_isPlaying) {
      if (_currentTime >= session.metadata.duration) {
        _currentTime = 0.0;
        session.audioSeek(0.0);
      }
      _lastTickTime = DateTime.now();
      session.audioPlay(_currentTime);
      _playbackTicker?.start();
    } else {
      session.audioPause();
      _playbackTicker?.stop();
      _lastTickTime = null;
    }
  }

  void _stepFrame(int frames) {
    final session = _session;
    if (session == null) return;
    if (_isPlaying) {
      _togglePlayPause();
    }
    final dt = frames / session.metadata.fps;
    _seekAndRender(_currentTime + dt, syncAudio: true);
  }

  Future<void> _applyPatch(String patchJson, String description) async {
    final session = _session;
    if (session == null) return;

    try {
      session.applyPatch(patchJson, description);

      final updatedTimeline = session.getTimelineData();
      final updatedBounds = session.getNodeBounds(_currentTime);

      NodeBoundsInfo? selectedBounds;
      ComputedNodeDetails? selectedDetails;
      if (_selectedNodeId != null) {
        for (final b in updatedBounds) {
          if (b.nodeId == _selectedNodeId || (_selectedBounds != null && b.jsonPointer == _selectedBounds!.jsonPointer)) {
            selectedBounds = b;
            break;
          }
        }
        selectedDetails = session.getNodeDetails(_selectedNodeId!, _currentTime);
      }

      setState(() {
        _timelineData = updatedTimeline;
        _currentVisibleBounds = updatedBounds;
        _selectedBounds = selectedBounds;
        _selectedNodeDetails = selectedDetails;
      });

      await _seekAndRender(_currentTime, syncAudio: false);
    } catch (e) {
      if (mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(
            content: Text('Patch failed: $e'),
            backgroundColor: Colors.redAccent,
          ),
        );
      }
    }
  }

  Future<void> _handleUndo() async {
    final session = _session;
    if (session == null || !session.canUndo()) return;

    try {
      final undone = session.undo();
      if (undone) {
        final updatedTimeline = session.getTimelineData();
        final updatedBounds = session.getNodeBounds(_currentTime);

        NodeBoundsInfo? selectedBounds;
        ComputedNodeDetails? selectedDetails;
        if (_selectedNodeId != null) {
          for (final b in updatedBounds) {
            if (b.nodeId == _selectedNodeId || (_selectedBounds != null && b.jsonPointer == _selectedBounds!.jsonPointer)) {
              selectedBounds = b;
              break;
            }
          }
          selectedDetails = session.getNodeDetails(_selectedNodeId!, _currentTime);
        }

        setState(() {
          _timelineData = updatedTimeline;
          _currentVisibleBounds = updatedBounds;
          _selectedBounds = selectedBounds;
          _selectedNodeDetails = selectedDetails;
        });

        await _seekAndRender(_currentTime, syncAudio: false);
      }
    } catch (e) {
      if (mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(
            content: Text('Undo failed: $e'),
            backgroundColor: Colors.redAccent,
          ),
        );
      }
    }
  }

  Future<void> _handleRedo() async {
    final session = _session;
    if (session == null || !session.canRedo()) return;

    try {
      final redone = session.redo();
      if (redone) {
        final updatedTimeline = session.getTimelineData();
        final updatedBounds = session.getNodeBounds(_currentTime);

        NodeBoundsInfo? selectedBounds;
        ComputedNodeDetails? selectedDetails;
        if (_selectedNodeId != null) {
          for (final b in updatedBounds) {
            if (b.nodeId == _selectedNodeId || (_selectedBounds != null && b.jsonPointer == _selectedBounds!.jsonPointer)) {
              selectedBounds = b;
              break;
            }
          }
          selectedDetails = session.getNodeDetails(_selectedNodeId!, _currentTime);
        }

        setState(() {
          _timelineData = updatedTimeline;
          _currentVisibleBounds = updatedBounds;
          _selectedBounds = selectedBounds;
          _selectedNodeDetails = selectedDetails;
        });

        await _seekAndRender(_currentTime, syncAudio: false);
      }
    } catch (e) {
      if (mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(
            content: Text('Redo failed: $e'),
            backgroundColor: Colors.redAccent,
          ),
        );
      }
    }
  }

  Future<void> _handleSave() async {
    final session = _session;
    if (session == null) return;

    try {
      session.saveProject();
      if (mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          const SnackBar(
            content: Text('Project saved successfully.'),
            backgroundColor: Color(0xFF2E7D32),
            duration: Duration(seconds: 2),
          ),
        );
      }
    } catch (e) {
      if (mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(
            content: Text('Failed to save project: $e'),
            backgroundColor: Colors.redAccent,
          ),
        );
      }
    }
  }

  Offset _findParentOffset(String pointer) {
    final lastChildrenIdx = pointer.lastIndexOf('/children/');
    if (lastChildrenIdx != -1) {
      final parentPointer = pointer.substring(0, lastChildrenIdx);
      for (final b in _currentVisibleBounds) {
        if (b.jsonPointer == parentPointer) {
          return Offset(b.x, b.y);
        }
      }
    }
    return Offset.zero;
  }

  void _handleNudge(double dx, double dy) {
    if (_selectedBounds == null || _session == null) return;
    final pointer = _selectedBounds!.jsonPointer.isNotEmpty
        ? _selectedBounds!.jsonPointer
        : '/scenes/0/nodes/${_selectedBounds!.nodeId}';
    final parentOffset = _findParentOffset(pointer);
    final targetX = (_selectedBounds!.x + dx) - parentOffset.dx;
    final targetY = (_selectedBounds!.y + dy) - parentOffset.dy;
    final patch = '[{"op": "add", "path": "$pointer/style/position", "value": "absolute"}, '
        '{"op": "add", "path": "$pointer/style/left", "value": "${targetX.round()}px"}, '
        '{"op": "add", "path": "$pointer/style/top", "value": "${targetY.round()}px"}, '
        '{"op": "remove", "path": "$pointer/style/right"}, '
        '{"op": "remove", "path": "$pointer/style/bottom"}]';
    _applyPatch(patch, 'Nudge ${_selectedBounds!.tag} #${_selectedBounds!.nodeId}');
  }

  void _handleDeleteSelected() {
    if (_selectedBounds == null || _session == null) return;
    final pointer = _selectedBounds!.jsonPointer.isNotEmpty
        ? _selectedBounds!.jsonPointer
        : '/scenes/0/nodes/${_selectedBounds!.nodeId}';
    final desc = 'Delete <${_selectedBounds!.tag}> #${_selectedBounds!.nodeId}';
    final patch = '[{"op": "remove", "path": "$pointer"}]';
    _selectNode(null);
    _applyPatch(patch, desc);
  }

  void _handleInsertPaletteItem(
      PaletteItemPayload payload, double? px, double? py) {
    final session = _session;
    final meta = _session?.metadata;
    if (session == null || meta == null) return;

    // 1. Determine active scene index
    int activeSceneIndex = 0;
    if (_timelineData != null && _timelineData!.scenes.isNotEmpty) {
      for (int i = 0; i < _timelineData!.scenes.length; i++) {
        final s = _timelineData!.scenes[i];
        if (_currentTime >= s.startTime &&
            _currentTime <= (s.startTime + s.duration)) {
          activeSceneIndex = i;
          break;
        }
      }
    }

    // 2. Determine target position
    final double targetX;
    final double targetY;
    if (px != null && py != null) {
      targetX = px;
      targetY = py;
    } else {
      // Center of canvas
      targetX = (meta.width * 0.25).clamp(40.0, meta.width - 400.0);
      targetY = (meta.height * 0.25).clamp(40.0, meta.height - 300.0);
    }

    // 3. Prepare style with absolute coordinates
    final style = Map<String, dynamic>.from(payload.defaultStyle);
    style['position'] = 'absolute';
    style['left'] = '${targetX.round()}px';
    style['top'] = '${targetY.round()}px';

    // 4. Construct node JSON
    final node = <String, dynamic>{
      'tag': payload.tag,
      if (payload.defaultContent != null) 'content': payload.defaultContent,
      if (payload.defaultAttrs.isNotEmpty)
        'attrs': Map<String, dynamic>.from(payload.defaultAttrs),
      'style': style,
    };

    final nodeJson = jsonEncode(node);
    final patch =
        '[{"op": "add", "path": "/scenes/$activeSceneIndex/nodes/-", "value": $nodeJson}]';
    _applyPatch(patch, 'Insert <${payload.tag}> into scene $activeSceneIndex');
  }

  void _handleExternalFilesDropped(
      List<String> filePaths, double px, double py) {
    final session = _session;
    if (session == null || filePaths.isEmpty) return;

    double currentX = px;
    double currentY = py;

    for (final filePath in filePaths) {
      try {
        final info = session.importAsset(filePath);
        final payload = PaletteItemPayload(
          kind: 'asset',
          tag: info.assetType == 'video'
              ? 'video'
              : info.assetType == 'audio'
                  ? 'audio'
                  : 'image',
          name: info.name,
          relativePath: info.relativePath,
          assetType: info.assetType,
          defaultAttrs: {
            'src': info.relativePath,
          },
          defaultStyle: info.assetType == 'video'
              ? {'width': '640px', 'height': '360px'}
              : info.assetType == 'image'
                  ? {'width': '400px', 'height': 'auto'}
                  : {},
        );
        _handleInsertPaletteItem(payload, currentX, currentY);
        currentX += 30;
        currentY += 30;
      } catch (e) {
        debugPrint('[Main] Error importing dropped file $filePath: $e');
      }
    }
  }

  void _onTimelineScrub(double time) {
    final session = _session;
    if (session == null) return;
    session.audioScrub(time);
    _seekAndRender(time, syncAudio: false);
  }

  Future<void> _handleSplitNode(String nodeIdOrPointer, double splitTime) async {
    final session = _session;
    if (session == null) return;

    try {
      session.splitNode(nodeIdOrPointer, splitTime);

      final updatedTimeline = session.getTimelineData();
      final updatedBounds = session.getNodeBounds(_currentTime);

      NodeBoundsInfo? selectedBounds;
      ComputedNodeDetails? selectedDetails;
      if (_selectedNodeId != null) {
        for (final b in updatedBounds) {
          if (b.nodeId == _selectedNodeId) {
            selectedBounds = b;
            break;
          }
        }
        selectedDetails = session.getNodeDetails(_selectedNodeId!, _currentTime);
      }

      setState(() {
        _timelineData = updatedTimeline;
        _currentVisibleBounds = updatedBounds;
        _selectedBounds = selectedBounds;
        _selectedNodeDetails = selectedDetails;
      });

      await _seekAndRender(_currentTime, syncAudio: false);

      if (mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          const SnackBar(
            content: Text('Node split successfully at playhead.'),
            duration: Duration(seconds: 2),
            behavior: SnackBarBehavior.floating,
          ),
        );
      }
    } catch (e) {
      if (mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(
            content: Text('Failed to split node: $e'),
            backgroundColor: Colors.redAccent,
            behavior: SnackBarBehavior.floating,
          ),
        );
      }
    }
  }

  void _handleSplitCurrent() {
    final selectedId = _selectedNodeId;
    if (selectedId == null || _session == null) return;
    _handleSplitNode(selectedId, _currentTime);
  }

  Future<void> _handleLiveCodeApplied(String code) async {
    final session = _session;
    if (session == null) return;
    try {
      session.applyRawJson(code, description: 'Live Code Edit');
      final updatedTimeline = session.getTimelineData();
      final updatedBounds = session.getNodeBounds(_currentTime);
      setState(() {
        _timelineData = updatedTimeline;
        _currentVisibleBounds = updatedBounds;
      });
      await _seekAndRender(_currentTime, syncAudio: false);
    } catch (e) {
      if (mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(
            content: Text('Failed to apply JSON: $e'),
            backgroundColor: const Color(0xFFFF5252),
          ),
        );
      }
    }
  }

  Future<void> _exportCleanJson() async {
    final session = _session;
    if (session == null) return;
    final defaultName = _currentProjectPath != null
        ? File(_currentProjectPath!).uri.pathSegments.last
        : 'project.json';
    final parentDir = _currentProjectPath != null
        ? File(_currentProjectPath!).parent.path
        : null;

    final selected = await FilePicker.platform.saveFile(
      dialogTitle: 'Export Clean Project JSON',
      fileName: defaultName,
      initialDirectory: parentDir,
      type: FileType.custom,
      allowedExtensions: ['json'],
    );
    if (selected != null) {
      try {
        session.exportProjectJson(selected);
        if (mounted) {
          ScaffoldMessenger.of(context).showSnackBar(
            SnackBar(
              content: Text('Exported project JSON to $selected'),
              backgroundColor: const Color(0xFF00E676),
            ),
          );
        }
      } catch (e) {
        if (mounted) {
          ScaffoldMessenger.of(context).showSnackBar(
            SnackBar(
              content: Text('Export failed: $e'),
              backgroundColor: const Color(0xFFFF5252),
            ),
          );
        }
      }
    }
  }

  void _handleKeyEvent(KeyEvent event) {
    if (event is! KeyDownEvent) return;

    final isCtrlPressed = HardwareKeyboard.instance.isControlPressed ||
        HardwareKeyboard.instance.isMetaPressed;
    final isShiftPressed = HardwareKeyboard.instance.isShiftPressed;

    if (isCtrlPressed) {
      if (event.logicalKey == LogicalKeyboardKey.keyZ) {
        if (isShiftPressed) {
          _handleRedo();
        } else {
          _handleUndo();
        }
        return;
      } else if (event.logicalKey == LogicalKeyboardKey.keyY) {
        _handleRedo();
        return;
      } else if (event.logicalKey == LogicalKeyboardKey.keyS) {
        _handleSave();
        return;
      } else if (event.logicalKey == LogicalKeyboardKey.keyK) {
        _handleSplitCurrent();
        return;
      }
    }

    if (!isCtrlPressed && event.logicalKey == LogicalKeyboardKey.keyS) {
      _handleSplitCurrent();
      return;
    }

    if (event.logicalKey == LogicalKeyboardKey.escape) {
      _selectNode(null);
      return;
    }

    if (event.logicalKey == LogicalKeyboardKey.delete ||
        event.logicalKey == LogicalKeyboardKey.backspace) {
      if (_selectedBounds != null) {
        _handleDeleteSelected();
        return;
      }
    }

    // Arrow keys nudge selected element if one is selected
    if (_selectedBounds != null && !isCtrlPressed) {
      final step = isShiftPressed ? 10.0 : 1.0;
      if (event.logicalKey == LogicalKeyboardKey.arrowLeft) {
        _handleNudge(-step, 0.0);
        return;
      } else if (event.logicalKey == LogicalKeyboardKey.arrowRight) {
        _handleNudge(step, 0.0);
        return;
      } else if (event.logicalKey == LogicalKeyboardKey.arrowUp) {
        _handleNudge(0.0, -step);
        return;
      } else if (event.logicalKey == LogicalKeyboardKey.arrowDown) {
        _handleNudge(0.0, step);
        return;
      }
    }

    // Default timeline navigation
    if (event.logicalKey == LogicalKeyboardKey.space) {
      _togglePlayPause();
    } else if (event.logicalKey == LogicalKeyboardKey.arrowLeft) {
      if (isShiftPressed) {
        _seekAndRender(_currentTime - 1.0, syncAudio: true);
      } else {
        _stepFrame(-1);
      }
    } else if (event.logicalKey == LogicalKeyboardKey.arrowRight) {
      if (isShiftPressed) {
        _seekAndRender(_currentTime + 1.0, syncAudio: true);
      } else {
        _stepFrame(1);
      }
    } else if (event.logicalKey == LogicalKeyboardKey.home) {
      _seekAndRender(0.0, syncAudio: true);
    } else if (event.logicalKey == LogicalKeyboardKey.end) {
      final duration = _session?.metadata.duration ?? 0.0;
      _seekAndRender(duration, syncAudio: true);
    } else if (event.logicalKey == LogicalKeyboardKey.keyL) {
      setState(() {
        _isLooping = !_isLooping;
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    final meta = _session?.metadata;
    final frame = _session?.getFrameInfo(_currentTime);

    return KeyboardListener(
      focusNode: _keyboardFocusNode,
      autofocus: true,
      onKeyEvent: _handleKeyEvent,
      child: Scaffold(
        body: Stack(
          children: [
            Column(
              children: [
                // Top Navigation & Controls Bar
                _buildTopBar(meta),

                // Main Workbench Docking Area (Outliner + Center Canvas/Timeline + Inspector / Code Editor)
                Expanded(
                  child: Builder(
                    builder: (context) {
                      if (_session == null ||
                          _workbenchMode == StudioWorkbenchMode.visual) {
                        return _buildVisualWorkbench(meta, frame);
                      }
                      if (_workbenchMode == StudioWorkbenchMode.code) {
                        return CodeEditorView(
                          session: _session,
                          onApplyCode: (code) => _handleLiveCodeApplied(code),
                          onRefresh: () => setState(() {}),
                        );
                      }
                      // Split Mode: Visual on Left, Code Editor on Right
                      return Row(
                        children: [
                          Expanded(
                            child: _buildVisualWorkbench(meta, frame),
                          ),
                          _buildVerticalSplitter(
                            onDelta: (dx) {
                              setState(() {
                                _codePaneWidth =
                                    (_codePaneWidth - dx).clamp(320.0, 900.0);
                              });
                            },
                          ),
                          SizedBox(
                            width: _codePaneWidth,
                            child: CodeEditorView(
                              session: _session,
                              onApplyCode: (code) =>
                                  _handleLiveCodeApplied(code),
                              onRefresh: () => setState(() {}),
                            ),
                          ),
                        ],
                      );
                    },
                  ),
                ),

                // Bottom Transport & Playback Bar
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
                    volume: _volume,
                    isMuted: _isMuted,
                    onPlayPause: _togglePlayPause,
                    onSeek: (time) => _seekAndRender(time, syncAudio: true),
                    onStepFrame: _stepFrame,
                    onJumpStart: () => _seekAndRender(0.0, syncAudio: true),
                    onJumpEnd: () => _seekAndRender(meta.duration, syncAudio: true),
                    onToggleLoop: () {
                      setState(() {
                        _isLooping = !_isLooping;
                      });
                    },
                    onVolumeChanged: (vol) {
                      setState(() {
                        _volume = vol.clamp(0.0, 1.0);
                        if (_volume > 0.0) {
                          _isMuted = false;
                          _preMuteVolume = _volume;
                        } else {
                          _isMuted = true;
                        }
                      });
                      _session?.audioSetVolume(_isMuted ? 0.0 : _volume);
                    },
                    onToggleMute: () {
                      setState(() {
                        if (_isMuted) {
                          _isMuted = false;
                          _volume = _preMuteVolume > 0.0 ? _preMuteVolume : 1.0;
                        } else {
                          _preMuteVolume = _volume > 0.0 ? _volume : 1.0;
                          _isMuted = true;
                          _volume = 0.0;
                        }
                      });
                      _session?.audioSetVolume(_isMuted ? 0.0 : _volume);
                    },
                  ),
              ],
            ),
            if (_isLoadingProject) _buildLoadingOverlay(),
          ],
        ),
      ),
    );
  }

  Widget _buildVisualWorkbench(ProjectMetadata? meta, FrameInfo? frame) {
    return Row(
      children: [
        // Left Drawer: Scene & Layer Outliner / Assets & Palette
        if (_showOutliner) ...[
          SizedBox(
            width: _outlinerWidth,
            child: Container(
              color: const Color(0xFF161920),
              child: Column(
                children: [
                  // Left Drawer Tab Switcher
                  Container(
                    height: 32,
                    decoration: const BoxDecoration(
                      color: Color(0xFF12151B),
                      border: Border(
                        bottom: BorderSide(
                            color: Color(0xFF2A2E39), width: 1),
                      ),
                    ),
                    child: Row(
                      children: [
                        Expanded(
                          child: _buildSidebarTabButton(
                            mode: LeftSidebarMode.outliner,
                            label: 'Outliner',
                            icon: Icons.account_tree_outlined,
                          ),
                        ),
                        Expanded(
                          child: _buildSidebarTabButton(
                            mode: LeftSidebarMode.assets,
                            label: 'Assets',
                            icon: Icons.auto_awesome_mosaic_rounded,
                          ),
                        ),
                      ],
                    ),
                  ),
                  // Active View
                  Expanded(
                    child: _leftSidebarMode == LeftSidebarMode.outliner
                        ? OutlinerView(
                            timelineData: _timelineData,
                            currentTime: _currentTime,
                            selectedNodeId: _selectedNodeId,
                            onSelectNode: (nodeId) => _selectNode(nodeId),
                            onSeekTo: (time) =>
                                _seekAndRender(time, syncAudio: true),
                          )
                        : AssetPaletteView(
                            session: _session,
                            onInsertItem: _handleInsertPaletteItem,
                            onRefresh: () => setState(() {}),
                          ),
                  ),
                ],
              ),
            ),
          ),
          _buildVerticalSplitter(
            onDelta: (dx) {
              setState(() {
                _outlinerWidth =
                    (_outlinerWidth + dx).clamp(180.0, 480.0);
              });
            },
          ),
        ],

        // Center Work Area: Video Viewport Canvas + Bottom Multi-Track Timeline
        Expanded(
          child: Column(
            children: [
              // Interactive Video Canvas
              Expanded(
                child: VideoCanvas(
                  image: _currentFrameImage,
                  projectWidth: meta?.width ?? 1920,
                  projectHeight: meta?.height ?? 1080,
                  onOpenProject: () => _openProjectFile(),
                  transformationController: _transformController,
                  showCheckerboard: _showCheckerboard,
                  selectedBounds: _selectedBounds,
                  hoveredBounds: _hoveredBounds,
                  allVisibleBounds: _currentVisibleBounds,
                  onTapProjectPoint: _onCanvasTap,
                  onHoverProjectPoint: _onCanvasHover,
                  onTransformCommitted: _applyPatch,
                  onItemDropped: _handleInsertPaletteItem,
                  onExternalFilesDropped: _handleExternalFilesDropped,
                ),
              ),

              // Bottom Drawer: Multi-Track Timeline
              if (_showTimeline && meta != null) ...[
                _buildHorizontalSplitter(
                  onDelta: (dy) {
                    setState(() {
                      _timelineHeight =
                          (_timelineHeight - dy).clamp(120.0, 500.0);
                    });
                  },
                ),
                SizedBox(
                  height: _timelineHeight,
                  child: TimelineView(
                    timelineData: _timelineData,
                    currentTime: _currentTime,
                    selectedNodeId: _selectedNodeId,
                    onSeek: (time) => _seekAndRender(time, syncAudio: true),
                    onScrub: (time) => _onTimelineScrub(time),
                    onSelectNode: (nodeId) => _selectNode(nodeId),
                    onApplyPatch: _applyPatch,
                    onSplitNode: (nodeIdOrPointer, splitTime) =>
                        _handleSplitNode(nodeIdOrPointer, splitTime),
                  ),
                ),
              ],
            ],
          ),
        ),

        // Right Drawer: Properties & Style Inspector
        if (_showInspector) ...[
          _buildVerticalSplitter(
            onDelta: (dx) {
              setState(() {
                _inspectorWidth =
                    (_inspectorWidth - dx).clamp(220.0, 520.0);
              });
            },
          ),
          SizedBox(
            width: _inspectorWidth,
            child: InspectorView(
              selectedNodeDetails: _selectedNodeDetails,
              projectMetadata: meta,
              currentFrameInfo: frame,
              onDeselect: () => _selectNode(null),
              onApplyPatch: _applyPatch,
            ),
          ),
        ],
      ],
    );
  }

  Widget _buildTopBar(ProjectMetadata? meta) {
    return Container(
      height: 48,
      padding: const EdgeInsets.symmetric(horizontal: 14),
      decoration: const BoxDecoration(
        color: Color(0xFF16181D),
        border: Border(
          bottom: BorderSide(color: Color(0xFF262A33), width: 1.5),
        ),
      ),
      child: Row(
        children: [
          // Brand Logo
          Row(
            children: [
              Container(
                padding: const EdgeInsets.all(5),
                decoration: BoxDecoration(
                  gradient: const LinearGradient(
                    colors: [Color(0xFF2979FF), Color(0xFF00E5FF)],
                  ),
                  borderRadius: BorderRadius.circular(5),
                ),
                child: const Icon(
                  Icons.play_circle_fill_rounded,
                  size: 16,
                  color: Colors.white,
                ),
              ),
              const SizedBox(width: 8),
              const Text(
                'J2V STUDIO',
                style: TextStyle(
                  fontWeight: FontWeight.w900,
                  fontSize: 13,
                  letterSpacing: 1.1,
                  color: Colors.white,
                ),
              ),
            ],
          ),
          const SizedBox(width: 18),

          // Open Project Button
          OutlinedButton.icon(
            onPressed: () => _openProjectFile(),
            icon: const Icon(Icons.folder_open_rounded, size: 15),
            label: const Text('Open Project'),
            style: OutlinedButton.styleFrom(
              foregroundColor: const Color(0xFFD6DBE6),
              side: const BorderSide(color: Color(0xFF383E4C)),
              padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
              shape: RoundedRectangleBorder(
                borderRadius: BorderRadius.circular(6),
              ),
            ),
          ),

          const SizedBox(width: 8),

          // Services & Overrides Button
          OutlinedButton.icon(
            onPressed: _openServicesDialog,
            icon: Icon(
              Icons.cloud_sync_rounded,
              size: 15,
              color: _servicesConfig.overrideProjectConfig
                  ? const Color(0xFF00E5FF)
                  : const Color(0xFFBAC0CD),
            ),
            label: Text(
              _servicesConfig.overrideProjectConfig
                  ? 'Services (Override)'
                  : 'Services',
              style: TextStyle(
                fontSize: 12,
                fontWeight: _servicesConfig.overrideProjectConfig
                    ? FontWeight.bold
                    : FontWeight.normal,
                color: _servicesConfig.overrideProjectConfig
                    ? const Color(0xFF00E5FF)
                    : const Color(0xFFBAC0CD),
              ),
            ),
            style: OutlinedButton.styleFrom(
              foregroundColor: const Color(0xFFD6DBE6),
              side: BorderSide(
                color: _servicesConfig.overrideProjectConfig
                    ? const Color(0xFF00E5FF).withValues(alpha: 0.6)
                    : const Color(0xFF383E4C),
              ),
              padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 8),
              shape: RoundedRectangleBorder(
                borderRadius: BorderRadius.circular(6),
              ),
            ),
          ),

          const SizedBox(width: 8),

          // Save Project Button
          if (_session != null)
            OutlinedButton.icon(
              onPressed: _handleSave,
              icon: const Icon(Icons.save_rounded, size: 15, color: Color(0xFF00E5FF)),
              label: const Text('Save'),
              style: OutlinedButton.styleFrom(
                foregroundColor: const Color(0xFFD6DBE6),
                side: const BorderSide(color: Color(0xFF383E4C)),
                padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 8),
                shape: RoundedRectangleBorder(
                  borderRadius: BorderRadius.circular(6),
                ),
              ),
            ),

          // Project Packaging Menu Button (Export Clean JSON, Bundle, Split)
          if (_session != null) ...[
            const SizedBox(width: 4),
            PopupMenuButton<String>(
              tooltip: 'Project Actions & Packaging',
              color: const Color(0xFF222731),
              icon: const Icon(Icons.inventory_2_outlined,
                  size: 16, color: Color(0xFFBAC0CD)),
              onSelected: (val) {
                if (val == 'export_json') {
                  _exportCleanJson();
                } else if (val == 'bundle') {
                  ProjectBundleDialog.showBundle(
                    context,
                    session: _session!,
                    projectPath: _currentProjectPath ?? '',
                  );
                } else if (val == 'split') {
                  ProjectBundleDialog.showSplit(
                    context,
                    session: _session!,
                    projectPath: _currentProjectPath ?? '',
                  );
                }
              },
              itemBuilder: (context) => [
                const PopupMenuItem(
                  value: 'export_json',
                  child: Row(
                    children: [
                      Icon(Icons.file_download_outlined,
                          size: 16, color: Color(0xFF00E5FF)),
                      SizedBox(width: 8),
                      Text('Export Clean JSON...'),
                    ],
                  ),
                ),
                const PopupMenuItem(
                  value: 'bundle',
                  child: Row(
                    children: [
                      Icon(Icons.archive_outlined,
                          size: 16, color: Color(0xFF00E676)),
                      SizedBox(width: 8),
                      Text('Bundle Project (Self-contained)...'),
                    ],
                  ),
                ),
                const PopupMenuItem(
                  value: 'split',
                  child: Row(
                    children: [
                      Icon(Icons.call_split_rounded,
                          size: 16, color: Color(0xFFFFB74D)),
                      SizedBox(width: 8),
                      Text('Split into Scenes (\$ref)...'),
                    ],
                  ),
                ),
              ],
            ),
          ],

          const SizedBox(width: 8),

          // Undo / Redo Buttons
          if (_session != null) ...[
            IconButton(
              icon: const Icon(Icons.undo_rounded, size: 17),
              color: _session!.canUndo() ? const Color(0xFF00E5FF) : const Color(0xFF4E5666),
              tooltip: _session!.canUndo()
                  ? 'Undo (Ctrl+Z): ${_session!.getUndoDescription() ?? ""}'
                  : 'Undo (Ctrl+Z)',
              onPressed: _session!.canUndo() ? _handleUndo : null,
              padding: EdgeInsets.zero,
              constraints: const BoxConstraints(minWidth: 32, minHeight: 32),
            ),
            IconButton(
              icon: const Icon(Icons.redo_rounded, size: 17),
              color: _session!.canRedo() ? const Color(0xFF00E5FF) : const Color(0xFF4E5666),
              tooltip: _session!.canRedo()
                  ? 'Redo (Ctrl+Y): ${_session!.getRedoDescription() ?? ""}'
                  : 'Redo (Ctrl+Y)',
              onPressed: _session!.canRedo() ? _handleRedo : null,
              padding: EdgeInsets.zero,
              constraints: const BoxConstraints(minWidth: 32, minHeight: 32),
            ),
            const SizedBox(width: 8),
          ],

          const SizedBox(width: 8),

          // Panel Toggles Divider
          Container(height: 20, width: 1, color: const Color(0xFF2E3442)),
          const SizedBox(width: 8),

          // Panel Toggle: Outliner
          _buildPanelToggleButton(
            label: 'Outliner',
            icon: Icons.account_tree_rounded,
            isActive: _showOutliner,
            onToggle: () {
              setState(() {
                _showOutliner = !_showOutliner;
              });
            },
          ),
          const SizedBox(width: 4),

          // Panel Toggle: Timeline
          _buildPanelToggleButton(
            label: 'Timeline',
            icon: Icons.view_timeline_rounded,
            isActive: _showTimeline,
            onToggle: () {
              setState(() {
                _showTimeline = !_showTimeline;
              });
            },
          ),
          const SizedBox(width: 4),

          // Panel Toggle: Inspector
          _buildPanelToggleButton(
            label: 'Inspector',
            icon: Icons.tune_rounded,
            isActive: _showInspector,
            onToggle: () {
              setState(() {
                _showInspector = !_showInspector;
              });
            },
          ),

          const SizedBox(width: 8),

          // Workbench Mode Switcher (Visual / Split / Code)
          if (_session != null) ...[
            Container(height: 20, width: 1, color: const Color(0xFF2E3442)),
            const SizedBox(width: 8),
            Container(
              decoration: BoxDecoration(
                color: const Color(0xFF161A22),
                borderRadius: BorderRadius.circular(6),
                border: Border.all(color: const Color(0xFF2A2E39)),
              ),
              padding: const EdgeInsets.all(2),
              child: Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  _buildWorkbenchButton(
                    mode: StudioWorkbenchMode.visual,
                    icon: Icons.dashboard_outlined,
                    tooltip: 'Visual Workbench',
                  ),
                  _buildWorkbenchButton(
                    mode: StudioWorkbenchMode.split,
                    icon: Icons.vertical_split_rounded,
                    tooltip: 'Split View (Visual + Code)',
                  ),
                  _buildWorkbenchButton(
                    mode: StudioWorkbenchMode.code,
                    icon: Icons.code_rounded,
                    tooltip: 'Code Only (Live Dual-Mode)',
                  ),
                ],
              ),
            ),
          ],

          const Spacer(),

          // Transparency Grid Toggle
          IconButton(
            icon: Icon(
              _showCheckerboard
                  ? Icons.grid_on_rounded
                  : Icons.grid_off_rounded,
              size: 17,
              color: _showCheckerboard
                  ? const Color(0xFF00E5FF)
                  : const Color(0xFF7F8796),
            ),
            tooltip: _showCheckerboard
                ? 'Transparency Grid: ON'
                : 'Transparency Grid: OFF',
            onPressed: () {
              setState(() {
                _showCheckerboard = !_showCheckerboard;
              });
            },
          ),
          const SizedBox(width: 6),

          // Project Specs Pill
          if (meta != null)
            Container(
              padding: const EdgeInsets.symmetric(horizontal: 9, vertical: 3.5),
              decoration: BoxDecoration(
                color: const Color(0xFF222731),
                borderRadius: BorderRadius.circular(6),
                border: Border.all(color: const Color(0xFF303644)),
              ),
              child: Text(
                _previewQuality == 1.0
                    ? '${meta.width} × ${meta.height}  @  ${meta.fps.toInt()} FPS'
                    : '${meta.width} × ${meta.height}  @  ${meta.fps.toInt()} FPS (${_session?.renderWidth}×${_session?.renderHeight})',
                style: const TextStyle(
                  fontFamily: 'monospace',
                  fontSize: 11.5,
                  fontWeight: FontWeight.w600,
                  color: Color(0xFF00E5FF),
                ),
              ),
            ),

          const SizedBox(width: 6),

          // Preview Quality Selector
          if (meta != null)
            PopupMenuButton<double>(
              tooltip: 'Preview Quality',
              color: const Color(0xFF222731),
              onSelected: _setPreviewQuality,
              itemBuilder: (context) => [
                const PopupMenuItem(
                  value: 1.0,
                  child: Text('Full Quality (100% Native)'),
                ),
                const PopupMenuItem(
                  value: 0.5,
                  child: Text('Half Quality (50% Low Resource)'),
                ),
                const PopupMenuItem(
                  value: 0.25,
                  child: Text('Quarter Quality (25% Fastest Draft)'),
                ),
              ],
              child: Container(
                padding: const EdgeInsets.symmetric(horizontal: 7, vertical: 4),
                decoration: BoxDecoration(
                  color: const Color(0xFF1E222A),
                  borderRadius: BorderRadius.circular(6),
                  border: Border.all(color: const Color(0xFF303644)),
                ),
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    const Icon(Icons.speed_rounded,
                        size: 13, color: Color(0xFF00E5FF)),
                    const SizedBox(width: 4),
                    Text(
                      _previewQuality == 1.0
                          ? '100%'
                          : _previewQuality == 0.5
                              ? '50%'
                              : '25%',
                      style: const TextStyle(
                        fontFamily: 'monospace',
                        fontSize: 11,
                        fontWeight: FontWeight.bold,
                        color: Color(0xFFBAC0CD),
                      ),
                    ),
                    const SizedBox(width: 2),
                    const Icon(Icons.arrow_drop_down,
                        size: 15, color: Color(0xFF7F8796)),
                  ],
                ),
              ),
            ),

          const SizedBox(width: 8),

          // Zoom Controls
          IconButton(
            icon: const Icon(Icons.fit_screen_rounded),
            iconSize: 17,
            tooltip: 'Fit to Window (100%)',
            color: const Color(0xFFBAC0CD),
            onPressed: _resetZoomToFit,
          ),
          PopupMenuButton<double>(
            tooltip: 'Zoom Level',
            color: const Color(0xFF222731),
            icon: const Icon(Icons.zoom_in_rounded,
                size: 19, color: Color(0xFFBAC0CD)),
            onSelected: _setZoomLevel,
            itemBuilder: (context) => [
              const PopupMenuItem(value: 0.25, child: Text('25%')),
              const PopupMenuItem(value: 0.50, child: Text('50%')),
              const PopupMenuItem(value: 1.00, child: Text('100%')),
              const PopupMenuItem(value: 1.50, child: Text('150%')),
              const PopupMenuItem(value: 2.00, child: Text('200%')),
            ],
          ),

          // Export Video Button
          if (_session != null && meta != null) ...[
            const SizedBox(width: 10),
            ElevatedButton.icon(
              onPressed: () => RenderDialog.show(
                context,
                session: _session!,
                projectPath: _currentProjectPath ?? '',
              ),
              icon: const Icon(Icons.movie_creation_outlined,
                  size: 15, color: Colors.white),
              label: const Text(
                'Export Video',
                style: TextStyle(
                  fontSize: 12,
                  fontWeight: FontWeight.w600,
                  color: Colors.white,
                ),
              ),
              style: ElevatedButton.styleFrom(
                backgroundColor: const Color(0xFF2979FF),
                foregroundColor: Colors.white,
                padding:
                    const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
                elevation: 0,
                shape: RoundedRectangleBorder(
                  borderRadius: BorderRadius.circular(6),
                ),
              ),
            ),
          ],
        ],
      ),
    );
  }

  Widget _buildWorkbenchButton({
    required StudioWorkbenchMode mode,
    required IconData icon,
    required String tooltip,
  }) {
    final isSelected = _workbenchMode == mode;
    return Tooltip(
      message: tooltip,
      child: InkWell(
        onTap: () {
          setState(() {
            _workbenchMode = mode;
          });
        },
        borderRadius: BorderRadius.circular(4),
        child: Container(
          padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 4),
          decoration: BoxDecoration(
            color: isSelected ? const Color(0xFF222834) : Colors.transparent,
            borderRadius: BorderRadius.circular(4),
          ),
          child: Icon(
            icon,
            size: 15,
            color: isSelected
                ? const Color(0xFF00E5FF)
                : const Color(0xFF7E8B9F),
          ),
        ),
      ),
    );
  }

  Widget _buildPanelToggleButton({
    required String label,
    required IconData icon,
    required bool isActive,
    required VoidCallback onToggle,
  }) {
    return InkWell(
      onTap: onToggle,
      borderRadius: BorderRadius.circular(6),
      child: Container(
        padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 5),
        decoration: BoxDecoration(
          color: isActive ? const Color(0xFF222834) : Colors.transparent,
          borderRadius: BorderRadius.circular(6),
          border: Border.all(
            color: isActive ? const Color(0xFF00E5FF).withValues(alpha: 0.5) : const Color(0xFF262C3A),
          ),
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            Icon(
              icon,
              size: 13,
              color: isActive ? const Color(0xFF00E5FF) : const Color(0xFF7E8B9F),
            ),
            const SizedBox(width: 5),
            Text(
              label,
              style: TextStyle(
                fontSize: 11,
                fontWeight: isActive ? FontWeight.bold : FontWeight.normal,
                color: isActive ? Colors.white : const Color(0xFF8F9BB3),
              ),
            ),
          ],
        ),
      ),
    );
  }

  Widget _buildSidebarTabButton({
    required LeftSidebarMode mode,
    required String label,
    required IconData icon,
  }) {
    final isActive = _leftSidebarMode == mode;
    return GestureDetector(
      behavior: HitTestBehavior.opaque,
      onTap: () {
        setState(() {
          _leftSidebarMode = mode;
        });
      },
      child: Container(
        alignment: Alignment.center,
        decoration: BoxDecoration(
          color: isActive ? const Color(0xFF1E2430) : Colors.transparent,
          border: Border(
            bottom: BorderSide(
              color: isActive ? const Color(0xFF2979FF) : Colors.transparent,
              width: 2,
            ),
          ),
        ),
        child: Row(
          mainAxisAlignment: MainAxisAlignment.center,
          mainAxisSize: MainAxisSize.min,
          children: [
            Icon(
              icon,
              size: 13,
              color:
                  isActive ? const Color(0xFF00E5FF) : const Color(0xFF9EA3AE),
            ),
            const SizedBox(width: 5),
            Flexible(
              child: Text(
                label,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: TextStyle(
                  fontSize: 11,
                  fontWeight: isActive ? FontWeight.bold : FontWeight.normal,
                  color: isActive ? Colors.white : const Color(0xFF9EA3AE),
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }

  Widget _buildVerticalSplitter({
    required ValueChanged<double> onDelta,
  }) {
    return MouseRegion(
      cursor: SystemMouseCursors.resizeColumn,
      child: GestureDetector(
        behavior: HitTestBehavior.opaque,
        onHorizontalDragUpdate: (details) => onDelta(details.delta.dx),
        child: Container(
          width: 4,
          color: const Color(0xFF1E222C),
        ),
      ),
    );
  }

  Widget _buildHorizontalSplitter({
    required ValueChanged<double> onDelta,
  }) {
    return MouseRegion(
      cursor: SystemMouseCursors.resizeRow,
      child: GestureDetector(
        behavior: HitTestBehavior.opaque,
        onVerticalDragUpdate: (details) => onDelta(details.delta.dy),
        child: Container(
          height: 4,
          color: const Color(0xFF1E222C),
        ),
      ),
    );
  }

  Widget _buildLoadingOverlay() {
    IconData stageIcon = Icons.movie_filter_rounded;
    final lowerStage = _loadingStage.toLowerCase();
    if (lowerStage.contains('tts') ||
        lowerStage.contains('voice') ||
        lowerStage.contains('speech')) {
      stageIcon = Icons.record_voice_over_rounded;
    } else if (lowerStage.contains('timeline') || lowerStage.contains('dag')) {
      stageIcon = Icons.timeline_rounded;
    } else if (lowerStage.contains('template') ||
        lowerStage.contains('bake') ||
        lowerStage.contains('rhai')) {
      stageIcon = Icons.auto_awesome_rounded;
    } else if (lowerStage.contains('font')) {
      stageIcon = Icons.font_download_rounded;
    } else if (lowerStage.contains('audio') || lowerStage.contains('mix')) {
      stageIcon = Icons.multitrack_audio_rounded;
    } else if (lowerStage.contains('style') || lowerStage.contains('css')) {
      stageIcon = Icons.style_rounded;
    }

    return Container(
      color: Colors.black.withValues(alpha: 0.72),
      child: Center(
        child: Container(
          width: 440,
          padding: const EdgeInsets.symmetric(horizontal: 28, vertical: 26),
          decoration: BoxDecoration(
            color: const Color(0xFF1B1F27),
            borderRadius: BorderRadius.circular(16),
            border: Border.all(color: const Color(0xFF2C3240), width: 1.5),
            boxShadow: [
              BoxShadow(
                color: Colors.black.withValues(alpha: 0.6),
                blurRadius: 30,
                spreadRadius: 8,
              ),
            ],
          ),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              // Icon Badge
              Container(
                width: 52,
                height: 52,
                decoration: BoxDecoration(
                  gradient: const LinearGradient(
                    colors: [Color(0xFF2979FF), Color(0xFF00E5FF)],
                    begin: Alignment.topLeft,
                    end: Alignment.bottomRight,
                  ),
                  borderRadius: BorderRadius.circular(14),
                  boxShadow: [
                    BoxShadow(
                      color: const Color(0xFF00E5FF).withValues(alpha: 0.35),
                      blurRadius: 16,
                      spreadRadius: 1,
                    ),
                  ],
                ),
                child: Icon(stageIcon, size: 26, color: Colors.white),
              ),
              const SizedBox(height: 18),

              // Title
              const Text(
                'Loading J2V Project',
                style: TextStyle(
                  fontSize: 18,
                  fontWeight: FontWeight.bold,
                  color: Colors.white,
                  letterSpacing: 0.4,
                ),
              ),
              const SizedBox(height: 6),

              // Project File Chip
              if (_loadingFilename != null)
                Container(
                  padding:
                      const EdgeInsets.symmetric(horizontal: 10, vertical: 3),
                  decoration: BoxDecoration(
                    color: const Color(0xFF14171D),
                    borderRadius: BorderRadius.circular(6),
                    border: Border.all(color: const Color(0xFF2A2F3D)),
                  ),
                  child: Text(
                    _loadingFilename!,
                    style: const TextStyle(
                      fontFamily: 'monospace',
                      fontSize: 12,
                      color: Color(0xFF00E5FF),
                    ),
                  ),
                ),
              const SizedBox(height: 22),

              // Progress Bar
              ClipRRect(
                borderRadius: BorderRadius.circular(4),
                child: LinearProgressIndicator(
                  value: _loadingProgress > 0.0 ? _loadingProgress : null,
                  minHeight: 6,
                  backgroundColor: const Color(0xFF252A36),
                  valueColor:
                      const AlwaysStoppedAnimation<Color>(Color(0xFF00E5FF)),
                ),
              ),
              const SizedBox(height: 12),

              // Stage message and percentage
              Row(
                mainAxisAlignment: MainAxisAlignment.spaceBetween,
                children: [
                  Expanded(
                    child: Text(
                      _loadingStage,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: const TextStyle(
                        fontSize: 12,
                        color: Color(0xFFBAC0CD),
                      ),
                    ),
                  ),
                  const SizedBox(width: 8),
                  Text(
                    '${(_loadingProgress * 100).toInt()}%',
                    style: const TextStyle(
                      fontFamily: 'monospace',
                      fontSize: 12,
                      fontWeight: FontWeight.bold,
                      color: Color(0xFF00E5FF),
                    ),
                  ),
                ],
              ),
            ],
          ),
        ),
      ),
    );
  }
}
