import 'dart:io';
import 'package:file_picker/file_picker.dart';
import 'package:flutter/material.dart';
import '../bridge/j2v_bridge.dart';

class ProjectBundleDialog extends StatefulWidget {
  final J2vSession? session;
  final String projectPath;
  final bool isSplitMode;
  final Future<void> Function(String path, {String? scenesFolder})? onActionOverride;

  const ProjectBundleDialog({
    super.key,
    this.session,
    required this.projectPath,
    this.isSplitMode = false,
    this.onActionOverride,
  });

  static Future<void> showBundle(
    BuildContext context, {
    required J2vSession session,
    required String projectPath,
  }) {
    return showDialog(
      context: context,
      builder: (context) => ProjectBundleDialog(
        session: session,
        projectPath: projectPath,
        isSplitMode: false,
      ),
    );
  }

  static Future<void> showSplit(
    BuildContext context, {
    required J2vSession session,
    required String projectPath,
  }) {
    return showDialog(
      context: context,
      builder: (context) => ProjectBundleDialog(
        session: session,
        projectPath: projectPath,
        isSplitMode: true,
      ),
    );
  }

  @override
  State<ProjectBundleDialog> createState() => _ProjectBundleDialogState();
}

class _ProjectBundleDialogState extends State<ProjectBundleDialog> {
  late TextEditingController _pathController;
  late TextEditingController _scenesFolderController;

  bool _isProcessing = false;
  String? _successMessage;
  String? _errorMessage;

  @override
  void initState() {
    super.initState();
    String projDir = '';
    String projName = 'project';
    if (widget.projectPath.isNotEmpty) {
      try {
        projDir = File(widget.projectPath).parent.path;
        projName = File(widget.projectPath)
            .uri
            .pathSegments
            .last
            .replaceAll('.json', '');
      } catch (_) {}
    }

    final sep = Platform.pathSeparator;
    if (widget.isSplitMode) {
      _scenesFolderController = TextEditingController(text: 'scenes');
      _pathController = TextEditingController(
          text: projDir.isNotEmpty ? '$projDir$sep$projName-split.json' : 'project-split.json');
    } else {
      _scenesFolderController = TextEditingController();
      _pathController = TextEditingController(
          text: projDir.isNotEmpty ? '$projDir$sep$projName-bundle.json' : 'project-bundle.json');
    }
  }

  @override
  void dispose() {
    _pathController.dispose();
    _scenesFolderController.dispose();
    super.dispose();
  }

  Future<void> _pickOutputFile() async {
    final curPath = _pathController.text;
    final parentDir = File(curPath).parent.path;
    final fileName = File(curPath).uri.pathSegments.last;

    final selected = await FilePicker.platform.saveFile(
      dialogTitle: widget.isSplitMode
          ? 'Save Split Modular Project'
          : 'Save Standalone Bundled Project',
      fileName: fileName,
      initialDirectory: parentDir,
      type: FileType.custom,
      allowedExtensions: ['json'],
    );

    if (selected != null) {
      setState(() {
        _pathController.text = selected;
      });
    }
  }

  Future<void> _execute() async {
    final targetPath = _pathController.text.trim();
    if (targetPath.isEmpty) {
      setState(() => _errorMessage = 'Please provide an output file path.');
      return;
    }

    setState(() {
      _isProcessing = true;
      _errorMessage = null;
      _successMessage = null;
    });

    try {
      if (widget.onActionOverride != null) {
        final folder = _scenesFolderController.text.trim();
        await widget.onActionOverride!(
          targetPath,
          scenesFolder: widget.isSplitMode ? folder : null,
        );
        setState(() {
          _isProcessing = false;
          _successMessage = widget.isSplitMode
              ? 'Successfully modularized project into "$folder/" folder and saved project to "$targetPath".'
              : 'Successfully bundled standalone project to "$targetPath".';
        });
      } else if (widget.session != null) {
        if (widget.isSplitMode) {
          final folder = _scenesFolderController.text.trim();
          final count = widget.session!.splitProject(
            folder.isNotEmpty ? folder : 'scenes',
            targetPath,
          );
          setState(() {
            _isProcessing = false;
            _successMessage =
                'Successfully modularized $count scene(s) into "$folder/" folder and saved project to "$targetPath".';
          });
        } else {
          final result = widget.session!.bundleProject(targetPath);
          setState(() {
            _isProcessing = false;
            _successMessage = result;
          });
        }
      } else {
        throw StateError('No active project session available.');
      }
    } catch (e) {
      setState(() {
        _isProcessing = false;
        _errorMessage = e.toString().replaceFirst('StateError: ', '');
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    final title = widget.isSplitMode
        ? 'Modularize Project (j2v split)'
        : 'Bundle Project (j2v bundle)';
    final description = widget.isSplitMode
        ? 'Extracts inline scenes into separate JSON files inside a scenes/ folder with \$ref pointers for clean Git branching.'
        : 'Consolidates external \$refs, template definitions, and styles into a standalone, self-contained project JSON.';

    return Dialog(
      backgroundColor: const Color(0xFF161920),
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(12),
        side: const BorderSide(color: Color(0xFF2A2E39), width: 1),
      ),
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 580),
        child: Padding(
          padding: const EdgeInsets.all(22.0),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              // Header
              Row(
                children: [
                  Container(
                    width: 34,
                    height: 34,
                    decoration: BoxDecoration(
                      color: const Color(0xFF2979FF).withValues(alpha: 0.2),
                      borderRadius: BorderRadius.circular(8),
                      border: Border.all(
                          color: const Color(0xFF2979FF).withValues(alpha: 0.5)),
                    ),
                    child: Icon(
                      widget.isSplitMode
                          ? Icons.call_split_rounded
                          : Icons.inventory_2_outlined,
                      color: const Color(0xFF00E5FF),
                      size: 18,
                    ),
                  ),
                  const SizedBox(width: 12),
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(
                          title,
                          style: const TextStyle(
                            color: Colors.white,
                            fontSize: 15,
                            fontWeight: FontWeight.bold,
                          ),
                        ),
                        const SizedBox(height: 2),
                        Text(
                          description,
                          style: const TextStyle(
                              color: Color(0xFF9EA3AE), fontSize: 11),
                        ),
                      ],
                    ),
                  ),
                ],
              ),
              const Divider(color: Color(0xFF262C3A), height: 28),

              if (_successMessage != null) ...[
                Container(
                  padding: const EdgeInsets.all(14),
                  decoration: BoxDecoration(
                    color: const Color(0xFF00E676).withValues(alpha: 0.15),
                    borderRadius: BorderRadius.circular(8),
                    border: Border.all(
                        color: const Color(0xFF00E676).withValues(alpha: 0.4)),
                  ),
                  child: Row(
                    children: [
                      const Icon(Icons.check_circle_outline_rounded,
                          color: Color(0xFF00E676), size: 20),
                      const SizedBox(width: 10),
                      Expanded(
                        child: Text(
                          _successMessage!,
                          style: const TextStyle(
                              color: Color(0xFFB9F6CA), fontSize: 12),
                        ),
                      ),
                    ],
                  ),
                ),
              ] else ...[
                if (widget.isSplitMode) ...[
                  const Text(
                    'SCENES SUBFOLDER NAME',
                    style: TextStyle(
                      color: Color(0xFF00E5FF),
                      fontSize: 10,
                      fontWeight: FontWeight.bold,
                      letterSpacing: 0.8,
                    ),
                  ),
                  const SizedBox(height: 6),
                  TextField(
                    controller: _scenesFolderController,
                    style: const TextStyle(
                        color: Colors.white,
                        fontSize: 12,
                        fontFamily: 'monospace'),
                    decoration: _inputDecoration('e.g. scenes'),
                  ),
                  const SizedBox(height: 16),
                ],

                const Text(
                  'OUTPUT PROJECT PATH',
                  style: TextStyle(
                    color: Color(0xFF00E5FF),
                    fontSize: 10,
                    fontWeight: FontWeight.bold,
                    letterSpacing: 0.8,
                  ),
                ),
                const SizedBox(height: 6),
                Row(
                  children: [
                    Expanded(
                      child: TextField(
                        controller: _pathController,
                        style: const TextStyle(
                            color: Colors.white,
                            fontSize: 12,
                            fontFamily: 'monospace'),
                        decoration: _inputDecoration('Target file destination'),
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
                            horizontal: 14, vertical: 12),
                        side: const BorderSide(color: Color(0xFF374151)),
                        shape: RoundedRectangleBorder(
                          borderRadius: BorderRadius.circular(6),
                        ),
                      ),
                    ),
                  ],
                ),
              ],

              if (_errorMessage != null) ...[
                const SizedBox(height: 12),
                Text(
                  _errorMessage!,
                  style:
                      const TextStyle(color: Color(0xFFFF5252), fontSize: 12),
                ),
              ],

              const SizedBox(height: 24),
              // Buttons
              Row(
                mainAxisAlignment: MainAxisAlignment.end,
                children: [
                  TextButton(
                    onPressed: () => Navigator.of(context).pop(),
                    style: TextButton.styleFrom(
                      foregroundColor: const Color(0xFF9EA3AE),
                    ),
                    child: Text(_successMessage != null ? 'Close' : 'Cancel'),
                  ),
                  if (_successMessage == null) ...[
                    const SizedBox(width: 8),
                    ElevatedButton.icon(
                      onPressed: _isProcessing ? null : _execute,
                      icon: _isProcessing
                          ? const SizedBox(
                              width: 14,
                              height: 14,
                              child: CircularProgressIndicator(
                                  strokeWidth: 2, color: Colors.white),
                            )
                          : Icon(
                              widget.isSplitMode
                                  ? Icons.call_split_rounded
                                  : Icons.inventory_2_rounded,
                              size: 16),
                      label: Text(widget.isSplitMode
                          ? 'Split Scenes'
                          : 'Bundle Standalone'),
                      style: ElevatedButton.styleFrom(
                        backgroundColor: const Color(0xFF2979FF),
                        foregroundColor: Colors.white,
                        padding: const EdgeInsets.symmetric(
                            horizontal: 18, vertical: 12),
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

  InputDecoration _inputDecoration(String hint) {
    return InputDecoration(
      isDense: true,
      hintText: hint,
      hintStyle: const TextStyle(color: Color(0xFF6B7280)),
      contentPadding:
          const EdgeInsets.symmetric(horizontal: 12, vertical: 11),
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
