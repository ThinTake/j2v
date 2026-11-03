import 'dart:convert';
import 'dart:math' as math;
import 'package:flutter/material.dart';
import '../bridge/j2v_bridge.dart';
import 'dag_overlay_painter.dart';
import 'timeline_clip_widget.dart';
import 'timeline_snapping.dart';

class TimelineView extends StatefulWidget {
  final ProjectTimelineData? timelineData;
  final double currentTime;
  final String? selectedNodeId;
  final ValueChanged<double> onSeek;
  final ValueChanged<double>? onScrub;
  final ValueChanged<String> onSelectNode;
  final Function(String patchJson, String description)? onApplyPatch;
  final Function(String nodeIdOrPointer, double splitTime)? onSplitNode;

  const TimelineView({
    super.key,
    required this.timelineData,
    required this.currentTime,
    required this.selectedNodeId,
    required this.onSeek,
    this.onScrub,
    required this.onSelectNode,
    this.onApplyPatch,
    this.onSplitNode,
  });

  @override
  State<TimelineView> createState() => _TimelineViewState();
}

class _TimelineViewState extends State<TimelineView> {
  final ScrollController _scrollController = ScrollController();
  double _pixelsPerSecond = 80.0; // Zoom factor
  bool _snappingEnabled = true;

  // Active interaction state
  String? _hoveredNodeId;
  TimelineSnapResult? _activeSnap;
  double? _dragStartGlobal;
  double? _dragNodeOriginalStart;
  double? _dragNodeOriginalDuration;

  // Drag-to-bind DAG anchor state
  String? _dragAnchorSourceId;
  bool _dragAnchorIsEnd = false;
  Offset? _dragBindingFrom;
  Offset? _dragBindingTo;

  // Screen layout geometry for DAG lines & drop targets
  final Map<String, Rect> _nodeRects = {};
  final Map<String, Rect> _wordRects = {};

  @override
  void dispose() {
    _scrollController.dispose();
    super.dispose();
  }

  void _zoom(double factor) {
    setState(() {
      _pixelsPerSecond = (_pixelsPerSecond * factor).clamp(20.0, 400.0);
    });
  }

  void _zoomFit(double containerWidth) {
    final duration = widget.timelineData?.totalDuration ?? 1.0;
    if (duration > 0 && containerWidth > 150) {
      final available = containerWidth - 120; // minus track header width
      setState(() {
        _pixelsPerSecond = (available / duration).clamp(20.0, 400.0);
      });
    }
  }

  TimelineNodeInfo? _getSelectedNode() {
    final selectedId = widget.selectedNodeId;
    if (selectedId == null || widget.timelineData == null) return null;

    for (final s in widget.timelineData!.scenes) {
      TimelineNodeInfo? search(TimelineNodeInfo n) {
        if (n.id == selectedId) return n;
        for (final c in n.children) {
          final res = search(c);
          if (res != null) return res;
        }
        return null;
      }

      for (final n in s.nodes) {
        final res = search(n);
        if (res != null) return res;
      }
    }
    return null;
  }

  bool _canSplitAtPlayhead() {
    final selected = _getSelectedNode();
    if (selected == null) return false;
    return widget.currentTime > (selected.globalStart + 0.05) &&
        widget.currentTime < (selected.globalEnd - 0.05);
  }

  void _handleSplitAtPlayhead() {
    final selected = _getSelectedNode();
    if (selected == null) return;

    if (!_canSplitAtPlayhead()) {
      ScaffoldMessenger.of(context).showSnackBar(
        const SnackBar(
          content: Text('Playhead must be inside the selected clip to split it.'),
          duration: Duration(seconds: 2),
          behavior: SnackBarBehavior.floating,
        ),
      );
      return;
    }

    if (widget.onSplitNode != null) {
      final target = selected.jsonPointer.isNotEmpty ? selected.jsonPointer : selected.id;
      widget.onSplitNode!(target, widget.currentTime);
    }
  }

  void _seekWithScrub(double time) {
    final totalDuration = widget.timelineData?.totalDuration ?? 0.0;
    double targetTime = time.clamp(0.0, totalDuration);

    if (_snappingEnabled) {
      final snap = TimelineSnappingEngine.computeSnap(
        targetTime: targetTime,
        pixelsPerSecond: _pixelsPerSecond,
        playheadTime: widget.currentTime,
        timelineData: widget.timelineData,
      );
      if (snap.didSnap) {
        targetTime = snap.snappedTime;
      }
    }

    widget.onSeek(targetTime);
    widget.onScrub?.call(targetTime);
  }

  @override
  Widget build(BuildContext context) {
    final timeline = widget.timelineData;
    final totalDuration = timeline?.totalDuration ?? 0.0;
    final contentWidth = math.max(totalDuration * _pixelsPerSecond, 400.0);
    final canSplit = _canSplitAtPlayhead();

    return Container(
      color: const Color(0xFF14171D),
      child: Column(
        children: [
          // Timeline Controls Header Toolbar
          Container(
            height: 38,
            padding: const EdgeInsets.symmetric(horizontal: 12),
            decoration: const BoxDecoration(
              color: Color(0xFF181C23),
              border: Border(
                bottom: BorderSide(color: Color(0xFF242934), width: 1.0),
              ),
            ),
            child: Row(
              children: [
                const Icon(Icons.timeline_rounded, size: 16, color: Color(0xFF00E5FF)),
                const SizedBox(width: 8),
                const Text(
                  'TIMELINE',
                  style: TextStyle(
                    fontSize: 12,
                    fontWeight: FontWeight.bold,
                    letterSpacing: 1.1,
                    color: Color(0xFFE0E6F0),
                  ),
                ),
                const SizedBox(width: 14),

                // Current Timecode Pill
                Container(
                  padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 3),
                  decoration: BoxDecoration(
                    color: const Color(0xFF1F2430),
                    borderRadius: BorderRadius.circular(4),
                    border: Border.all(color: const Color(0xFF2D3546)),
                  ),
                  child: Text(
                    '${_formatTime(widget.currentTime)} / ${_formatTime(totalDuration)}',
                    style: const TextStyle(
                      fontFamily: 'monospace',
                      fontSize: 11.5,
                      fontWeight: FontWeight.bold,
                      color: Color(0xFF00E5FF),
                    ),
                  ),
                ),

                const SizedBox(width: 12),
                const VerticalDivider(width: 1, indent: 8, endIndent: 8, color: Color(0xFF2E3544)),
                const SizedBox(width: 12),

                // Razor / Split Tool Button
                IconButton(
                  icon: const Icon(Icons.content_cut_rounded, size: 16),
                  color: canSplit ? const Color(0xFFFFD600) : const Color(0xFF5E6778),
                  tooltip: canSplit
                      ? 'Razor Tool: Split Selected Clip at Playhead (S / Ctrl+K)'
                      : 'Split at Playhead (Select a clip intersecting playhead)',
                  padding: EdgeInsets.zero,
                  constraints: const BoxConstraints(minWidth: 28, minHeight: 28),
                  onPressed: canSplit ? _handleSplitAtPlayhead : null,
                ),

                // Magnetic Snapping Toggle
                IconButton(
                  icon: Icon(
                    _snappingEnabled ? Icons.flash_on_rounded : Icons.flash_off_rounded,
                    size: 16,
                  ),
                  color: _snappingEnabled ? const Color(0xFF00E5FF) : const Color(0xFF5E6778),
                  tooltip: _snappingEnabled ? 'Magnetic Snapping: Enabled (N)' : 'Magnetic Snapping: Disabled (N)',
                  padding: EdgeInsets.zero,
                  constraints: const BoxConstraints(minWidth: 28, minHeight: 28),
                  onPressed: () => setState(() => _snappingEnabled = !_snappingEnabled),
                ),

                const Spacer(),

                // Zoom Controls
                IconButton(
                  icon: const Icon(Icons.remove_rounded, size: 16),
                  color: const Color(0xFF8F9BB3),
                  tooltip: 'Zoom Out (-)',
                  padding: EdgeInsets.zero,
                  constraints: const BoxConstraints(minWidth: 26, minHeight: 26),
                  onPressed: () => _zoom(0.8),
                ),
                Text(
                  '${(_pixelsPerSecond / 80.0 * 100).round()}%',
                  style: const TextStyle(
                    fontFamily: 'monospace',
                    fontSize: 11,
                    color: Color(0xFF8F9BB3),
                  ),
                ),
                IconButton(
                  icon: const Icon(Icons.add_rounded, size: 16),
                  color: const Color(0xFF8F9BB3),
                  tooltip: 'Zoom In (+)',
                  padding: EdgeInsets.zero,
                  constraints: const BoxConstraints(minWidth: 26, minHeight: 26),
                  onPressed: () => _zoom(1.25),
                ),
                const SizedBox(width: 8),
                LayoutBuilder(
                  builder: (context, constraints) => OutlinedButton(
                    onPressed: () => _zoomFit(constraints.maxWidth),
                    style: OutlinedButton.styleFrom(
                      foregroundColor: const Color(0xFFBAC0CD),
                      side: const BorderSide(color: Color(0xFF2E3544)),
                      padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 4),
                      minimumSize: const Size(40, 24),
                      shape: RoundedRectangleBorder(
                        borderRadius: BorderRadius.circular(4),
                      ),
                    ),
                    child: const Text('Fit', style: TextStyle(fontSize: 10.5)),
                  ),
                ),
              ],
            ),
          ),

          // Scrollable Tracks Area
          Expanded(
            child: timeline == null || timeline.scenes.isEmpty
                ? const Center(
                    child: Text(
                      'No timeline loaded',
                      style: TextStyle(fontSize: 12, color: Color(0xFF5E6778)),
                    ),
                  )
                : LayoutBuilder(
                    builder: (context, constraints) {
                      return Row(
                        children: [
                          // Left Fixed Track Headers
                          _buildTrackHeaders(timeline),

                          // Right Scrollable Time Tracks
                          Expanded(
                            child: SingleChildScrollView(
                              controller: _scrollController,
                              scrollDirection: Axis.horizontal,
                              child: SizedBox(
                                width: contentWidth + 80,
                                child: Stack(
                                  children: [
                                    // Track lanes content
                                    Column(
                                      crossAxisAlignment: CrossAxisAlignment.stretch,
                                      children: [
                                        // 1. Time Ruler
                                        _buildTimeRuler(totalDuration, contentWidth),

                                        // 2. Scenes Track
                                        _buildScenesTrack(timeline),

                                        // 3. Audio Waveform Track
                                        _buildAudioWaveformTrack(timeline, contentWidth),

                                        // 4. Speech Narration Track
                                        _buildNarrationTrack(timeline),

                                        // 5. Visual Layer Tracks
                                        Expanded(
                                          child: SingleChildScrollView(
                                            child: _buildVisualTracks(timeline),
                                          ),
                                        ),
                                      ],
                                    ),

                                    // Dynamic DAG Topological Overlay Layer
                                    Positioned.fill(
                                      child: IgnorePointer(
                                        ignoring: _dragBindingFrom == null,
                                        child: CustomPaint(
                                          painter: DagOverlayPainter(
                                            timelineData: timeline,
                                            pixelsPerSecond: _pixelsPerSecond,
                                            selectedNodeId: widget.selectedNodeId,
                                            hoveredNodeId: _hoveredNodeId,
                                            nodeRects: _nodeRects,
                                            wordRects: _wordRects,
                                            dragBindingFrom: _dragBindingFrom,
                                            dragBindingTo: _dragBindingTo,
                                          ),
                                        ),
                                      ),
                                    ),

                                    // Magnetic Snapping Guide Line & Badge
                                    if (_activeSnap != null && _activeSnap!.didSnap)
                                      _buildSnapGuideOverlay(_activeSnap!),

                                    // Playhead Line Overlay
                                    _buildPlayhead(totalDuration),
                                  ],
                                ),
                              ),
                            ),
                          ),
                        ],
                      );
                    },
                  ),
          ),
        ],
      ),
    );
  }

  Widget _buildTrackHeaders(ProjectTimelineData timeline) {
    const headerWidth = 110.0;

    return Container(
      width: headerWidth,
      decoration: const BoxDecoration(
        color: Color(0xFF161920),
        border: Border(
          right: BorderSide(color: Color(0xFF242934), width: 1.0),
        ),
      ),
      child: Column(
        children: [
          // Ruler Spacer
          Container(
            height: 26,
            padding: const EdgeInsets.symmetric(horizontal: 8),
            alignment: Alignment.centerLeft,
            color: const Color(0xFF181C24),
            child: const Text(
              'Tracks',
              style: TextStyle(
                fontSize: 10,
                fontWeight: FontWeight.bold,
                color: Color(0xFF5E6778),
              ),
            ),
          ),

          // Scene Track Header
          _buildTrackHeaderItem('Scenes', Icons.movie_creation_rounded, const Color(0xFF2979FF), 34),

          // Audio Track Header
          _buildTrackHeaderItem('Master Audio', Icons.graphic_eq_rounded, const Color(0xFF00E5FF), 44),

          // Narration Track Header
          _buildTrackHeaderItem('Speech / Words', Icons.record_voice_over_rounded, const Color(0xFFD500F9), 36),

          // Visual Layers Header
          Expanded(
            child: Container(
              padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 8),
              alignment: Alignment.topLeft,
              child: const Row(
                children: [
                  Icon(Icons.layers_rounded, size: 13, color: Color(0xFF8F9BB3)),
                  SizedBox(width: 5),
                  Expanded(
                    child: Text(
                      'Visual Layers',
                      style: TextStyle(fontSize: 10.5, color: Color(0xFF8F9BB3)),
                      overflow: TextOverflow.ellipsis,
                    ),
                  ),
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }

  Widget _buildTrackHeaderItem(String title, IconData icon, Color color, double height) {
    return Container(
      height: height,
      padding: const EdgeInsets.symmetric(horizontal: 8),
      decoration: const BoxDecoration(
        border: Border(bottom: BorderSide(color: Color(0xFF1E222C), width: 1.0)),
      ),
      child: Row(
        children: [
          Icon(icon, size: 13, color: color),
          const SizedBox(width: 6),
          Expanded(
            child: Text(
              title,
              style: const TextStyle(
                fontSize: 10.5,
                fontWeight: FontWeight.w600,
                color: Color(0xFFC5CEE0),
              ),
              overflow: TextOverflow.ellipsis,
            ),
          ),
        ],
      ),
    );
  }

  Widget _buildTimeRuler(double totalDuration, double contentWidth) {
    return GestureDetector(
      onTapDown: (details) {
        final time = (details.localPosition.dx / _pixelsPerSecond).clamp(0.0, totalDuration);
        _seekWithScrub(time);
      },
      onHorizontalDragUpdate: (details) {
        final time = (details.localPosition.dx / _pixelsPerSecond).clamp(0.0, totalDuration);
        _seekWithScrub(time);
      },
      child: Container(
        height: 26,
        color: const Color(0xFF181C24),
        child: CustomPaint(
          size: Size(contentWidth, 26),
          painter: _TimeRulerPainter(
            totalDuration: totalDuration,
            pixelsPerSecond: _pixelsPerSecond,
          ),
        ),
      ),
    );
  }

  Widget _buildScenesTrack(ProjectTimelineData timeline) {
    return Container(
      height: 34,
      decoration: const BoxDecoration(
        color: Color(0xFF13161C),
        border: Border(bottom: BorderSide(color: Color(0xFF1E222C), width: 1.0)),
      ),
      child: Stack(
        children: timeline.scenes.map((scene) {
          final left = scene.startTime * _pixelsPerSecond;
          final width = scene.duration * _pixelsPerSecond;

          final colors = [
            const Color(0xFF2979FF),
            const Color(0xFF7C4DFF),
            const Color(0xFF00B0FF),
            const Color(0xFF00E5FF),
          ];
          final color = colors[scene.index % colors.length];

          return Positioned(
            left: left,
            top: 2,
            bottom: 2,
            width: math.max(width - 2.0, 4.0),
            child: InkWell(
              onTap: () => widget.onSeek(scene.startTime),
              child: Container(
                padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 2),
                decoration: BoxDecoration(
                  color: color.withValues(alpha: 0.22),
                  borderRadius: BorderRadius.circular(4),
                  border: Border.all(color: color.withValues(alpha: 0.6)),
                ),
                child: Row(
                  children: [
                    Icon(Icons.movie_creation_outlined, size: 11, color: color),
                    const SizedBox(width: 4),
                    Expanded(
                      child: Text(
                        scene.id,
                        style: TextStyle(
                          fontSize: 10,
                          fontWeight: FontWeight.bold,
                          color: color,
                        ),
                        overflow: TextOverflow.ellipsis,
                      ),
                    ),
                    Text(
                      '${scene.duration.toStringAsFixed(1)}s',
                      style: TextStyle(
                        fontSize: 9,
                        fontFamily: 'monospace',
                        color: color.withValues(alpha: 0.8),
                      ),
                    ),
                  ],
                ),
              ),
            ),
          );
        }).toList(),
      ),
    );
  }

  Widget _buildAudioWaveformTrack(ProjectTimelineData timeline, double contentWidth) {
    final peaks = timeline.waveform;

    return Container(
      height: 44,
      decoration: const BoxDecoration(
        color: Color(0xFF11141A),
        border: Border(bottom: BorderSide(color: Color(0xFF1E222C), width: 1.0)),
      ),
      child: peaks.isEmpty
          ? const Center(
              child: Text(
                'No audio in project',
                style: TextStyle(fontSize: 10, color: Color(0xFF485060)),
              ),
            )
          : CustomPaint(
              size: Size(contentWidth, 44),
              painter: _AudioWaveformPainter(
                peaks: peaks,
                totalDuration: timeline.totalDuration,
                pixelsPerSecond: _pixelsPerSecond,
              ),
            ),
    );
  }

  Widget _buildNarrationTrack(ProjectTimelineData timeline) {
    // Collect all words from all narration nodes
    final allWords = <_WordItem>[];
    for (final scene in timeline.scenes) {
      void collectWords(TimelineNodeInfo node) {
        if (node.words.isNotEmpty) {
          for (final w in node.words) {
            allWords.add(_WordItem(
              nodeId: node.id,
              word: w,
              globalStart: node.globalStart + w.start,
              globalEnd: node.globalStart + w.end,
            ));
          }
        }
        for (final child in node.children) {
          collectWords(child);
        }
      }

      for (final n in scene.nodes) {
        collectWords(n);
      }
    }

    return Container(
      height: 36,
      decoration: const BoxDecoration(
        color: Color(0xFF13161C),
        border: Border(bottom: BorderSide(color: Color(0xFF1E222C), width: 1.0)),
      ),
      child: allWords.isEmpty
          ? const Center(
              child: Text(
                'No narration word anchors',
                style: TextStyle(fontSize: 10, color: Color(0xFF485060)),
              ),
            )
          : Stack(
              children: allWords.map((item) {
                final left = item.globalStart * _pixelsPerSecond;
                final duration = math.max(item.globalEnd - item.globalStart, 0.08);
                final width = duration * _pixelsPerSecond;
                final isCurrent = widget.currentTime >= item.globalStart &&
                    widget.currentTime <= item.globalEnd;

                // Cache word screen rect for DAG connections (e.g. "vo:freight")
                final wordKey = '${item.nodeId}:${item.word.text.toLowerCase()}';
                _wordRects[wordKey] = Rect.fromLTWH(left, 104, width, 28); // 104 = ruler (26) + scene (34) + audio (44)

                return Positioned(
                  left: left,
                  top: 4,
                  bottom: 4,
                  width: math.max(width - 1.0, 16.0),
                  child: InkWell(
                    onTap: () => widget.onSeek(item.globalStart),
                    child: Container(
                      padding: const EdgeInsets.symmetric(horizontal: 4),
                      alignment: Alignment.center,
                      decoration: BoxDecoration(
                        color: isCurrent
                            ? const Color(0xFF00E5FF).withValues(alpha: 0.35)
                            : const Color(0xFFD500F9).withValues(alpha: 0.18),
                        borderRadius: BorderRadius.circular(3),
                        border: Border.all(
                          color: isCurrent
                              ? const Color(0xFF00E5FF)
                              : const Color(0xFFD500F9).withValues(alpha: 0.5),
                        ),
                      ),
                      child: Text(
                        item.word.text,
                        style: TextStyle(
                          fontSize: 9.5,
                          fontWeight: isCurrent ? FontWeight.bold : FontWeight.normal,
                          color: isCurrent ? Colors.white : const Color(0xFFE1BEE7),
                        ),
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                      ),
                    ),
                  ),
                );
              }).toList(),
            ),
    );
  }

  Widget _buildVisualTracks(ProjectTimelineData timeline) {
    // Flatten all visual nodes
    final layers = <TimelineNodeInfo>[];
    for (final scene in timeline.scenes) {
      void collectVisual(TimelineNodeInfo node) {
        if (!node.hasAudio) {
          layers.add(node);
        }
        for (final child in node.children) {
          collectVisual(child);
        }
      }

      for (final n in scene.nodes) {
        collectVisual(n);
      }
    }

    double currentTrackY = 140.0; // ruler(26) + scene(34) + audio(44) + speech(36)

    return Column(
      children: layers.map((node) {
        final left = node.globalStart * _pixelsPerSecond;
        final duration = math.max(node.globalEnd - node.globalStart, 0.1);
        final width = duration * _pixelsPerSecond;
        final isSelected = widget.selectedNodeId == node.id;
        final isActive =
            widget.currentTime >= node.globalStart && widget.currentTime <= node.globalEnd;

        // Record screen rect for DAG overlay
        _nodeRects[node.id] = Rect.fromLTWH(left, currentTrackY, width, 26);
        currentTrackY += 31.0; // 28 height + 3 margin

        return Container(
          height: 28,
          margin: const EdgeInsets.symmetric(vertical: 1.5),
          child: Stack(
            children: [
              Positioned(
                left: left,
                top: 1,
                bottom: 1,
                width: math.max(width, 24.0),
                child: TimelineClipWidget(
                  node: node,
                  pixelsPerSecond: _pixelsPerSecond,
                  isSelected: isSelected,
                  isActive: isActive,
                  onSelect: () => widget.onSelectNode(node.id),
                  onDragMove: (deltaSec) => _handleClipMove(node, deltaSec),
                  onDragMoveEnd: () => _commitClipMove(node),
                  onTrimLeft: (deltaSec) => _handleClipTrimLeft(node, deltaSec),
                  onTrimLeftEnd: () => _commitClipTrimLeft(node),
                  onTrimRight: (deltaSec) => _handleClipTrimRight(node, deltaSec),
                  onTrimRightEnd: () => _commitClipTrimRight(node),
                  onPinDragStart: (nodeId, isEnd, globalPos) {
                    setState(() {
                      _dragAnchorSourceId = nodeId;
                      _dragAnchorIsEnd = isEnd;
                      final local = _globalToLocal(globalPos);
                      _dragBindingFrom = local;
                      _dragBindingTo = local;
                    });
                  },
                  onPinDragUpdate: (globalPos) {
                    setState(() {
                      _dragBindingTo = _globalToLocal(globalPos);
                    });
                  },
                  onPinDragEnd: (_) => _finishPinDrag(node),
                ),
              ),
            ],
          ),
        );
      }).toList(),
    );
  }

  Offset _globalToLocal(Offset globalPos) {
    final renderBox = context.findRenderObject() as RenderBox?;
    if (renderBox != null) {
      final localInWidget = renderBox.globalToLocal(globalPos);
      final scrollOffset = _scrollController.hasClients ? _scrollController.offset : 0.0;
      return Offset(localInWidget.dx - 110.0 + scrollOffset, localInWidget.dy - 38.0);
    }
    return globalPos;
  }

  void _handleClipMove(TimelineNodeInfo node, double deltaSec) {
    _dragStartGlobal ??= node.globalStart;
    final candidateGlobal = _dragStartGlobal! + deltaSec;

    if (_snappingEnabled) {
      final snap = TimelineSnappingEngine.computeSnap(
        targetTime: candidateGlobal,
        pixelsPerSecond: _pixelsPerSecond,
        playheadTime: widget.currentTime,
        timelineData: widget.timelineData,
        ignoreNodeId: node.id,
      );
      setState(() {
        _activeSnap = snap;
      });
    }
  }

  void _commitClipMove(TimelineNodeInfo node) {
    if (widget.onApplyPatch == null || node.jsonPointer.isEmpty) {
      setState(() {
        _activeSnap = null;
        _dragStartGlobal = null;
      });
      return;
    }

    final finalGlobal = _activeSnap?.didSnap == true
        ? _activeSnap!.snappedTime
        : (_dragStartGlobal ?? node.globalStart);

    // Calculate scene-relative start
    final scene = widget.timelineData?.scenes.firstWhere(
      (s) => s.id == node.sceneId,
      orElse: () => widget.timelineData!.scenes[0],
    );
    final sceneStart = scene?.startTime ?? 0.0;
    final newSceneLocalStart = math.max(finalGlobal - sceneStart, 0.0);

    final patchJson = json.encode([
      {
        'op': 'add',
        'path': '${node.jsonPointer}/start',
        'value': '${newSceneLocalStart.toStringAsFixed(3)}s',
      }
    ]);

    setState(() {
      _activeSnap = null;
      _dragStartGlobal = null;
    });

    widget.onApplyPatch!(patchJson, 'Move ${node.id} to ${newSceneLocalStart.toStringAsFixed(2)}s');
  }

  void _handleClipTrimRight(TimelineNodeInfo node, double deltaSec) {
    _dragNodeOriginalDuration ??= (node.end - node.start);
    final candidateDuration = math.max(_dragNodeOriginalDuration! + deltaSec, 0.1);
    final candidateEnd = node.globalStart + candidateDuration;

    if (_snappingEnabled) {
      final snap = TimelineSnappingEngine.computeSnap(
        targetTime: candidateEnd,
        pixelsPerSecond: _pixelsPerSecond,
        playheadTime: widget.currentTime,
        timelineData: widget.timelineData,
        ignoreNodeId: node.id,
      );
      setState(() {
        _activeSnap = snap;
      });
    }
  }

  void _commitClipTrimRight(TimelineNodeInfo node) {
    if (widget.onApplyPatch == null || node.jsonPointer.isEmpty) {
      setState(() {
        _activeSnap = null;
        _dragNodeOriginalDuration = null;
      });
      return;
    }

    double finalDuration;
    if (_activeSnap?.didSnap == true) {
      finalDuration = math.max(_activeSnap!.snappedTime - node.globalStart, 0.1);
    } else {
      finalDuration = _dragNodeOriginalDuration ?? (node.end - node.start);
    }

    final patchJson = json.encode([
      {
        'op': 'add',
        'path': '${node.jsonPointer}/duration',
        'value': '${finalDuration.toStringAsFixed(3)}s',
      }
    ]);

    setState(() {
      _activeSnap = null;
      _dragNodeOriginalDuration = null;
    });

    widget.onApplyPatch!(patchJson, 'Trim ${node.id} duration to ${finalDuration.toStringAsFixed(2)}s');
  }

  void _handleClipTrimLeft(TimelineNodeInfo node, double deltaSec) {
    _dragNodeOriginalStart ??= node.start;
    _dragNodeOriginalDuration ??= (node.end - node.start);
    final candidateGlobalStart = node.globalStart + deltaSec;

    if (_snappingEnabled) {
      final snap = TimelineSnappingEngine.computeSnap(
        targetTime: candidateGlobalStart,
        pixelsPerSecond: _pixelsPerSecond,
        playheadTime: widget.currentTime,
        timelineData: widget.timelineData,
        ignoreNodeId: node.id,
      );
      setState(() {
        _activeSnap = snap;
      });
    }
  }

  void _commitClipTrimLeft(TimelineNodeInfo node) {
    if (widget.onApplyPatch == null || node.jsonPointer.isEmpty) {
      setState(() {
        _activeSnap = null;
        _dragNodeOriginalStart = null;
        _dragNodeOriginalDuration = null;
      });
      return;
    }

    final origStart = _dragNodeOriginalStart ?? node.start;
    final origDur = _dragNodeOriginalDuration ?? (node.end - node.start);
    final origEnd = origStart + origDur;

    double newStart;
    if (_activeSnap?.didSnap == true) {
      final scene = widget.timelineData?.scenes.firstWhere(
        (s) => s.id == node.sceneId,
        orElse: () => widget.timelineData!.scenes[0],
      );
      final sceneStart = scene?.startTime ?? 0.0;
      newStart = math.max(_activeSnap!.snappedTime - sceneStart, 0.0);
    } else {
      newStart = origStart;
    }

    final newDuration = math.max(origEnd - newStart, 0.1);

    final patchJson = json.encode([
      {
        'op': 'add',
        'path': '${node.jsonPointer}/start',
        'value': '${newStart.toStringAsFixed(3)}s',
      },
      {
        'op': 'add',
        'path': '${node.jsonPointer}/duration',
        'value': '${newDuration.toStringAsFixed(3)}s',
      }
    ]);

    setState(() {
      _activeSnap = null;
      _dragNodeOriginalStart = null;
      _dragNodeOriginalDuration = null;
    });

    widget.onApplyPatch!(patchJson, 'Trim in-point of ${node.id}');
  }

  void _finishPinDrag(TimelineNodeInfo node) {
    final dropPos = _dragBindingTo;
    final srcId = _dragAnchorSourceId;

    if (dropPos != null && srcId != null && widget.onApplyPatch != null) {
      // 1. Check if dropped over a speech word chip
      for (final entry in _wordRects.entries) {
        if (entry.value.contains(dropPos)) {
          final wordAnchor = entry.key; // e.g. "vo:freight"
          final parts = wordAnchor.split(':');
          if (parts.length >= 2) {
            final triggerExpr = '${parts[0]}@word:${parts[1]}';
            _bindDependency(node, triggerExpr);
          }
          break;
        }
      }

      // 2. Check if dropped over a sibling clip
      for (final entry in _nodeRects.entries) {
        if (entry.key != srcId && entry.value.contains(dropPos)) {
          final targetClipId = entry.key;
          final anchor = (dropPos.dx - entry.value.left) < entry.value.width * 0.5 ? 'start' : 'end';
          final triggerExpr = '$targetClipId@$anchor';
          _bindDependency(node, triggerExpr);
          break;
        }
      }
    }

    setState(() {
      _dragAnchorSourceId = null;
      _dragBindingFrom = null;
      _dragBindingTo = null;
    });
  }

  void _bindDependency(TimelineNodeInfo node, String anchorExpr) {
    if (node.jsonPointer.isEmpty || widget.onApplyPatch == null) return;

    final patchJson = json.encode([
      {
        'op': 'add',
        'path': '${node.jsonPointer}/triggerBy',
        'value': anchorExpr,
      }
    ]);

    widget.onApplyPatch!(patchJson, 'Bind ${node.id} triggerBy: $anchorExpr');
  }

  Widget _buildSnapGuideOverlay(TimelineSnapResult snap) {
    return Positioned(
      left: snap.snapX - 1.0,
      top: 0,
      bottom: 0,
      child: IgnorePointer(
        child: Column(
          children: [
            // Snap Label Pill Badge
            Container(
              padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 2),
              decoration: BoxDecoration(
                color: const Color(0xFFFFD600),
                borderRadius: BorderRadius.circular(3),
                boxShadow: const [
                  BoxShadow(color: Colors.black54, blurRadius: 4),
                ],
              ),
              child: Text(
                snap.snapLabel ?? 'Snap',
                style: const TextStyle(
                  fontSize: 9,
                  fontWeight: FontWeight.bold,
                  color: Colors.black,
                ),
              ),
            ),
            // Vertical Guideline
            Expanded(
              child: Container(
                width: 1.5,
                color: const Color(0xFFFFD600),
              ),
            ),
          ],
        ),
      ),
    );
  }

  Widget _buildPlayhead(double totalDuration) {
    final playheadX = widget.currentTime * _pixelsPerSecond;

    return Positioned(
      left: playheadX - 6.0,
      top: 0,
      bottom: 0,
      width: 12.0,
      child: IgnorePointer(
        child: Column(
          children: [
            // Scrubber Head (Red inverted triangle)
            CustomPaint(
              size: const Size(12, 10),
              painter: _PlayheadHeadPainter(),
            ),
            // Vertical playhead line
            Expanded(
              child: Container(
                width: 1.5,
                color: const Color(0xFFFF1744),
              ),
            ),
          ],
        ),
      ),
    );
  }

  String _formatTime(double seconds) {
    final m = (seconds / 60).floor();
    final s = (seconds % 60).floor();
    final ms = ((seconds % 1) * 100).floor();
    return '${m.toString().padLeft(2, '0')}:${s.toString().padLeft(2, '0')}.${ms.toString().padLeft(2, '0')}';
  }
}

class _WordItem {
  final String nodeId;
  final WordTiming word;
  final double globalStart;
  final double globalEnd;

  _WordItem({
    required this.nodeId,
    required this.word,
    required this.globalStart,
    required this.globalEnd,
  });
}

class _TimeRulerPainter extends CustomPainter {
  final double totalDuration;
  final double pixelsPerSecond;

  _TimeRulerPainter({
    required this.totalDuration,
    required this.pixelsPerSecond,
  });

  @override
  void paint(Canvas canvas, Size size) {
    final tickPaint = Paint()
      ..color = const Color(0xFF485060)
      ..strokeWidth = 1.0;
    final majorTickPaint = Paint()
      ..color = const Color(0xFF8F9BB3)
      ..strokeWidth = 1.0;

    double stepSec = 1.0;
    if (pixelsPerSecond > 180) {
      stepSec = 0.5;
    } else if (pixelsPerSecond < 40) {
      stepSec = 2.0;
    }

    final maxSec = totalDuration.ceil() + 1;
    for (double sec = 0.0; sec <= maxSec; sec += stepSec) {
      final x = sec * pixelsPerSecond;
      if (x > size.width) break;

      final isWholeSec = (sec % 1.0) == 0;
      final tickH = isWholeSec ? 12.0 : 6.0;

      canvas.drawLine(
        Offset(x, size.height - tickH),
        Offset(x, size.height),
        isWholeSec ? majorTickPaint : tickPaint,
      );

      if (isWholeSec) {
        final tp = TextPainter(
          text: TextSpan(
            text: '${sec.toInt()}s',
            style: const TextStyle(
              color: Color(0xFF8F9BB3),
              fontSize: 9,
              fontFamily: 'monospace',
            ),
          ),
          textDirection: TextDirection.ltr,
        )..layout();
        tp.paint(canvas, Offset(x + 2.0, 2.0));
      }
    }
  }

  @override
  bool shouldRepaint(covariant _TimeRulerPainter oldDelegate) =>
      oldDelegate.totalDuration != totalDuration ||
      oldDelegate.pixelsPerSecond != pixelsPerSecond;
}

class _AudioWaveformPainter extends CustomPainter {
  final List<double> peaks;
  final double totalDuration;
  final double pixelsPerSecond;

  _AudioWaveformPainter({
    required this.peaks,
    required this.totalDuration,
    required this.pixelsPerSecond,
  });

  @override
  void paint(Canvas canvas, Size size) {
    if (peaks.isEmpty) return;

    final centerY = size.height / 2;
    final barPaint = Paint()
      ..color = const Color(0xFF00E5FF).withValues(alpha: 0.85)
      ..strokeWidth = 1.5
      ..strokeCap = StrokeCap.round;

    final stepX = (totalDuration * pixelsPerSecond) / peaks.length;

    for (int i = 0; i < peaks.length; i++) {
      final x = i * stepX;
      if (x > size.width) break;

      final amp = peaks[i].clamp(0.0, 1.0);
      final barH = math.max(amp * centerY * 0.9, 1.0);

      canvas.drawLine(
        Offset(x, centerY - barH),
        Offset(x, centerY + barH),
        barPaint,
      );
    }
  }

  @override
  bool shouldRepaint(covariant _AudioWaveformPainter oldDelegate) =>
      oldDelegate.peaks != peaks ||
      oldDelegate.pixelsPerSecond != pixelsPerSecond ||
      oldDelegate.totalDuration != totalDuration;
}

class _PlayheadHeadPainter extends CustomPainter {
  @override
  void paint(Canvas canvas, Size size) {
    final paint = Paint()
      ..color = const Color(0xFFFF1744)
      ..style = PaintingStyle.fill;

    final path = Path()
      ..moveTo(0, 0)
      ..lineTo(size.width, 0)
      ..lineTo(size.width / 2, size.height)
      ..close();

    canvas.drawPath(path, paint);
  }

  @override
  bool shouldRepaint(covariant CustomPainter oldDelegate) => false;
}
