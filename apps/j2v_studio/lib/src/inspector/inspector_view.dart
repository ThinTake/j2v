import 'dart:math' as math;
import 'package:flutter/material.dart';
import '../bridge/j2v_bridge.dart';

class InspectorView extends StatelessWidget {
  final ComputedNodeDetails? selectedNodeDetails;
  final ProjectMetadata? projectMetadata;
  final FrameInfo? currentFrameInfo;
  final VoidCallback onDeselect;
  final void Function(String patchJson, String description)? onApplyPatch;

  const InspectorView({
    super.key,
    required this.selectedNodeDetails,
    required this.projectMetadata,
    required this.currentFrameInfo,
    required this.onDeselect,
    this.onApplyPatch,
  });

  @override
  Widget build(BuildContext context) {
    return Container(
      color: const Color(0xFF14171D),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          // Inspector Header Bar
          Container(
            height: 40,
            padding: const EdgeInsets.symmetric(horizontal: 12),
            decoration: const BoxDecoration(
              color: Color(0xFF181C23),
              border: Border(
                bottom: BorderSide(color: Color(0xFF242934), width: 1.0),
              ),
            ),
            child: Row(
              children: [
                const Icon(Icons.tune_rounded, size: 16, color: Color(0xFF00E5FF)),
                const SizedBox(width: 8),
                const Text(
                  'INSPECTOR',
                  style: TextStyle(
                    fontSize: 12,
                    fontWeight: FontWeight.bold,
                    letterSpacing: 1.1,
                    color: Color(0xFFE0E6F0),
                  ),
                ),
                const Spacer(),
                if (selectedNodeDetails != null)
                  IconButton(
                    icon: const Icon(Icons.close_rounded, size: 16, color: Color(0xFF8F9BB3)),
                    tooltip: 'Deselect Node',
                    onPressed: onDeselect,
                    padding: EdgeInsets.zero,
                    constraints: const BoxConstraints(minWidth: 28, minHeight: 28),
                  ),
              ],
            ),
          ),

          // Body Content
          Expanded(
            child: selectedNodeDetails != null
                ? _buildNodeInspector(selectedNodeDetails!)
                : _buildProjectOverview(),
          ),
        ],
      ),
    );
  }

  Widget _buildNodeInspector(ComputedNodeDetails details) {
    final hasTypography = details.fontFamily != null ||
        details.fontSize != null ||
        details.fontWeight != null ||
        details.textColor != null ||
        matchesTextTag(details.tag);

    return ListView(
      padding: const EdgeInsets.all(12),
      children: [
        // Node Identity Card
        Container(
          padding: const EdgeInsets.all(12),
          decoration: BoxDecoration(
            color: const Color(0xFF1A1E26),
            borderRadius: BorderRadius.circular(8),
            border: Border.all(color: const Color(0xFF262C3A)),
          ),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Row(
                children: [
                  Container(
                    padding: const EdgeInsets.symmetric(horizontal: 7, vertical: 3),
                    decoration: BoxDecoration(
                      color: const Color(0xFF00E5FF).withValues(alpha: 0.18),
                      borderRadius: BorderRadius.circular(4),
                    ),
                    child: Text(
                      '<${details.tag}>',
                      style: const TextStyle(
                        fontSize: 12,
                        fontWeight: FontWeight.bold,
                        color: Color(0xFF00E5FF),
                      ),
                    ),
                  ),
                  const SizedBox(width: 8),
                  Expanded(
                    child: Text(
                      details.nodeId,
                      style: const TextStyle(
                        fontSize: 13,
                        fontWeight: FontWeight.bold,
                        color: Colors.white,
                      ),
                      overflow: TextOverflow.ellipsis,
                    ),
                  ),
                ],
              ),
              const SizedBox(height: 8),
              Row(
                children: [
                  const Icon(Icons.movie_creation_outlined, size: 13, color: Color(0xFF7E8B9F)),
                  const SizedBox(width: 5),
                  Text(
                    'Scene: ${details.sceneId}',
                    style: const TextStyle(fontSize: 11, color: Color(0xFF8F9BB3)),
                  ),
                  const Spacer(),
                  const Icon(Icons.timer_outlined, size: 13, color: Color(0xFF7E8B9F)),
                  const SizedBox(width: 5),
                  Text(
                    '${details.activeInterval[0].toStringAsFixed(2)}s ➔ ${details.activeInterval[1].toStringAsFixed(2)}s',
                    style: const TextStyle(
                      fontSize: 11,
                      fontFamily: 'monospace',
                      color: Color(0xFF00E5FF),
                    ),
                  ),
                ],
              ),
            ],
          ),
        ),

        const SizedBox(height: 12),

        // Visual CSS Box Model Concentric Diagram
        _buildSectionHeader('COMPUTED BOX MODEL'),
        _buildBoxModelDiagram(details),

        const SizedBox(height: 12),

        // Dimensions & Position
        _buildSectionHeader('COORDINATES & SIZE'),
        Container(
          padding: const EdgeInsets.all(10),
          decoration: BoxDecoration(
            color: const Color(0xFF1A1E26),
            borderRadius: BorderRadius.circular(8),
            border: Border.all(color: const Color(0xFF262C3A)),
          ),
          child: Column(
            children: [
              _buildPropRow('Position (X, Y)',
                  '${details.computedX.round()}px,  ${details.computedY.round()}px'),
              const Divider(color: Color(0xFF242A36), height: 12),
              _buildEditableNumberRow(
                'Width',
                details.computedWidth,
                10.0,
                (val) => _patchProperty(details, 'width', '${val.round()}px', 'Change width to ${val.round()}px'),
              ),
              const Divider(color: Color(0xFF242A36), height: 12),
              _buildEditableNumberRow(
                'Height',
                details.computedHeight,
                10.0,
                (val) => _patchProperty(details, 'height', '${val.round()}px', 'Change height to ${val.round()}px'),
              ),
              const Divider(color: Color(0xFF242A36), height: 12),
              _buildSliderRow(
                'Opacity',
                details.opacity ?? 1.0,
                (val) => _patchProperty(details, 'opacity', val, 'Set opacity to ${(val * 100).round()}%'),
              ),
            ],
          ),
        ),

        const SizedBox(height: 12),

        // Typography Section
        if (hasTypography) ...[
          _buildSectionHeader('TYPOGRAPHY'),
          Container(
            padding: const EdgeInsets.all(10),
            decoration: BoxDecoration(
              color: const Color(0xFF1A1E26),
              borderRadius: BorderRadius.circular(8),
              border: Border.all(color: const Color(0xFF262C3A)),
            ),
            child: Column(
              children: [
                if (details.fontFamily != null)
                  _buildPropRow('Font Family', details.fontFamily!),
                if (details.fontSize != null) ...[
                  const Divider(color: Color(0xFF242A36), height: 12),
                  _buildEditableNumberRow(
                    'Font Size',
                    details.fontSize!,
                    2.0,
                    (val) => _patchProperty(details, 'fontSize', '${val.round()}px', 'Change font size to ${val.round()}px'),
                  ),
                ],
                if (details.fontWeight != null) ...[
                  const Divider(color: Color(0xFF242A36), height: 12),
                  _buildPropRow('Font Weight', '${details.fontWeight}'),
                ],
                if (details.textColor != null) ...[
                  const Divider(color: Color(0xFF242A36), height: 12),
                  _buildColorPropRow('Text Color', details.textColor!),
                ],
              ],
            ),
          ),
          const SizedBox(height: 12),
        ],

        // Styling & Layout Section
        _buildSectionHeader('STYLING & LAYOUT'),
        Container(
          padding: const EdgeInsets.all(10),
          decoration: BoxDecoration(
            color: const Color(0xFF1A1E26),
            borderRadius: BorderRadius.circular(8),
            border: Border.all(color: const Color(0xFF262C3A)),
          ),
          child: Column(
            children: [
              if (details.background != null) ...[
                _buildPropRow('Background', details.background!),
                const Divider(color: Color(0xFF242A36), height: 12),
              ],
              _buildEditableNumberRow(
                'Border Radius',
                details.borderRadius ?? 0.0,
                2.0,
                (val) => _patchProperty(details, 'borderRadius', '${val.round()}px', 'Change border radius to ${val.round()}px'),
              ),
              if (details.display != null) ...[
                const Divider(color: Color(0xFF242A36), height: 12),
                _buildPropRow('Display', details.display!),
              ],
              if (details.flexDirection != null) ...[
                const Divider(color: Color(0xFF242A36), height: 12),
                _buildPropRow('Flex Direction', details.flexDirection!),
              ],
              if (details.justifyContent != null) ...[
                const Divider(color: Color(0xFF242A36), height: 12),
                _buildPropRow('Justify Content', details.justifyContent!),
              ],
              if (details.alignItems != null)
                _buildPropRow('Align Items', details.alignItems!),
            ],
          ),
        ),

        const SizedBox(height: 12),

        // Animation presets
        if (details.animationIn != null || details.animationOut != null) ...[
          _buildSectionHeader('ANIMATION PRESETS'),
          Container(
            padding: const EdgeInsets.all(10),
            decoration: BoxDecoration(
              color: const Color(0xFF1A1E26),
              borderRadius: BorderRadius.circular(8),
              border: Border.all(color: const Color(0xFF262C3A)),
            ),
            child: Column(
              children: [
                if (details.animationIn != null)
                  _buildPropRow('Animation In', details.animationIn!),
                if (details.animationIn != null && details.animationOut != null)
                  const Divider(color: Color(0xFF242A36), height: 12),
                if (details.animationOut != null)
                  _buildPropRow('Animation Out', details.animationOut!),
              ],
            ),
          ),
          const SizedBox(height: 12),
        ],

        // Text Content
        if (details.content != null && details.content!.isNotEmpty) ...[
          _buildSectionHeader('CONTENT'),
          Container(
            padding: const EdgeInsets.all(10),
            decoration: BoxDecoration(
              color: const Color(0xFF1A1E26),
              borderRadius: BorderRadius.circular(8),
              border: Border.all(color: const Color(0xFF262C3A)),
            ),
            child: SelectableText(
              details.content!,
              style: const TextStyle(fontSize: 12, color: Color(0xFFBAC0CD), height: 1.4),
            ),
          ),
          const SizedBox(height: 12),
        ],

        // Raw Attributes
        if (details.attrs.isNotEmpty) ...[
          _buildSectionHeader('ATTRIBUTES'),
          Container(
            padding: const EdgeInsets.all(10),
            decoration: BoxDecoration(
              color: const Color(0xFF1A1E26),
              borderRadius: BorderRadius.circular(8),
              border: Border.all(color: const Color(0xFF262C3A)),
            ),
            child: Column(
              children: details.attrs.entries.map((entry) {
                return Padding(
                  padding: const EdgeInsets.symmetric(vertical: 3),
                  child: Row(
                    children: [
                      Text(
                        entry.key,
                        style: const TextStyle(
                          fontSize: 11,
                          fontFamily: 'monospace',
                          color: Color(0xFF00E5FF),
                        ),
                      ),
                      const SizedBox(width: 8),
                      Expanded(
                        child: Text(
                          '${entry.value}',
                          style: const TextStyle(
                            fontSize: 11,
                            fontFamily: 'monospace',
                            color: Color(0xFFC5CEE0),
                          ),
                          textAlign: TextAlign.end,
                          overflow: TextOverflow.ellipsis,
                        ),
                      ),
                    ],
                  ),
                );
              }).toList(),
            ),
          ),
        ],

        const SizedBox(height: 16),

        // Actions: Delete Node
        SizedBox(
          width: double.infinity,
          height: 36,
          child: OutlinedButton.icon(
            onPressed: () => _deleteNode(details),
            icon: const Icon(Icons.delete_outline_rounded, size: 16, color: Color(0xFFFF5252)),
            label: Text(
              'Delete <${details.tag}> #${details.nodeId}',
              style: const TextStyle(fontSize: 12, color: Color(0xFFFF5252), fontWeight: FontWeight.bold),
              overflow: TextOverflow.ellipsis,
            ),
            style: OutlinedButton.styleFrom(
              side: const BorderSide(color: Color(0xFF5A2A2A)),
              backgroundColor: const Color(0xFF26181A),
              shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(6)),
            ),
          ),
        ),
        const SizedBox(height: 20),
      ],
    );
  }

  void _patchProperty(ComputedNodeDetails details, String propPath, dynamic value, String desc) {
    if (onApplyPatch == null) return;
    final pointer = details.jsonPointer.isNotEmpty
        ? details.jsonPointer
        : '/scenes/0/nodes/${details.nodeId}';
    final valJson = value is num || value is bool ? '$value' : '"$value"';
    final patch = '[{"op": "add", "path": "$pointer/style/$propPath", "value": $valJson}]';
    onApplyPatch!(patch, desc);
  }

  void _deleteNode(ComputedNodeDetails details) {
    if (onApplyPatch == null) return;
    final pointer = details.jsonPointer.isNotEmpty
        ? details.jsonPointer
        : '/scenes/0/nodes/${details.nodeId}';
    final patch = '[{"op": "remove", "path": "$pointer"}]';
    onApplyPatch!(patch, 'Delete <${details.tag}> #${details.nodeId}');
    onDeselect();
  }

  Widget _buildEditableNumberRow(
    String label,
    double currentValue,
    double step,
    void Function(double) onChanged,
  ) {
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 2),
      child: Row(
        children: [
          Text(
            label,
            style: const TextStyle(fontSize: 12, color: Color(0xFF8F9BB3)),
          ),
          const Spacer(),
          IconButton(
            icon: const Icon(Icons.remove, size: 13, color: Color(0xFF8F9BB3)),
            onPressed: () {
              final next = math.max(0.0, currentValue - step);
              onChanged(next);
            },
            padding: EdgeInsets.zero,
            constraints: const BoxConstraints(minWidth: 22, minHeight: 22),
          ),
          Container(
            padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 2),
            decoration: BoxDecoration(
              color: const Color(0xFF14171D),
              borderRadius: BorderRadius.circular(4),
              border: Border.all(color: const Color(0xFF2E3544)),
            ),
            child: Text(
              '${currentValue.round()}px',
              style: const TextStyle(
                fontSize: 11,
                fontFamily: 'monospace',
                fontWeight: FontWeight.bold,
                color: Color(0xFF00E5FF),
              ),
            ),
          ),
          IconButton(
            icon: const Icon(Icons.add, size: 13, color: Color(0xFF8F9BB3)),
            onPressed: () {
              onChanged(currentValue + step);
            },
            padding: EdgeInsets.zero,
            constraints: const BoxConstraints(minWidth: 22, minHeight: 22),
          ),
        ],
      ),
    );
  }

  Widget _buildSliderRow(
    String label,
    double currentValue,
    void Function(double) onChanged,
  ) {
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 2),
      child: Row(
        children: [
          Text(
            label,
            style: const TextStyle(fontSize: 12, color: Color(0xFF8F9BB3)),
          ),
          const SizedBox(width: 8),
          Expanded(
            child: SliderTheme(
              data: SliderThemeData(
                activeTrackColor: const Color(0xFF00E5FF),
                inactiveTrackColor: const Color(0xFF242A36),
                thumbColor: Colors.white,
                thumbShape: const RoundSliderThumbShape(enabledThumbRadius: 6),
                trackHeight: 3,
                overlayShape: SliderComponentShape.noOverlay,
              ),
              child: Slider(
                value: currentValue.clamp(0.0, 1.0),
                min: 0.0,
                max: 1.0,
                onChanged: (val) {
                  onChanged((val * 100).round() / 100.0);
                },
              ),
            ),
          ),
          const SizedBox(width: 8),
          Text(
            '${(currentValue * 100).round()}%',
            style: const TextStyle(
              fontSize: 11,
              fontFamily: 'monospace',
              fontWeight: FontWeight.bold,
              color: Color(0xFF00E5FF),
            ),
          ),
        ],
      ),
    );
  }

  Widget _buildBoxModelDiagram(ComputedNodeDetails details) {
    final m = details.margin;
    final p = details.padding;

    return Container(
      padding: const EdgeInsets.all(12),
      decoration: BoxDecoration(
        color: const Color(0xFF1A1E26),
        borderRadius: BorderRadius.circular(8),
        border: Border.all(color: const Color(0xFF262C3A)),
      ),
      child: Column(
        children: [
          // Outer Margin Box
          Container(
            padding: const EdgeInsets.all(10),
            decoration: BoxDecoration(
              color: const Color(0xFFF57C00).withValues(alpha: 0.12),
              borderRadius: BorderRadius.circular(6),
              border: Border.all(color: const Color(0xFFF57C00).withValues(alpha: 0.5)),
            ),
            child: Column(
              children: [
                _buildBoxLabel('MARGIN', '${m[0].round()}'),
                Row(
                  mainAxisAlignment: MainAxisAlignment.spaceBetween,
                  children: [
                    Text('${m[3].round()}', style: _boxNumStyle(const Color(0xFFF57C00))),
                    // Inner Padding Box
                    Expanded(
                      child: Container(
                        margin: const EdgeInsets.symmetric(horizontal: 8, vertical: 4),
                        padding: const EdgeInsets.all(8),
                        decoration: BoxDecoration(
                          color: const Color(0xFF00E676).withValues(alpha: 0.12),
                          borderRadius: BorderRadius.circular(4),
                          border: Border.all(color: const Color(0xFF00E676).withValues(alpha: 0.5)),
                        ),
                        child: Column(
                          children: [
                            _buildBoxLabel('PADDING', '${p[0].round()}'),
                            Row(
                              mainAxisAlignment: MainAxisAlignment.spaceBetween,
                              children: [
                                Text('${p[3].round()}', style: _boxNumStyle(const Color(0xFF00E676))),
                                // Center Content Dimensions
                                Container(
                                  padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 6),
                                  decoration: BoxDecoration(
                                    color: const Color(0xFF2979FF).withValues(alpha: 0.25),
                                    borderRadius: BorderRadius.circular(4),
                                    border: Border.all(color: const Color(0xFF2979FF)),
                                  ),
                                  child: Text(
                                    '${details.computedWidth.round()} × ${details.computedHeight.round()}',
                                    style: const TextStyle(
                                      fontSize: 11,
                                      fontWeight: FontWeight.bold,
                                      fontFamily: 'monospace',
                                      color: Color(0xFF00E5FF),
                                    ),
                                  ),
                                ),
                                Text('${p[1].round()}', style: _boxNumStyle(const Color(0xFF00E676))),
                              ],
                            ),
                            Text('${p[2].round()}', style: _boxNumStyle(const Color(0xFF00E676))),
                          ],
                        ),
                      ),
                    ),
                    Text('${m[1].round()}', style: _boxNumStyle(const Color(0xFFF57C00))),
                  ],
                ),
                Text('${m[2].round()}', style: _boxNumStyle(const Color(0xFFF57C00))),
              ],
            ),
          ),
        ],
      ),
    );
  }

  Widget _buildBoxLabel(String label, String topVal) {
    return Row(
      mainAxisAlignment: MainAxisAlignment.center,
      children: [
        Text(
          label,
          style: const TextStyle(fontSize: 8.5, letterSpacing: 0.8, color: Color(0xFF7E8B9F)),
        ),
        const SizedBox(width: 6),
        Text(topVal, style: _boxNumStyle(const Color(0xFFC5CEE0))),
      ],
    );
  }

  TextStyle _boxNumStyle(Color color) {
    return TextStyle(
      fontSize: 10,
      fontFamily: 'monospace',
      fontWeight: FontWeight.bold,
      color: color,
    );
  }

  Widget _buildSectionHeader(String title) {
    return Padding(
      padding: const EdgeInsets.only(bottom: 6, left: 2),
      child: Text(
        title,
        style: const TextStyle(
          fontSize: 10.5,
          fontWeight: FontWeight.bold,
          letterSpacing: 1.0,
          color: Color(0xFF7E8B9F),
        ),
      ),
    );
  }

  Widget _buildPropRow(String label, String value) {
    return Row(
      mainAxisAlignment: MainAxisAlignment.spaceBetween,
      children: [
        Text(label, style: const TextStyle(fontSize: 11.5, color: Color(0xFF8F9BB3))),
        Text(
          value,
          style: const TextStyle(
            fontSize: 11.5,
            fontWeight: FontWeight.w600,
            fontFamily: 'monospace',
            color: Colors.white,
          ),
        ),
      ],
    );
  }

  Widget _buildColorPropRow(String label, String hexColor) {
    Color? parsedColor;
    try {
      final clean = hexColor.replaceAll('#', '').trim();
      if (clean.length == 6) {
        parsedColor = Color(int.parse('FF$clean', radix: 16));
      } else if (clean.length == 8) {
        parsedColor = Color(int.parse(clean, radix: 16));
      }
    } catch (_) {}

    return Row(
      mainAxisAlignment: MainAxisAlignment.spaceBetween,
      children: [
        Text(label, style: const TextStyle(fontSize: 11.5, color: Color(0xFF8F9BB3))),
        Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            if (parsedColor != null)
              Container(
                width: 12,
                height: 12,
                margin: const EdgeInsets.only(right: 6),
                decoration: BoxDecoration(
                  color: parsedColor,
                  borderRadius: BorderRadius.circular(3),
                  border: Border.all(color: Colors.white30),
                ),
              ),
            Text(
              hexColor,
              style: const TextStyle(
                fontSize: 11.5,
                fontWeight: FontWeight.w600,
                fontFamily: 'monospace',
                color: Colors.white,
              ),
            ),
          ],
        ),
      ],
    );
  }

  Widget _buildProjectOverview() {
    final meta = projectMetadata;
    final frame = currentFrameInfo;

    return ListView(
      padding: const EdgeInsets.all(12),
      children: [
        Container(
          padding: const EdgeInsets.all(14),
          decoration: BoxDecoration(
            color: const Color(0xFF1A1E26),
            borderRadius: BorderRadius.circular(8),
            border: Border.all(color: const Color(0xFF262C3A)),
          ),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              const Row(
                children: [
                  Icon(Icons.video_camera_front_rounded, size: 16, color: Color(0xFF00E5FF)),
                  SizedBox(width: 8),
                  Text(
                    'PROJECT OVERVIEW',
                    style: TextStyle(
                      fontSize: 12,
                      fontWeight: FontWeight.bold,
                      letterSpacing: 1.0,
                      color: Colors.white,
                    ),
                  ),
                ],
              ),
              const SizedBox(height: 12),
              if (meta != null) ...[
                _buildPropRow('Resolution', '${meta.width} × ${meta.height}'),
                const Divider(color: Color(0xFF242A36), height: 12),
                _buildPropRow('Frame Rate', '${meta.fps.toInt()} FPS'),
                const Divider(color: Color(0xFF242A36), height: 12),
                _buildPropRow('Total Duration', '${meta.duration.toStringAsFixed(2)}s'),
                const Divider(color: Color(0xFF242A36), height: 12),
                _buildPropRow('Total Frames', '${meta.totalFrames}'),
                const Divider(color: Color(0xFF242A36), height: 12),
                _buildPropRow('Scene Count', '${meta.scenes.length}'),
              ] else
                const Text(
                  'No project loaded',
                  style: TextStyle(fontSize: 12, color: Color(0xFF7E8B9F)),
                ),
            ],
          ),
        ),

        const SizedBox(height: 12),

        if (frame != null) ...[
          _buildSectionHeader('CURRENT PLAYHEAD'),
          Container(
            padding: const EdgeInsets.all(12),
            decoration: BoxDecoration(
              color: const Color(0xFF1A1E26),
              borderRadius: BorderRadius.circular(8),
              border: Border.all(color: const Color(0xFF262C3A)),
            ),
            child: Column(
              children: [
                _buildPropRow('Timecode', '${frame.currentTime.toStringAsFixed(2)}s'),
                const Divider(color: Color(0xFF242A36), height: 12),
                _buildPropRow('Frame Number', '${frame.frameNumber}'),
                const Divider(color: Color(0xFF242A36), height: 12),
                _buildPropRow('Active Scene', frame.primarySceneId ?? 'None'),
                if (frame.isInTransition) ...[
                  const Divider(color: Color(0xFF242A36), height: 12),
                  _buildPropRow('Transition', 'Active'),
                ],
              ],
            ),
          ),
        ],

        const SizedBox(height: 20),
        const Center(
          child: Text(
            'Select any node in the outliner or canvas\nto inspect computed box model & styles.',
            textAlign: TextAlign.center,
            style: TextStyle(fontSize: 11, color: Color(0xFF5E6778), height: 1.4),
          ),
        ),
      ],
    );
  }

  bool matchesTextTag(String tag) {
    return const ['h1', 'h2', 'h3', 'h4', 'h5', 'h6', 'p', 'text', 'span', 'rich-code', 'code']
        .contains(tag.toLowerCase());
  }
}
