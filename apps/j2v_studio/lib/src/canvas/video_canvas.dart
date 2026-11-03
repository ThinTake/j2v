import 'dart:math' as math;
import 'dart:ui' as ui;
import 'package:desktop_drop/desktop_drop.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import '../assets/asset_palette_view.dart';
import '../bridge/j2v_bridge.dart';
import 'selection_overlay_painter.dart';
import 'snapping_engine.dart';
import 'transform_gizmo.dart';

class VideoCanvas extends StatefulWidget {
  final ui.Image? image;
  final int projectWidth;
  final int projectHeight;
  final VoidCallback onOpenProject;
  final TransformationController transformationController;
  final bool showCheckerboard;
  final NodeBoundsInfo? selectedBounds;
  final NodeBoundsInfo? hoveredBounds;
  final List<NodeBoundsInfo> allVisibleBounds;
  final void Function(double projectX, double projectY)? onTapProjectPoint;
  final void Function(double projectX, double projectY)? onHoverProjectPoint;
  final void Function(String patchJson, String description)? onTransformCommitted;
  final void Function(PaletteItemPayload payload, double px, double py)? onItemDropped;
  final void Function(List<String> filePaths, double px, double py)? onExternalFilesDropped;

  const VideoCanvas({
    super.key,
    required this.image,
    required this.projectWidth,
    required this.projectHeight,
    required this.onOpenProject,
    required this.transformationController,
    this.showCheckerboard = true,
    this.selectedBounds,
    this.hoveredBounds,
    this.allVisibleBounds = const [],
    this.onTapProjectPoint,
    this.onHoverProjectPoint,
    this.onTransformCommitted,
    this.onItemDropped,
    this.onExternalFilesDropped,
  });

  @override
  State<VideoCanvas> createState() => _VideoCanvasState();
}

class _VideoCanvasState extends State<VideoCanvas> {
  GizmoHandle _hoverHandle = GizmoHandle.none;
  GizmoHandle _activeHandle = GizmoHandle.none;
  Offset? _dragStartLocal;
  Rect? _dragStartProjectRect;
  Rect? _currentDragProjectRect;
  double? _currentRotationDeg;
  List<SnapGuideLine> _activeGuides = const [];
  bool _isDesktopDraggingOver = false;

  @override
  Widget build(BuildContext context) {
    if (widget.image == null) {
      return Center(
        child: Container(
          width: 500,
          padding: const EdgeInsets.all(40),
          decoration: BoxDecoration(
            color: const Color(0xFF1A1D21),
            borderRadius: BorderRadius.circular(16),
            border: Border.all(color: const Color(0xFF2E333D), width: 1.5),
            boxShadow: [
              BoxShadow(
                color: Colors.black.withValues(alpha: 0.4),
                blurRadius: 24,
                spreadRadius: 4,
              ),
            ],
          ),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              Container(
                width: 72,
                height: 72,
                decoration: BoxDecoration(
                  gradient: const LinearGradient(
                    colors: [Color(0xFF2979FF), Color(0xFF00E5FF)],
                    begin: Alignment.topLeft,
                    end: Alignment.bottomRight,
                  ),
                  borderRadius: BorderRadius.circular(20),
                ),
                child: const Icon(
                  Icons.movie_creation_outlined,
                  size: 38,
                  color: Colors.white,
                ),
              ),
              const SizedBox(height: 24),
              const Text(
                'J2V Video Studio',
                style: TextStyle(
                  fontSize: 22,
                  fontWeight: FontWeight.bold,
                  color: Colors.white,
                  letterSpacing: 0.5,
                ),
              ),
              const SizedBox(height: 10),
              const Text(
                'Open a J2V project JSON to preview, inspect, and arrange timeline animations.',
                textAlign: TextAlign.center,
                style: TextStyle(
                  fontSize: 14,
                  color: Color(0xFF9EA3AE),
                  height: 1.4,
                ),
              ),
              const SizedBox(height: 28),
              ElevatedButton.icon(
                onPressed: widget.onOpenProject,
                icon: const Icon(Icons.folder_open_rounded, size: 20),
                label: const Text('Open Project JSON'),
                style: ElevatedButton.styleFrom(
                  backgroundColor: const Color(0xFF2979FF),
                  foregroundColor: Colors.white,
                  padding:
                      const EdgeInsets.symmetric(horizontal: 24, vertical: 14),
                  shape: RoundedRectangleBorder(
                    borderRadius: BorderRadius.circular(10),
                  ),
                  elevation: 2,
                ),
              ),
            ],
          ),
        ),
      );
    }

    final aspectRatio = widget.projectWidth / widget.projectHeight;
    final isInteractingWithGizmo =
        _activeHandle != GizmoHandle.none || _hoverHandle != GizmoHandle.none;

    return InteractiveViewer(
      transformationController: widget.transformationController,
      boundaryMargin: const EdgeInsets.all(500.0),
      minScale: 0.05,
      maxScale: 6.0,
      panEnabled: !isInteractingWithGizmo,
      child: Center(
        child: Container(
          decoration: BoxDecoration(
            color: const Color(0xFF14171D),
            boxShadow: [
              BoxShadow(
                color: Colors.black.withValues(alpha: 0.6),
                blurRadius: 30,
                spreadRadius: 8,
              ),
            ],
            border: Border.all(color: const Color(0xFF2A2E38), width: 1),
          ),
          child: AspectRatio(
            aspectRatio: aspectRatio,
            child: ClipRect(
              child: LayoutBuilder(
                builder: (context, constraints) {
                  final scaleX = constraints.maxWidth / widget.projectWidth;
                  final scaleY = constraints.maxHeight / widget.projectHeight;

                  return DropTarget(
                    onDragEntered: (_) =>
                        setState(() => _isDesktopDraggingOver = true),
                    onDragExited: (_) =>
                        setState(() => _isDesktopDraggingOver = false),
                    onDragDone: (details) {
                      setState(() => _isDesktopDraggingOver = false);
                      if (widget.onExternalFilesDropped != null &&
                          scaleX > 0 &&
                          scaleY > 0) {
                        final local = details.localPosition;
                        final px = (local.dx / scaleX)
                            .clamp(0.0, widget.projectWidth.toDouble());
                        final py = (local.dy / scaleY)
                            .clamp(0.0, widget.projectHeight.toDouble());
                        final paths = details.files.map((f) => f.path).toList();
                        widget.onExternalFilesDropped!(paths, px, py);
                      }
                    },
                    child: DragTarget<PaletteItemPayload>(
                      onWillAcceptWithDetails: (_) => true,
                      onAcceptWithDetails: (details) {
                        if (widget.onItemDropped != null &&
                            scaleX > 0 &&
                            scaleY > 0) {
                          final renderBox =
                              context.findRenderObject() as RenderBox?;
                          if (renderBox != null) {
                            final local =
                                renderBox.globalToLocal(details.offset);
                            final px = (local.dx / scaleX)
                                .clamp(0.0, widget.projectWidth.toDouble());
                            final py = (local.dy / scaleY)
                                .clamp(0.0, widget.projectHeight.toDouble());
                            widget.onItemDropped!(details.data, px, py);
                          }
                        }
                      },
                      builder: (dragContext, candidateData, rejectedData) {
                        final isPaletteDragOver = candidateData.isNotEmpty;

                        return Stack(
                          fit: StackFit.expand,
                          children: [
                            Listener(
                              onPointerDown: (event) {
                                _handlePointerDown(
                                    event.localPosition, scaleX, scaleY);
                              },
                              child: MouseRegion(
                                cursor: TransformGizmo.cursorForHandle(
                                    _activeHandle != GizmoHandle.none
                                        ? _activeHandle
                                        : _hoverHandle),
                                onHover: (event) {
                                  _handleHover(
                                      event.localPosition, scaleX, scaleY);
                                },
                                child: GestureDetector(
                                  behavior: HitTestBehavior.opaque,
                                  onPanStart: (details) {
                                    _handlePanStart(
                                        details.localPosition, scaleX, scaleY);
                                  },
                                  onPanUpdate: (details) {
                                    _handlePanUpdate(
                                        details.localPosition, scaleX, scaleY);
                                  },
                                  onPanEnd: (details) {
                                    _handlePanEnd();
                                  },
                                  onTapUp: (details) {
                                    if (_activeHandle == GizmoHandle.none &&
                                        _hoverHandle == GizmoHandle.none) {
                                      if (widget.onTapProjectPoint != null &&
                                          constraints.maxWidth > 0 &&
                                          constraints.maxHeight > 0) {
                                        final px = details.localPosition.dx /
                                            constraints.maxWidth *
                                            widget.projectWidth;
                                        final py = details.localPosition.dy /
                                            constraints.maxHeight *
                                            widget.projectHeight;
                                        widget.onTapProjectPoint!(px, py);
                                      }
                                    }
                                  },
                                  child: Stack(
                                    fit: StackFit.expand,
                                    children: [
                                      if (widget.showCheckerboard)
                                        const CustomPaint(
                                          painter: CheckerboardPainter(
                                            squareSize: 20.0,
                                            color1: Color(0xFF14171D),
                                            color2: Color(0xFF202530),
                                          ),
                                        ),
                                      RawImage(
                                        image: widget.image,
                                        fit: BoxFit.contain,
                                        filterQuality: FilterQuality.medium,
                                      ),
                                      CustomPaint(
                                        painter: SelectionOverlayPainter(
                                          selectedBounds: widget.selectedBounds,
                                          hoveredBounds: widget.hoveredBounds,
                                          dragProjectRect:
                                              _currentDragProjectRect,
                                          dragRotationDeg: _currentRotationDeg,
                                          activeGuides: _activeGuides,
                                          projectWidth:
                                              widget.projectWidth.toDouble(),
                                          projectHeight:
                                              widget.projectHeight.toDouble(),
                                        ),
                                      ),
                                    ],
                                  ),
                                ),
                              ),
                            ),

                            // Drag-over visual feedback on canvas
                            if (isPaletteDragOver || _isDesktopDraggingOver)
                              Positioned.fill(
                                child: IgnorePointer(
                                  child: Container(
                                    decoration: BoxDecoration(
                                      border: Border.all(
                                        color: const Color(0xFF00E5FF),
                                        width: 2.5,
                                      ),
                                    ),
                                    child: Center(
                                      child: Container(
                                        padding: const EdgeInsets.symmetric(
                                            horizontal: 16, vertical: 10),
                                        decoration: BoxDecoration(
                                          color: const Color(0xFF101318)
                                              .withValues(alpha: 0.9),
                                          borderRadius:
                                              BorderRadius.circular(8),
                                          border: Border.all(
                                            color: const Color(0xFF00E5FF),
                                            width: 1,
                                          ),
                                          boxShadow: const [
                                            BoxShadow(
                                              color: Colors.black54,
                                              blurRadius: 16,
                                              offset: Offset(0, 4),
                                            ),
                                          ],
                                        ),
                                        child: Row(
                                          mainAxisSize: MainAxisSize.min,
                                          children: [
                                            const Icon(
                                              Icons.add_location_alt_rounded,
                                              color: Color(0xFF00E5FF),
                                              size: 20,
                                            ),
                                            const SizedBox(width: 8),
                                            Text(
                                              isPaletteDragOver
                                                  ? 'Drop to insert item at position'
                                                  : 'Drop files to import & insert',
                                              style: const TextStyle(
                                                color: Colors.white,
                                                fontWeight: FontWeight.bold,
                                                fontSize: 12,
                                              ),
                                            ),
                                          ],
                                        ),
                                      ),
                                    ),
                                  ),
                                ),
                              ),
                          ],
                        );
                      },
                    ),
                  );
                },
              ),
            ),
          ),
        ),
      ),
    );
  }

  void _handleHover(Offset localPos, double scaleX, double scaleY) {
    if (_activeHandle != GizmoHandle.none) return;

    if (widget.selectedBounds != null && scaleX > 0 && scaleY > 0) {
      final sRect = Rect.fromLTWH(
        widget.selectedBounds!.x * scaleX,
        widget.selectedBounds!.y * scaleY,
        math.max(widget.selectedBounds!.width * scaleX, 2.0),
        math.max(widget.selectedBounds!.height * scaleY, 2.0),
      );

      final handle = TransformGizmo.hitTest(sRect, localPos);
      if (handle != _hoverHandle) {
        setState(() {
          _hoverHandle = handle;
        });
      }
    } else if (_hoverHandle != GizmoHandle.none) {
      setState(() {
        _hoverHandle = GizmoHandle.none;
      });
    }

    if (widget.onHoverProjectPoint != null && scaleX > 0 && scaleY > 0) {
      widget.onHoverProjectPoint!(localPos.dx / scaleX, localPos.dy / scaleY);
    }
  }

  void _handlePointerDown(Offset localPos, double scaleX, double scaleY) {
    if (widget.selectedBounds == null || scaleX <= 0 || scaleY <= 0) return;

    final sRect = Rect.fromLTWH(
      widget.selectedBounds!.x * scaleX,
      widget.selectedBounds!.y * scaleY,
      math.max(widget.selectedBounds!.width * scaleX, 2.0),
      math.max(widget.selectedBounds!.height * scaleY, 2.0),
    );

    final handle = TransformGizmo.hitTest(sRect, localPos);
    if (handle != GizmoHandle.none) {
      setState(() {
        _activeHandle = handle;
        _hoverHandle = handle;
        _dragStartLocal = localPos;
        _dragStartProjectRect = Rect.fromLTWH(
          widget.selectedBounds!.x,
          widget.selectedBounds!.y,
          widget.selectedBounds!.width,
          widget.selectedBounds!.height,
        );
        _currentDragProjectRect = _dragStartProjectRect;
        _currentRotationDeg = 0.0;
        _activeGuides = const [];
      });
    }
  }

  void _handlePanStart(Offset localPos, double scaleX, double scaleY) {
    if (widget.selectedBounds == null || scaleX <= 0 || scaleY <= 0) return;

    if (_activeHandle != GizmoHandle.none && _dragStartLocal != null) {
      // Already initialized in pointer down
      return;
    }

    final sRect = Rect.fromLTWH(
      widget.selectedBounds!.x * scaleX,
      widget.selectedBounds!.y * scaleY,
      math.max(widget.selectedBounds!.width * scaleX, 2.0),
      math.max(widget.selectedBounds!.height * scaleY, 2.0),
    );

    final handle = _activeHandle != GizmoHandle.none
        ? _activeHandle
        : TransformGizmo.hitTest(sRect, localPos);

    if (handle != GizmoHandle.none) {
      setState(() {
        _activeHandle = handle;
        _dragStartLocal = localPos;
        _dragStartProjectRect = Rect.fromLTWH(
          widget.selectedBounds!.x,
          widget.selectedBounds!.y,
          widget.selectedBounds!.width,
          widget.selectedBounds!.height,
        );
        _currentDragProjectRect = _dragStartProjectRect;
        _currentRotationDeg = 0.0;
        _activeGuides = const [];
      });
    }
  }

  void _handlePanUpdate(Offset localPos, double scaleX, double scaleY) {
    if (_activeHandle == GizmoHandle.none ||
        _dragStartLocal == null ||
        _dragStartProjectRect == null ||
        scaleX <= 0 ||
        scaleY <= 0) {
      return;
    }

    final isShiftPressed = HardwareKeyboard.instance.isShiftPressed;
    final deltaProjX = (localPos.dx - _dragStartLocal!.dx) / scaleX;
    final deltaProjY = (localPos.dy - _dragStartLocal!.dy) / scaleY;

    final orig = _dragStartProjectRect!;

    if (_activeHandle == GizmoHandle.rotation) {
      // Rotation interaction
      final centerScreen = Offset(
        orig.center.dx * scaleX,
        orig.center.dy * scaleY,
      );
      final angleRad = math.atan2(
        localPos.dy - centerScreen.dy,
        localPos.dx - centerScreen.dx,
      );
      // Angle offset from -pi/2 (top)
      double deg = (angleRad + math.pi / 2.0) * 180.0 / math.pi;
      deg = (deg % 360.0 + 360.0) % 360.0;
      if (deg > 180.0) deg -= 360.0;

      if (isShiftPressed) {
        // Snap to 15 degree increments
        deg = (deg / 15.0).round() * 15.0;
      }

      setState(() {
        _currentRotationDeg = deg;
      });
      return;
    }

    if (_activeHandle == GizmoHandle.move) {
      // Translation interaction
      final rawTarget = Rect.fromLTWH(
        orig.left + deltaProjX,
        orig.top + deltaProjY,
        orig.width,
        orig.height,
      );

      final snap = SnappingEngine.computeSnap(
        targetRect: rawTarget,
        siblingBounds: widget.allVisibleBounds,
        selectedNodeId: widget.selectedBounds!.nodeId,
        projectWidth: widget.projectWidth.toDouble(),
        projectHeight: widget.projectHeight.toDouble(),
      );

      setState(() {
        _currentDragProjectRect = snap.snappedRect;
        _activeGuides = snap.activeGuides;
      });
      return;
    }

    // Resize interaction
    double newLeft = orig.left;
    double newTop = orig.top;
    double newWidth = orig.width;
    double newHeight = orig.height;

    switch (_activeHandle) {
      case GizmoHandle.e:
        newWidth = math.max(10.0, orig.width + deltaProjX);
        break;
      case GizmoHandle.w:
        final rawW = math.max(10.0, orig.width - deltaProjX);
        newLeft = orig.right - rawW;
        newWidth = rawW;
        break;
      case GizmoHandle.s:
        newHeight = math.max(10.0, orig.height + deltaProjY);
        break;
      case GizmoHandle.n:
        final rawH = math.max(10.0, orig.height - deltaProjY);
        newTop = orig.bottom - rawH;
        newHeight = rawH;
        break;
      case GizmoHandle.se:
        newWidth = math.max(10.0, orig.width + deltaProjX);
        newHeight = math.max(10.0, orig.height + deltaProjY);
        if (isShiftPressed && orig.height > 0) {
          final aspect = orig.width / orig.height;
          newHeight = newWidth / aspect;
        }
        break;
      case GizmoHandle.sw:
        final rawW = math.max(10.0, orig.width - deltaProjX);
        newLeft = orig.right - rawW;
        newWidth = rawW;
        newHeight = math.max(10.0, orig.height + deltaProjY);
        if (isShiftPressed && orig.height > 0) {
          final aspect = orig.width / orig.height;
          newHeight = newWidth / aspect;
        }
        break;
      case GizmoHandle.ne:
        newWidth = math.max(10.0, orig.width + deltaProjX);
        final rawH = math.max(10.0, orig.height - deltaProjY);
        newTop = orig.bottom - rawH;
        newHeight = rawH;
        if (isShiftPressed && orig.height > 0) {
          final aspect = orig.width / orig.height;
          newHeight = newWidth / aspect;
          newTop = orig.bottom - newHeight;
        }
        break;
      case GizmoHandle.nw:
        final rawW = math.max(10.0, orig.width - deltaProjX);
        newLeft = orig.right - rawW;
        newWidth = rawW;
        final rawH = math.max(10.0, orig.height - deltaProjY);
        newTop = orig.bottom - rawH;
        newHeight = rawH;
        if (isShiftPressed && orig.height > 0) {
          final aspect = orig.width / orig.height;
          newHeight = newWidth / aspect;
          newTop = orig.bottom - newHeight;
        }
        break;
      default:
        break;
    }

    final rawTarget = Rect.fromLTWH(newLeft, newTop, newWidth, newHeight);
    final snap = SnappingEngine.computeSnap(
      targetRect: rawTarget,
      siblingBounds: widget.allVisibleBounds,
      selectedNodeId: widget.selectedBounds!.nodeId,
      projectWidth: widget.projectWidth.toDouble(),
      projectHeight: widget.projectHeight.toDouble(),
    );

    setState(() {
      _currentDragProjectRect = snap.snappedRect;
      _activeGuides = snap.activeGuides;
    });
  }

  Offset _findParentOffset(String pointer) {
    final lastChildrenIdx = pointer.lastIndexOf('/children/');
    if (lastChildrenIdx != -1) {
      final parentPointer = pointer.substring(0, lastChildrenIdx);
      for (final b in widget.allVisibleBounds) {
        if (b.jsonPointer == parentPointer) {
          return Offset(b.x, b.y);
        }
      }
    }
    return Offset.zero;
  }

  void _handlePanEnd() {
    if (_activeHandle == GizmoHandle.none ||
        _dragStartProjectRect == null ||
        _currentDragProjectRect == null ||
        widget.selectedBounds == null) {
      _resetInteraction();
      return;
    }

    final orig = _dragStartProjectRect!;
    final cur = _currentDragProjectRect!;
    final handle = _activeHandle;
    final rotDeg = _currentRotationDeg ?? 0.0;
    final pointer = widget.selectedBounds!.jsonPointer.isNotEmpty
        ? widget.selectedBounds!.jsonPointer
        : '/scenes/0/nodes/${widget.selectedBounds!.nodeId}';

    _resetInteraction();

    if (handle == GizmoHandle.rotation) {
      if (rotDeg.abs() > 0.1 && widget.onTransformCommitted != null) {
        final patch =
            '[{"op": "add", "path": "$pointer/style/transform", "value": "rotate(${rotDeg.round()}deg)"}]';
        widget.onTransformCommitted!(
          patch,
          'Rotate ${widget.selectedBounds!.tag} #${widget.selectedBounds!.nodeId} by ${rotDeg.round()}°',
        );
      }
      return;
    }

    if (handle == GizmoHandle.move) {
      final deltaX = cur.left - orig.left;
      final deltaY = cur.top - orig.top;
      if ((deltaX.abs() > 0.5 || deltaY.abs() > 0.5) &&
          widget.onTransformCommitted != null) {
        final parentOffset = _findParentOffset(pointer);
        final targetLeft = cur.left - parentOffset.dx;
        final targetTop = cur.top - parentOffset.dy;
        final patch =
            '[{"op": "add", "path": "$pointer/style/position", "value": "absolute"}, '
            '{"op": "add", "path": "$pointer/style/left", "value": "${targetLeft.round()}px"}, '
            '{"op": "add", "path": "$pointer/style/top", "value": "${targetTop.round()}px"}, '
            '{"op": "remove", "path": "$pointer/style/right"}, '
            '{"op": "remove", "path": "$pointer/style/bottom"}]';
        widget.onTransformCommitted!(
          patch,
          'Move ${widget.selectedBounds!.tag} #${widget.selectedBounds!.nodeId} to (${cur.left.round()}, ${cur.top.round()})',
        );
      }
      return;
    }

    // Resize handles
    final deltaW = (cur.width - orig.width).abs();
    final deltaH = (cur.height - orig.height).abs();
    final deltaL = (cur.left - orig.left).abs();
    final deltaT = (cur.top - orig.top).abs();

    if ((deltaW > 0.5 || deltaH > 0.5 || deltaL > 0.5 || deltaT > 0.5) &&
        widget.onTransformCommitted != null) {
      final parentOffset = _findParentOffset(pointer);
      final ops = <String>[];
      ops.add('{"op": "add", "path": "$pointer/style/position", "value": "absolute"}');
      ops.add('{"op": "add", "path": "$pointer/style/width", "value": "${cur.width.round()}px"}');
      ops.add('{"op": "add", "path": "$pointer/style/height", "value": "${cur.height.round()}px"}');
      if (deltaL > 0.5) {
        final targetL = cur.left - parentOffset.dx;
        ops.add('{"op": "add", "path": "$pointer/style/left", "value": "${targetL.round()}px"}');
      }
      if (deltaT > 0.5) {
        final targetT = cur.top - parentOffset.dy;
        ops.add('{"op": "add", "path": "$pointer/style/top", "value": "${targetT.round()}px"}');
      }
      final patch = '[${ops.join(", ")}]';
      widget.onTransformCommitted!(
        patch,
        'Resize ${widget.selectedBounds!.tag} #${widget.selectedBounds!.nodeId} to ${cur.width.round()} × ${cur.height.round()}',
      );
    }
  }

  void _resetInteraction() {
    setState(() {
      _activeHandle = GizmoHandle.none;
      _dragStartLocal = null;
      _dragStartProjectRect = null;
      _currentDragProjectRect = null;
      _currentRotationDeg = null;
      _activeGuides = const [];
    });
  }
}

class CheckerboardPainter extends CustomPainter {
  final double squareSize;
  final Color color1;
  final Color color2;

  const CheckerboardPainter({
    required this.squareSize,
    required this.color1,
    required this.color2,
  });

  @override
  void paint(Canvas canvas, Size size) {
    final paint1 = Paint()..color = color1;
    final paint2 = Paint()..color = color2;

    final cols = (size.width / squareSize).ceil();
    final rows = (size.height / squareSize).ceil();

    for (int r = 0; r < rows; r++) {
      for (int c = 0; c < cols; c++) {
        final isEven = (r + c) % 2 == 0;
        final rect = Rect.fromLTWH(
          c * squareSize,
          r * squareSize,
          squareSize,
          squareSize,
        );
        canvas.drawRect(rect, isEven ? paint1 : paint2);
      }
    }
  }

  @override
  bool shouldRepaint(covariant CheckerboardPainter oldDelegate) {
    return oldDelegate.squareSize != squareSize ||
        oldDelegate.color1 != color1 ||
        oldDelegate.color2 != color2;
  }
}
