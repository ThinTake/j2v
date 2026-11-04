import 'dart:async';
import 'dart:convert';
import 'package:flutter/material.dart';
import '../bridge/j2v_bridge.dart';

class CodeEditorView extends StatefulWidget {
  final J2vSession? session;
  final String? initialCode;
  final ValueChanged<String> onApplyCode;
  final VoidCallback onRefresh;

  const CodeEditorView({
    super.key,
    required this.session,
    this.initialCode,
    required this.onApplyCode,
    required this.onRefresh,
  });

  @override
  State<CodeEditorView> createState() => _CodeEditorViewState();
}

class _CodeEditorViewState extends State<CodeEditorView> {
  late TextEditingController _codeController;
  late ScrollController _codeScrollController;
  late ScrollController _gutterScrollController;

  Timer? _debounceTimer;
  ValidationReport? _report;
  bool _isDirty = false;
  int _lineCount = 1;

  @override
  void initState() {
    super.initState();
    _codeScrollController = ScrollController();
    _gutterScrollController = ScrollController();

    final initialCode = widget.initialCode ??
        (widget.session != null
            ? widget.session!.getRawJson()
            : '{\n  "meta": { "width": 1920, "height": 1080, "fps": 30 },\n  "scenes": []\n}');

    _codeController = TextEditingController(text: initialCode);
    _lineCount = '\n'.allMatches(initialCode).length + 1;

    // Sync vertical scroll between gutter and code area
    _codeScrollController.addListener(() {
      if (_gutterScrollController.hasClients &&
          _gutterScrollController.offset != _codeScrollController.offset) {
        _gutterScrollController.jumpTo(_codeScrollController.offset);
      }
    });

    _validateLive(initialCode);
  }

  @override
  void didUpdateWidget(covariant CodeEditorView oldWidget) {
    super.didUpdateWidget(oldWidget);
    // When external edits occur (e.g. gizmo move), update code editor if not currently typing
    if (!_isDirty && widget.session != null) {
      try {
        final currentSessionJson = widget.session!.getRawJson();
        if (currentSessionJson != _codeController.text) {
          _codeController.text = currentSessionJson;
          setState(() {
            _lineCount = '\n'.allMatches(currentSessionJson).length + 1;
          });
          _validateLive(currentSessionJson);
        }
      } catch (_) {}
    }
  }

  @override
  void dispose() {
    _debounceTimer?.cancel();
    _codeController.dispose();
    _codeScrollController.dispose();
    _gutterScrollController.dispose();
    super.dispose();
  }

  void _onCodeChanged(String text) {
    _isDirty = true;
    final lines = '\n'.allMatches(text).length + 1;
    if (lines != _lineCount) {
      setState(() => _lineCount = lines);
    }

    _debounceTimer?.cancel();
    _debounceTimer = Timer(const Duration(milliseconds: 350), () {
      _validateAndCommit(text);
    });
  }

  void _validateLive(String text) {
    final report = J2vSession.validateJson(text);
    setState(() {
      _report = report;
    });
  }

  void _validateAndCommit(String text) {
    final report = J2vSession.validateJson(text);
    setState(() {
      _report = report;
    });

    if (report.success && report.errors.isEmpty) {
      try {
        widget.onApplyCode(text);
        _isDirty = false;
      } catch (e) {
        // If engine resolution fails, keep as error
      }
    }
  }

  void _formatJson() {
    try {
      final parsed = jsonDecode(_codeController.text);
      final formatted = const JsonEncoder.withIndent('  ').convert(parsed);
      _codeController.text = formatted;
      _onCodeChanged(formatted);
    } catch (_) {}
  }

  void _revertCode() {
    if (widget.session != null) {
      final original = widget.session!.getRawJson();
      _codeController.text = original;
      setState(() {
        _isDirty = false;
        _lineCount = '\n'.allMatches(original).length + 1;
      });
      _validateLive(original);
    }
  }

  void _jumpToLine(int line) {
    const lineHeight = 20.0;
    final targetOffset = (line - 1) * lineHeight;
    if (_codeScrollController.hasClients) {
      _codeScrollController.animateTo(
        targetOffset.clamp(0.0, _codeScrollController.position.maxScrollExtent),
        duration: const Duration(milliseconds: 250),
        curve: Curves.easeOut,
      );
    }
  }

  @override
  Widget build(BuildContext context) {
    final report = _report;
    final hasErrors = report != null && report.errors.isNotEmpty;
    final hasWarnings = report != null && report.warnings.isNotEmpty;

    return Container(
      color: const Color(0xFF13161D),
      child: Column(
        children: [
          // Toolbar Header
          Container(
            height: 38,
            padding: const EdgeInsets.symmetric(horizontal: 12),
            decoration: const BoxDecoration(
              color: Color(0xFF1A1E26),
              border: Border(
                bottom: BorderSide(color: Color(0xFF262C3A), width: 1),
              ),
            ),
            child: Row(
              children: [
                const Icon(Icons.code_rounded,
                    color: Color(0xFF00E5FF), size: 16),
                const SizedBox(width: 8),
                const Text(
                  'Project JSON Source',
                  style: TextStyle(
                    color: Colors.white,
                    fontWeight: FontWeight.bold,
                    fontSize: 12,
                    letterSpacing: 0.3,
                  ),
                ),
                if (_isDirty) ...[
                  const SizedBox(width: 8),
                  Container(
                    width: 7,
                    height: 7,
                    decoration: const BoxDecoration(
                      color: Color(0xFFFFB300),
                      shape: BoxShape.circle,
                    ),
                  ),
                ],
                const Spacer(),
                // Format Button
                OutlinedButton.icon(
                  onPressed: _formatJson,
                  icon: const Icon(Icons.format_align_left_rounded, size: 14),
                  label: const Text('Format JSON'),
                  style: OutlinedButton.styleFrom(
                    foregroundColor: const Color(0xFFBAC0CD),
                    side: const BorderSide(color: Color(0xFF374151)),
                    padding:
                        const EdgeInsets.symmetric(horizontal: 10, vertical: 4),
                    visualDensity: VisualDensity.compact,
                    shape: RoundedRectangleBorder(
                      borderRadius: BorderRadius.circular(6),
                    ),
                  ),
                ),
                const SizedBox(width: 8),
                // Revert Button
                if (_isDirty) ...[
                  TextButton.icon(
                    onPressed: _revertCode,
                    icon: const Icon(Icons.undo_rounded, size: 14),
                    label: const Text('Revert'),
                    style: TextButton.styleFrom(
                      foregroundColor: const Color(0xFFFF8A80),
                      visualDensity: VisualDensity.compact,
                    ),
                  ),
                  const SizedBox(width: 6),
                ],
                // Apply Changes Button
                ElevatedButton.icon(
                  onPressed: () => _validateAndCommit(_codeController.text),
                  icon: const Icon(Icons.check_rounded, size: 14),
                  label: const Text('Apply Changes'),
                  style: ElevatedButton.styleFrom(
                    backgroundColor: const Color(0xFF2979FF),
                    foregroundColor: Colors.white,
                    padding:
                        const EdgeInsets.symmetric(horizontal: 10, vertical: 4),
                    visualDensity: VisualDensity.compact,
                    shape: RoundedRectangleBorder(
                      borderRadius: BorderRadius.circular(6),
                    ),
                  ),
                ),
              ],
            ),
          ),

          // Code Text Area with Line Number Gutter
          Expanded(
            child: Row(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                // Gutter (Line Numbers)
                Container(
                  width: 52,
                  color: const Color(0xFF101218),
                  child: ListView.builder(
                    controller: _gutterScrollController,
                    physics: const NeverScrollableScrollPhysics(),
                    padding: const EdgeInsets.symmetric(vertical: 12),
                    itemCount: _lineCount,
                    itemExtent: 20.0,
                    itemBuilder: (context, index) {
                      final lineNum = index + 1;
                      final isErrorLine = report?.errors.any((e) => e.line == lineNum) ?? false;
                      return Container(
                        alignment: Alignment.centerRight,
                        padding: const EdgeInsets.only(right: 12),
                        color: isErrorLine
                            ? const Color(0xFFFF5252).withValues(alpha: 0.2)
                            : Colors.transparent,
                        child: Text(
                          '$lineNum',
                          style: TextStyle(
                            fontFamily: 'monospace',
                            fontSize: 11,
                            color: isErrorLine
                                ? const Color(0xFFFF5252)
                                : const Color(0xFF4B5563),
                            fontWeight: isErrorLine
                                ? FontWeight.bold
                                : FontWeight.normal,
                          ),
                        ),
                      );
                    },
                  ),
                ),
                // Code Input Field
                Expanded(
                  child: SingleChildScrollView(
                    controller: _codeScrollController,
                    padding: const EdgeInsets.symmetric(
                        horizontal: 14, vertical: 12),
                    child: TextField(
                      controller: _codeController,
                      onChanged: _onCodeChanged,
                      maxLines: null,
                      keyboardType: TextInputType.multiline,
                      style: const TextStyle(
                        fontFamily: 'monospace',
                        fontSize: 12.5,
                        color: Color(0xFFECEFF4),
                        height: 20.0 / 12.5,
                      ),
                      cursorColor: const Color(0xFF00E5FF),
                      decoration: const InputDecoration(
                        border: InputBorder.none,
                        isDense: true,
                        contentPadding: EdgeInsets.zero,
                      ),
                    ),
                  ),
                ),
              ],
            ),
          ),

          // Bottom Validation Diagnostics Banner
          if (hasErrors || hasWarnings)
            Container(
              constraints: const BoxConstraints(maxHeight: 140),
              decoration: BoxDecoration(
                color: hasErrors
                    ? const Color(0xFF26181C)
                    : const Color(0xFF242218),
                border: Border(
                  top: BorderSide(
                    color: hasErrors
                        ? const Color(0xFFFF5252).withValues(alpha: 0.5)
                        : const Color(0xFFFFB300).withValues(alpha: 0.5),
                    width: 1,
                  ),
                ),
              ),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  Container(
                    padding:
                        const EdgeInsets.symmetric(horizontal: 12, vertical: 6),
                    color: Colors.black26,
                    child: Row(
                      children: [
                        Icon(
                          hasErrors
                              ? Icons.error_outline_rounded
                              : Icons.warning_amber_rounded,
                          size: 15,
                          color: hasErrors
                              ? const Color(0xFFFF5252)
                              : const Color(0xFFFFB300),
                        ),
                        const SizedBox(width: 6),
                        Text(
                          hasErrors
                              ? '${report.errors.length} RFC 6902 Validation Error(s)'
                              : '${report.warnings.length} Warning(s)',
                          style: TextStyle(
                            fontSize: 11,
                            fontWeight: FontWeight.bold,
                            color: hasErrors
                                ? const Color(0xFFFF8A80)
                                : const Color(0xFFFFE082),
                          ),
                        ),
                      ],
                    ),
                  ),
                  Expanded(
                    child: ListView(
                      padding: const EdgeInsets.symmetric(
                          horizontal: 10, vertical: 4),
                      children: [
                        for (final err in report.errors)
                          _buildDiagnosticItem(err, isError: true),
                        for (final warn in report.warnings)
                          _buildDiagnosticItem(warn, isError: false),
                      ],
                    ),
                  ),
                ],
              ),
            ),
        ],
      ),
    );
  }

  Widget _buildDiagnosticItem(ValidationIssue issue, {required bool isError}) {
    return InkWell(
      onTap: issue.line != null ? () => _jumpToLine(issue.line!) : null,
      child: Padding(
        padding: const EdgeInsets.symmetric(vertical: 3),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            if (issue.line != null)
              Container(
                margin: const EdgeInsets.only(right: 8, top: 1),
                padding:
                    const EdgeInsets.symmetric(horizontal: 5, vertical: 1),
                decoration: BoxDecoration(
                  color: isError ? const Color(0xFF421D24) : const Color(0xFF3F361E),
                  borderRadius: BorderRadius.circular(3),
                ),
                child: Text(
                  'L${issue.line}',
                  style: TextStyle(
                    fontFamily: 'monospace',
                    fontSize: 10,
                    fontWeight: FontWeight.bold,
                    color: isError
                        ? const Color(0xFFFF8A80)
                        : const Color(0xFFFFE082),
                  ),
                ),
              ),
            Expanded(
              child: Text(
                issue.path.isNotEmpty
                    ? '[${issue.path}] ${issue.message}'
                    : issue.message,
                style: const TextStyle(
                  fontSize: 11,
                  color: Color(0xFFD8DEE9),
                  height: 1.3,
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}
