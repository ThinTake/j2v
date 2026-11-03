import 'dart:math' as math;
import 'package:flutter/material.dart';
import '../bridge/j2v_bridge.dart';

class TimelineClipWidget extends StatefulWidget {
  final TimelineNodeInfo node;
  final double pixelsPerSecond;
  final bool isSelected;
  final bool isActive;
  final VoidCallback onSelect;
  final ValueChanged<double> onDragMove;
  final VoidCallback onDragMoveEnd;
  final ValueChanged<double> onTrimLeft;
  final VoidCallback onTrimLeftEnd;
  final ValueChanged<double> onTrimRight;
  final VoidCallback onTrimRightEnd;
  final Function(String nodeId, bool isEnd, Offset globalPos)? onPinDragStart;
  final Function(Offset globalPos)? onPinDragUpdate;
  final Function(Offset globalPos)? onPinDragEnd;

  const TimelineClipWidget({
    super.key,
    required this.node,
    required this.pixelsPerSecond,
    required this.isSelected,
    required this.isActive,
    required this.onSelect,
    required this.onDragMove,
    required this.onDragMoveEnd,
    required this.onTrimLeft,
    required this.onTrimLeftEnd,
    required this.onTrimRight,
    required this.onTrimRightEnd,
    this.onPinDragStart,
    this.onPinDragUpdate,
    this.onPinDragEnd,
  });

  @override
  State<TimelineClipWidget> createState() => _TimelineClipWidgetState();
}

class _TimelineClipWidgetState extends State<TimelineClipWidget> {
  bool _isHovered = false;

  @override
  Widget build(BuildContext context) {
    final node = widget.node;
    final isUntil = node.untilTarget != null && node.untilTarget!.isNotEmpty;
    final hasTrigger = node.triggerBy.isNotEmpty;

    final borderColor = widget.isSelected
        ? const Color(0xFF00E5FF)
        : widget.isActive
            ? const Color(0xFF2979FF)
            : const Color(0xFF384050);

    final bgColor = widget.isSelected
        ? const Color(0xFF00E5FF).withValues(alpha: 0.28)
        : widget.isActive
            ? const Color(0xFF2979FF).withValues(alpha: 0.22)
            : const Color(0xFF242A36);

    return MouseRegion(
      onEnter: (_) => setState(() => _isHovered = true),
      onExit: (_) => setState(() => _isHovered = false),
      child: GestureDetector(
        onTap: widget.onSelect,
        onHorizontalDragUpdate: (details) {
          final dt = details.primaryDelta! / widget.pixelsPerSecond;
          widget.onDragMove(dt);
        },
        onHorizontalDragEnd: (_) => widget.onDragMoveEnd(),
        child: Container(
          decoration: BoxDecoration(
            color: bgColor,
            borderRadius: BorderRadius.circular(4),
            border: Border.all(
              color: borderColor,
              width: widget.isSelected ? 1.5 : 1.0,
            ),
          ),
          child: Stack(
            clipBehavior: Clip.none,
            children: [
              // Dynamic until: chevrons background pattern if stretchable
              if (isUntil)
                Positioned(
                  right: 0,
                  top: 0,
                  bottom: 0,
                  width: 18,
                  child: CustomPaint(
                    painter: _UntilChevronsPainter(),
                  ),
                ),

              // Content row
              ClipRect(
                child: Padding(
                  padding: const EdgeInsets.symmetric(horizontal: 8),
                  child: Row(
                    children: [
                      // Tag label
                      Text(
                        node.tag,
                        style: TextStyle(
                          fontSize: 9.5,
                          fontWeight: FontWeight.bold,
                          color: widget.isSelected
                              ? const Color(0xFF00E5FF)
                              : const Color(0xFF8F9BB3),
                        ),
                      ),
                      const SizedBox(width: 4),

                      // ID label
                      Expanded(
                        child: Text(
                          node.id,
                          style: const TextStyle(fontSize: 9.5, color: Colors.white),
                          overflow: TextOverflow.ellipsis,
                        ),
                      ),

                      // Relative trigger badge
                      if (hasTrigger) ...[
                        Flexible(
                          child: Container(
                            padding: const EdgeInsets.symmetric(horizontal: 4, vertical: 1),
                            decoration: BoxDecoration(
                              color: const Color(0xFF2979FF).withValues(alpha: 0.35),
                              borderRadius: BorderRadius.circular(3),
                            ),
                            child: Text(
                              '⚡ ${node.triggerBy.first}',
                              style: const TextStyle(
                                fontSize: 8.5,
                                fontFamily: 'monospace',
                                color: Color(0xFF82B1FF),
                              ),
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                            ),
                          ),
                        ),
                        const SizedBox(width: 4),
                      ],

                      // Duration display
                      Text(
                        '${(node.end - node.start).toStringAsFixed(1)}s',
                        style: TextStyle(
                          fontSize: 8.5,
                          fontFamily: 'monospace',
                          color: Colors.white.withValues(alpha: 0.65),
                        ),
                      ),
                    ],
                  ),
                ),
              ),

              // Left Trim Handle
              Positioned(
                left: 0,
                top: 0,
                bottom: 0,
                width: 6,
                child: MouseRegion(
                  cursor: SystemMouseCursors.resizeLeftRight,
                  child: GestureDetector(
                    behavior: HitTestBehavior.opaque,
                    onHorizontalDragUpdate: (details) {
                      final dt = details.primaryDelta! / widget.pixelsPerSecond;
                      widget.onTrimLeft(dt);
                    },
                    onHorizontalDragEnd: (_) => widget.onTrimLeftEnd(),
                    child: Container(
                      decoration: BoxDecoration(
                        color: (_isHovered || widget.isSelected)
                            ? const Color(0xFF00E5FF).withValues(alpha: 0.6)
                            : Colors.transparent,
                        borderRadius: const BorderRadius.horizontal(left: Radius.circular(3)),
                      ),
                    ),
                  ),
                ),
              ),

              // Right Trim Handle
              Positioned(
                right: 0,
                top: 0,
                bottom: 0,
                width: 6,
                child: MouseRegion(
                  cursor: SystemMouseCursors.resizeLeftRight,
                  child: GestureDetector(
                    behavior: HitTestBehavior.opaque,
                    onHorizontalDragUpdate: (details) {
                      final dt = details.primaryDelta! / widget.pixelsPerSecond;
                      widget.onTrimRight(dt);
                    },
                    onHorizontalDragEnd: (_) => widget.onTrimRightEnd(),
                    child: Container(
                      decoration: BoxDecoration(
                        color: (_isHovered || widget.isSelected)
                            ? const Color(0xFF00E5FF).withValues(alpha: 0.6)
                            : Colors.transparent,
                        borderRadius: const BorderRadius.horizontal(right: Radius.circular(3)),
                      ),
                    ),
                  ),
                ),
              ),

              // Left Anchor Pin (●) (Start Anchor Pin)
              if (_isHovered || widget.isSelected)
                Positioned(
                  left: -5,
                  top: 0,
                  bottom: 0,
                  child: Center(
                    child: MouseRegion(
                      cursor: SystemMouseCursors.precise,
                      child: GestureDetector(
                        onPanStart: (details) {
                          widget.onPinDragStart?.call(node.id, false, details.globalPosition);
                        },
                        onPanUpdate: (details) {
                          widget.onPinDragUpdate?.call(details.globalPosition);
                        },
                        onPanEnd: (details) {
                          widget.onPinDragEnd?.call(Offset.zero);
                        },
                        child: Container(
                          width: 10,
                          height: 10,
                          decoration: BoxDecoration(
                            color: const Color(0xFF00E5FF),
                            shape: BoxShape.circle,
                            border: Border.all(color: Colors.white, width: 1.5),
                            boxShadow: [
                              BoxShadow(
                                color: const Color(0xFF00E5FF).withValues(alpha: 0.8),
                                blurRadius: 4,
                              ),
                            ],
                          ),
                        ),
                      ),
                    ),
                  ),
                ),

              // Right Anchor Pin (●) (End Anchor Pin)
              if (_isHovered || widget.isSelected)
                Positioned(
                  right: -5,
                  top: 0,
                  bottom: 0,
                  child: Center(
                    child: MouseRegion(
                      cursor: SystemMouseCursors.precise,
                      child: GestureDetector(
                        onPanStart: (details) {
                          widget.onPinDragStart?.call(node.id, true, details.globalPosition);
                        },
                        onPanUpdate: (details) {
                          widget.onPinDragUpdate?.call(details.globalPosition);
                        },
                        onPanEnd: (details) {
                          widget.onPinDragEnd?.call(Offset.zero);
                        },
                        child: Container(
                          width: 10,
                          height: 10,
                          decoration: BoxDecoration(
                            color: const Color(0xFF2979FF),
                            shape: BoxShape.circle,
                            border: Border.all(color: Colors.white, width: 1.5),
                            boxShadow: [
                              BoxShadow(
                                color: const Color(0xFF2979FF).withValues(alpha: 0.8),
                                blurRadius: 4,
                              ),
                            ],
                          ),
                        ),
                      ),
                    ),
                  ),
                ),
            ],
          ),
        ),
      ),
    );
  }
}

class _UntilChevronsPainter extends CustomPainter {
  @override
  void paint(Canvas canvas, Size size) {
    final paint = Paint()
      ..color = const Color(0xFFFFD600).withValues(alpha: 0.7)
      ..strokeWidth = 1.5
      ..style = PaintingStyle.stroke;

    final centerY = size.height / 2;
    for (double x = 4; x < size.width; x += 6) {
      canvas.drawLine(Offset(x, 4), Offset(x + 3, centerY), paint);
      canvas.drawLine(Offset(x + 3, centerY), Offset(x, size.height - 4), paint);
    }
  }

  @override
  bool shouldRepaint(covariant CustomPainter oldDelegate) => false;
}
