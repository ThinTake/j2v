import 'dart:io';
import 'package:desktop_drop/desktop_drop.dart';
import 'package:file_picker/file_picker.dart';
import 'package:flutter/material.dart';
import '../bridge/j2v_bridge.dart';

enum AssetPaletteTab {
  assets,
  components,
  templates,
}

/// Drag-and-drop payload format used when dragging items from the palette
/// onto the interactive video canvas.
class PaletteItemPayload {
  final String kind; // 'asset', 'component', 'template'
  final String tag;
  final String? name;
  final String? relativePath;
  final String? assetType;
  final Map<String, dynamic> defaultAttrs;
  final Map<String, dynamic> defaultStyle;
  final String? defaultContent;

  const PaletteItemPayload({
    required this.kind,
    required this.tag,
    this.name,
    this.relativePath,
    this.assetType,
    this.defaultAttrs = const {},
    this.defaultStyle = const {},
    this.defaultContent,
  });

  Map<String, dynamic> toJson() => {
        'kind': kind,
        'tag': tag,
        if (name != null) 'name': name,
        if (relativePath != null) 'relativePath': relativePath,
        if (assetType != null) 'assetType': assetType,
        'defaultAttrs': defaultAttrs,
        'defaultStyle': defaultStyle,
        if (defaultContent != null) 'defaultContent': defaultContent,
      };

  factory PaletteItemPayload.fromJson(Map<String, dynamic> json) =>
      PaletteItemPayload(
        kind: json['kind'] as String? ?? 'component',
        tag: json['tag'] as String? ?? 'div',
        name: json['name'] as String?,
        relativePath: json['relativePath'] as String?,
        assetType: json['assetType'] as String?,
        defaultAttrs:
            (json['defaultAttrs'] as Map?)?.cast<String, dynamic>() ?? const {},
        defaultStyle:
            (json['defaultStyle'] as Map?)?.cast<String, dynamic>() ?? const {},
        defaultContent: json['defaultContent'] as String?,
      );
}

/// Built-in component specification for J2V rich primitives
class BuiltInComponentSpec {
  final String tag;
  final String name;
  final String category;
  final String description;
  final IconData icon;
  final Color iconColor;
  final Map<String, dynamic> defaultAttrs;
  final Map<String, dynamic> defaultStyle;
  final String? defaultContent;

  const BuiltInComponentSpec({
    required this.tag,
    required this.name,
    required this.category,
    required this.description,
    required this.icon,
    required this.iconColor,
    this.defaultAttrs = const {},
    this.defaultStyle = const {},
    this.defaultContent,
  });
}

const List<BuiltInComponentSpec> kBuiltInComponents = [
  // --- Visual & UI ---
  BuiltInComponentSpec(
    tag: 'text',
    name: 'Heading / Text',
    category: 'Visual & UI',
    description: 'Crisp vector typography with font, weight, and color styles',
    icon: Icons.title_rounded,
    iconColor: Color(0xFF00E5FF),
    defaultContent: 'Heading Title',
    defaultStyle: {
      'fontSize': '48px',
      'fontWeight': 'bold',
      'color': '#FFFFFF',
    },
  ),
  BuiltInComponentSpec(
    tag: 'div',
    name: 'Container (Div)',
    category: 'Visual & UI',
    description: 'Generic layout container for flex or absolute positioning',
    icon: Icons.check_box_outline_blank_rounded,
    iconColor: Color(0xFF90CAF9),
    defaultStyle: {
      'width': '400px',
      'height': '300px',
      'backgroundColor': 'rgba(255, 255, 255, 0.05)',
      'borderRadius': '8px',
      'padding': '16px',
    },
  ),
  BuiltInComponentSpec(
    tag: 'image',
    name: 'Image Box',
    category: 'Visual & UI',
    description: 'Raster or vector image display node',
    icon: Icons.image_rounded,
    iconColor: Color(0xFF26A69A),
    defaultAttrs: {
      'src': 'assets/image.png',
      'fit': 'cover',
    },
    defaultStyle: {
      'width': '320px',
      'height': '240px',
      'borderRadius': '8px',
    },
  ),
  BuiltInComponentSpec(
    tag: 'card',
    name: 'Card Container',
    category: 'Visual & UI',
    description: 'Glassmorphism or solid styled background container',
    icon: Icons.dashboard_customize_rounded,
    iconColor: Color(0xFF7C4DFF),
    defaultStyle: {
      'width': '480px',
      'height': '280px',
      'backgroundColor': 'rgba(28, 33, 44, 0.85)',
      'borderRadius': '16px',
      'padding': '24px',
      'border': '1px solid rgba(255, 255, 255, 0.12)',
    },
  ),
  BuiltInComponentSpec(
    tag: 'callout',
    name: 'Annotation Callout',
    category: 'Visual & UI',
    description: 'Stylized annotation box with auto-calculated border geometry',
    icon: Icons.chat_bubble_outline_rounded,
    iconColor: Color(0xFFFFB300),
    defaultAttrs: {
      'type': 'info',
    },
    defaultContent: 'Key takeaway or highlight note',
    defaultStyle: {
      'width': '400px',
      'height': '140px',
      'backgroundColor': 'rgba(245, 158, 11, 0.15)',
      'borderLeft': '4px solid #F59E0B',
      'borderRadius': '8px',
      'padding': '16px',
      'fontSize': '20px',
      'color': '#FFFFFF',
    },
  ),
  BuiltInComponentSpec(
    tag: 'compare',
    name: 'Split Compare',
    category: 'Visual & UI',
    description: 'Interactive before/after split slider view comparing images',
    icon: Icons.compare_rounded,
    iconColor: Color(0xFF00E676),
    defaultStyle: {
      'width': '640px',
      'height': '360px',
      'borderRadius': '12px',
    },
  ),

  // --- Data & Charts ---
  BuiltInComponentSpec(
    tag: 'chart',
    name: 'Data Visualizer',
    category: 'Data & Charts',
    description: 'Dynamic bar, line, donut, and pie charts with animated series',
    icon: Icons.bar_chart_rounded,
    iconColor: Color(0xFF2979FF),
    defaultAttrs: {
      'type': 'bar',
      'data': [
        {'label': 'Q1', 'value': 45},
        {'label': 'Q2', 'value': 78},
        {'label': 'Q3', 'value': 62},
        {'label': 'Q4', 'value': 95},
      ],
      'theme': 'neon',
    },
    defaultStyle: {
      'width': '520px',
      'height': '320px',
      'backgroundColor': 'rgba(20, 24, 33, 0.9)',
      'borderRadius': '16px',
      'padding': '20px',
    },
  ),
  BuiltInComponentSpec(
    tag: 'counter',
    name: 'Animated Counter',
    category: 'Data & Charts',
    description: 'Numeric metric counting up or down with easing and prefixes',
    icon: Icons.pin_outlined,
    iconColor: Color(0xFFFF4081),
    defaultAttrs: {
      'from': 0,
      'to': 12500,
      'prefix': '\$',
      'duration': '2s',
    },
    defaultStyle: {
      'fontSize': '64px',
      'fontWeight': '800',
      'color': '#00E5FF',
    },
  ),
  BuiltInComponentSpec(
    tag: 'progress',
    name: 'Progress Indicator',
    category: 'Data & Charts',
    description: 'Animated linear bar or circular ring with percentage binding',
    icon: Icons.donut_large_rounded,
    iconColor: Color(0xFF64FFDA),
    defaultAttrs: {
      'value': 0.85,
      'showLabel': true,
    },
    defaultStyle: {
      'width': '420px',
      'height': '24px',
      'borderRadius': '12px',
      'backgroundColor': 'rgba(255, 255, 255, 0.1)',
    },
  ),
  BuiltInComponentSpec(
    tag: 'qrcode',
    name: 'Brand QR Code',
    category: 'Data & Charts',
    description: 'ISO/IEC 18004 QR code matrix with custom colors and logo slot',
    icon: Icons.qr_code_2_rounded,
    iconColor: Colors.white,
    defaultAttrs: {
      'value': 'https://github.com/j2v-engine',
      'errorCorrection': 'H',
    },
    defaultStyle: {
      'width': '220px',
      'height': '220px',
      'backgroundColor': '#FFFFFF',
      'padding': '12px',
      'borderRadius': '12px',
    },
  ),

  // --- Developer & Code ---
  BuiltInComponentSpec(
    tag: 'rich-code',
    name: 'Syntax Code Snippet',
    category: 'Developer & Code',
    description: 'Syntax-highlighted code block with line highlights and theme',
    icon: Icons.code_rounded,
    iconColor: Color(0xFF40C4FF),
    defaultAttrs: {
      'language': 'rust',
      'code': 'fn main() {\n    let engine = J2v::new();\n    println!("Rendering 60 FPS!");\n}',
      'theme': 'dracula',
      'showLineNumbers': true,
    },
    defaultStyle: {
      'width': '580px',
      'height': '260px',
      'backgroundColor': '#1E1E2E',
      'borderRadius': '14px',
      'padding': '18px',
      'fontSize': '18px',
    },
  ),
  BuiltInComponentSpec(
    tag: 'terminal',
    name: 'Terminal Cast',
    category: 'Developer & Code',
    description: 'Animated CLI window with command typing and colored output',
    icon: Icons.terminal_rounded,
    iconColor: Color(0xFF69F0AE),
    defaultAttrs: {
      'command': 'cargo run --release',
      'output': 'Compiling j2v v0.1.0\nFinished release [optimized] in 2.3s\nRendered video in 1.4s (85 FPS)',
      'prompt': '\$ ',
    },
    defaultStyle: {
      'width': '600px',
      'height': '300px',
      'backgroundColor': '#13161C',
      'borderRadius': '12px',
      'border': '1px solid #2B303C',
      'padding': '16px',
    },
  ),
];

class AssetPaletteView extends StatefulWidget {
  final J2vSession? session;
  final void Function(PaletteItemPayload payload, double? px, double? py)
      onInsertItem;
  final VoidCallback onRefresh;

  const AssetPaletteView({
    super.key,
    required this.session,
    required this.onInsertItem,
    required this.onRefresh,
  });

  @override
  State<AssetPaletteView> createState() => _AssetPaletteViewState();
}

class _AssetPaletteViewState extends State<AssetPaletteView> {
  AssetPaletteTab _currentTab = AssetPaletteTab.assets;
  String _searchQuery = '';
  String _assetFilter = 'all'; // all, image, audio, video, font
  bool _isDraggingOver = false;
  List<ProjectAssetInfo> _assets = [];
  List<ProjectTemplateInfo> _templates = [];
  bool _isLoading = false;

  @override
  void initState() {
    super.initState();
    _loadData();
  }

  @override
  void didUpdateWidget(covariant AssetPaletteView oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.session != widget.session) {
      _loadData();
    }
  }

  void _loadData() {
    final session = widget.session;
    if (session == null) {
      setState(() {
        _assets = [];
        _templates = [];
      });
      return;
    }

    try {
      final assets = session.getProjectAssets();
      final templates = session.getProjectTemplates();
      setState(() {
        _assets = assets;
        _templates = templates;
      });
    } catch (e) {
      debugPrint('[AssetPaletteView] Error loading assets: $e');
    }
  }

  Future<void> _handleImportAsset() async {
    final session = widget.session;
    if (session == null) return;

    final result = await FilePicker.platform.pickFiles(
      dialogTitle: 'Import Media Asset into Project',
      type: FileType.custom,
      allowedExtensions: [
        'png', 'jpg', 'jpeg', 'webp', 'gif', 'svg',
        'mp3', 'wav', 'aac', 'ogg', 'flac',
        'mp4', 'webm', 'mov',
        'ttf', 'otf', 'woff', 'woff2',
      ],
    );

    if (result != null && result.files.isNotEmpty) {
      final path = result.files.single.path;
      if (path != null) {
        _importFile(path);
      }
    }
  }

  void _importFile(String filePath) {
    final session = widget.session;
    if (session == null) return;

    try {
      final info = session.importAsset(filePath);
      _loadData();
      widget.onRefresh();

      if (mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(
            content: Text('Imported ${info.name} (${info.relativePath})'),
            backgroundColor: const Color(0xFF2979FF),
            duration: const Duration(seconds: 3),
          ),
        );
      }
    } catch (e) {
      if (mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(
            content: Text('Import failed: $e'),
            backgroundColor: Colors.redAccent,
          ),
        );
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    return Container(
      color: const Color(0xFF161920),
      child: Column(
        children: [
          // Header & Tab Buttons
          _buildHeader(),

          // Search & Filter Sub-Bar
          _buildSearchBar(),

          // Main Tab Content
          Expanded(
            child: DropTarget(
              onDragEntered: (details) => setState(() => _isDraggingOver = true),
              onDragExited: (details) => setState(() => _isDraggingOver = false),
              onDragDone: (details) {
                setState(() => _isDraggingOver = false);
                for (final file in details.files) {
                  _importFile(file.path);
                }
              },
              child: Stack(
                children: [
                  IndexedStack(
                    index: _currentTab.index,
                    children: [
                      _buildAssetsView(),
                      _buildComponentsView(),
                      _buildTemplatesView(),
                    ],
                  ),

                  // OS Drag-over Highlight Backdrop
                  if (_isDraggingOver)
                    Container(
                      color: const Color(0xFF2979FF).withValues(alpha: 0.25),
                      child: Center(
                        child: Container(
                          padding: const EdgeInsets.symmetric(
                              horizontal: 24, vertical: 16),
                          decoration: BoxDecoration(
                            color: const Color(0xFF1E2430),
                            borderRadius: BorderRadius.circular(12),
                            border: Border.all(
                                color: const Color(0xFF2979FF), width: 2),
                          ),
                          child: const Row(
                            mainAxisSize: MainAxisSize.min,
                            children: [
                              Icon(Icons.file_upload_outlined,
                                  color: Color(0xFF00E5FF), size: 28),
                              SizedBox(width: 12),
                              Text(
                                'Drop files to import into project assets',
                                style: TextStyle(
                                  color: Colors.white,
                                  fontWeight: FontWeight.bold,
                                  fontSize: 14,
                                ),
                              ),
                            ],
                          ),
                        ),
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

  Widget _buildHeader() {
    return Container(
      padding: const EdgeInsets.fromLTRB(12, 10, 12, 8),
      decoration: const BoxDecoration(
        color: Color(0xFF1A1E26),
        border: Border(bottom: BorderSide(color: Color(0xFF2A2E39), width: 1)),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Row(
            children: [
              const Icon(Icons.auto_awesome_mosaic_rounded,
                  color: Color(0xFF00E5FF), size: 18),
              const SizedBox(width: 8),
              const Expanded(
                child: Text(
                  'Assets & Palette',
                  overflow: TextOverflow.ellipsis,
                  style: TextStyle(
                    color: Colors.white,
                    fontWeight: FontWeight.bold,
                    fontSize: 13,
                    letterSpacing: 0.3,
                  ),
                ),
              ),
              if (_currentTab == AssetPaletteTab.assets)
                InkWell(
                  onTap: _handleImportAsset,
                  borderRadius: BorderRadius.circular(6),
                  child: Container(
                    padding:
                        const EdgeInsets.symmetric(horizontal: 8, vertical: 4),
                    decoration: BoxDecoration(
                      color: const Color(0xFF2979FF),
                      borderRadius: BorderRadius.circular(6),
                    ),
                    child: const Row(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        Icon(Icons.add_rounded, size: 15, color: Colors.white),
                        SizedBox(width: 3),
                        Text(
                          'Import',
                          style: TextStyle(
                            color: Colors.white,
                            fontSize: 11,
                            fontWeight: FontWeight.bold,
                          ),
                        ),
                      ],
                    ),
                  ),
                ),
            ],
          ),
          const SizedBox(height: 8),
          // Tab Switcher
          Container(
            height: 28,
            decoration: BoxDecoration(
              color: const Color(0xFF101318),
              borderRadius: BorderRadius.circular(6),
            ),
            child: Row(
              children: [
                _buildTabButton(AssetPaletteTab.assets, 'Assets',
                    Icons.perm_media_outlined),
                _buildTabButton(AssetPaletteTab.components, 'Built-in',
                    Icons.widgets_outlined),
                _buildTabButton(AssetPaletteTab.templates, 'Templates',
                    Icons.code_rounded),
              ],
            ),
          ),
        ],
      ),
    );
  }

  Widget _buildTabButton(
      AssetPaletteTab tab, String label, IconData icon) {
    final isActive = _currentTab == tab;
    return Expanded(
      child: GestureDetector(
        behavior: HitTestBehavior.opaque,
        onTap: () => setState(() => _currentTab = tab),
        child: Container(
          alignment: Alignment.center,
          decoration: BoxDecoration(
            color: isActive ? const Color(0xFF2979FF) : Colors.transparent,
            borderRadius: BorderRadius.circular(6),
          ),
          child: Row(
            mainAxisAlignment: MainAxisAlignment.center,
            mainAxisSize: MainAxisSize.min,
            children: [
              Icon(icon,
                  size: 13,
                  color: isActive ? Colors.white : const Color(0xFF9EA3AE)),
              const SizedBox(width: 4),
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
      ),
    );
  }

  Widget _buildSearchBar() {
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 6),
      decoration: const BoxDecoration(
        color: Color(0xFF1A1E26),
        border: Border(bottom: BorderSide(color: Color(0xFF252934), width: 1)),
      ),
      child: Column(
        children: [
          TextField(
            onChanged: (val) => setState(() => _searchQuery = val.trim()),
            style: const TextStyle(fontSize: 12, color: Colors.white),
            decoration: InputDecoration(
              isDense: true,
              hintText: _currentTab == AssetPaletteTab.assets
                  ? 'Search media assets...'
                  : _currentTab == AssetPaletteTab.components
                      ? 'Search primitives & widgets...'
                      : 'Search project templates...',
              hintStyle:
                  const TextStyle(fontSize: 12, color: Color(0xFF6B7280)),
              prefixIcon: const Icon(Icons.search_rounded,
                  size: 16, color: Color(0xFF6B7280)),
              prefixIconConstraints:
                  const BoxConstraints(minWidth: 28, minHeight: 28),
              suffixIcon: _searchQuery.isNotEmpty
                  ? GestureDetector(
                      onTap: () => setState(() => _searchQuery = ''),
                      child: const Icon(Icons.close_rounded,
                          size: 14, color: Color(0xFF9EA3AE)),
                    )
                  : null,
              suffixIconConstraints:
                  const BoxConstraints(minWidth: 24, minHeight: 24),
              filled: true,
              fillColor: const Color(0xFF101318),
              contentPadding:
                  const EdgeInsets.symmetric(horizontal: 10, vertical: 8),
              border: OutlineInputBorder(
                borderRadius: BorderRadius.circular(6),
                borderSide: BorderSide.none,
              ),
            ),
          ),
          if (_currentTab == AssetPaletteTab.assets) ...[
            const SizedBox(height: 6),
            SingleChildScrollView(
              scrollDirection: Axis.horizontal,
              child: Row(
                children: [
                  _buildTypeFilterChip('all', 'All (${_assets.length})'),
                  const SizedBox(width: 4),
                  _buildTypeFilterChip(
                      'image',
                      'Images (${_assets.where((a) => a.assetType == 'image').length})'),
                  const SizedBox(width: 4),
                  _buildTypeFilterChip(
                      'audio',
                      'Audio (${_assets.where((a) => a.assetType == 'audio').length})'),
                  const SizedBox(width: 4),
                  _buildTypeFilterChip(
                      'video',
                      'Videos (${_assets.where((a) => a.assetType == 'video').length})'),
                  const SizedBox(width: 4),
                  _buildTypeFilterChip(
                      'font',
                      'Fonts (${_assets.where((a) => a.assetType == 'font').length})'),
                ],
              ),
            ),
          ],
        ],
      ),
    );
  }

  Widget _buildTypeFilterChip(String filterKey, String label) {
    final isSelected = _assetFilter == filterKey;
    return GestureDetector(
      onTap: () => setState(() => _assetFilter = filterKey),
      child: Container(
        padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 3),
        decoration: BoxDecoration(
          color: isSelected
              ? const Color(0xFF2979FF).withValues(alpha: 0.25)
              : const Color(0xFF101318),
          borderRadius: BorderRadius.circular(4),
          border: Border.all(
            color: isSelected ? const Color(0xFF2979FF) : const Color(0xFF2A2E39),
            width: 1,
          ),
        ),
        child: Text(
          label,
          style: TextStyle(
            fontSize: 10,
            color: isSelected ? const Color(0xFF00E5FF) : const Color(0xFF9EA3AE),
            fontWeight: isSelected ? FontWeight.bold : FontWeight.normal,
          ),
        ),
      ),
    );
  }

  // --- 1. MEDIA ASSETS VIEW ---

  Widget _buildAssetsView() {
    var filtered = _assets;
    if (_assetFilter != 'all') {
      filtered = filtered.where((a) => a.assetType == _assetFilter).toList();
    }
    if (_searchQuery.isNotEmpty) {
      final q = _searchQuery.toLowerCase();
      filtered = filtered
          .where((a) =>
              a.name.toLowerCase().contains(q) ||
              a.relativePath.toLowerCase().contains(q))
          .toList();
    }

    if (filtered.isEmpty) {
      return Center(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            const Icon(Icons.perm_media_outlined,
                size: 38, color: Color(0xFF4B5563)),
            const SizedBox(height: 12),
            const Text(
              'No Media Assets Found',
              style: TextStyle(
                color: Color(0xFF9EA3AE),
                fontSize: 13,
                fontWeight: FontWeight.bold,
              ),
            ),
            const SizedBox(height: 6),
            const Padding(
              padding: EdgeInsets.symmetric(horizontal: 24),
              child: Text(
                'Drag media files here or click Import to add images, audio, video, or fonts.',
                textAlign: TextAlign.center,
                style: TextStyle(color: Color(0xFF6B7280), fontSize: 11),
              ),
            ),
            const SizedBox(height: 14),
            ElevatedButton.icon(
              onPressed: _handleImportAsset,
              icon: const Icon(Icons.file_upload_outlined, size: 16),
              label: const Text('Import Files'),
              style: ElevatedButton.styleFrom(
                backgroundColor: const Color(0xFF202531),
                foregroundColor: Colors.white,
                padding:
                    const EdgeInsets.symmetric(horizontal: 14, vertical: 8),
                shape: RoundedRectangleBorder(
                  borderRadius: BorderRadius.circular(6),
                  side: const BorderSide(color: Color(0xFF374151)),
                ),
              ),
            ),
          ],
        ),
      );
    }

    return ListView.builder(
      padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 8),
      itemCount: filtered.length,
      itemBuilder: (context, index) {
        final asset = filtered[index];
        return _buildAssetListItem(asset);
      },
    );
  }

  Widget _buildAssetListItem(ProjectAssetInfo asset) {
    final payload = PaletteItemPayload(
      kind: 'asset',
      tag: asset.assetType == 'video'
          ? 'video'
          : asset.assetType == 'audio'
              ? 'audio'
              : 'image',
      name: asset.name,
      relativePath: asset.relativePath,
      assetType: asset.assetType,
      defaultAttrs: {
        'src': asset.relativePath,
      },
      defaultStyle: asset.assetType == 'video'
          ? {
              'width': '640px',
              'height': '360px',
            }
          : asset.assetType == 'image'
              ? {
                  'width': '400px',
                  'height': 'auto',
                }
              : {},
    );

    return Draggable<PaletteItemPayload>(
      data: payload,
      feedback: Material(
        color: Colors.transparent,
        child: Container(
          padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 10),
          decoration: BoxDecoration(
            color: const Color(0xFF1E2430),
            borderRadius: BorderRadius.circular(8),
            boxShadow: const [
              BoxShadow(
                color: Colors.black45,
                blurRadius: 16,
                offset: Offset(0, 4),
              ),
            ],
            border: Border.all(color: const Color(0xFF2979FF), width: 1.5),
          ),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              _buildAssetIcon(asset, size: 16),
              const SizedBox(width: 8),
              Text(
                asset.name,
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
      child: Container(
        margin: const EdgeInsets.only(bottom: 6),
        padding: const EdgeInsets.all(8),
        decoration: BoxDecoration(
          color: const Color(0xFF1A1E26),
          borderRadius: BorderRadius.circular(8),
          border: Border.all(color: const Color(0xFF262A36), width: 1),
        ),
        child: Row(
          children: [
            // Thumbnail / Icon Preview Box
            Container(
              width: 44,
              height: 44,
              decoration: BoxDecoration(
                color: const Color(0xFF101318),
                borderRadius: BorderRadius.circular(6),
                border: Border.all(color: const Color(0xFF2A2E39), width: 1),
              ),
              clipBehavior: Clip.antiAlias,
              child: _buildAssetThumbnail(asset),
            ),
            const SizedBox(width: 10),
            // Info Column
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    asset.name,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: const TextStyle(
                      color: Colors.white,
                      fontSize: 12,
                      fontWeight: FontWeight.w600,
                    ),
                  ),
                  const SizedBox(height: 2),
                  Row(
                    children: [
                      Container(
                        padding: const EdgeInsets.symmetric(
                            horizontal: 4, vertical: 1),
                        decoration: BoxDecoration(
                          color: const Color(0xFF252A36),
                          borderRadius: BorderRadius.circular(3),
                        ),
                        child: Text(
                          asset.extension.toUpperCase(),
                          style: const TextStyle(
                            fontSize: 9,
                            fontWeight: FontWeight.bold,
                            color: Color(0xFF00E5FF),
                          ),
                        ),
                      ),
                      const SizedBox(width: 6),
                      Text(
                        _formatFileSize(asset.sizeBytes),
                        style: const TextStyle(
                          fontSize: 10,
                          color: Color(0xFF9EA3AE),
                        ),
                      ),
                    ],
                  ),
                ],
              ),
            ),
            // Insert Button
            IconButton(
              icon: const Icon(Icons.add_circle_outline_rounded,
                  color: Color(0xFF2979FF), size: 20),
              tooltip: 'Insert into active scene',
              onPressed: () => widget.onInsertItem(payload, null, null),
            ),
          ],
        ),
      ),
    );
  }

  Widget _buildAssetThumbnail(ProjectAssetInfo asset) {
    if (asset.assetType == 'image') {
      final file = File(asset.absolutePath);
      if (file.existsSync()) {
        return Image.file(
          file,
          fit: BoxFit.cover,
          errorBuilder: (_, __, ___) => _buildAssetIcon(asset),
        );
      }
    }
    return _buildAssetIcon(asset);
  }

  Widget _buildAssetIcon(ProjectAssetInfo asset, {double size = 22}) {
    IconData iconData;
    Color iconColor;

    switch (asset.assetType) {
      case 'image':
        iconData = Icons.image_rounded;
        iconColor = const Color(0xFF00E5FF);
        break;
      case 'audio':
        iconData = Icons.audiotrack_rounded;
        iconColor = const Color(0xFFFFB300);
        break;
      case 'video':
        iconData = Icons.movie_creation_rounded;
        iconColor = const Color(0xFFFF4081);
        break;
      case 'font':
        iconData = Icons.font_download_rounded;
        iconColor = const Color(0xFF7C4DFF);
        break;
      default:
        iconData = Icons.insert_drive_file_rounded;
        iconColor = const Color(0xFF9EA3AE);
        break;
    }

    return Center(child: Icon(iconData, size: size, color: iconColor));
  }

  String _formatFileSize(int bytes) {
    if (bytes < 1024) return '$bytes B';
    if (bytes < 1024 * 1024) return '${(bytes / 1024).toStringAsFixed(1)} KB';
    return '${(bytes / (1024 * 1024)).toStringAsFixed(1)} MB';
  }

  // --- 2. BUILT-IN COMPONENTS PALETTE ---

  Widget _buildComponentsView() {
    var filtered = kBuiltInComponents;
    if (_searchQuery.isNotEmpty) {
      final q = _searchQuery.toLowerCase();
      filtered = filtered
          .where((c) =>
              c.name.toLowerCase().contains(q) ||
              c.tag.toLowerCase().contains(q) ||
              c.description.toLowerCase().contains(q) ||
              c.category.toLowerCase().contains(q))
          .toList();
    }

    return ListView.builder(
      padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 8),
      itemCount: filtered.length,
      itemBuilder: (context, index) {
        final comp = filtered[index];
        return _buildComponentCard(comp);
      },
    );
  }

  Widget _buildComponentCard(BuiltInComponentSpec comp) {
    final payload = PaletteItemPayload(
      kind: 'component',
      tag: comp.tag,
      name: comp.name,
      defaultAttrs: comp.defaultAttrs,
      defaultStyle: comp.defaultStyle,
      defaultContent: comp.defaultContent,
    );

    return Draggable<PaletteItemPayload>(
      data: payload,
      feedback: Material(
        color: Colors.transparent,
        child: Container(
          padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 10),
          decoration: BoxDecoration(
            color: const Color(0xFF1E2430),
            borderRadius: BorderRadius.circular(8),
            boxShadow: const [
              BoxShadow(
                color: Colors.black45,
                blurRadius: 16,
                offset: Offset(0, 4),
              ),
            ],
            border: Border.all(color: comp.iconColor, width: 1.5),
          ),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              Icon(comp.icon, color: comp.iconColor, size: 18),
              const SizedBox(width: 8),
              Text(
                '<${comp.tag}>',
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
      child: Container(
        margin: const EdgeInsets.only(bottom: 8),
        padding: const EdgeInsets.all(10),
        decoration: BoxDecoration(
          color: const Color(0xFF1A1E26),
          borderRadius: BorderRadius.circular(8),
          border: Border.all(color: const Color(0xFF262A36), width: 1),
        ),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            // Icon Badge
            Container(
              width: 36,
              height: 36,
              decoration: BoxDecoration(
                color: comp.iconColor.withValues(alpha: 0.15),
                borderRadius: BorderRadius.circular(8),
                border: Border.all(
                    color: comp.iconColor.withValues(alpha: 0.3), width: 1),
              ),
              child: Center(
                child: Icon(comp.icon, color: comp.iconColor, size: 20),
              ),
            ),
            const SizedBox(width: 10),
            // Text Details
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Row(
                    children: [
                      Flexible(
                        child: Text(
                          comp.name,
                          overflow: TextOverflow.ellipsis,
                          maxLines: 1,
                          style: const TextStyle(
                            color: Colors.white,
                            fontSize: 12,
                            fontWeight: FontWeight.bold,
                          ),
                        ),
                      ),
                      const SizedBox(width: 6),
                      Container(
                        padding: const EdgeInsets.symmetric(
                            horizontal: 5, vertical: 1),
                        decoration: BoxDecoration(
                          color: const Color(0xFF252A36),
                          borderRadius: BorderRadius.circular(3),
                        ),
                        child: Text(
                          '<${comp.tag}>',
                          style: TextStyle(
                            fontSize: 10,
                            fontFamily: 'monospace',
                            fontWeight: FontWeight.w600,
                            color: comp.iconColor,
                          ),
                        ),
                      ),
                    ],
                  ),
                  const SizedBox(height: 3),
                  Text(
                    comp.description,
                    maxLines: 2,
                    overflow: TextOverflow.ellipsis,
                    style: const TextStyle(
                      fontSize: 11,
                      color: Color(0xFF9EA3AE),
                      height: 1.25,
                    ),
                  ),
                ],
              ),
            ),
            // Quick Insert Action
            IconButton(
              icon: const Icon(Icons.add_circle_outline_rounded,
                  color: Color(0xFF2979FF), size: 20),
              tooltip: 'Insert <${comp.tag}> into scene',
              onPressed: () => widget.onInsertItem(payload, null, null),
            ),
          ],
        ),
      ),
    );
  }

  // --- 3. PROJECT TEMPLATES VIEW ---

  Widget _buildTemplatesView() {
    var filtered = _templates;
    if (_searchQuery.isNotEmpty) {
      final q = _searchQuery.toLowerCase();
      filtered = filtered
          .where((t) =>
              t.tag.toLowerCase().contains(q) ||
              (t.description?.toLowerCase().contains(q) ?? false))
          .toList();
    }

    if (filtered.isEmpty) {
      return const Center(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Icon(Icons.code_off_rounded, size: 38, color: Color(0xFF4B5563)),
            SizedBox(height: 12),
            Text(
              'No Custom Templates Defined',
              style: TextStyle(
                color: Color(0xFF9EA3AE),
                fontSize: 13,
                fontWeight: FontWeight.bold,
              ),
            ),
            SizedBox(height: 6),
            Padding(
              padding: EdgeInsets.symmetric(horizontal: 24),
              child: Text(
                'Reusable templates defined in project.json under "templates": { "ui-card": "..." } appear here.',
                textAlign: TextAlign.center,
                style: TextStyle(color: Color(0xFF6B7280), fontSize: 11),
              ),
            ),
          ],
        ),
      );
    }

    return ListView.builder(
      padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 8),
      itemCount: filtered.length,
      itemBuilder: (context, index) {
        final tmpl = filtered[index];
        return _buildTemplateCard(tmpl);
      },
    );
  }

  Widget _buildTemplateCard(ProjectTemplateInfo tmpl) {
    final payload = PaletteItemPayload(
      kind: 'template',
      tag: tmpl.tag,
      name: tmpl.tag,
      defaultAttrs: {},
      defaultStyle: {
        'width': '400px',
        'height': 'auto',
      },
    );

    return Draggable<PaletteItemPayload>(
      data: payload,
      feedback: Material(
        color: Colors.transparent,
        child: Container(
          padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 10),
          decoration: BoxDecoration(
            color: const Color(0xFF1E2430),
            borderRadius: BorderRadius.circular(8),
            boxShadow: const [
              BoxShadow(
                color: Colors.black45,
                blurRadius: 16,
                offset: Offset(0, 4),
              ),
            ],
            border: Border.all(color: const Color(0xFF00E5FF), width: 1.5),
          ),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              const Icon(Icons.style_rounded, color: Color(0xFF00E5FF), size: 18),
              const SizedBox(width: 8),
              Text(
                '<${tmpl.tag}>',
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
      child: Container(
        margin: const EdgeInsets.only(bottom: 8),
        padding: const EdgeInsets.all(10),
        decoration: BoxDecoration(
          color: const Color(0xFF1A1E26),
          borderRadius: BorderRadius.circular(8),
          border: Border.all(color: const Color(0xFF262A36), width: 1),
        ),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Container(
              width: 36,
              height: 36,
              decoration: BoxDecoration(
                color: const Color(0xFF00E5FF).withValues(alpha: 0.15),
                borderRadius: BorderRadius.circular(8),
                border: Border.all(
                    color: const Color(0xFF00E5FF).withValues(alpha: 0.3),
                    width: 1),
              ),
              child: const Center(
                child:
                    Icon(Icons.style_rounded, color: Color(0xFF00E5FF), size: 20),
              ),
            ),
            const SizedBox(width: 10),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(
                    '<${tmpl.tag}>',
                    style: const TextStyle(
                      color: Colors.white,
                      fontSize: 13,
                      fontFamily: 'monospace',
                      fontWeight: FontWeight.bold,
                    ),
                  ),
                  if (tmpl.description != null) ...[
                    const SizedBox(height: 2),
                    Text(
                      tmpl.description!,
                      maxLines: 2,
                      overflow: TextOverflow.ellipsis,
                      style: const TextStyle(
                          fontSize: 11, color: Color(0xFF9EA3AE)),
                    ),
                  ],
                  if (tmpl.sourcePath != null) ...[
                    const SizedBox(height: 2),
                    Text(
                      tmpl.sourcePath!,
                      style: const TextStyle(
                        fontSize: 10,
                        color: Color(0xFF6B7280),
                        fontStyle: FontStyle.italic,
                      ),
                    ),
                  ],
                  if (tmpl.params.isNotEmpty) ...[
                    const SizedBox(height: 4),
                    Wrap(
                      spacing: 4,
                      runSpacing: 2,
                      children: tmpl.params.map((p) {
                        return Container(
                          padding: const EdgeInsets.symmetric(
                              horizontal: 4, vertical: 1),
                          decoration: BoxDecoration(
                            color: const Color(0xFF252A36),
                            borderRadius: BorderRadius.circular(3),
                          ),
                          child: Text(
                            p,
                            style: const TextStyle(
                              fontSize: 9,
                              color: Color(0xFF00E5FF),
                            ),
                          ),
                        );
                      }).toList(),
                    ),
                  ],
                ],
              ),
            ),
            IconButton(
              icon: const Icon(Icons.add_circle_outline_rounded,
                  color: Color(0xFF2979FF), size: 20),
              tooltip: 'Instantiate <${tmpl.tag}> in scene',
              onPressed: () => widget.onInsertItem(payload, null, null),
            ),
          ],
        ),
      ),
    );
  }
}
