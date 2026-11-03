import 'package:flutter/material.dart';
import '../bridge/j2v_bridge.dart';

class OutlinerView extends StatefulWidget {
  final ProjectTimelineData? timelineData;
  final double currentTime;
  final String? selectedNodeId;
  final ValueChanged<String> onSelectNode;
  final ValueChanged<double> onSeekTo;

  const OutlinerView({
    super.key,
    required this.timelineData,
    required this.currentTime,
    required this.selectedNodeId,
    required this.onSelectNode,
    required this.onSeekTo,
  });

  @override
  State<OutlinerView> createState() => _OutlinerViewState();
}

class _OutlinerViewState extends State<OutlinerView> {
  final TextEditingController _searchController = TextEditingController();
  final Set<String> _collapsedSceneIds = {};
  String _filterQuery = '';

  @override
  void dispose() {
    _searchController.dispose();
    super.dispose();
  }

  Color _getTagColor(String tag) {
    switch (tag.toLowerCase()) {
      case 'h1':
      case 'h2':
      case 'h3':
      case 'text':
      case 'p':
      case 'span':
        return const Color(0xFF00E5FF);
      case 'image':
      case 'img':
      case 'svg':
        return const Color(0xFFFF9100);
      case 'narrator':
      case 'speech':
        return const Color(0xFF2979FF);
      case 'audio':
        return const Color(0xFFD500F9);
      case 'rich-code':
      case 'code':
        return const Color(0xFF00E676);
      case 'chart':
      case 'kpi':
        return const Color(0xFFFFD600);
      case 'container':
      case 'card':
      case 'box':
      case 'flex':
      case 'div':
      case 'grid':
        return const Color(0xFF90A4AE);
      case 'particles':
      case 'shapes':
      case 'shape':
        return const Color(0xFFFF4081);
      default:
        return const Color(0xFF7C4DFF);
    }
  }

  IconData _getTagIcon(String tag) {
    switch (tag.toLowerCase()) {
      case 'h1':
      case 'h2':
      case 'h3':
      case 'text':
      case 'p':
      case 'span':
        return Icons.text_fields_rounded;
      case 'image':
      case 'img':
      case 'svg':
        return Icons.image_rounded;
      case 'narrator':
      case 'speech':
        return Icons.record_voice_over_rounded;
      case 'audio':
        return Icons.audiotrack_rounded;
      case 'rich-code':
      case 'code':
        return Icons.code_rounded;
      case 'chart':
      case 'kpi':
        return Icons.bar_chart_rounded;
      case 'container':
      case 'card':
      case 'box':
      case 'flex':
      case 'div':
      case 'grid':
        return Icons.check_box_outline_blank_rounded;
      case 'video':
        return Icons.movie_rounded;
      case 'qrcode':
        return Icons.qr_code_rounded;
      case 'counter':
      case 'progress':
      case 'ticker':
        return Icons.timer_rounded;
      case 'table':
        return Icons.table_chart_rounded;
      default:
        return Icons.layers_rounded;
    }
  }

  bool _nodeMatchesFilter(TimelineNodeInfo node, String query) {
    if (query.isEmpty) return true;
    if (node.id.toLowerCase().contains(query) ||
        node.tag.toLowerCase().contains(query) ||
        (node.content != null && node.content!.toLowerCase().contains(query))) {
      return true;
    }
    for (final child in node.children) {
      if (_nodeMatchesFilter(child, query)) return true;
    }
    return false;
  }

  @override
  Widget build(BuildContext context) {
    final timeline = widget.timelineData;

    return Container(
      color: const Color(0xFF14171D),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          // Header Bar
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
                const Icon(Icons.account_tree_rounded, size: 16, color: Color(0xFF00E5FF)),
                const SizedBox(width: 8),
                const Text(
                  'OUTLINER',
                  style: TextStyle(
                    fontSize: 12,
                    fontWeight: FontWeight.bold,
                    letterSpacing: 1.1,
                    color: Color(0xFFE0E6F0),
                  ),
                ),
                const Spacer(),
                if (timeline != null)
                  Container(
                    padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 2),
                    decoration: BoxDecoration(
                      color: const Color(0xFF222834),
                      borderRadius: BorderRadius.circular(4),
                    ),
                    child: Text(
                      '${timeline.scenes.length} Scenes',
                      style: const TextStyle(
                        fontSize: 10.5,
                        fontFamily: 'monospace',
                        color: Color(0xFF8F9BB3),
                      ),
                    ),
                  ),
              ],
            ),
          ),

          // Search / Filter Input
          Container(
            padding: const EdgeInsets.all(8),
            decoration: const BoxDecoration(
              border: Border(
                bottom: BorderSide(color: Color(0xFF202530), width: 1.0),
              ),
            ),
            child: TextField(
              controller: _searchController,
              onChanged: (val) {
                setState(() {
                  _filterQuery = val.trim().toLowerCase();
                });
              },
              style: const TextStyle(fontSize: 12, color: Colors.white),
              decoration: InputDecoration(
                isDense: true,
                filled: true,
                fillColor: const Color(0xFF1C212A),
                hintText: 'Filter layers (tag, id, text)...',
                hintStyle: const TextStyle(fontSize: 12, color: Color(0xFF5E6778)),
                prefixIcon: const Icon(Icons.search_rounded, size: 16, color: Color(0xFF5E6778)),
                prefixIconConstraints: const BoxConstraints(minWidth: 32, minHeight: 32),
                suffixIcon: _filterQuery.isNotEmpty
                    ? IconButton(
                        icon: const Icon(Icons.clear_rounded, size: 14, color: Color(0xFF8F9BB3)),
                        onPressed: () {
                          _searchController.clear();
                          setState(() {
                            _filterQuery = '';
                          });
                        },
                      )
                    : null,
                suffixIconConstraints: const BoxConstraints(minWidth: 28, minHeight: 28),
                border: OutlineInputBorder(
                  borderRadius: BorderRadius.circular(6),
                  borderSide: const BorderSide(color: Color(0xFF2E3544)),
                ),
                enabledBorder: OutlineInputBorder(
                  borderRadius: BorderRadius.circular(6),
                  borderSide: const BorderSide(color: Color(0xFF262C3A)),
                ),
                focusedBorder: OutlineInputBorder(
                  borderRadius: BorderRadius.circular(6),
                  borderSide: const BorderSide(color: Color(0xFF00E5FF)),
                ),
                contentPadding: const EdgeInsets.symmetric(horizontal: 10, vertical: 8),
              ),
            ),
          ),

          // Tree View
          Expanded(
            child: timeline == null || timeline.scenes.isEmpty
                ? const Center(
                    child: Text(
                      'No project loaded',
                      style: TextStyle(fontSize: 12, color: Color(0xFF5E6778)),
                    ),
                  )
                : ListView.builder(
                    padding: const EdgeInsets.symmetric(vertical: 4),
                    itemCount: timeline.scenes.length,
                    itemBuilder: (context, sceneIndex) {
                      final scene = timeline.scenes[sceneIndex];
                      final isCollapsed = _collapsedSceneIds.contains(scene.id);
                      final isSceneActive = widget.currentTime >= scene.startTime &&
                          widget.currentTime < (scene.startTime + scene.duration);

                      // Filter matching nodes
                      final filteredNodes = scene.nodes
                          .where((n) => _nodeMatchesFilter(n, _filterQuery))
                          .toList();

                      if (_filterQuery.isNotEmpty && filteredNodes.isEmpty) {
                        return const SizedBox.shrink();
                      }

                      return Column(
                        crossAxisAlignment: CrossAxisAlignment.stretch,
                        children: [
                          // Scene Header Tile
                          InkWell(
                            onTap: () {
                              setState(() {
                                if (isCollapsed) {
                                  _collapsedSceneIds.remove(scene.id);
                                } else {
                                  _collapsedSceneIds.add(scene.id);
                                }
                              });
                            },
                            onDoubleTap: () => widget.onSeekTo(scene.startTime),
                            child: Container(
                              padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 6),
                              margin: const EdgeInsets.symmetric(horizontal: 4, vertical: 2),
                              decoration: BoxDecoration(
                                color: isSceneActive
                                    ? const Color(0xFF202633)
                                    : const Color(0xFF181C23),
                                borderRadius: BorderRadius.circular(6),
                                border: Border.all(
                                  color: isSceneActive
                                      ? const Color(0xFF2979FF).withValues(alpha: 0.5)
                                      : const Color(0xFF242A36),
                                ),
                              ),
                              child: Row(
                                children: [
                                  Icon(
                                    isCollapsed
                                        ? Icons.chevron_right_rounded
                                        : Icons.expand_more_rounded,
                                    size: 16,
                                    color: const Color(0xFF8F9BB3),
                                  ),
                                  const SizedBox(width: 4),
                                  Icon(
                                    Icons.movie_creation_rounded,
                                    size: 14,
                                    color: isSceneActive
                                        ? const Color(0xFF00E5FF)
                                        : const Color(0xFF7E8B9F),
                                  ),
                                  const SizedBox(width: 6),
                                  Expanded(
                                    child: Text(
                                      '${sceneIndex + 1}. ${scene.id}',
                                      style: TextStyle(
                                        fontSize: 12,
                                        fontWeight: FontWeight.w600,
                                        color: isSceneActive
                                            ? Colors.white
                                            : const Color(0xFFC5CEE0),
                                      ),
                                      overflow: TextOverflow.ellipsis,
                                    ),
                                  ),
                                  // Scene time badge
                                  Container(
                                    padding:
                                        const EdgeInsets.symmetric(horizontal: 5, vertical: 1.5),
                                    decoration: BoxDecoration(
                                      color: const Color(0xFF14171E),
                                      borderRadius: BorderRadius.circular(4),
                                    ),
                                    child: Text(
                                      '${scene.duration.toStringAsFixed(1)}s',
                                      style: const TextStyle(
                                        fontSize: 10,
                                        fontFamily: 'monospace',
                                        color: Color(0xFF8F9BB3),
                                      ),
                                    ),
                                  ),
                                ],
                              ),
                            ),
                          ),

                          // Scene Child Nodes
                          if (!isCollapsed)
                            ...filteredNodes.map((node) => _buildNodeTile(node, scene)),
                        ],
                      );
                    },
                  ),
          ),
        ],
      ),
    );
  }

  Widget _buildNodeTile(TimelineNodeInfo node, TimelineSceneInfo scene) {
    final isSelected = widget.selectedNodeId == node.id;
    final isNodeActive = widget.currentTime >= node.globalStart &&
        widget.currentTime <= node.globalEnd;
    final tagColor = _getTagColor(node.tag);
    final tagIcon = _getTagIcon(node.tag);
    final indent = (node.depth + 1) * 16.0;

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        InkWell(
          onTap: () => widget.onSelectNode(node.id),
          onDoubleTap: () => widget.onSeekTo(node.globalStart),
          child: Container(
            padding: EdgeInsets.only(left: 8 + indent, right: 8, top: 4, bottom: 4),
            margin: const EdgeInsets.symmetric(horizontal: 4, vertical: 1),
            decoration: BoxDecoration(
              color: isSelected
                  ? const Color(0xFF00E5FF).withValues(alpha: 0.15)
                  : Colors.transparent,
              borderRadius: BorderRadius.circular(4),
              border: isSelected
                  ? Border.all(color: const Color(0xFF00E5FF).withValues(alpha: 0.8), width: 1.0)
                  : null,
            ),
            child: Row(
              children: [
                // Active indicator dot
                Container(
                  width: 6,
                  height: 6,
                  decoration: BoxDecoration(
                    shape: BoxShape.circle,
                    color: isNodeActive ? const Color(0xFF00E676) : const Color(0xFF384050),
                    boxShadow: isNodeActive
                        ? [
                            BoxShadow(
                              color: const Color(0xFF00E676).withValues(alpha: 0.6),
                              blurRadius: 4,
                            ),
                          ]
                        : null,
                  ),
                ),
                const SizedBox(width: 8),

                // Tag Icon Badge
                Container(
                  padding: const EdgeInsets.all(2.5),
                  decoration: BoxDecoration(
                    color: tagColor.withValues(alpha: 0.15),
                    borderRadius: BorderRadius.circular(3),
                  ),
                  child: Icon(tagIcon, size: 12, color: tagColor),
                ),
                const SizedBox(width: 6),

                // Tag & Node ID
                Expanded(
                  child: Row(
                    children: [
                      Text(
                        node.tag,
                        style: TextStyle(
                          fontSize: 11,
                          fontWeight: FontWeight.bold,
                          color: tagColor,
                        ),
                      ),
                      const SizedBox(width: 5),
                      Expanded(
                        child: Text(
                          node.id,
                          style: TextStyle(
                            fontSize: 11,
                            color: isSelected ? Colors.white : const Color(0xFFA5B0C2),
                          ),
                          overflow: TextOverflow.ellipsis,
                        ),
                      ),
                    ],
                  ),
                ),

                // Timing Pill
                Text(
                  '${node.start.toStringAsFixed(1)}s-${node.end.toStringAsFixed(1)}s',
                  style: const TextStyle(
                    fontSize: 9.5,
                    fontFamily: 'monospace',
                    color: Color(0xFF677286),
                  ),
                ),
              ],
            ),
          ),
        ),

        // Recursive child nodes
        if (node.children.isNotEmpty)
          ...node.children.map((child) => _buildNodeTile(child, scene)),
      ],
    );
  }
}
