import 'dart:convert';
import 'dart:ffi';
import 'dart:io';
import 'dart:isolate';
import 'dart:typed_data';
import 'dart:ui' as ui;
import 'package:ffi/ffi.dart';

// C function signatures
typedef _J2vProgressCallbackC = Void Function(
    Uint32, Float, Pointer<Void>);

const List<String> kLoadingStageNames = [
  'Parsing project and expanding templates...',
  'Applying stylesheets & CSS cascade...',
  'Synthesizing voiceover & speech alignment (TTS)...',
  'Solving timeline DAG & speech anchors...',
  'Pre-baking reactive templates & Rhai hooks...',
  'Loading project fonts & assets...',
  'Building 48kHz master audio mix bus...',
  'Ready',
];

typedef _J2vSessionOpenWithOptionsC = Pointer<Void> Function(
    Pointer<Utf8>, Pointer<Utf8>, Pointer<Void>, Pointer<Void>);
typedef _J2vSessionOpenWithOptionsDart = Pointer<Void> Function(
    Pointer<Utf8>, Pointer<Utf8>, Pointer<Void>, Pointer<Void>);

typedef _J2vSessionOpenWithProgressC = Pointer<Void> Function(
    Pointer<Utf8>, Pointer<Void>, Pointer<Void>);
typedef _J2vSessionOpenWithProgressDart = Pointer<Void> Function(
    Pointer<Utf8>, Pointer<Void>, Pointer<Void>);

typedef _J2vSessionOpenC = Pointer<Void> Function(Pointer<Utf8>);
typedef _J2vSessionOpenDart = Pointer<Void> Function(Pointer<Utf8>);

typedef _J2vSessionCloseC = Void Function(Pointer<Void>);
typedef _J2vSessionCloseDart = void Function(Pointer<Void>);

typedef _J2vSessionGetDimensionsC = Int32 Function(
    Pointer<Void>, Pointer<Uint32>, Pointer<Uint32>);
typedef _J2vSessionGetDimensionsDart = int Function(
    Pointer<Void>, Pointer<Uint32>, Pointer<Uint32>);

typedef _J2vSessionGetMetadataJsonC = Pointer<Utf8> Function(Pointer<Void>);
typedef _J2vSessionGetMetadataJsonDart = Pointer<Utf8> Function(Pointer<Void>);

typedef _J2vSessionGetFrameInfoJsonC = Pointer<Utf8> Function(
    Pointer<Void>, Double);
typedef _J2vSessionGetFrameInfoJsonDart = Pointer<Utf8> Function(
    Pointer<Void>, double);

typedef _J2vSessionFreeStringC = Void Function(Pointer<Utf8>);
typedef _J2vSessionFreeStringDart = void Function(Pointer<Utf8>);

typedef _J2vSessionRenderFrameRgbaC = Int32 Function(
    Pointer<Void>, Double, Pointer<Uint8>, IntPtr, Pointer<Double>);
typedef _J2vSessionRenderFrameRgbaDart = int Function(
    Pointer<Void>, double, Pointer<Uint8>, int, Pointer<Double>);

typedef _J2vSessionAudioPlayC = Int32 Function(Pointer<Void>, Double);
typedef _J2vSessionAudioPlayDart = int Function(Pointer<Void>, double);

typedef _J2vSessionAudioPauseC = Int32 Function(Pointer<Void>);
typedef _J2vSessionAudioPauseDart = int Function(Pointer<Void>);

typedef _J2vSessionAudioSeekC = Int32 Function(Pointer<Void>, Double);
typedef _J2vSessionAudioSeekDart = int Function(Pointer<Void>, double);

typedef _J2vSessionAudioSetVolumeC = Int32 Function(Pointer<Void>, Float);
typedef _J2vSessionAudioSetVolumeDart = int Function(Pointer<Void>, double);

typedef _J2vSessionAudioGetVolumeC = Float Function(Pointer<Void>);
typedef _J2vSessionAudioGetVolumeDart = double Function(Pointer<Void>);

typedef _J2vSessionAudioHasAudioC = Int32 Function(Pointer<Void>);
typedef _J2vSessionAudioHasAudioDart = int Function(Pointer<Void>);

typedef _J2vSessionSetRenderScaleC = Int32 Function(Pointer<Void>, Float);
typedef _J2vSessionSetRenderScaleDart = int Function(Pointer<Void>, double);

typedef _J2vSessionGetRenderDimensionsC = Int32 Function(
    Pointer<Void>, Pointer<Uint32>, Pointer<Uint32>);
typedef _J2vSessionGetRenderDimensionsDart = int Function(
    Pointer<Void>, Pointer<Uint32>, Pointer<Uint32>);

typedef _J2vSessionGetProjectTimelineJsonC = Pointer<Utf8> Function(Pointer<Void>);
typedef _J2vSessionGetProjectTimelineJsonDart = Pointer<Utf8> Function(Pointer<Void>);

typedef _J2vSessionGetNodeBoundsJsonC = Pointer<Utf8> Function(Pointer<Void>, Double);
typedef _J2vSessionGetNodeBoundsJsonDart = Pointer<Utf8> Function(Pointer<Void>, double);

typedef _J2vSessionGetNodeDetailsJsonC = Pointer<Utf8> Function(
    Pointer<Void>, Pointer<Utf8>, Double);
typedef _J2vSessionGetNodeDetailsJsonDart = Pointer<Utf8> Function(
    Pointer<Void>, Pointer<Utf8>, double);

typedef _J2vSessionHitTestC = Pointer<Utf8> Function(
    Pointer<Void>, Double, Float, Float);
typedef _J2vSessionHitTestDart = Pointer<Utf8> Function(
    Pointer<Void>, double, double, double);

typedef _J2vSessionApplyPatchC = Int32 Function(
    Pointer<Void>, Pointer<Utf8>, Pointer<Utf8>);
typedef _J2vSessionApplyPatchDart = int Function(
    Pointer<Void>, Pointer<Utf8>, Pointer<Utf8>);

typedef _J2vSessionUndoC = Int32 Function(Pointer<Void>);
typedef _J2vSessionUndoDart = int Function(Pointer<Void>);

typedef _J2vSessionRedoC = Int32 Function(Pointer<Void>);
typedef _J2vSessionRedoDart = int Function(Pointer<Void>);

typedef _J2vSessionCanUndoC = Int32 Function(Pointer<Void>);
typedef _J2vSessionCanUndoDart = int Function(Pointer<Void>);

typedef _J2vSessionCanRedoC = Int32 Function(Pointer<Void>);
typedef _J2vSessionCanRedoDart = int Function(Pointer<Void>);

typedef _J2vSessionGetUndoDescC = Pointer<Utf8> Function(Pointer<Void>);
typedef _J2vSessionGetUndoDescDart = Pointer<Utf8> Function(Pointer<Void>);

typedef _J2vSessionGetRedoDescC = Pointer<Utf8> Function(Pointer<Void>);
typedef _J2vSessionGetRedoDescDart = Pointer<Utf8> Function(Pointer<Void>);

typedef _J2vSessionGetNodeJsonPointerC = Pointer<Utf8> Function(
    Pointer<Void>, Pointer<Utf8>);
typedef _J2vSessionGetNodeJsonPointerDart = Pointer<Utf8> Function(
    Pointer<Void>, Pointer<Utf8>);

typedef _J2vSessionGetProjectJsonC = Pointer<Utf8> Function(Pointer<Void>);
typedef _J2vSessionGetProjectJsonDart = Pointer<Utf8> Function(Pointer<Void>);

typedef _J2vSessionSaveProjectC = Int32 Function(Pointer<Void>);
typedef _J2vSessionSaveProjectDart = int Function(Pointer<Void>);

typedef _J2vSessionAudioScrubC = Int32 Function(Pointer<Void>, Double);
typedef _J2vSessionAudioScrubDart = int Function(Pointer<Void>, double);

typedef _J2vSessionSplitNodeC = Int32 Function(
    Pointer<Void>, Pointer<Utf8>, Double, Bool);
typedef _J2vSessionSplitNodeDart = int Function(
    Pointer<Void>, Pointer<Utf8>, double, bool);

typedef _J2vSessionGetAssetsC = Pointer<Utf8> Function(Pointer<Void>);
typedef _J2vSessionGetAssetsDart = Pointer<Utf8> Function(Pointer<Void>);

typedef _J2vSessionGetTemplatesC = Pointer<Utf8> Function(Pointer<Void>);
typedef _J2vSessionGetTemplatesDart = Pointer<Utf8> Function(Pointer<Void>);

typedef _J2vSessionImportAssetC = Pointer<Utf8> Function(
    Pointer<Void>, Pointer<Utf8>, Pointer<Utf8>);
typedef _J2vSessionImportAssetDart = Pointer<Utf8> Function(
    Pointer<Void>, Pointer<Utf8>, Pointer<Utf8>);

class _OpenProjectParams {
  final String dylibPath;
  final String projectPath;
  final int callbackAddr;
  final String? optionsJson;

  const _OpenProjectParams({
    required this.dylibPath,
    required this.projectPath,
    required this.callbackAddr,
    this.optionsJson,
  });
}

int _openProjectWorker(_OpenProjectParams params) {
  final dylib = DynamicLibrary.open(params.dylibPath);
  final pathPtr = params.projectPath.toNativeUtf8();
  Pointer<Utf8>? optionsPtr;
  if (params.optionsJson != null && params.optionsJson!.isNotEmpty) {
    optionsPtr = params.optionsJson!.toNativeUtf8();
  }

  try {
    final cbPtr = params.callbackAddr != 0
        ? Pointer<Void>.fromAddress(params.callbackAddr)
        : nullptr;

    Pointer<Void> handle = nullptr;
    try {
      final openWithOptions = dylib.lookupFunction<
          _J2vSessionOpenWithOptionsC,
          _J2vSessionOpenWithOptionsDart>(
        'j2v_session_open_with_options',
      );
      handle = openWithOptions(
        pathPtr,
        optionsPtr ?? nullptr,
        cbPtr,
        nullptr,
      );
    } catch (_) {
      final openWithProgress = dylib.lookupFunction<
          _J2vSessionOpenWithProgressC,
          _J2vSessionOpenWithProgressDart>(
        'j2v_session_open_with_progress',
      );
      handle = openWithProgress(pathPtr, cbPtr, nullptr);
    }

    if (handle == nullptr) {
      String reason = '';
      try {
        final getLastError = dylib.lookupFunction<
            Pointer<Utf8> Function(),
            Pointer<Utf8> Function()>('j2v_session_get_last_error');
        final freeStr = dylib.lookupFunction<
            Void Function(Pointer<Utf8>),
            void Function(Pointer<Utf8>)>('j2v_session_free_string');
        final errPtr = getLastError();
        if (errPtr != nullptr) {
          reason = errPtr.toDartString();
          freeStr(errPtr);
        }
      } catch (_) {}
      final extra = reason.isNotEmpty ? ': $reason' : '';
      throw StateError('Failed to open J2V project at ${params.projectPath}$extra');
    }
    return handle.address;
  } finally {
    calloc.free(pathPtr);
    if (optionsPtr != null) {
      calloc.free(optionsPtr);
    }
  }
}

Future<int> _runOpenWorkerInIsolate(_OpenProjectParams params) {
  return Isolate.run(() => _openProjectWorker(params));
}

class SceneMetadata {
  final String id;
  final int index;
  final double startTime;
  final double duration;

  SceneMetadata({
    required this.id,
    required this.index,
    required this.startTime,
    required this.duration,
  });

  factory SceneMetadata.fromJson(Map<String, dynamic> json) {
    return SceneMetadata(
      id: json['id'] as String? ?? '',
      index: (json['index'] as num?)?.toInt() ?? 0,
      startTime: ((json['startTime'] ?? json['start_time']) as num?)?.toDouble() ?? 0.0,
      duration: (json['duration'] as num?)?.toDouble() ?? 0.0,
    );
  }
}

class ProjectMetadata {
  final String projectPath;
  final int width;
  final int height;
  final double fps;
  final double duration;
  final int totalFrames;
  final List<SceneMetadata> scenes;

  ProjectMetadata({
    required this.projectPath,
    required this.width,
    required this.height,
    required this.fps,
    required this.duration,
    required this.totalFrames,
    required this.scenes,
  });

  factory ProjectMetadata.fromJson(Map<String, dynamic> json) {
    final scenesList = (json['scenes'] as List? ?? [])
        .map((s) => SceneMetadata.fromJson(s as Map<String, dynamic>))
        .toList();

    return ProjectMetadata(
      projectPath: (json['projectPath'] ?? json['project_path']) as String? ?? '',
      width: (json['width'] as num?)?.toInt() ?? 1920,
      height: (json['height'] as num?)?.toInt() ?? 1080,
      fps: (json['fps'] as num?)?.toDouble() ?? 30.0,
      duration: (json['duration'] as num?)?.toDouble() ?? 0.0,
      totalFrames: ((json['totalFrames'] ?? json['total_frames']) as num?)?.toInt() ?? 0,
      scenes: scenesList,
    );
  }
}

class FrameInfo {
  final double currentTime;
  final int frameNumber;
  final int? primarySceneIndex;
  final String? primarySceneId;
  final double? primarySceneLocalTime;
  final bool isInTransition;

  FrameInfo({
    required this.currentTime,
    required this.frameNumber,
    this.primarySceneIndex,
    this.primarySceneId,
    this.primarySceneLocalTime,
    required this.isInTransition,
  });

  factory FrameInfo.fromJson(Map<String, dynamic> json) {
    return FrameInfo(
      currentTime: (json['currentTime'] as num).toDouble(),
      frameNumber: json['frameNumber'] as int,
      primarySceneIndex: json['primarySceneIndex'] as int?,
      primarySceneId: json['primarySceneId'] as String?,
      primarySceneLocalTime:
          (json['primarySceneLocalTime'] as num?)?.toDouble(),
      isInTransition: json['isInTransition'] as bool,
    );
  }
}

class WordTiming {
  final String text;
  final double start;
  final double end;
  final double score;
  final bool estimated;

  WordTiming({
    required this.text,
    required this.start,
    required this.end,
    this.score = 1.0,
    this.estimated = false,
  });

  factory WordTiming.fromJson(Map<String, dynamic> json) {
    return WordTiming(
      text: json['text'] as String? ?? '',
      start: (json['start'] as num?)?.toDouble() ?? 0.0,
      end: (json['end'] as num?)?.toDouble() ?? 0.0,
      score: (json['score'] as num?)?.toDouble() ?? 1.0,
      estimated: json['estimated'] as bool? ?? false,
    );
  }
}

class TimelineNodeInfo {
  final String id;
  final String tag;
  final String sceneId;
  final String jsonPointer;
  final double start;
  final double end;
  final double globalStart;
  final double globalEnd;
  final int depth;
  final bool isContainer;
  final bool hasAudio;
  final List<WordTiming> words;
  final String? content;
  final List<String> triggerBy;
  final String? durationExpr;
  final String? startExpr;
  final String? untilTarget;
  final List<TimelineNodeInfo> children;

  TimelineNodeInfo({
    required this.id,
    required this.tag,
    required this.sceneId,
    this.jsonPointer = '',
    required this.start,
    required this.end,
    required this.globalStart,
    required this.globalEnd,
    required this.depth,
    required this.isContainer,
    required this.hasAudio,
    required this.words,
    this.content,
    this.triggerBy = const [],
    this.durationExpr,
    this.startExpr,
    this.untilTarget,
    required this.children,
  });

  factory TimelineNodeInfo.fromJson(Map<String, dynamic> json) {
    final wordsList = (json['words'] as List? ?? [])
        .map((w) => WordTiming.fromJson(w as Map<String, dynamic>))
        .toList();
    final childrenList = (json['children'] as List? ?? [])
        .map((c) => TimelineNodeInfo.fromJson(c as Map<String, dynamic>))
        .toList();
    final triggerByList = (json['triggerBy'] as List? ?? [])
        .map((e) => e.toString())
        .toList();

    return TimelineNodeInfo(
      id: json['id'] as String? ?? '',
      tag: json['tag'] as String? ?? '',
      sceneId: json['sceneId'] as String? ?? '',
      jsonPointer: json['jsonPointer'] as String? ?? '',
      start: (json['start'] as num?)?.toDouble() ?? 0.0,
      end: (json['end'] as num?)?.toDouble() ?? 0.0,
      globalStart: (json['globalStart'] as num?)?.toDouble() ?? 0.0,
      globalEnd: (json['globalEnd'] as num?)?.toDouble() ?? 0.0,
      depth: (json['depth'] as num?)?.toInt() ?? 0,
      isContainer: json['isContainer'] as bool? ?? false,
      hasAudio: json['hasAudio'] as bool? ?? false,
      words: wordsList,
      content: json['content'] as String?,
      triggerBy: triggerByList,
      durationExpr: json['durationExpr'] as String?,
      startExpr: json['startExpr'] as String?,
      untilTarget: json['untilTarget'] as String?,
      children: childrenList,
    );
  }
}

class TimelineSceneInfo {
  final String id;
  final int index;
  final double startTime;
  final double duration;
  final String? background;
  final String? transitionKind;
  final double? transitionDuration;
  final List<TimelineNodeInfo> nodes;

  TimelineSceneInfo({
    required this.id,
    required this.index,
    required this.startTime,
    required this.duration,
    this.background,
    this.transitionKind,
    this.transitionDuration,
    required this.nodes,
  });

  factory TimelineSceneInfo.fromJson(Map<String, dynamic> json) {
    final nodesList = (json['nodes'] as List? ?? [])
        .map((n) => TimelineNodeInfo.fromJson(n as Map<String, dynamic>))
        .toList();

    return TimelineSceneInfo(
      id: json['id'] as String? ?? '',
      index: (json['index'] as num?)?.toInt() ?? 0,
      startTime: (json['startTime'] as num?)?.toDouble() ?? 0.0,
      duration: (json['duration'] as num?)?.toDouble() ?? 0.0,
      background: json['background'] as String?,
      transitionKind: json['transitionKind'] as String?,
      transitionDuration: (json['transitionDuration'] as num?)?.toDouble(),
      nodes: nodesList,
    );
  }
}

class ProjectTimelineData {
  final List<TimelineSceneInfo> scenes;
  final double totalDuration;
  final double fps;
  final int width;
  final int height;
  final List<double> waveform;

  ProjectTimelineData({
    required this.scenes,
    required this.totalDuration,
    required this.fps,
    required this.width,
    required this.height,
    required this.waveform,
  });

  factory ProjectTimelineData.fromJson(Map<String, dynamic> json) {
    final scenesList = (json['scenes'] as List? ?? [])
        .map((s) => TimelineSceneInfo.fromJson(s as Map<String, dynamic>))
        .toList();
    final waveformList = (json['waveform'] as List? ?? [])
        .map((w) => (w as num).toDouble())
        .toList();

    return ProjectTimelineData(
      scenes: scenesList,
      totalDuration: (json['totalDuration'] as num?)?.toDouble() ?? 0.0,
      fps: (json['fps'] as num?)?.toDouble() ?? 30.0,
      width: (json['width'] as num?)?.toInt() ?? 1920,
      height: (json['height'] as num?)?.toInt() ?? 1080,
      waveform: waveformList,
    );
  }
}

class NodeBoundsInfo {
  final String nodeId;
  final String tag;
  final String sceneId;
  final String jsonPointer;
  final double x;
  final double y;
  final double width;
  final double height;
  final bool isContainer;
  final int depth;

  NodeBoundsInfo({
    required this.nodeId,
    required this.tag,
    required this.sceneId,
    this.jsonPointer = '',
    required this.x,
    required this.y,
    required this.width,
    required this.height,
    required this.isContainer,
    required this.depth,
  });

  factory NodeBoundsInfo.fromJson(Map<String, dynamic> json) {
    return NodeBoundsInfo(
      nodeId: json['nodeId'] as String? ?? '',
      tag: json['tag'] as String? ?? '',
      sceneId: json['sceneId'] as String? ?? '',
      jsonPointer: json['jsonPointer'] as String? ?? '',
      x: (json['x'] as num?)?.toDouble() ?? 0.0,
      y: (json['y'] as num?)?.toDouble() ?? 0.0,
      width: (json['width'] as num?)?.toDouble() ?? 0.0,
      height: (json['height'] as num?)?.toDouble() ?? 0.0,
      isContainer: json['isContainer'] as bool? ?? false,
      depth: (json['depth'] as num?)?.toInt() ?? 0,
    );
  }
}

class ComputedNodeDetails {
  final String nodeId;
  final String tag;
  final String sceneId;
  final String jsonPointer;
  final List<double> activeInterval;
  final double computedX;
  final double computedY;
  final double computedWidth;
  final double computedHeight;
  final List<double> margin;
  final List<double> padding;
  final String? fontFamily;
  final double? fontSize;
  final int? fontWeight;
  final String? textColor;
  final String? background;
  final double? borderRadius;
  final double? opacity;
  final String? display;
  final String? flexDirection;
  final String? justifyContent;
  final String? alignItems;
  final String? animationIn;
  final String? animationOut;
  final Map<String, dynamic> attrs;
  final String? content;

  ComputedNodeDetails({
    required this.nodeId,
    required this.tag,
    required this.sceneId,
    this.jsonPointer = '',
    required this.activeInterval,
    required this.computedX,
    required this.computedY,
    required this.computedWidth,
    required this.computedHeight,
    required this.margin,
    required this.padding,
    this.fontFamily,
    this.fontSize,
    this.fontWeight,
    this.textColor,
    this.background,
    this.borderRadius,
    this.opacity,
    this.display,
    this.flexDirection,
    this.justifyContent,
    this.alignItems,
    this.animationIn,
    this.animationOut,
    required this.attrs,
    this.content,
  });

  factory ComputedNodeDetails.fromJson(Map<String, dynamic> json) {
    final activeList = (json['activeInterval'] as List? ?? [0.0, 0.0])
        .map((v) => (v as num).toDouble())
        .toList();
    final marginList = (json['margin'] as List? ?? [0.0, 0.0, 0.0, 0.0])
        .map((v) => (v as num).toDouble())
        .toList();
    final paddingList = (json['padding'] as List? ?? [0.0, 0.0, 0.0, 0.0])
        .map((v) => (v as num).toDouble())
        .toList();

    return ComputedNodeDetails(
      nodeId: json['nodeId'] as String? ?? '',
      tag: json['tag'] as String? ?? '',
      sceneId: json['sceneId'] as String? ?? '',
      jsonPointer: json['jsonPointer'] as String? ?? '',
      activeInterval: activeList,
      computedX: (json['computedX'] as num?)?.toDouble() ?? 0.0,
      computedY: (json['computedY'] as num?)?.toDouble() ?? 0.0,
      computedWidth: (json['computedWidth'] as num?)?.toDouble() ?? 0.0,
      computedHeight: (json['computedHeight'] as num?)?.toDouble() ?? 0.0,
      margin: marginList,
      padding: paddingList,
      fontFamily: json['fontFamily'] as String?,
      fontSize: (json['fontSize'] as num?)?.toDouble(),
      fontWeight: (json['fontWeight'] as num?)?.toInt(),
      textColor: json['textColor'] as String?,
      background: json['background'] as String?,
      borderRadius: (json['borderRadius'] as num?)?.toDouble(),
      opacity: (json['opacity'] as num?)?.toDouble(),
      display: json['display'] as String?,
      flexDirection: json['flexDirection'] as String?,
      justifyContent: json['justifyContent'] as String?,
      alignItems: json['alignItems'] as String?,
      animationIn: json['animationIn'] as String?,
      animationOut: json['animationOut'] as String?,
      attrs: (json['attrs'] as Map?)?.cast<String, dynamic>() ?? {},
      content: json['content'] as String?,
    );
  }
}

class ProjectAssetInfo {
  final String name;
  final String relativePath;
  final String absolutePath;
  final String assetType; // image, audio, video, font, lottie, other
  final int sizeBytes;
  final String extension;

  const ProjectAssetInfo({
    required this.name,
    required this.relativePath,
    required this.absolutePath,
    required this.assetType,
    required this.sizeBytes,
    required this.extension,
  });

  factory ProjectAssetInfo.fromJson(Map<String, dynamic> json) {
    return ProjectAssetInfo(
      name: json['name'] as String? ?? '',
      relativePath: json['relativePath'] as String? ?? '',
      absolutePath: json['absolutePath'] as String? ?? '',
      assetType: json['assetType'] as String? ?? 'other',
      sizeBytes: (json['sizeBytes'] as num?)?.toInt() ?? 0,
      extension: json['extension'] as String? ?? '',
    );
  }

  String get formattedSize {
    if (sizeBytes < 1024) return '$sizeBytes B';
    if (sizeBytes < 1024 * 1024) {
      return '${(sizeBytes / 1024).toStringAsFixed(1)} KB';
    }
    return '${(sizeBytes / (1024 * 1024)).toStringAsFixed(1)} MB';
  }
}

class ProjectTemplateInfo {
  final String tag;
  final String? description;
  final List<String> params;
  final String? sourcePath;

  const ProjectTemplateInfo({
    required this.tag,
    this.description,
    this.params = const [],
    this.sourcePath,
  });

  factory ProjectTemplateInfo.fromJson(Map<String, dynamic> json) {
    return ProjectTemplateInfo(
      tag: json['tag'] as String? ?? '',
      description: json['description'] as String?,
      params: (json['params'] as List<dynamic>?)
              ?.map((e) => e.toString())
              .toList() ??
          const [],
      sourcePath: json['sourcePath'] as String?,
    );
  }
}

class J2vSession {
  static DynamicLibrary? _dylib;
  static String? _resolvedDylibPath;

  static String get resolvedDylibPath {
    if (_resolvedDylibPath != null) return _resolvedDylibPath!;

    final candidatePaths = [
      'j2v_editor_core.dll',
      r'C:\rust\target\debug\j2v_editor_core.dll',
      r'C:\rust\target\release\j2v_editor_core.dll',
      'target/debug/j2v_editor_core.dll',
      'target/release/j2v_editor_core.dll',
      'libj2v_editor_core.so',
      'libj2v_editor_core.dylib',
    ];

    final exeDir = File(Platform.resolvedExecutable).parent.path;
    candidatePaths.insert(0, '$exeDir/j2v_editor_core.dll');

    for (final path in candidatePaths) {
      if (File(path).existsSync()) {
        _resolvedDylibPath = path;
        return path;
      }
    }

    _resolvedDylibPath = 'j2v_editor_core.dll';
    return _resolvedDylibPath!;
  }

  static DynamicLibrary get dylib {
    if (_dylib != null) return _dylib!;
    final path = resolvedDylibPath;
    try {
      _dylib = DynamicLibrary.open(path);
      return _dylib!;
    } catch (e) {
      throw StateError(
          'Could not load j2v_editor_core dynamic library from $path. Error: $e');
    }
  }

  static _J2vSessionOpenDart get _openFn =>
      dylib.lookupFunction<_J2vSessionOpenC, _J2vSessionOpenDart>(
          'j2v_session_open');

  static _J2vSessionCloseDart get _closeFn =>
      dylib.lookupFunction<_J2vSessionCloseC, _J2vSessionCloseDart>(
          'j2v_session_close');

  static _J2vSessionGetDimensionsDart get _getDimensionsFn =>
      dylib.lookupFunction<_J2vSessionGetDimensionsC,
          _J2vSessionGetDimensionsDart>('j2v_session_get_dimensions');

  static _J2vSessionGetMetadataJsonDart get _getMetadataFn =>
      dylib.lookupFunction<_J2vSessionGetMetadataJsonC,
          _J2vSessionGetMetadataJsonDart>('j2v_session_get_metadata_json');

  static _J2vSessionGetFrameInfoJsonDart get _getFrameInfoFn =>
      dylib.lookupFunction<_J2vSessionGetFrameInfoJsonC,
          _J2vSessionGetFrameInfoJsonDart>('j2v_session_get_frame_info_json');

  static _J2vSessionFreeStringDart get _freeStringFn =>
      dylib.lookupFunction<_J2vSessionFreeStringC, _J2vSessionFreeStringDart>(
          'j2v_session_free_string');

  static String? getLastError() {
    try {
      final getLastErrorFn = dylib.lookupFunction<
          Pointer<Utf8> Function(),
          Pointer<Utf8> Function()>('j2v_session_get_last_error');
      final errPtr = getLastErrorFn();
      if (errPtr != nullptr) {
        final msg = errPtr.toDartString();
        _freeStringFn(errPtr);
        return msg;
      }
    } catch (_) {}
    return null;
  }

  static _J2vSessionRenderFrameRgbaDart get _renderFrameFn =>
      dylib.lookupFunction<_J2vSessionRenderFrameRgbaC,
          _J2vSessionRenderFrameRgbaDart>('j2v_session_render_frame_rgba');

  static _J2vSessionAudioPlayDart get _audioPlayFn =>
      dylib.lookupFunction<_J2vSessionAudioPlayC, _J2vSessionAudioPlayDart>(
          'j2v_session_audio_play');

  static _J2vSessionAudioPauseDart get _audioPauseFn =>
      dylib.lookupFunction<_J2vSessionAudioPauseC, _J2vSessionAudioPauseDart>(
          'j2v_session_audio_pause');

  static _J2vSessionAudioSeekDart get _audioSeekFn =>
      dylib.lookupFunction<_J2vSessionAudioSeekC, _J2vSessionAudioSeekDart>(
          'j2v_session_audio_seek');

  static _J2vSessionAudioScrubDart get _audioScrubFn =>
      dylib.lookupFunction<_J2vSessionAudioScrubC, _J2vSessionAudioScrubDart>(
          'j2v_session_audio_scrub');

  static _J2vSessionAudioSetVolumeDart get _audioSetVolumeFn =>
      dylib.lookupFunction<_J2vSessionAudioSetVolumeC,
          _J2vSessionAudioSetVolumeDart>('j2v_session_audio_set_volume');

  static _J2vSessionAudioGetVolumeDart get _audioGetVolumeFn =>
      dylib.lookupFunction<_J2vSessionAudioGetVolumeC,
          _J2vSessionAudioGetVolumeDart>('j2v_session_audio_get_volume');

  static _J2vSessionAudioHasAudioDart get _audioHasAudioFn =>
      dylib.lookupFunction<_J2vSessionAudioHasAudioC,
          _J2vSessionAudioHasAudioDart>('j2v_session_audio_has_audio');

  static _J2vSessionSetRenderScaleDart get _setRenderScaleFn =>
      dylib.lookupFunction<_J2vSessionSetRenderScaleC,
          _J2vSessionSetRenderScaleDart>('j2v_session_set_render_scale');

  static _J2vSessionGetRenderDimensionsDart get _getRenderDimensionsFn =>
      dylib.lookupFunction<_J2vSessionGetRenderDimensionsC,
          _J2vSessionGetRenderDimensionsDart>(
          'j2v_session_get_render_dimensions');

  static _J2vSessionGetProjectTimelineJsonDart get _getProjectTimelineFn =>
      dylib.lookupFunction<_J2vSessionGetProjectTimelineJsonC,
          _J2vSessionGetProjectTimelineJsonDart>(
          'j2v_session_get_project_timeline_json');

  static _J2vSessionGetNodeBoundsJsonDart get _getNodeBoundsFn =>
      dylib.lookupFunction<_J2vSessionGetNodeBoundsJsonC,
          _J2vSessionGetNodeBoundsJsonDart>(
          'j2v_session_get_node_bounds_json');

  static _J2vSessionGetNodeDetailsJsonDart get _getNodeDetailsFn =>
      dylib.lookupFunction<_J2vSessionGetNodeDetailsJsonC,
          _J2vSessionGetNodeDetailsJsonDart>(
          'j2v_session_get_node_details_json');

  static _J2vSessionHitTestDart get _hitTestFn =>
      dylib.lookupFunction<_J2vSessionHitTestC, _J2vSessionHitTestDart>(
          'j2v_session_hit_test');

  static _J2vSessionApplyPatchDart get _applyPatchFn =>
      dylib.lookupFunction<_J2vSessionApplyPatchC, _J2vSessionApplyPatchDart>(
          'j2v_session_apply_patch');

  static _J2vSessionUndoDart get _undoFn =>
      dylib.lookupFunction<_J2vSessionUndoC, _J2vSessionUndoDart>(
          'j2v_session_undo');

  static _J2vSessionRedoDart get _redoFn =>
      dylib.lookupFunction<_J2vSessionRedoC, _J2vSessionRedoDart>(
          'j2v_session_redo');

  static _J2vSessionCanUndoDart get _canUndoFn =>
      dylib.lookupFunction<_J2vSessionCanUndoC, _J2vSessionCanUndoDart>(
          'j2v_session_can_undo');

  static _J2vSessionCanRedoDart get _canRedoFn =>
      dylib.lookupFunction<_J2vSessionCanRedoC, _J2vSessionCanRedoDart>(
          'j2v_session_can_redo');

  static _J2vSessionGetUndoDescDart get _getUndoDescFn =>
      dylib.lookupFunction<_J2vSessionGetUndoDescC, _J2vSessionGetUndoDescDart>(
          'j2v_session_get_undo_description');

  static _J2vSessionGetRedoDescDart get _getRedoDescFn =>
      dylib.lookupFunction<_J2vSessionGetRedoDescC, _J2vSessionGetRedoDescDart>(
          'j2v_session_get_redo_description');

  static _J2vSessionGetNodeJsonPointerDart get _getNodeJsonPointerFn =>
      dylib.lookupFunction<_J2vSessionGetNodeJsonPointerC,
          _J2vSessionGetNodeJsonPointerDart>(
          'j2v_session_get_node_json_pointer');

  static _J2vSessionGetProjectJsonDart get _getProjectJsonFn =>
      dylib.lookupFunction<_J2vSessionGetProjectJsonC,
          _J2vSessionGetProjectJsonDart>(
          'j2v_session_get_project_json');

  static _J2vSessionSaveProjectDart get _saveProjectFn =>
      dylib.lookupFunction<_J2vSessionSaveProjectC, _J2vSessionSaveProjectDart>(
          'j2v_session_save_project');

  static _J2vSessionSplitNodeDart get _splitNodeFn =>
      dylib.lookupFunction<_J2vSessionSplitNodeC, _J2vSessionSplitNodeDart>(
          'j2v_session_split_node');

  static _J2vSessionGetAssetsDart get _getAssetsFn =>
      dylib.lookupFunction<_J2vSessionGetAssetsC, _J2vSessionGetAssetsDart>(
          'j2v_session_get_assets');

  static _J2vSessionGetTemplatesDart get _getTemplatesFn =>
      dylib.lookupFunction<_J2vSessionGetTemplatesC, _J2vSessionGetTemplatesDart>(
          'j2v_session_get_templates');

  static _J2vSessionImportAssetDart get _importAssetFn =>
      dylib.lookupFunction<_J2vSessionImportAssetC, _J2vSessionImportAssetDart>(
          'j2v_session_import_asset');

  final Pointer<Void> _handle;
  final ProjectMetadata metadata;
  Pointer<Uint8>? _pixelBuffer;
  int _bufferSize = 0;
  int _renderWidth = 0;
  int _renderHeight = 0;
  double _renderScale = 1.0;
  final Pointer<Double> _renderMsPtr = calloc<Double>();

  int get renderWidth => _renderWidth;
  int get renderHeight => _renderHeight;
  double get renderScale => _renderScale;

  J2vSession._(this._handle, this.metadata) {
    _renderWidth = metadata.width;
    _renderHeight = metadata.height;
    _bufferSize = _renderWidth * _renderHeight * 4;
    _pixelBuffer = calloc<Uint8>(_bufferSize);
  }

  static Future<J2vSession> open(
    String projectPath, {
    void Function(String stage, double progress)? onProgress,
    String? optionsJson,
  }) async {
    final dylibPath = resolvedDylibPath;

    NativeCallable<_J2vProgressCallbackC>? nativeCallable;
    int callbackAddr = 0;
    if (onProgress != null) {
      nativeCallable = NativeCallable<_J2vProgressCallbackC>.listener(
        (int stageId, double progress, Pointer<Void> _) {
          final msg = (stageId >= 0 && stageId < kLoadingStageNames.length)
              ? kLoadingStageNames[stageId]
              : 'Processing...';
          onProgress(msg, progress);
        },
      );
      callbackAddr = nativeCallable.nativeFunction.address;
    }

    try {
      final handleAddr = await _runOpenWorkerInIsolate(
        _OpenProjectParams(
          dylibPath: dylibPath,
          projectPath: projectPath,
          callbackAddr: callbackAddr,
          optionsJson: optionsJson,
        ),
      );
      final handle = Pointer<Void>.fromAddress(handleAddr);
      final metaPtr = _getMetadataFn(handle);
      if (metaPtr == nullptr) {
        _closeFn(handle);
        throw StateError('Failed to get project metadata');
      }
      final metaJson = metaPtr.toDartString();
      _freeStringFn(metaPtr);
      final metaMap = json.decode(metaJson) as Map<String, dynamic>;
      final metadata = ProjectMetadata.fromJson(metaMap);

      return J2vSession._(handle, metadata);
    } finally {
      nativeCallable?.close();
    }
  }

  void setRenderScale(double scale) {
    _renderScale = scale.clamp(0.1, 1.0);
    _setRenderScaleFn(_handle, _renderScale);

    final wPtr = calloc<Uint32>();
    final hPtr = calloc<Uint32>();
    try {
      _getRenderDimensionsFn(_handle, wPtr, hPtr);
      _renderWidth = wPtr.value;
      _renderHeight = hPtr.value;
      final requiredSize = _renderWidth * _renderHeight * 4;
      if (_pixelBuffer == null || _bufferSize < requiredSize) {
        if (_pixelBuffer != null) {
          calloc.free(_pixelBuffer!);
        }
        _bufferSize = requiredSize;
        _pixelBuffer = calloc<Uint8>(_bufferSize);
      }
    } finally {
      calloc.free(wPtr);
      calloc.free(hPtr);
    }
  }

  void close() {
    if (_pixelBuffer != null) {
      calloc.free(_pixelBuffer!);
      _pixelBuffer = null;
    }
    calloc.free(_renderMsPtr);
    _closeFn(_handle);
  }

  void dispose() => close();

  FrameInfo seek(double timeSeconds) {
    final infoPtr = _getFrameInfoFn(_handle, timeSeconds);
    if (infoPtr == nullptr) {
      throw StateError('Failed to get frame info');
    }
    final infoJson = infoPtr.toDartString();
    _freeStringFn(infoPtr);
    final infoMap = json.decode(infoJson) as Map<String, dynamic>;
    return FrameInfo.fromJson(infoMap);
  }

  FrameInfo getFrameInfo(double timeSeconds) {
    return seek(timeSeconds);
  }

  Future<ui.Image> renderFrameImage(double timeSeconds,
      {Function(double latencyMs)? onLatency}) async {
    if (_pixelBuffer == null) {
      throw StateError('Session closed or unallocated buffer');
    }

    final code = _renderFrameFn(
      _handle,
      timeSeconds,
      _pixelBuffer!,
      _bufferSize,
      _renderMsPtr,
    );

    if (code != 0) {
      throw StateError('Rust render_frame_rgba failed with error code $code');
    }

    if (onLatency != null) {
      onLatency(_renderMsPtr.value);
    }

    final bytes = _pixelBuffer!.asTypedList(_renderWidth * _renderHeight * 4);
    final descriptor = ui.ImageDescriptor.raw(
      await ui.ImmutableBuffer.fromUint8List(Uint8List.fromList(bytes)),
      width: _renderWidth,
      height: _renderHeight,
      pixelFormat: ui.PixelFormat.rgba8888,
    );

    final codec = await descriptor.instantiateCodec();
    final frame = await codec.getNextFrame();
    return frame.image;
  }

  void audioPlay(double startSeconds) {
    _audioPlayFn(_handle, startSeconds);
  }

  void audioPause() {
    _audioPauseFn(_handle);
  }

  void audioSeek(double seconds) {
    _audioSeekFn(_handle, seconds);
  }

  void audioScrub(double seconds) {
    _audioScrubFn(_handle, seconds);
  }

  void audioSetVolume(double volume) {
    _audioSetVolumeFn(_handle, volume);
  }

  double audioGetVolume() {
    return _audioGetVolumeFn(_handle);
  }

  bool audioHasAudio() {
    return _audioHasAudioFn(_handle) != 0;
  }

  ProjectTimelineData getTimelineData() {
    final ptr = _getProjectTimelineFn(_handle);
    if (ptr == nullptr) {
      throw StateError('Failed to get project timeline data');
    }
    try {
      final jsonStr = ptr.toDartString();
      final map = json.decode(jsonStr) as Map<String, dynamic>;
      return ProjectTimelineData.fromJson(map);
    } finally {
      _freeStringFn(ptr);
    }
  }

  List<NodeBoundsInfo> getNodeBounds(double timeSeconds) {
    final ptr = _getNodeBoundsFn(_handle, timeSeconds);
    if (ptr == nullptr) return const [];
    try {
      final jsonStr = ptr.toDartString();
      final list = json.decode(jsonStr) as List? ?? [];
      return list
          .map((item) => NodeBoundsInfo.fromJson(item as Map<String, dynamic>))
          .toList();
    } finally {
      _freeStringFn(ptr);
    }
  }

  ComputedNodeDetails? getNodeDetails(String nodeId, double timeSeconds) {
    final nodeIdPtr = nodeId.toNativeUtf8();
    try {
      final ptr = _getNodeDetailsFn(_handle, nodeIdPtr, timeSeconds);
      if (ptr == nullptr) return null;
      try {
        final jsonStr = ptr.toDartString();
        final map = json.decode(jsonStr) as Map<String, dynamic>;
        return ComputedNodeDetails.fromJson(map);
      } finally {
        _freeStringFn(ptr);
      }
    } finally {
      calloc.free(nodeIdPtr);
    }
  }

  String? hitTest(double timeSeconds, double x, double y) {
    final ptr = _hitTestFn(_handle, timeSeconds, x, y);
    if (ptr == nullptr) return null;
    try {
      return ptr.toDartString();
    } finally {
      _freeStringFn(ptr);
    }
  }

  void applyPatch(String patchJson, [String description = 'Edit']) {
    final patchPtr = patchJson.toNativeUtf8();
    final descPtr = description.toNativeUtf8();
    try {
      final code = _applyPatchFn(_handle, patchPtr, descPtr);
      if (code != 0) {
        final err = getLastError() ?? 'Unknown error';
        throw StateError('Failed to apply RFC 6902 patch: $err');
      }
    } finally {
      calloc.free(patchPtr);
      calloc.free(descPtr);
    }
  }

  bool undo() {
    final code = _undoFn(_handle);
    if (code < 0) {
      final err = getLastError() ?? 'Unknown error';
      throw StateError('Failed to undo: $err');
    }
    return code == 1;
  }

  bool redo() {
    final code = _redoFn(_handle);
    if (code < 0) {
      final err = getLastError() ?? 'Unknown error';
      throw StateError('Failed to redo: $err');
    }
    return code == 1;
  }

  bool canUndo() {
    return _canUndoFn(_handle) != 0;
  }

  bool canRedo() {
    return _canRedoFn(_handle) != 0;
  }

  String? getUndoDescription() {
    final ptr = _getUndoDescFn(_handle);
    if (ptr == nullptr) return null;
    try {
      return ptr.toDartString();
    } finally {
      _freeStringFn(ptr);
    }
  }

  String? getRedoDescription() {
    final ptr = _getRedoDescFn(_handle);
    if (ptr == nullptr) return null;
    try {
      return ptr.toDartString();
    } finally {
      _freeStringFn(ptr);
    }
  }

  String? getNodeJsonPointer(String nodeId) {
    final idPtr = nodeId.toNativeUtf8();
    try {
      final ptr = _getNodeJsonPointerFn(_handle, idPtr);
      if (ptr == nullptr) return null;
      try {
        return ptr.toDartString();
      } finally {
        _freeStringFn(ptr);
      }
    } finally {
      calloc.free(idPtr);
    }
  }

  String getProjectJson() {
    final ptr = _getProjectJsonFn(_handle);
    if (ptr == nullptr) return '{}';
    try {
      return ptr.toDartString();
    } finally {
      _freeStringFn(ptr);
    }
  }

  void splitNode(String nodeIdOrPointer, double splitTime,
      {bool isGlobal = true}) {
    final targetPtr = nodeIdOrPointer.toNativeUtf8();
    try {
      final code = _splitNodeFn(_handle, targetPtr, splitTime, isGlobal);
      if (code != 0) {
        final err = getLastError() ?? 'Unknown error';
        throw StateError('Failed to split node: $err');
      }
    } finally {
      calloc.free(targetPtr);
    }
  }

  void saveProject() {
    final code = _saveProjectFn(_handle);
    if (code != 0) {
      final err = getLastError() ?? 'Unknown error';
      throw StateError('Failed to save project: $err');
    }
  }

  List<ProjectAssetInfo> getProjectAssets() {
    final ptr = _getAssetsFn(_handle);
    if (ptr == nullptr) return [];
    try {
      final jsonStr = ptr.toDartString();
      final list = jsonDecode(jsonStr) as List<dynamic>;
      return list
          .map((e) => ProjectAssetInfo.fromJson(e as Map<String, dynamic>))
          .toList();
    } finally {
      _freeStringFn(ptr);
    }
  }

  List<ProjectTemplateInfo> getProjectTemplates() {
    final ptr = _getTemplatesFn(_handle);
    if (ptr == nullptr) return [];
    try {
      final jsonStr = ptr.toDartString();
      final list = jsonDecode(jsonStr) as List<dynamic>;
      return list
          .map((e) => ProjectTemplateInfo.fromJson(e as Map<String, dynamic>))
          .toList();
    } finally {
      _freeStringFn(ptr);
    }
  }

  ProjectAssetInfo importAsset(String sourcePath, {String? targetSubfolder}) {
    final srcPtr = sourcePath.toNativeUtf8();
    final subPtr = targetSubfolder != null ? targetSubfolder.toNativeUtf8() : nullptr;
    try {
      final ptr = _importAssetFn(_handle, srcPtr, subPtr);
      if (ptr == nullptr) {
        final err = getLastError() ?? 'Unknown error';
        throw StateError('Failed to import asset: $err');
      }
      try {
        final jsonStr = ptr.toDartString();
        return ProjectAssetInfo.fromJson(
            jsonDecode(jsonStr) as Map<String, dynamic>);
      } finally {
        _freeStringFn(ptr);
      }
    } finally {
      calloc.free(srcPtr);
      if (subPtr != nullptr) calloc.free(subPtr);
    }
  }
}
