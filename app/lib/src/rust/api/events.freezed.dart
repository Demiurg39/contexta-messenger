// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'events.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$ServerEvent {





@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is ServerEvent);
}


@override
int get hashCode => runtimeType.hashCode;

@override
String toString() {
    return 'ServerEvent()';
}


}

/// @nodoc
class $ServerEventCopyWith<$Res>  {
$ServerEventCopyWith(ServerEvent _, $Res Function(ServerEvent) __);
}


/// Adds pattern-matching-related methods to [ServerEvent].
extension ServerEventPatterns on ServerEvent {
/// A variant of `map` that fallback to returning `orElse`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeMap<TResult extends Object?>({TResult Function( ServerEvent_ConnectionStateChanged value)?  connectionStateChanged,TResult Function( ServerEvent_ChatCreated value)?  chatCreated,TResult Function( ServerEvent_MessageReceived value)?  messageReceived,TResult Function( ServerEvent_MessageUpdated value)?  messageUpdated,TResult Function( ServerEvent_MessageDeleted value)?  messageDeleted,TResult Function( ServerEvent_DeliveryStatusUpdated value)?  deliveryStatusUpdated,TResult Function( ServerEvent_TypingChanged value)?  typingChanged,TResult Function( ServerEvent_PresenceChanged value)?  presenceChanged,TResult Function( ServerEvent_ThreadUpdated value)?  threadUpdated,TResult Function( ServerEvent_MemoryExtracted value)?  memoryExtracted,TResult Function( ServerEvent_MemoryUpdated value)?  memoryUpdated,TResult Function( ServerEvent_FraudAlertRaised value)?  fraudAlertRaised,TResult Function( ServerEvent_TwinDraftSuggested value)?  twinDraftSuggested,TResult Function( ServerEvent_TwinNeedsOwner value)?  twinNeedsOwner,TResult Function( ServerEvent_TranscriptionFailed value)?  transcriptionFailed,required TResult orElse(),}){
final _that = this;
switch (_that) {
case ServerEvent_ConnectionStateChanged() when connectionStateChanged != null:
return connectionStateChanged(_that);case ServerEvent_ChatCreated() when chatCreated != null:
return chatCreated(_that);case ServerEvent_MessageReceived() when messageReceived != null:
return messageReceived(_that);case ServerEvent_MessageUpdated() when messageUpdated != null:
return messageUpdated(_that);case ServerEvent_MessageDeleted() when messageDeleted != null:
return messageDeleted(_that);case ServerEvent_DeliveryStatusUpdated() when deliveryStatusUpdated != null:
return deliveryStatusUpdated(_that);case ServerEvent_TypingChanged() when typingChanged != null:
return typingChanged(_that);case ServerEvent_PresenceChanged() when presenceChanged != null:
return presenceChanged(_that);case ServerEvent_ThreadUpdated() when threadUpdated != null:
return threadUpdated(_that);case ServerEvent_MemoryExtracted() when memoryExtracted != null:
return memoryExtracted(_that);case ServerEvent_MemoryUpdated() when memoryUpdated != null:
return memoryUpdated(_that);case ServerEvent_FraudAlertRaised() when fraudAlertRaised != null:
return fraudAlertRaised(_that);case ServerEvent_TwinDraftSuggested() when twinDraftSuggested != null:
return twinDraftSuggested(_that);case ServerEvent_TwinNeedsOwner() when twinNeedsOwner != null:
return twinNeedsOwner(_that);case ServerEvent_TranscriptionFailed() when transcriptionFailed != null:
return transcriptionFailed(_that);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// Callbacks receives the raw object, upcasted.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case final Subclass2 value:
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult map<TResult extends Object?>({required TResult Function( ServerEvent_ConnectionStateChanged value)  connectionStateChanged,required TResult Function( ServerEvent_ChatCreated value)  chatCreated,required TResult Function( ServerEvent_MessageReceived value)  messageReceived,required TResult Function( ServerEvent_MessageUpdated value)  messageUpdated,required TResult Function( ServerEvent_MessageDeleted value)  messageDeleted,required TResult Function( ServerEvent_DeliveryStatusUpdated value)  deliveryStatusUpdated,required TResult Function( ServerEvent_TypingChanged value)  typingChanged,required TResult Function( ServerEvent_PresenceChanged value)  presenceChanged,required TResult Function( ServerEvent_ThreadUpdated value)  threadUpdated,required TResult Function( ServerEvent_MemoryExtracted value)  memoryExtracted,required TResult Function( ServerEvent_MemoryUpdated value)  memoryUpdated,required TResult Function( ServerEvent_FraudAlertRaised value)  fraudAlertRaised,required TResult Function( ServerEvent_TwinDraftSuggested value)  twinDraftSuggested,required TResult Function( ServerEvent_TwinNeedsOwner value)  twinNeedsOwner,required TResult Function( ServerEvent_TranscriptionFailed value)  transcriptionFailed,}){
final _that = this;
switch (_that) {
case ServerEvent_ConnectionStateChanged():
return connectionStateChanged(_that);case ServerEvent_ChatCreated():
return chatCreated(_that);case ServerEvent_MessageReceived():
return messageReceived(_that);case ServerEvent_MessageUpdated():
return messageUpdated(_that);case ServerEvent_MessageDeleted():
return messageDeleted(_that);case ServerEvent_DeliveryStatusUpdated():
return deliveryStatusUpdated(_that);case ServerEvent_TypingChanged():
return typingChanged(_that);case ServerEvent_PresenceChanged():
return presenceChanged(_that);case ServerEvent_ThreadUpdated():
return threadUpdated(_that);case ServerEvent_MemoryExtracted():
return memoryExtracted(_that);case ServerEvent_MemoryUpdated():
return memoryUpdated(_that);case ServerEvent_FraudAlertRaised():
return fraudAlertRaised(_that);case ServerEvent_TwinDraftSuggested():
return twinDraftSuggested(_that);case ServerEvent_TwinNeedsOwner():
return twinNeedsOwner(_that);case ServerEvent_TranscriptionFailed():
return transcriptionFailed(_that);}
}
/// A variant of `map` that fallback to returning `null`.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case final Subclass value:
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>({TResult? Function( ServerEvent_ConnectionStateChanged value)?  connectionStateChanged,TResult? Function( ServerEvent_ChatCreated value)?  chatCreated,TResult? Function( ServerEvent_MessageReceived value)?  messageReceived,TResult? Function( ServerEvent_MessageUpdated value)?  messageUpdated,TResult? Function( ServerEvent_MessageDeleted value)?  messageDeleted,TResult? Function( ServerEvent_DeliveryStatusUpdated value)?  deliveryStatusUpdated,TResult? Function( ServerEvent_TypingChanged value)?  typingChanged,TResult? Function( ServerEvent_PresenceChanged value)?  presenceChanged,TResult? Function( ServerEvent_ThreadUpdated value)?  threadUpdated,TResult? Function( ServerEvent_MemoryExtracted value)?  memoryExtracted,TResult? Function( ServerEvent_MemoryUpdated value)?  memoryUpdated,TResult? Function( ServerEvent_FraudAlertRaised value)?  fraudAlertRaised,TResult? Function( ServerEvent_TwinDraftSuggested value)?  twinDraftSuggested,TResult? Function( ServerEvent_TwinNeedsOwner value)?  twinNeedsOwner,TResult? Function( ServerEvent_TranscriptionFailed value)?  transcriptionFailed,}){
final _that = this;
switch (_that) {
case ServerEvent_ConnectionStateChanged() when connectionStateChanged != null:
return connectionStateChanged(_that);case ServerEvent_ChatCreated() when chatCreated != null:
return chatCreated(_that);case ServerEvent_MessageReceived() when messageReceived != null:
return messageReceived(_that);case ServerEvent_MessageUpdated() when messageUpdated != null:
return messageUpdated(_that);case ServerEvent_MessageDeleted() when messageDeleted != null:
return messageDeleted(_that);case ServerEvent_DeliveryStatusUpdated() when deliveryStatusUpdated != null:
return deliveryStatusUpdated(_that);case ServerEvent_TypingChanged() when typingChanged != null:
return typingChanged(_that);case ServerEvent_PresenceChanged() when presenceChanged != null:
return presenceChanged(_that);case ServerEvent_ThreadUpdated() when threadUpdated != null:
return threadUpdated(_that);case ServerEvent_MemoryExtracted() when memoryExtracted != null:
return memoryExtracted(_that);case ServerEvent_MemoryUpdated() when memoryUpdated != null:
return memoryUpdated(_that);case ServerEvent_FraudAlertRaised() when fraudAlertRaised != null:
return fraudAlertRaised(_that);case ServerEvent_TwinDraftSuggested() when twinDraftSuggested != null:
return twinDraftSuggested(_that);case ServerEvent_TwinNeedsOwner() when twinNeedsOwner != null:
return twinNeedsOwner(_that);case ServerEvent_TranscriptionFailed() when transcriptionFailed != null:
return transcriptionFailed(_that);case _:
  return null;

}
}
/// A variant of `when` that fallback to an `orElse` callback.
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return orElse();
/// }
/// ```

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>({TResult Function( ConnectionState state)?  connectionStateChanged,TResult Function( ChatSummary chat)?  chatCreated,TResult Function( MessageDto message)?  messageReceived,TResult Function( MessageDto message)?  messageUpdated,TResult Function( UuidValue chatId,  UuidValue messageId)?  messageDeleted,TResult Function( UuidValue chatId,  UuidValue messageId,  DeliveryStatus status)?  deliveryStatusUpdated,TResult Function( UuidValue chatId,  UuidValue userId,  bool isTyping)?  typingChanged,TResult Function( UuidValue userId,  bool isOnline,  DateTime? lastSeenAt)?  presenceChanged,TResult Function( ThreadDto thread)?  threadUpdated,TResult Function( MemoryItemDto memory)?  memoryExtracted,TResult Function( MemoryItemDto memory)?  memoryUpdated,TResult Function( FraudAlertDto alert)?  fraudAlertRaised,TResult Function( UuidValue chatId,  String suggestedText)?  twinDraftSuggested,TResult Function( UuidValue chatId,  UuidValue messageId,  String reason)?  twinNeedsOwner,TResult Function( UuidValue chatId,  UuidValue messageId,  String reason)?  transcriptionFailed,required TResult orElse(),}) {final _that = this;
switch (_that) {
case ServerEvent_ConnectionStateChanged() when connectionStateChanged != null:
return connectionStateChanged(_that.state);case ServerEvent_ChatCreated() when chatCreated != null:
return chatCreated(_that.chat);case ServerEvent_MessageReceived() when messageReceived != null:
return messageReceived(_that.message);case ServerEvent_MessageUpdated() when messageUpdated != null:
return messageUpdated(_that.message);case ServerEvent_MessageDeleted() when messageDeleted != null:
return messageDeleted(_that.chatId,_that.messageId);case ServerEvent_DeliveryStatusUpdated() when deliveryStatusUpdated != null:
return deliveryStatusUpdated(_that.chatId,_that.messageId,_that.status);case ServerEvent_TypingChanged() when typingChanged != null:
return typingChanged(_that.chatId,_that.userId,_that.isTyping);case ServerEvent_PresenceChanged() when presenceChanged != null:
return presenceChanged(_that.userId,_that.isOnline,_that.lastSeenAt);case ServerEvent_ThreadUpdated() when threadUpdated != null:
return threadUpdated(_that.thread);case ServerEvent_MemoryExtracted() when memoryExtracted != null:
return memoryExtracted(_that.memory);case ServerEvent_MemoryUpdated() when memoryUpdated != null:
return memoryUpdated(_that.memory);case ServerEvent_FraudAlertRaised() when fraudAlertRaised != null:
return fraudAlertRaised(_that.alert);case ServerEvent_TwinDraftSuggested() when twinDraftSuggested != null:
return twinDraftSuggested(_that.chatId,_that.suggestedText);case ServerEvent_TwinNeedsOwner() when twinNeedsOwner != null:
return twinNeedsOwner(_that.chatId,_that.messageId,_that.reason);case ServerEvent_TranscriptionFailed() when transcriptionFailed != null:
return transcriptionFailed(_that.chatId,_that.messageId,_that.reason);case _:
  return orElse();

}
}
/// A `switch`-like method, using callbacks.
///
/// As opposed to `map`, this offers destructuring.
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case Subclass2(:final field2):
///     return ...;
/// }
/// ```

@optionalTypeArgs TResult when<TResult extends Object?>({required TResult Function( ConnectionState state)  connectionStateChanged,required TResult Function( ChatSummary chat)  chatCreated,required TResult Function( MessageDto message)  messageReceived,required TResult Function( MessageDto message)  messageUpdated,required TResult Function( UuidValue chatId,  UuidValue messageId)  messageDeleted,required TResult Function( UuidValue chatId,  UuidValue messageId,  DeliveryStatus status)  deliveryStatusUpdated,required TResult Function( UuidValue chatId,  UuidValue userId,  bool isTyping)  typingChanged,required TResult Function( UuidValue userId,  bool isOnline,  DateTime? lastSeenAt)  presenceChanged,required TResult Function( ThreadDto thread)  threadUpdated,required TResult Function( MemoryItemDto memory)  memoryExtracted,required TResult Function( MemoryItemDto memory)  memoryUpdated,required TResult Function( FraudAlertDto alert)  fraudAlertRaised,required TResult Function( UuidValue chatId,  String suggestedText)  twinDraftSuggested,required TResult Function( UuidValue chatId,  UuidValue messageId,  String reason)  twinNeedsOwner,required TResult Function( UuidValue chatId,  UuidValue messageId,  String reason)  transcriptionFailed,}) {final _that = this;
switch (_that) {
case ServerEvent_ConnectionStateChanged():
return connectionStateChanged(_that.state);case ServerEvent_ChatCreated():
return chatCreated(_that.chat);case ServerEvent_MessageReceived():
return messageReceived(_that.message);case ServerEvent_MessageUpdated():
return messageUpdated(_that.message);case ServerEvent_MessageDeleted():
return messageDeleted(_that.chatId,_that.messageId);case ServerEvent_DeliveryStatusUpdated():
return deliveryStatusUpdated(_that.chatId,_that.messageId,_that.status);case ServerEvent_TypingChanged():
return typingChanged(_that.chatId,_that.userId,_that.isTyping);case ServerEvent_PresenceChanged():
return presenceChanged(_that.userId,_that.isOnline,_that.lastSeenAt);case ServerEvent_ThreadUpdated():
return threadUpdated(_that.thread);case ServerEvent_MemoryExtracted():
return memoryExtracted(_that.memory);case ServerEvent_MemoryUpdated():
return memoryUpdated(_that.memory);case ServerEvent_FraudAlertRaised():
return fraudAlertRaised(_that.alert);case ServerEvent_TwinDraftSuggested():
return twinDraftSuggested(_that.chatId,_that.suggestedText);case ServerEvent_TwinNeedsOwner():
return twinNeedsOwner(_that.chatId,_that.messageId,_that.reason);case ServerEvent_TranscriptionFailed():
return transcriptionFailed(_that.chatId,_that.messageId,_that.reason);}
}
/// A variant of `when` that fallback to returning `null`
///
/// It is equivalent to doing:
/// ```dart
/// switch (sealedClass) {
///   case Subclass(:final field):
///     return ...;
///   case _:
///     return null;
/// }
/// ```

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>({TResult? Function( ConnectionState state)?  connectionStateChanged,TResult? Function( ChatSummary chat)?  chatCreated,TResult? Function( MessageDto message)?  messageReceived,TResult? Function( MessageDto message)?  messageUpdated,TResult? Function( UuidValue chatId,  UuidValue messageId)?  messageDeleted,TResult? Function( UuidValue chatId,  UuidValue messageId,  DeliveryStatus status)?  deliveryStatusUpdated,TResult? Function( UuidValue chatId,  UuidValue userId,  bool isTyping)?  typingChanged,TResult? Function( UuidValue userId,  bool isOnline,  DateTime? lastSeenAt)?  presenceChanged,TResult? Function( ThreadDto thread)?  threadUpdated,TResult? Function( MemoryItemDto memory)?  memoryExtracted,TResult? Function( MemoryItemDto memory)?  memoryUpdated,TResult? Function( FraudAlertDto alert)?  fraudAlertRaised,TResult? Function( UuidValue chatId,  String suggestedText)?  twinDraftSuggested,TResult? Function( UuidValue chatId,  UuidValue messageId,  String reason)?  twinNeedsOwner,TResult? Function( UuidValue chatId,  UuidValue messageId,  String reason)?  transcriptionFailed,}) {final _that = this;
switch (_that) {
case ServerEvent_ConnectionStateChanged() when connectionStateChanged != null:
return connectionStateChanged(_that.state);case ServerEvent_ChatCreated() when chatCreated != null:
return chatCreated(_that.chat);case ServerEvent_MessageReceived() when messageReceived != null:
return messageReceived(_that.message);case ServerEvent_MessageUpdated() when messageUpdated != null:
return messageUpdated(_that.message);case ServerEvent_MessageDeleted() when messageDeleted != null:
return messageDeleted(_that.chatId,_that.messageId);case ServerEvent_DeliveryStatusUpdated() when deliveryStatusUpdated != null:
return deliveryStatusUpdated(_that.chatId,_that.messageId,_that.status);case ServerEvent_TypingChanged() when typingChanged != null:
return typingChanged(_that.chatId,_that.userId,_that.isTyping);case ServerEvent_PresenceChanged() when presenceChanged != null:
return presenceChanged(_that.userId,_that.isOnline,_that.lastSeenAt);case ServerEvent_ThreadUpdated() when threadUpdated != null:
return threadUpdated(_that.thread);case ServerEvent_MemoryExtracted() when memoryExtracted != null:
return memoryExtracted(_that.memory);case ServerEvent_MemoryUpdated() when memoryUpdated != null:
return memoryUpdated(_that.memory);case ServerEvent_FraudAlertRaised() when fraudAlertRaised != null:
return fraudAlertRaised(_that.alert);case ServerEvent_TwinDraftSuggested() when twinDraftSuggested != null:
return twinDraftSuggested(_that.chatId,_that.suggestedText);case ServerEvent_TwinNeedsOwner() when twinNeedsOwner != null:
return twinNeedsOwner(_that.chatId,_that.messageId,_that.reason);case ServerEvent_TranscriptionFailed() when transcriptionFailed != null:
return transcriptionFailed(_that.chatId,_that.messageId,_that.reason);case _:
  return null;

}
}

}

/// @nodoc


class ServerEvent_ConnectionStateChanged extends ServerEvent {
  const ServerEvent_ConnectionStateChanged({required this.state}): super._();
  

 final  ConnectionState state;

/// Create a copy of ServerEvent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$ServerEvent_ConnectionStateChangedCopyWith<ServerEvent_ConnectionStateChanged> get copyWith => _$ServerEvent_ConnectionStateChangedCopyWithImpl<ServerEvent_ConnectionStateChanged>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is ServerEvent_ConnectionStateChanged&&(identical(other.state, state) || other.state == state));
}


@override
int get hashCode {
    return Object.hash(runtimeType,state);
}

@override
String toString() {
    return 'ServerEvent.connectionStateChanged(state: $state)';
}


}

/// @nodoc
abstract mixin class $ServerEvent_ConnectionStateChangedCopyWith<$Res> implements $ServerEventCopyWith<$Res> {
  factory $ServerEvent_ConnectionStateChangedCopyWith(ServerEvent_ConnectionStateChanged value, $Res Function(ServerEvent_ConnectionStateChanged) _then) = _$ServerEvent_ConnectionStateChangedCopyWithImpl;
@useResult
$Res call({
 ConnectionState state
});




}
/// @nodoc
class _$ServerEvent_ConnectionStateChangedCopyWithImpl<$Res>
    implements $ServerEvent_ConnectionStateChangedCopyWith<$Res> {
  _$ServerEvent_ConnectionStateChangedCopyWithImpl(this._self, this._then);

  final ServerEvent_ConnectionStateChanged _self;
  final $Res Function(ServerEvent_ConnectionStateChanged) _then;

/// Create a copy of ServerEvent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? state = null,}) {
  return _then(ServerEvent_ConnectionStateChanged(
state: null == state ? _self.state : state // ignore: cast_nullable_to_non_nullable
as ConnectionState,
  ));
}


}

/// @nodoc


class ServerEvent_ChatCreated extends ServerEvent {
  const ServerEvent_ChatCreated({required this.chat}): super._();
  

 final  ChatSummary chat;

/// Create a copy of ServerEvent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$ServerEvent_ChatCreatedCopyWith<ServerEvent_ChatCreated> get copyWith => _$ServerEvent_ChatCreatedCopyWithImpl<ServerEvent_ChatCreated>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is ServerEvent_ChatCreated&&(identical(other.chat, chat) || other.chat == chat));
}


@override
int get hashCode {
    return Object.hash(runtimeType,chat);
}

@override
String toString() {
    return 'ServerEvent.chatCreated(chat: $chat)';
}


}

/// @nodoc
abstract mixin class $ServerEvent_ChatCreatedCopyWith<$Res> implements $ServerEventCopyWith<$Res> {
  factory $ServerEvent_ChatCreatedCopyWith(ServerEvent_ChatCreated value, $Res Function(ServerEvent_ChatCreated) _then) = _$ServerEvent_ChatCreatedCopyWithImpl;
@useResult
$Res call({
 ChatSummary chat
});




}
/// @nodoc
class _$ServerEvent_ChatCreatedCopyWithImpl<$Res>
    implements $ServerEvent_ChatCreatedCopyWith<$Res> {
  _$ServerEvent_ChatCreatedCopyWithImpl(this._self, this._then);

  final ServerEvent_ChatCreated _self;
  final $Res Function(ServerEvent_ChatCreated) _then;

/// Create a copy of ServerEvent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? chat = null,}) {
  return _then(ServerEvent_ChatCreated(
chat: null == chat ? _self.chat : chat // ignore: cast_nullable_to_non_nullable
as ChatSummary,
  ));
}


}

/// @nodoc


class ServerEvent_MessageReceived extends ServerEvent {
  const ServerEvent_MessageReceived({required this.message}): super._();
  

 final  MessageDto message;

/// Create a copy of ServerEvent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$ServerEvent_MessageReceivedCopyWith<ServerEvent_MessageReceived> get copyWith => _$ServerEvent_MessageReceivedCopyWithImpl<ServerEvent_MessageReceived>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is ServerEvent_MessageReceived&&(identical(other.message, message) || other.message == message));
}


@override
int get hashCode {
    return Object.hash(runtimeType,message);
}

@override
String toString() {
    return 'ServerEvent.messageReceived(message: $message)';
}


}

/// @nodoc
abstract mixin class $ServerEvent_MessageReceivedCopyWith<$Res> implements $ServerEventCopyWith<$Res> {
  factory $ServerEvent_MessageReceivedCopyWith(ServerEvent_MessageReceived value, $Res Function(ServerEvent_MessageReceived) _then) = _$ServerEvent_MessageReceivedCopyWithImpl;
@useResult
$Res call({
 MessageDto message
});




}
/// @nodoc
class _$ServerEvent_MessageReceivedCopyWithImpl<$Res>
    implements $ServerEvent_MessageReceivedCopyWith<$Res> {
  _$ServerEvent_MessageReceivedCopyWithImpl(this._self, this._then);

  final ServerEvent_MessageReceived _self;
  final $Res Function(ServerEvent_MessageReceived) _then;

/// Create a copy of ServerEvent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? message = null,}) {
  return _then(ServerEvent_MessageReceived(
message: null == message ? _self.message : message // ignore: cast_nullable_to_non_nullable
as MessageDto,
  ));
}


}

/// @nodoc


class ServerEvent_MessageUpdated extends ServerEvent {
  const ServerEvent_MessageUpdated({required this.message}): super._();
  

 final  MessageDto message;

/// Create a copy of ServerEvent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$ServerEvent_MessageUpdatedCopyWith<ServerEvent_MessageUpdated> get copyWith => _$ServerEvent_MessageUpdatedCopyWithImpl<ServerEvent_MessageUpdated>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is ServerEvent_MessageUpdated&&(identical(other.message, message) || other.message == message));
}


@override
int get hashCode {
    return Object.hash(runtimeType,message);
}

@override
String toString() {
    return 'ServerEvent.messageUpdated(message: $message)';
}


}

/// @nodoc
abstract mixin class $ServerEvent_MessageUpdatedCopyWith<$Res> implements $ServerEventCopyWith<$Res> {
  factory $ServerEvent_MessageUpdatedCopyWith(ServerEvent_MessageUpdated value, $Res Function(ServerEvent_MessageUpdated) _then) = _$ServerEvent_MessageUpdatedCopyWithImpl;
@useResult
$Res call({
 MessageDto message
});




}
/// @nodoc
class _$ServerEvent_MessageUpdatedCopyWithImpl<$Res>
    implements $ServerEvent_MessageUpdatedCopyWith<$Res> {
  _$ServerEvent_MessageUpdatedCopyWithImpl(this._self, this._then);

  final ServerEvent_MessageUpdated _self;
  final $Res Function(ServerEvent_MessageUpdated) _then;

/// Create a copy of ServerEvent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? message = null,}) {
  return _then(ServerEvent_MessageUpdated(
message: null == message ? _self.message : message // ignore: cast_nullable_to_non_nullable
as MessageDto,
  ));
}


}

/// @nodoc


class ServerEvent_MessageDeleted extends ServerEvent {
  const ServerEvent_MessageDeleted({required this.chatId, required this.messageId}): super._();
  

 final  UuidValue chatId;
 final  UuidValue messageId;

/// Create a copy of ServerEvent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$ServerEvent_MessageDeletedCopyWith<ServerEvent_MessageDeleted> get copyWith => _$ServerEvent_MessageDeletedCopyWithImpl<ServerEvent_MessageDeleted>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is ServerEvent_MessageDeleted&&(identical(other.chatId, chatId) || other.chatId == chatId)&&(identical(other.messageId, messageId) || other.messageId == messageId));
}


@override
int get hashCode {
    return Object.hash(runtimeType,chatId,messageId);
}

@override
String toString() {
    return 'ServerEvent.messageDeleted(chatId: $chatId, messageId: $messageId)';
}


}

/// @nodoc
abstract mixin class $ServerEvent_MessageDeletedCopyWith<$Res> implements $ServerEventCopyWith<$Res> {
  factory $ServerEvent_MessageDeletedCopyWith(ServerEvent_MessageDeleted value, $Res Function(ServerEvent_MessageDeleted) _then) = _$ServerEvent_MessageDeletedCopyWithImpl;
@useResult
$Res call({
 UuidValue chatId, UuidValue messageId
});




}
/// @nodoc
class _$ServerEvent_MessageDeletedCopyWithImpl<$Res>
    implements $ServerEvent_MessageDeletedCopyWith<$Res> {
  _$ServerEvent_MessageDeletedCopyWithImpl(this._self, this._then);

  final ServerEvent_MessageDeleted _self;
  final $Res Function(ServerEvent_MessageDeleted) _then;

/// Create a copy of ServerEvent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? chatId = null,Object? messageId = null,}) {
  return _then(ServerEvent_MessageDeleted(
chatId: null == chatId ? _self.chatId : chatId // ignore: cast_nullable_to_non_nullable
as UuidValue,messageId: null == messageId ? _self.messageId : messageId // ignore: cast_nullable_to_non_nullable
as UuidValue,
  ));
}


}

/// @nodoc


class ServerEvent_DeliveryStatusUpdated extends ServerEvent {
  const ServerEvent_DeliveryStatusUpdated({required this.chatId, required this.messageId, required this.status}): super._();
  

 final  UuidValue chatId;
 final  UuidValue messageId;
 final  DeliveryStatus status;

/// Create a copy of ServerEvent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$ServerEvent_DeliveryStatusUpdatedCopyWith<ServerEvent_DeliveryStatusUpdated> get copyWith => _$ServerEvent_DeliveryStatusUpdatedCopyWithImpl<ServerEvent_DeliveryStatusUpdated>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is ServerEvent_DeliveryStatusUpdated&&(identical(other.chatId, chatId) || other.chatId == chatId)&&(identical(other.messageId, messageId) || other.messageId == messageId)&&(identical(other.status, status) || other.status == status));
}


@override
int get hashCode {
    return Object.hash(runtimeType,chatId,messageId,status);
}

@override
String toString() {
    return 'ServerEvent.deliveryStatusUpdated(chatId: $chatId, messageId: $messageId, status: $status)';
}


}

/// @nodoc
abstract mixin class $ServerEvent_DeliveryStatusUpdatedCopyWith<$Res> implements $ServerEventCopyWith<$Res> {
  factory $ServerEvent_DeliveryStatusUpdatedCopyWith(ServerEvent_DeliveryStatusUpdated value, $Res Function(ServerEvent_DeliveryStatusUpdated) _then) = _$ServerEvent_DeliveryStatusUpdatedCopyWithImpl;
@useResult
$Res call({
 UuidValue chatId, UuidValue messageId, DeliveryStatus status
});




}
/// @nodoc
class _$ServerEvent_DeliveryStatusUpdatedCopyWithImpl<$Res>
    implements $ServerEvent_DeliveryStatusUpdatedCopyWith<$Res> {
  _$ServerEvent_DeliveryStatusUpdatedCopyWithImpl(this._self, this._then);

  final ServerEvent_DeliveryStatusUpdated _self;
  final $Res Function(ServerEvent_DeliveryStatusUpdated) _then;

/// Create a copy of ServerEvent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? chatId = null,Object? messageId = null,Object? status = null,}) {
  return _then(ServerEvent_DeliveryStatusUpdated(
chatId: null == chatId ? _self.chatId : chatId // ignore: cast_nullable_to_non_nullable
as UuidValue,messageId: null == messageId ? _self.messageId : messageId // ignore: cast_nullable_to_non_nullable
as UuidValue,status: null == status ? _self.status : status // ignore: cast_nullable_to_non_nullable
as DeliveryStatus,
  ));
}


}

/// @nodoc


class ServerEvent_TypingChanged extends ServerEvent {
  const ServerEvent_TypingChanged({required this.chatId, required this.userId, required this.isTyping}): super._();
  

 final  UuidValue chatId;
 final  UuidValue userId;
 final  bool isTyping;

/// Create a copy of ServerEvent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$ServerEvent_TypingChangedCopyWith<ServerEvent_TypingChanged> get copyWith => _$ServerEvent_TypingChangedCopyWithImpl<ServerEvent_TypingChanged>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is ServerEvent_TypingChanged&&(identical(other.chatId, chatId) || other.chatId == chatId)&&(identical(other.userId, userId) || other.userId == userId)&&(identical(other.isTyping, isTyping) || other.isTyping == isTyping));
}


@override
int get hashCode {
    return Object.hash(runtimeType,chatId,userId,isTyping);
}

@override
String toString() {
    return 'ServerEvent.typingChanged(chatId: $chatId, userId: $userId, isTyping: $isTyping)';
}


}

/// @nodoc
abstract mixin class $ServerEvent_TypingChangedCopyWith<$Res> implements $ServerEventCopyWith<$Res> {
  factory $ServerEvent_TypingChangedCopyWith(ServerEvent_TypingChanged value, $Res Function(ServerEvent_TypingChanged) _then) = _$ServerEvent_TypingChangedCopyWithImpl;
@useResult
$Res call({
 UuidValue chatId, UuidValue userId, bool isTyping
});




}
/// @nodoc
class _$ServerEvent_TypingChangedCopyWithImpl<$Res>
    implements $ServerEvent_TypingChangedCopyWith<$Res> {
  _$ServerEvent_TypingChangedCopyWithImpl(this._self, this._then);

  final ServerEvent_TypingChanged _self;
  final $Res Function(ServerEvent_TypingChanged) _then;

/// Create a copy of ServerEvent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? chatId = null,Object? userId = null,Object? isTyping = null,}) {
  return _then(ServerEvent_TypingChanged(
chatId: null == chatId ? _self.chatId : chatId // ignore: cast_nullable_to_non_nullable
as UuidValue,userId: null == userId ? _self.userId : userId // ignore: cast_nullable_to_non_nullable
as UuidValue,isTyping: null == isTyping ? _self.isTyping : isTyping // ignore: cast_nullable_to_non_nullable
as bool,
  ));
}


}

/// @nodoc


class ServerEvent_PresenceChanged extends ServerEvent {
  const ServerEvent_PresenceChanged({required this.userId, required this.isOnline, this.lastSeenAt}): super._();
  

 final  UuidValue userId;
 final  bool isOnline;
 final  DateTime? lastSeenAt;

/// Create a copy of ServerEvent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$ServerEvent_PresenceChangedCopyWith<ServerEvent_PresenceChanged> get copyWith => _$ServerEvent_PresenceChangedCopyWithImpl<ServerEvent_PresenceChanged>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is ServerEvent_PresenceChanged&&(identical(other.userId, userId) || other.userId == userId)&&(identical(other.isOnline, isOnline) || other.isOnline == isOnline)&&(identical(other.lastSeenAt, lastSeenAt) || other.lastSeenAt == lastSeenAt));
}


@override
int get hashCode {
    return Object.hash(runtimeType,userId,isOnline,lastSeenAt);
}

@override
String toString() {
    return 'ServerEvent.presenceChanged(userId: $userId, isOnline: $isOnline, lastSeenAt: $lastSeenAt)';
}


}

/// @nodoc
abstract mixin class $ServerEvent_PresenceChangedCopyWith<$Res> implements $ServerEventCopyWith<$Res> {
  factory $ServerEvent_PresenceChangedCopyWith(ServerEvent_PresenceChanged value, $Res Function(ServerEvent_PresenceChanged) _then) = _$ServerEvent_PresenceChangedCopyWithImpl;
@useResult
$Res call({
 UuidValue userId, bool isOnline, DateTime? lastSeenAt
});




}
/// @nodoc
class _$ServerEvent_PresenceChangedCopyWithImpl<$Res>
    implements $ServerEvent_PresenceChangedCopyWith<$Res> {
  _$ServerEvent_PresenceChangedCopyWithImpl(this._self, this._then);

  final ServerEvent_PresenceChanged _self;
  final $Res Function(ServerEvent_PresenceChanged) _then;

/// Create a copy of ServerEvent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? userId = null,Object? isOnline = null,Object? lastSeenAt = freezed,}) {
  return _then(ServerEvent_PresenceChanged(
userId: null == userId ? _self.userId : userId // ignore: cast_nullable_to_non_nullable
as UuidValue,isOnline: null == isOnline ? _self.isOnline : isOnline // ignore: cast_nullable_to_non_nullable
as bool,lastSeenAt: freezed == lastSeenAt ? _self.lastSeenAt : lastSeenAt // ignore: cast_nullable_to_non_nullable
as DateTime?,
  ));
}


}

/// @nodoc


class ServerEvent_ThreadUpdated extends ServerEvent {
  const ServerEvent_ThreadUpdated({required this.thread}): super._();
  

 final  ThreadDto thread;

/// Create a copy of ServerEvent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$ServerEvent_ThreadUpdatedCopyWith<ServerEvent_ThreadUpdated> get copyWith => _$ServerEvent_ThreadUpdatedCopyWithImpl<ServerEvent_ThreadUpdated>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is ServerEvent_ThreadUpdated&&(identical(other.thread, thread) || other.thread == thread));
}


@override
int get hashCode {
    return Object.hash(runtimeType,thread);
}

@override
String toString() {
    return 'ServerEvent.threadUpdated(thread: $thread)';
}


}

/// @nodoc
abstract mixin class $ServerEvent_ThreadUpdatedCopyWith<$Res> implements $ServerEventCopyWith<$Res> {
  factory $ServerEvent_ThreadUpdatedCopyWith(ServerEvent_ThreadUpdated value, $Res Function(ServerEvent_ThreadUpdated) _then) = _$ServerEvent_ThreadUpdatedCopyWithImpl;
@useResult
$Res call({
 ThreadDto thread
});




}
/// @nodoc
class _$ServerEvent_ThreadUpdatedCopyWithImpl<$Res>
    implements $ServerEvent_ThreadUpdatedCopyWith<$Res> {
  _$ServerEvent_ThreadUpdatedCopyWithImpl(this._self, this._then);

  final ServerEvent_ThreadUpdated _self;
  final $Res Function(ServerEvent_ThreadUpdated) _then;

/// Create a copy of ServerEvent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? thread = null,}) {
  return _then(ServerEvent_ThreadUpdated(
thread: null == thread ? _self.thread : thread // ignore: cast_nullable_to_non_nullable
as ThreadDto,
  ));
}


}

/// @nodoc


class ServerEvent_MemoryExtracted extends ServerEvent {
  const ServerEvent_MemoryExtracted({required this.memory}): super._();
  

 final  MemoryItemDto memory;

/// Create a copy of ServerEvent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$ServerEvent_MemoryExtractedCopyWith<ServerEvent_MemoryExtracted> get copyWith => _$ServerEvent_MemoryExtractedCopyWithImpl<ServerEvent_MemoryExtracted>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is ServerEvent_MemoryExtracted&&(identical(other.memory, memory) || other.memory == memory));
}


@override
int get hashCode {
    return Object.hash(runtimeType,memory);
}

@override
String toString() {
    return 'ServerEvent.memoryExtracted(memory: $memory)';
}


}

/// @nodoc
abstract mixin class $ServerEvent_MemoryExtractedCopyWith<$Res> implements $ServerEventCopyWith<$Res> {
  factory $ServerEvent_MemoryExtractedCopyWith(ServerEvent_MemoryExtracted value, $Res Function(ServerEvent_MemoryExtracted) _then) = _$ServerEvent_MemoryExtractedCopyWithImpl;
@useResult
$Res call({
 MemoryItemDto memory
});




}
/// @nodoc
class _$ServerEvent_MemoryExtractedCopyWithImpl<$Res>
    implements $ServerEvent_MemoryExtractedCopyWith<$Res> {
  _$ServerEvent_MemoryExtractedCopyWithImpl(this._self, this._then);

  final ServerEvent_MemoryExtracted _self;
  final $Res Function(ServerEvent_MemoryExtracted) _then;

/// Create a copy of ServerEvent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? memory = null,}) {
  return _then(ServerEvent_MemoryExtracted(
memory: null == memory ? _self.memory : memory // ignore: cast_nullable_to_non_nullable
as MemoryItemDto,
  ));
}


}

/// @nodoc


class ServerEvent_MemoryUpdated extends ServerEvent {
  const ServerEvent_MemoryUpdated({required this.memory}): super._();
  

 final  MemoryItemDto memory;

/// Create a copy of ServerEvent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$ServerEvent_MemoryUpdatedCopyWith<ServerEvent_MemoryUpdated> get copyWith => _$ServerEvent_MemoryUpdatedCopyWithImpl<ServerEvent_MemoryUpdated>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is ServerEvent_MemoryUpdated&&(identical(other.memory, memory) || other.memory == memory));
}


@override
int get hashCode {
    return Object.hash(runtimeType,memory);
}

@override
String toString() {
    return 'ServerEvent.memoryUpdated(memory: $memory)';
}


}

/// @nodoc
abstract mixin class $ServerEvent_MemoryUpdatedCopyWith<$Res> implements $ServerEventCopyWith<$Res> {
  factory $ServerEvent_MemoryUpdatedCopyWith(ServerEvent_MemoryUpdated value, $Res Function(ServerEvent_MemoryUpdated) _then) = _$ServerEvent_MemoryUpdatedCopyWithImpl;
@useResult
$Res call({
 MemoryItemDto memory
});




}
/// @nodoc
class _$ServerEvent_MemoryUpdatedCopyWithImpl<$Res>
    implements $ServerEvent_MemoryUpdatedCopyWith<$Res> {
  _$ServerEvent_MemoryUpdatedCopyWithImpl(this._self, this._then);

  final ServerEvent_MemoryUpdated _self;
  final $Res Function(ServerEvent_MemoryUpdated) _then;

/// Create a copy of ServerEvent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? memory = null,}) {
  return _then(ServerEvent_MemoryUpdated(
memory: null == memory ? _self.memory : memory // ignore: cast_nullable_to_non_nullable
as MemoryItemDto,
  ));
}


}

/// @nodoc


class ServerEvent_FraudAlertRaised extends ServerEvent {
  const ServerEvent_FraudAlertRaised({required this.alert}): super._();
  

 final  FraudAlertDto alert;

/// Create a copy of ServerEvent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$ServerEvent_FraudAlertRaisedCopyWith<ServerEvent_FraudAlertRaised> get copyWith => _$ServerEvent_FraudAlertRaisedCopyWithImpl<ServerEvent_FraudAlertRaised>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is ServerEvent_FraudAlertRaised&&(identical(other.alert, alert) || other.alert == alert));
}


@override
int get hashCode {
    return Object.hash(runtimeType,alert);
}

@override
String toString() {
    return 'ServerEvent.fraudAlertRaised(alert: $alert)';
}


}

/// @nodoc
abstract mixin class $ServerEvent_FraudAlertRaisedCopyWith<$Res> implements $ServerEventCopyWith<$Res> {
  factory $ServerEvent_FraudAlertRaisedCopyWith(ServerEvent_FraudAlertRaised value, $Res Function(ServerEvent_FraudAlertRaised) _then) = _$ServerEvent_FraudAlertRaisedCopyWithImpl;
@useResult
$Res call({
 FraudAlertDto alert
});




}
/// @nodoc
class _$ServerEvent_FraudAlertRaisedCopyWithImpl<$Res>
    implements $ServerEvent_FraudAlertRaisedCopyWith<$Res> {
  _$ServerEvent_FraudAlertRaisedCopyWithImpl(this._self, this._then);

  final ServerEvent_FraudAlertRaised _self;
  final $Res Function(ServerEvent_FraudAlertRaised) _then;

/// Create a copy of ServerEvent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? alert = null,}) {
  return _then(ServerEvent_FraudAlertRaised(
alert: null == alert ? _self.alert : alert // ignore: cast_nullable_to_non_nullable
as FraudAlertDto,
  ));
}


}

/// @nodoc


class ServerEvent_TwinDraftSuggested extends ServerEvent {
  const ServerEvent_TwinDraftSuggested({required this.chatId, required this.suggestedText}): super._();
  

 final  UuidValue chatId;
 final  String suggestedText;

/// Create a copy of ServerEvent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$ServerEvent_TwinDraftSuggestedCopyWith<ServerEvent_TwinDraftSuggested> get copyWith => _$ServerEvent_TwinDraftSuggestedCopyWithImpl<ServerEvent_TwinDraftSuggested>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is ServerEvent_TwinDraftSuggested&&(identical(other.chatId, chatId) || other.chatId == chatId)&&(identical(other.suggestedText, suggestedText) || other.suggestedText == suggestedText));
}


@override
int get hashCode {
    return Object.hash(runtimeType,chatId,suggestedText);
}

@override
String toString() {
    return 'ServerEvent.twinDraftSuggested(chatId: $chatId, suggestedText: $suggestedText)';
}


}

/// @nodoc
abstract mixin class $ServerEvent_TwinDraftSuggestedCopyWith<$Res> implements $ServerEventCopyWith<$Res> {
  factory $ServerEvent_TwinDraftSuggestedCopyWith(ServerEvent_TwinDraftSuggested value, $Res Function(ServerEvent_TwinDraftSuggested) _then) = _$ServerEvent_TwinDraftSuggestedCopyWithImpl;
@useResult
$Res call({
 UuidValue chatId, String suggestedText
});




}
/// @nodoc
class _$ServerEvent_TwinDraftSuggestedCopyWithImpl<$Res>
    implements $ServerEvent_TwinDraftSuggestedCopyWith<$Res> {
  _$ServerEvent_TwinDraftSuggestedCopyWithImpl(this._self, this._then);

  final ServerEvent_TwinDraftSuggested _self;
  final $Res Function(ServerEvent_TwinDraftSuggested) _then;

/// Create a copy of ServerEvent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? chatId = null,Object? suggestedText = null,}) {
  return _then(ServerEvent_TwinDraftSuggested(
chatId: null == chatId ? _self.chatId : chatId // ignore: cast_nullable_to_non_nullable
as UuidValue,suggestedText: null == suggestedText ? _self.suggestedText : suggestedText // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class ServerEvent_TwinNeedsOwner extends ServerEvent {
  const ServerEvent_TwinNeedsOwner({required this.chatId, required this.messageId, required this.reason}): super._();
  

 final  UuidValue chatId;
 final  UuidValue messageId;
 final  String reason;

/// Create a copy of ServerEvent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$ServerEvent_TwinNeedsOwnerCopyWith<ServerEvent_TwinNeedsOwner> get copyWith => _$ServerEvent_TwinNeedsOwnerCopyWithImpl<ServerEvent_TwinNeedsOwner>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is ServerEvent_TwinNeedsOwner&&(identical(other.chatId, chatId) || other.chatId == chatId)&&(identical(other.messageId, messageId) || other.messageId == messageId)&&(identical(other.reason, reason) || other.reason == reason));
}


@override
int get hashCode {
    return Object.hash(runtimeType,chatId,messageId,reason);
}

@override
String toString() {
    return 'ServerEvent.twinNeedsOwner(chatId: $chatId, messageId: $messageId, reason: $reason)';
}


}

/// @nodoc
abstract mixin class $ServerEvent_TwinNeedsOwnerCopyWith<$Res> implements $ServerEventCopyWith<$Res> {
  factory $ServerEvent_TwinNeedsOwnerCopyWith(ServerEvent_TwinNeedsOwner value, $Res Function(ServerEvent_TwinNeedsOwner) _then) = _$ServerEvent_TwinNeedsOwnerCopyWithImpl;
@useResult
$Res call({
 UuidValue chatId, UuidValue messageId, String reason
});




}
/// @nodoc
class _$ServerEvent_TwinNeedsOwnerCopyWithImpl<$Res>
    implements $ServerEvent_TwinNeedsOwnerCopyWith<$Res> {
  _$ServerEvent_TwinNeedsOwnerCopyWithImpl(this._self, this._then);

  final ServerEvent_TwinNeedsOwner _self;
  final $Res Function(ServerEvent_TwinNeedsOwner) _then;

/// Create a copy of ServerEvent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? chatId = null,Object? messageId = null,Object? reason = null,}) {
  return _then(ServerEvent_TwinNeedsOwner(
chatId: null == chatId ? _self.chatId : chatId // ignore: cast_nullable_to_non_nullable
as UuidValue,messageId: null == messageId ? _self.messageId : messageId // ignore: cast_nullable_to_non_nullable
as UuidValue,reason: null == reason ? _self.reason : reason // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class ServerEvent_TranscriptionFailed extends ServerEvent {
  const ServerEvent_TranscriptionFailed({required this.chatId, required this.messageId, required this.reason}): super._();
  

 final  UuidValue chatId;
 final  UuidValue messageId;
 final  String reason;

/// Create a copy of ServerEvent
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$ServerEvent_TranscriptionFailedCopyWith<ServerEvent_TranscriptionFailed> get copyWith => _$ServerEvent_TranscriptionFailedCopyWithImpl<ServerEvent_TranscriptionFailed>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is ServerEvent_TranscriptionFailed&&(identical(other.chatId, chatId) || other.chatId == chatId)&&(identical(other.messageId, messageId) || other.messageId == messageId)&&(identical(other.reason, reason) || other.reason == reason));
}


@override
int get hashCode {
    return Object.hash(runtimeType,chatId,messageId,reason);
}

@override
String toString() {
    return 'ServerEvent.transcriptionFailed(chatId: $chatId, messageId: $messageId, reason: $reason)';
}


}

/// @nodoc
abstract mixin class $ServerEvent_TranscriptionFailedCopyWith<$Res> implements $ServerEventCopyWith<$Res> {
  factory $ServerEvent_TranscriptionFailedCopyWith(ServerEvent_TranscriptionFailed value, $Res Function(ServerEvent_TranscriptionFailed) _then) = _$ServerEvent_TranscriptionFailedCopyWithImpl;
@useResult
$Res call({
 UuidValue chatId, UuidValue messageId, String reason
});




}
/// @nodoc
class _$ServerEvent_TranscriptionFailedCopyWithImpl<$Res>
    implements $ServerEvent_TranscriptionFailedCopyWith<$Res> {
  _$ServerEvent_TranscriptionFailedCopyWithImpl(this._self, this._then);

  final ServerEvent_TranscriptionFailed _self;
  final $Res Function(ServerEvent_TranscriptionFailed) _then;

/// Create a copy of ServerEvent
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') $Res call({Object? chatId = null,Object? messageId = null,Object? reason = null,}) {
  return _then(ServerEvent_TranscriptionFailed(
chatId: null == chatId ? _self.chatId : chatId // ignore: cast_nullable_to_non_nullable
as UuidValue,messageId: null == messageId ? _self.messageId : messageId // ignore: cast_nullable_to_non_nullable
as UuidValue,reason: null == reason ? _self.reason : reason // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

// dart format on
