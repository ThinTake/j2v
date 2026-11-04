import 'dart:io';
import 'package:file_picker/file_picker.dart';
import 'package:flutter/material.dart';
import '../bridge/j2v_bridge.dart';

enum RenderPreset {
  youtube1080p,
  youtube4k,
  verticalShorts,
  squarePost,
  transparentWebm,
  matchProject,
}

class RenderDialog extends StatefulWidget {
  final J2vSession? session;
  final String projectPath;
  final ProjectMetadata? initialMetadata;
  final Future<void> Function(RenderJobConfig config, void Function(RenderProgressEvent) onProgress)? onRenderOverride;

  const RenderDialog({
    super.key,
    this.session,
    required this.projectPath,
    this.initialMetadata,
    this.onRenderOverride,
  });

  static Future<void> show(
    BuildContext context, {
    required J2vSession session,
    required String projectPath,
  }) {
    return showDialog(
      context: context,
      barrierDismissible: false,
      builder: (context) => RenderDialog(
        session: session,
        projectPath: projectPath,
      ),
    );
  }

  @override
  State<RenderDialog> createState() => _RenderDialogState();
}

class _RenderDialogState extends State<RenderDialog> {
  RenderPreset _selectedPreset = RenderPreset.matchProject;

  late int _width;
  late int _height;
  late int _fps;
  int _crf = 21;
  String _encoder = 'auto';
  bool _alpha = false;
  bool _noAudio = false;

  late TextEditingController _outputController;
  bool _isRendering = false;
  bool _isFinished = false;
  String? _errorMessage;
  String? _successMessage;

  RenderProgressEvent? _progress;
  J2vCancelHandle? _cancelHandle;

  @override
  void initState() {
    super.initState();
    final meta = widget.initialMetadata ?? widget.session?.metadata;
    _width = meta?.width ?? 1920;
    _height = meta?.height ?? 1080;
    _fps = meta?.fps.round() ?? 30;

    String defaultOutput = 'output.mp4';
    if (widget.projectPath.isNotEmpty) {
      try {
        final projDir = File(widget.projectPath).parent.path;
        final projName = File(widget.projectPath)
            .uri
            .pathSegments
            .last
            .replaceAll('.json', '');
        defaultOutput = '$projDir${Platform.pathSeparator}$projName.mp4';
      } catch (_) {}
    }
    _outputController = TextEditingController(text: defaultOutput);
  }

  @override
  void dispose() {
    _outputController.dispose();
    _cancelHandle?.dispose();
    super.dispose();
  }

  void _applyPreset(RenderPreset preset) {
    setState(() {
      _selectedPreset = preset;
      final meta = widget.initialMetadata ?? widget.session?.metadata;
      final projW = meta?.width ?? 1920;
      final projH = meta?.height ?? 1080;
      final projFps = meta?.fps.round() ?? 30;
      switch (preset) {
        case RenderPreset.youtube1080p:
          _width = 1920;
          _height = 1080;
          _fps = 60;
          _alpha = false;
          _updateOutputExtension('.mp4');
          break;
        case RenderPreset.youtube4k:
          _width = 3840;
          _height = 2160;
          _fps = 60;
          _alpha = false;
          _updateOutputExtension('.mp4');
          break;
        case RenderPreset.verticalShorts:
          _width = 1080;
          _height = 1920;
          _fps = 60;
          _alpha = false;
          _updateOutputExtension('.mp4');
          break;
        case RenderPreset.squarePost:
          _width = 1080;
          _height = 1080;
          _fps = 30;
          _alpha = false;
          _updateOutputExtension('.mp4');
          break;
        case RenderPreset.transparentWebm:
          _width = projW;
          _height = projH;
          _fps = projFps;
          _alpha = true;
          _updateOutputExtension('.webm');
          break;
        case RenderPreset.matchProject:
          _width = projW;
          _height = projH;
          _fps = projFps;
          _alpha = false;
          _updateOutputExtension('.mp4');
          break;
      }
    });
  }

  void _updateOutputExtension(String ext) {
    final cur = _outputController.text;
    if (cur.toLowerCase().endsWith('.mp4') ||
        cur.toLowerCase().endsWith('.webm') ||
        cur.toLowerCase().endsWith('.mov')) {
      final dotIdx = cur.lastIndexOf('.');
      _outputController.text = '${cur.substring(0, dotIdx)}$ext';
    } else {
      _outputController.text = '$cur$ext';
    }
  }

  Future<void> _pickOutputFile() async {
    final curPath = _outputController.text;
    final parentDir = File(curPath).parent.path;
    final fileName = File(curPath).uri.pathSegments.last;

    final selected = await FilePicker.platform.saveFile(
      dialogTitle: 'Select Output Video Destination',
      fileName: fileName,
      initialDirectory: parentDir,
      type: FileType.custom,
      allowedExtensions: _alpha ? ['webm'] : ['mp4', 'webm', 'mov'],
    );

    if (selected != null) {
      setState(() {
        _outputController.text = selected;
      });
    }
  }

  Future<void> _startRender() async {
    final outPath = _outputController.text.trim();
    if (outPath.isEmpty) {
      setState(() => _errorMessage = 'Please specify an output video destination path.');
      return;
    }

    if (_alpha && !outPath.toLowerCase().endsWith('.webm')) {
      setState(() => _errorMessage = 'Transparent alpha rendering requires a .webm file extension.');
      return;
    }

    setState(() {
      _isRendering = true;
      _isFinished = false;
      _errorMessage = null;
      _successMessage = null;
      _progress = null;
    });

    _cancelHandle?.dispose();
    _cancelHandle = J2vCancelHandle();

    final config = RenderJobConfig(
      outputPath: outPath,
      width: _width,
      height: _height,
      fps: _fps,
      crf: _crf,
      encoder: _encoder,
      alpha: _alpha,
      noAudio: _noAudio,
    );

    try {
      String resultMsg = 'Video rendered successfully.';
      if (widget.onRenderOverride != null) {
        await widget.onRenderOverride!(config, (p) {
          if (mounted) {
            setState(() {
              _progress = p;
            });
          }
        });
      } else if (widget.session != null) {
        resultMsg = await widget.session!.renderVideo(
          config,
          onProgress: (p) {
            if (mounted) {
              setState(() {
                _progress = p;
              });
            }
          },
          cancelHandle: _cancelHandle,
        );
      } else {
        throw StateError('No active render session available.');
      }

      if (mounted) {
        setState(() {
          _isRendering = false;
          _isFinished = true;
          _successMessage = resultMsg;
        });
      }
    } catch (e) {
      if (mounted) {
        setState(() {
          _isRendering = false;
          _errorMessage = e.toString().replaceFirst('StateError: ', '');
        });
      }
    }
  }

  void _cancelRender() {
    _cancelHandle?.cancel();
    setState(() {
      _errorMessage = 'Cancelling render...';
    });
  }

  void _openRenderedVideo() {
    final path = _outputController.text;
    if (Platform.isWindows) {
      Process.run('explorer.exe', [path]);
    } else if (Platform.isMacOS) {
      Process.run('open', [path]);
    } else {
      Process.run('xdg-open', [path]);
    }
  }

  void _openOutputFolder() {
    final path = _outputController.text;
    final dir = File(path).parent.path;
    if (Platform.isWindows) {
      Process.run('explorer.exe', ['/select,', path]);
    } else if (Platform.isMacOS) {
      Process.run('open', ['-R', path]);
    } else {
      Process.run('xdg-open', [dir]);
    }
  }

  @override
  Widget build(BuildContext context) {
    return Dialog(
      backgroundColor: const Color(0xFF161920),
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(12),
        side: const BorderSide(color: Color(0xFF2A2E39), width: 1),
      ),
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 680, maxHeight: 720),
        child: Padding(
          padding: const EdgeInsets.all(24.0),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              // Header
              Row(
                children: [
                  Container(
                    width: 36,
                    height: 36,
                    decoration: BoxDecoration(
                      gradient: const LinearGradient(
                        colors: [Color(0xFF2979FF), Color(0xFF00E5FF)],
                        begin: Alignment.topLeft,
                        end: Alignment.bottomRight,
                      ),
                      borderRadius: BorderRadius.circular(8),
                    ),
                    child: const Icon(Icons.movie_creation_outlined,
                        color: Colors.white, size: 20),
                  ),
                  const SizedBox(width: 12),
                  const Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(
                          'Export Production Video',
                          style: TextStyle(
                            color: Colors.white,
                            fontSize: 16,
                            fontWeight: FontWeight.bold,
                            letterSpacing: 0.3,
                          ),
                        ),
                        SizedBox(height: 2),
                        Text(
                          'Hardware-accelerated Skia & FFmpeg video pipeline',
                          style: TextStyle(color: Color(0xFF9EA3AE), fontSize: 12),
                          overflow: TextOverflow.ellipsis,
                        ),
                      ],
                    ),
                  ),
                  if (!_isRendering)
                    IconButton(
                      icon: const Icon(Icons.close_rounded,
                          color: Color(0xFF9EA3AE), size: 20),
                      onPressed: () => Navigator.of(context).pop(),
                    ),
                ],
              ),
              const Divider(color: Color(0xFF262C3A), height: 32),

              // Content: Active Rendering / Finished / Configuration
              Expanded(
                child: _isRendering || _isFinished
                    ? _buildProgressView()
                    : _buildConfigView(),
              ),

              const Divider(color: Color(0xFF262C3A), height: 32),

              // Action Buttons Footer
              Row(
                mainAxisAlignment: MainAxisAlignment.end,
                children: [
                  if (_isRendering)
                    OutlinedButton.icon(
                      onPressed: _cancelRender,
                      icon: const Icon(Icons.stop_circle_outlined,
                          color: Color(0xFFFF5252), size: 18),
                      label: const Text('Cancel Render',
                          style: TextStyle(color: Color(0xFFFF5252))),
                      style: OutlinedButton.styleFrom(
                        side: const BorderSide(color: Color(0xFFFF5252)),
                        padding: const EdgeInsets.symmetric(
                            horizontal: 18, vertical: 12),
                      ),
                    )
                  else if (_isFinished) ...[
                    OutlinedButton.icon(
                      onPressed: _openOutputFolder,
                      icon: const Icon(Icons.folder_open_rounded, size: 18),
                      label: const Text('Show in Folder'),
                      style: OutlinedButton.styleFrom(
                        foregroundColor: const Color(0xFFBAC0CD),
                        side: const BorderSide(color: Color(0xFF374151)),
                        padding: const EdgeInsets.symmetric(
                            horizontal: 16, vertical: 12),
                      ),
                    ),
                    const SizedBox(width: 10),
                    ElevatedButton.icon(
                      onPressed: _openRenderedVideo,
                      icon: const Icon(Icons.play_arrow_rounded, size: 18),
                      label: const Text('Play Video'),
                      style: ElevatedButton.styleFrom(
                        backgroundColor: const Color(0xFF00E5FF),
                        foregroundColor: Colors.black,
                        padding: const EdgeInsets.symmetric(
                            horizontal: 20, vertical: 12),
                      ),
                    ),
                    const SizedBox(width: 10),
                    ElevatedButton(
                      onPressed: () => Navigator.of(context).pop(),
                      style: ElevatedButton.styleFrom(
                        backgroundColor: const Color(0xFF2979FF),
                        foregroundColor: Colors.white,
                        padding: const EdgeInsets.symmetric(
                            horizontal: 20, vertical: 12),
                      ),
                      child: const Text('Done'),
                    ),
                  ] else ...[
                    TextButton(
                      onPressed: () => Navigator.of(context).pop(),
                      style: TextButton.styleFrom(
                        foregroundColor: const Color(0xFF9EA3AE),
                        padding: const EdgeInsets.symmetric(
                            horizontal: 16, vertical: 12),
                      ),
                      child: const Text('Close'),
                    ),
                    const SizedBox(width: 10),
                    ElevatedButton.icon(
                      onPressed: _startRender,
                      icon: const Icon(Icons.play_arrow_rounded, size: 20),
                      label: const Text('Start Render'),
                      style: ElevatedButton.styleFrom(
                        backgroundColor: const Color(0xFF2979FF),
                        foregroundColor: Colors.white,
                        padding: const EdgeInsets.symmetric(
                            horizontal: 24, vertical: 14),
                        shape: RoundedRectangleBorder(
                          borderRadius: BorderRadius.circular(8),
                        ),
                        elevation: 2,
                      ),
                    ),
                  ],
                ],
              ),
            ],
          ),
        ),
      ),
    );
  }

  Widget _buildConfigView() {
    return SingleChildScrollView(
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          // Preset Selector Chips
          const Text(
            'TARGET PRESET',
            style: TextStyle(
              color: Color(0xFF00E5FF),
              fontSize: 11,
              fontWeight: FontWeight.bold,
              letterSpacing: 0.8,
            ),
          ),
          const SizedBox(height: 8),
          Wrap(
            spacing: 8,
            runSpacing: 8,
            children: [
              _buildPresetChip(
                RenderPreset.matchProject,
                'Project Native',
                '${(widget.initialMetadata ?? widget.session?.metadata)?.width ?? 1920}×${(widget.initialMetadata ?? widget.session?.metadata)?.height ?? 1080} @ ${((widget.initialMetadata ?? widget.session?.metadata)?.fps ?? 30).round()}fps',
              ),
              _buildPresetChip(
                RenderPreset.youtube1080p,
                'YouTube 1080p',
                '1920×1080 @ 60fps',
              ),
              _buildPresetChip(
                RenderPreset.youtube4k,
                '4K UHD',
                '3840×2160 @ 60fps',
              ),
              _buildPresetChip(
                RenderPreset.verticalShorts,
                'Vertical 9:16',
                '1080×1920 (Reels / Shorts)',
              ),
              _buildPresetChip(
                RenderPreset.squarePost,
                'Square 1:1',
                '1080×1080 (Social Post)',
              ),
              _buildPresetChip(
                RenderPreset.transparentWebm,
                'Transparent WebM',
                'VP9 with Alpha Channel',
              ),
            ],
          ),
          const SizedBox(height: 20),

          // Output Video Destination
          const Text(
            'OUTPUT DESTINATION',
            style: TextStyle(
              color: Color(0xFF00E5FF),
              fontSize: 11,
              fontWeight: FontWeight.bold,
              letterSpacing: 0.8,
            ),
          ),
          const SizedBox(height: 8),
          Row(
            children: [
              Expanded(
                child: TextField(
                  controller: _outputController,
                  style: const TextStyle(
                      color: Colors.white,
                      fontSize: 12,
                      fontFamily: 'monospace'),
                  decoration: InputDecoration(
                    isDense: true,
                    contentPadding: const EdgeInsets.symmetric(
                        horizontal: 12, vertical: 12),
                    filled: true,
                    fillColor: const Color(0xFF101318),
                    border: OutlineInputBorder(
                      borderRadius: BorderRadius.circular(6),
                      borderSide: const BorderSide(color: Color(0xFF2E3440)),
                    ),
                    enabledBorder: OutlineInputBorder(
                      borderRadius: BorderRadius.circular(6),
                      borderSide: const BorderSide(color: Color(0xFF2E3440)),
                    ),
                  ),
                ),
              ),
              const SizedBox(width: 8),
              OutlinedButton.icon(
                onPressed: _pickOutputFile,
                icon: const Icon(Icons.folder_open_rounded, size: 16),
                label: const Text('Browse...'),
                style: OutlinedButton.styleFrom(
                  foregroundColor: Colors.white,
                  padding: const EdgeInsets.symmetric(
                      horizontal: 14, vertical: 13),
                  side: const BorderSide(color: Color(0xFF374151)),
                  shape: RoundedRectangleBorder(
                    borderRadius: BorderRadius.circular(6),
                  ),
                ),
              ),
            ],
          ),
          const SizedBox(height: 20),

          // Technical Options Grid
          Row(
            children: [
              // Resolution
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    const Text('Resolution (W × H)',
                        style: TextStyle(
                            color: Color(0xFF9EA3AE), fontSize: 11)),
                    const SizedBox(height: 6),
                    Row(
                      children: [
                        Expanded(
                          child: _buildNumberField('Width', _width, (v) {
                            setState(() => _width = v);
                          }),
                        ),
                        const Padding(
                          padding: EdgeInsets.symmetric(horizontal: 6),
                          child: Text('×',
                              style: TextStyle(color: Color(0xFF6B7280))),
                        ),
                        Expanded(
                          child: _buildNumberField('Height', _height, (v) {
                            setState(() => _height = v);
                          }),
                        ),
                      ],
                    ),
                  ],
                ),
              ),
              const SizedBox(width: 16),
              // Frame Rate
              SizedBox(
                width: 110,
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    const Text('Frame Rate',
                        style: TextStyle(
                            color: Color(0xFF9EA3AE), fontSize: 11)),
                    const SizedBox(height: 6),
                    DropdownButtonFormField<int>(
                      value: _fps,
                      isDense: true,
                      isExpanded: true,
                      dropdownColor: const Color(0xFF1E2430),
                      style: const TextStyle(color: Colors.white, fontSize: 12),
                      decoration: _dropdownDecoration(),
                      items: const [
                        DropdownMenuItem(value: 24, child: Text('24 FPS')),
                        DropdownMenuItem(value: 30, child: Text('30 FPS')),
                        DropdownMenuItem(value: 60, child: Text('60 FPS')),
                        DropdownMenuItem(value: 120, child: Text('120 FPS')),
                      ],
                      onChanged: (v) {
                        if (v != null) setState(() => _fps = v);
                      },
                    ),
                  ],
                ),
              ),
            ],
          ),
          const SizedBox(height: 16),

          Row(
            children: [
              // Encoder Choice
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    const Text('Hardware Video Encoder',
                        style: TextStyle(
                            color: Color(0xFF9EA3AE), fontSize: 11)),
                    const SizedBox(height: 6),
                    DropdownButtonFormField<String>(
                      value: _encoder,
                      isDense: true,
                      isExpanded: true,
                      dropdownColor: const Color(0xFF1E2430),
                      style: const TextStyle(color: Colors.white, fontSize: 12),
                      decoration: _dropdownDecoration(),
                      items: const [
                        DropdownMenuItem(
                            value: 'auto',
                            child: Text('Auto-Detect Best Hardware')),
                        DropdownMenuItem(
                            value: 'nvenc',
                            child: Text('NVIDIA NVENC (GPU H.264)')),
                        DropdownMenuItem(
                            value: 'qsv',
                            child: Text('Intel QuickSync (QSV)')),
                        DropdownMenuItem(
                            value: 'amf',
                            child: Text('AMD AMF (GPU)')),
                        DropdownMenuItem(
                            value: 'cpu',
                            child: Text('Software CPU (libx264)')),
                      ],
                      onChanged: (v) {
                        if (v != null) setState(() => _encoder = v);
                      },
                    ),
                  ],
                ),
              ),
              const SizedBox(width: 16),
              // Quality CRF
              SizedBox(
                width: 140,
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    const Text('Quality (CRF)',
                        style: TextStyle(
                            color: Color(0xFF9EA3AE), fontSize: 11)),
                    const SizedBox(height: 6),
                    DropdownButtonFormField<int>(
                      value: _crf,
                      isDense: true,
                      isExpanded: true,
                      dropdownColor: const Color(0xFF1E2430),
                      style: const TextStyle(color: Colors.white, fontSize: 12),
                      decoration: _dropdownDecoration(),
                      items: const [
                        DropdownMenuItem(value: 16, child: Text('Visually Lossless (16)')),
                        DropdownMenuItem(value: 18, child: Text('High Quality (18)')),
                        DropdownMenuItem(value: 21, child: Text('Standard (21)')),
                        DropdownMenuItem(value: 26, child: Text('Fast Draft (26)')),
                      ],
                      onChanged: (v) {
                        if (v != null) setState(() => _crf = v);
                      },
                    ),
                  ],
                ),
              ),
            ],
          ),
          const SizedBox(height: 16),

          // Alpha & Audio Toggles
          Wrap(
            spacing: 20,
            runSpacing: 8,
            crossAxisAlignment: WrapCrossAlignment.center,
            children: [
              Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  Checkbox(
                    value: _alpha,
                    activeColor: const Color(0xFF2979FF),
                    onChanged: (v) {
                      setState(() {
                        _alpha = v ?? false;
                        if (_alpha) _updateOutputExtension('.webm');
                      });
                    },
                  ),
                  const Text('Transparent Alpha (WebM VP9)',
                      style: TextStyle(color: Colors.white, fontSize: 12)),
                ],
              ),
              Row(
                mainAxisSize: MainAxisSize.min,
                children: [
                  Checkbox(
                    value: _noAudio,
                    activeColor: const Color(0xFF2979FF),
                    onChanged: (v) => setState(() => _noAudio = v ?? false),
                  ),
                  const Text('Mute Audio in Export',
                      style: TextStyle(color: Colors.white, fontSize: 12)),
                ],
              ),
            ],
          ),

          if (_errorMessage != null) ...[
            const SizedBox(height: 14),
            Container(
              padding: const EdgeInsets.all(12),
              decoration: BoxDecoration(
                color: const Color(0xFFFF5252).withValues(alpha: 0.15),
                borderRadius: BorderRadius.circular(6),
                border: Border.all(
                    color: const Color(0xFFFF5252).withValues(alpha: 0.4)),
              ),
              child: Row(
                children: [
                  const Icon(Icons.error_outline_rounded,
                      color: Color(0xFFFF5252), size: 18),
                  const SizedBox(width: 8),
                  Expanded(
                    child: Text(
                      _errorMessage!,
                      style: const TextStyle(
                          color: Color(0xFFFF8A80), fontSize: 12),
                    ),
                  ),
                ],
              ),
            ),
          ],
        ],
      ),
    );
  }

  Widget _buildProgressView() {
    final prog = _progress;
    final percent = prog?.percent ?? 0.0;
    final curFrame = prog?.currentFrame ?? 0;
    final totFrames = prog?.totalFrames ?? 1;
    final fps = prog?.fps ?? 0.0;
    final eta = prog?.formattedEta ?? '--:--';
    final scene = prog?.activeScene ?? 'Preparing scene graph...';

    return Center(
      child: Container(
        padding: const EdgeInsets.symmetric(horizontal: 20, vertical: 10),
        child: Column(
          mainAxisAlignment: MainAxisAlignment.center,
          children: [
            if (_isFinished) ...[
              Container(
                width: 64,
                height: 64,
                decoration: const BoxDecoration(
                  color: Color(0xFF00E676),
                  shape: BoxShape.circle,
                ),
                child: const Icon(Icons.check_rounded,
                    color: Colors.black, size: 40),
              ),
              const SizedBox(height: 16),
              const Text(
                'Render Complete!',
                style: TextStyle(
                    color: Colors.white,
                    fontSize: 20,
                    fontWeight: FontWeight.bold),
              ),
              const SizedBox(height: 8),
              Text(
                _successMessage ?? 'Video was successfully rendered and saved.',
                textAlign: TextAlign.center,
                style: const TextStyle(color: Color(0xFF9EA3AE), fontSize: 13),
              ),
            ] else ...[
              // Live Progress Ring / Bar
              Text(
                '${percent.toStringAsFixed(1)}%',
                style: const TextStyle(
                  color: Color(0xFF00E5FF),
                  fontSize: 42,
                  fontWeight: FontWeight.w800,
                  fontFamily: 'monospace',
                ),
              ),
              const SizedBox(height: 12),
              ClipRRect(
                borderRadius: BorderRadius.circular(6),
                child: LinearProgressIndicator(
                  value: (percent / 100.0).clamp(0.0, 1.0),
                  minHeight: 10,
                  backgroundColor: const Color(0xFF101318),
                  valueColor: const AlwaysStoppedAnimation<Color>(
                      Color(0xFF2979FF)),
                ),
              ),
              const SizedBox(height: 20),
              // Stats Cards
              Row(
                mainAxisAlignment: MainAxisAlignment.spaceEvenly,
                children: [
                  _buildStatCard('FRAMES', '$curFrame / $totFrames'),
                  _buildStatCard('SPEED', '${fps.toStringAsFixed(1)} FPS'),
                  _buildStatCard('ESTIMATED TIME', eta),
                ],
              ),
              const SizedBox(height: 16),
              Container(
                padding:
                    const EdgeInsets.symmetric(horizontal: 14, vertical: 8),
                decoration: BoxDecoration(
                  color: const Color(0xFF101318),
                  borderRadius: BorderRadius.circular(6),
                  border: Border.all(color: const Color(0xFF262C3A)),
                ),
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    const SizedBox(
                      width: 12,
                      height: 12,
                      child: CircularProgressIndicator(
                        strokeWidth: 2,
                        valueColor:
                            AlwaysStoppedAnimation<Color>(Color(0xFF00E5FF)),
                      ),
                    ),
                    const SizedBox(width: 8),
                    Text(
                      'Rendering: $scene',
                      style: const TextStyle(
                          color: Color(0xFFBAC0CD), fontSize: 12),
                    ),
                  ],
                ),
              ),
            ],
            if (_errorMessage != null) ...[
              const SizedBox(height: 16),
              Text(
                _errorMessage!,
                textAlign: TextAlign.center,
                style:
                    const TextStyle(color: Color(0xFFFF5252), fontSize: 12),
              ),
            ],
          ],
        ),
      ),
    );
  }

  Widget _buildPresetChip(RenderPreset preset, String title, String subtitle) {
    final isSelected = _selectedPreset == preset;
    return InkWell(
      onTap: () => _applyPreset(preset),
      borderRadius: BorderRadius.circular(8),
      child: Container(
        padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
        decoration: BoxDecoration(
          color: isSelected
              ? const Color(0xFF2979FF).withValues(alpha: 0.2)
              : const Color(0xFF101318),
          borderRadius: BorderRadius.circular(8),
          border: Border.all(
            color: isSelected ? const Color(0xFF2979FF) : const Color(0xFF2A2E39),
            width: isSelected ? 1.5 : 1,
          ),
        ),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          mainAxisSize: MainAxisSize.min,
          children: [
            Text(
              title,
              style: TextStyle(
                color: isSelected ? const Color(0xFF00E5FF) : Colors.white,
                fontWeight: FontWeight.bold,
                fontSize: 12,
              ),
            ),
            const SizedBox(height: 2),
            Text(
              subtitle,
              style: const TextStyle(
                color: Color(0xFF9EA3AE),
                fontSize: 10,
              ),
            ),
          ],
        ),
      ),
    );
  }

  Widget _buildStatCard(String label, String value) {
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 10),
      decoration: BoxDecoration(
        color: const Color(0xFF101318),
        borderRadius: BorderRadius.circular(8),
        border: Border.all(color: const Color(0xFF2A2E39)),
      ),
      child: Column(
        children: [
          Text(label,
              style: const TextStyle(
                  color: Color(0xFF6B7280),
                  fontSize: 10,
                  fontWeight: FontWeight.bold)),
          const SizedBox(height: 4),
          Text(
            value,
            style: const TextStyle(
                color: Colors.white,
                fontSize: 14,
                fontWeight: FontWeight.bold,
                fontFamily: 'monospace'),
          ),
        ],
      ),
    );
  }

  Widget _buildNumberField(
      String label, int value, ValueChanged<int> onChanged) {
    return TextFormField(
      initialValue: value.toString(),
      keyboardType: TextInputType.number,
      style: const TextStyle(
          color: Colors.white, fontSize: 12, fontFamily: 'monospace'),
      decoration: InputDecoration(
        isDense: true,
        contentPadding:
            const EdgeInsets.symmetric(horizontal: 10, vertical: 10),
        filled: true,
        fillColor: const Color(0xFF101318),
        border: OutlineInputBorder(
          borderRadius: BorderRadius.circular(6),
          borderSide: const BorderSide(color: Color(0xFF2E3440)),
        ),
        enabledBorder: OutlineInputBorder(
          borderRadius: BorderRadius.circular(6),
          borderSide: const BorderSide(color: Color(0xFF2E3440)),
        ),
      ),
      onChanged: (text) {
        final parsed = int.tryParse(text);
        if (parsed != null && parsed > 0) onChanged(parsed);
      },
    );
  }

  InputDecoration _dropdownDecoration() {
    return InputDecoration(
      isDense: true,
      contentPadding:
          const EdgeInsets.symmetric(horizontal: 10, vertical: 8),
      filled: true,
      fillColor: const Color(0xFF101318),
      border: OutlineInputBorder(
        borderRadius: BorderRadius.circular(6),
        borderSide: const BorderSide(color: Color(0xFF2E3440)),
      ),
      enabledBorder: OutlineInputBorder(
        borderRadius: BorderRadius.circular(6),
        borderSide: const BorderSide(color: Color(0xFF2E3440)),
      ),
    );
  }
}
