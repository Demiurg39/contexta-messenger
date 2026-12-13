// GENERATED CODE - DO NOT MODIFY BY HAND
// coverage:ignore-file
// ignore_for_file: type=lint, type=warning, deprecated_member_use, deprecated_member_use_from_same_package
// ignore_for_file: unused_element, deprecated_member_use, deprecated_member_use_from_same_package, use_function_type_syntax_for_parameters, unnecessary_const, avoid_init_to_null, invalid_override_different_default_values_named, prefer_expression_function_bodies, annotate_overrides, invalid_annotation_target, unnecessary_question_mark

part of 'api.dart';

// **************************************************************************
// FreezedGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// dart format off
T _$identity<T>(T value) => value;
/// @nodoc
mixin _$ContextaError {

 String get field0;
/// Create a copy of ContextaError
/// with the given fields replaced by the non-null parameter values.
@JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$ContextaErrorCopyWith<ContextaError> get copyWith => _$ContextaErrorCopyWithImpl<ContextaError>(this as ContextaError, _$identity);



@override
bool operator ==(Object other) {
  final _this = this as ContextaError;
  return identical(this, other) || (other.runtimeType == runtimeType&&other is ContextaError&&(identical(other.field0, _this.field0) || other.field0 == _this.field0));
}


@override
int get hashCode {
  final _this = this as ContextaError;
  return Object.hash(runtimeType,_this.field0);
}

@override
String toString() {
  final _this = this as ContextaError;
  return 'ContextaError(field0: ${_this.field0})';
}


}

/// @nodoc
abstract mixin class $ContextaErrorCopyWith<$Res>  {
  factory $ContextaErrorCopyWith(ContextaError value, $Res Function(ContextaError) _then) = _$ContextaErrorCopyWithImpl;
@useResult
$Res call({
 String field0
});




}
/// @nodoc
class _$ContextaErrorCopyWithImpl<$Res>
    implements $ContextaErrorCopyWith<$Res> {
  _$ContextaErrorCopyWithImpl(this._self, this._then);

  final ContextaError _self;
  final $Res Function(ContextaError) _then;

/// Create a copy of ContextaError
/// with the given fields replaced by the non-null parameter values.
@pragma('vm:prefer-inline') @override $Res call({Object? field0 = null,}) {
  return _then(_self.copyWith(
field0: null == field0 ? _self.field0 : field0 // ignore: cast_nullable_to_non_nullable
as String,
  ));
}

}


/// Adds pattern-matching-related methods to [ContextaError].
extension ContextaErrorPatterns on ContextaError {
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

@optionalTypeArgs TResult maybeMap<TResult extends Object?>({TResult Function( ContextaError_Validation value)?  validation,TResult Function( ContextaError_Unauthorized value)?  unauthorized,TResult Function( ContextaError_NotFound value)?  notFound,TResult Function( ContextaError_Conflict value)?  conflict,TResult Function( ContextaError_RateLimited value)?  rateLimited,TResult Function( ContextaError_Network value)?  network,TResult Function( ContextaError_Internal value)?  internal,required TResult orElse(),}){
final _that = this;
switch (_that) {
case ContextaError_Validation() when validation != null:
return validation(_that);case ContextaError_Unauthorized() when unauthorized != null:
return unauthorized(_that);case ContextaError_NotFound() when notFound != null:
return notFound(_that);case ContextaError_Conflict() when conflict != null:
return conflict(_that);case ContextaError_RateLimited() when rateLimited != null:
return rateLimited(_that);case ContextaError_Network() when network != null:
return network(_that);case ContextaError_Internal() when internal != null:
return internal(_that);case _:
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

@optionalTypeArgs TResult map<TResult extends Object?>({required TResult Function( ContextaError_Validation value)  validation,required TResult Function( ContextaError_Unauthorized value)  unauthorized,required TResult Function( ContextaError_NotFound value)  notFound,required TResult Function( ContextaError_Conflict value)  conflict,required TResult Function( ContextaError_RateLimited value)  rateLimited,required TResult Function( ContextaError_Network value)  network,required TResult Function( ContextaError_Internal value)  internal,}){
final _that = this;
switch (_that) {
case ContextaError_Validation():
return validation(_that);case ContextaError_Unauthorized():
return unauthorized(_that);case ContextaError_NotFound():
return notFound(_that);case ContextaError_Conflict():
return conflict(_that);case ContextaError_RateLimited():
return rateLimited(_that);case ContextaError_Network():
return network(_that);case ContextaError_Internal():
return internal(_that);}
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

@optionalTypeArgs TResult? mapOrNull<TResult extends Object?>({TResult? Function( ContextaError_Validation value)?  validation,TResult? Function( ContextaError_Unauthorized value)?  unauthorized,TResult? Function( ContextaError_NotFound value)?  notFound,TResult? Function( ContextaError_Conflict value)?  conflict,TResult? Function( ContextaError_RateLimited value)?  rateLimited,TResult? Function( ContextaError_Network value)?  network,TResult? Function( ContextaError_Internal value)?  internal,}){
final _that = this;
switch (_that) {
case ContextaError_Validation() when validation != null:
return validation(_that);case ContextaError_Unauthorized() when unauthorized != null:
return unauthorized(_that);case ContextaError_NotFound() when notFound != null:
return notFound(_that);case ContextaError_Conflict() when conflict != null:
return conflict(_that);case ContextaError_RateLimited() when rateLimited != null:
return rateLimited(_that);case ContextaError_Network() when network != null:
return network(_that);case ContextaError_Internal() when internal != null:
return internal(_that);case _:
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

@optionalTypeArgs TResult maybeWhen<TResult extends Object?>({TResult Function( String field0)?  validation,TResult Function( String field0)?  unauthorized,TResult Function( String field0)?  notFound,TResult Function( String field0)?  conflict,TResult Function( String field0)?  rateLimited,TResult Function( String field0)?  network,TResult Function( String field0)?  internal,required TResult orElse(),}) {final _that = this;
switch (_that) {
case ContextaError_Validation() when validation != null:
return validation(_that.field0);case ContextaError_Unauthorized() when unauthorized != null:
return unauthorized(_that.field0);case ContextaError_NotFound() when notFound != null:
return notFound(_that.field0);case ContextaError_Conflict() when conflict != null:
return conflict(_that.field0);case ContextaError_RateLimited() when rateLimited != null:
return rateLimited(_that.field0);case ContextaError_Network() when network != null:
return network(_that.field0);case ContextaError_Internal() when internal != null:
return internal(_that.field0);case _:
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

@optionalTypeArgs TResult when<TResult extends Object?>({required TResult Function( String field0)  validation,required TResult Function( String field0)  unauthorized,required TResult Function( String field0)  notFound,required TResult Function( String field0)  conflict,required TResult Function( String field0)  rateLimited,required TResult Function( String field0)  network,required TResult Function( String field0)  internal,}) {final _that = this;
switch (_that) {
case ContextaError_Validation():
return validation(_that.field0);case ContextaError_Unauthorized():
return unauthorized(_that.field0);case ContextaError_NotFound():
return notFound(_that.field0);case ContextaError_Conflict():
return conflict(_that.field0);case ContextaError_RateLimited():
return rateLimited(_that.field0);case ContextaError_Network():
return network(_that.field0);case ContextaError_Internal():
return internal(_that.field0);}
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

@optionalTypeArgs TResult? whenOrNull<TResult extends Object?>({TResult? Function( String field0)?  validation,TResult? Function( String field0)?  unauthorized,TResult? Function( String field0)?  notFound,TResult? Function( String field0)?  conflict,TResult? Function( String field0)?  rateLimited,TResult? Function( String field0)?  network,TResult? Function( String field0)?  internal,}) {final _that = this;
switch (_that) {
case ContextaError_Validation() when validation != null:
return validation(_that.field0);case ContextaError_Unauthorized() when unauthorized != null:
return unauthorized(_that.field0);case ContextaError_NotFound() when notFound != null:
return notFound(_that.field0);case ContextaError_Conflict() when conflict != null:
return conflict(_that.field0);case ContextaError_RateLimited() when rateLimited != null:
return rateLimited(_that.field0);case ContextaError_Network() when network != null:
return network(_that.field0);case ContextaError_Internal() when internal != null:
return internal(_that.field0);case _:
  return null;

}
}

}

/// @nodoc


class ContextaError_Validation extends ContextaError {
  const ContextaError_Validation(this.field0): super._();
  

@override final  String field0;

/// Create a copy of ContextaError
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$ContextaError_ValidationCopyWith<ContextaError_Validation> get copyWith => _$ContextaError_ValidationCopyWithImpl<ContextaError_Validation>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is ContextaError_Validation&&(identical(other.field0, field0) || other.field0 == field0));
}


@override
int get hashCode {
    return Object.hash(runtimeType,field0);
}

@override
String toString() {
    return 'ContextaError.validation(field0: $field0)';
}


}

/// @nodoc
abstract mixin class $ContextaError_ValidationCopyWith<$Res> implements $ContextaErrorCopyWith<$Res> {
  factory $ContextaError_ValidationCopyWith(ContextaError_Validation value, $Res Function(ContextaError_Validation) _then) = _$ContextaError_ValidationCopyWithImpl;
@override @useResult
$Res call({
 String field0
});




}
/// @nodoc
class _$ContextaError_ValidationCopyWithImpl<$Res>
    implements $ContextaError_ValidationCopyWith<$Res> {
  _$ContextaError_ValidationCopyWithImpl(this._self, this._then);

  final ContextaError_Validation _self;
  final $Res Function(ContextaError_Validation) _then;

/// Create a copy of ContextaError
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? field0 = null,}) {
  return _then(ContextaError_Validation(
null == field0 ? _self.field0 : field0 // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class ContextaError_Unauthorized extends ContextaError {
  const ContextaError_Unauthorized(this.field0): super._();
  

@override final  String field0;

/// Create a copy of ContextaError
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$ContextaError_UnauthorizedCopyWith<ContextaError_Unauthorized> get copyWith => _$ContextaError_UnauthorizedCopyWithImpl<ContextaError_Unauthorized>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is ContextaError_Unauthorized&&(identical(other.field0, field0) || other.field0 == field0));
}


@override
int get hashCode {
    return Object.hash(runtimeType,field0);
}

@override
String toString() {
    return 'ContextaError.unauthorized(field0: $field0)';
}


}

/// @nodoc
abstract mixin class $ContextaError_UnauthorizedCopyWith<$Res> implements $ContextaErrorCopyWith<$Res> {
  factory $ContextaError_UnauthorizedCopyWith(ContextaError_Unauthorized value, $Res Function(ContextaError_Unauthorized) _then) = _$ContextaError_UnauthorizedCopyWithImpl;
@override @useResult
$Res call({
 String field0
});




}
/// @nodoc
class _$ContextaError_UnauthorizedCopyWithImpl<$Res>
    implements $ContextaError_UnauthorizedCopyWith<$Res> {
  _$ContextaError_UnauthorizedCopyWithImpl(this._self, this._then);

  final ContextaError_Unauthorized _self;
  final $Res Function(ContextaError_Unauthorized) _then;

/// Create a copy of ContextaError
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? field0 = null,}) {
  return _then(ContextaError_Unauthorized(
null == field0 ? _self.field0 : field0 // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class ContextaError_NotFound extends ContextaError {
  const ContextaError_NotFound(this.field0): super._();
  

@override final  String field0;

/// Create a copy of ContextaError
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$ContextaError_NotFoundCopyWith<ContextaError_NotFound> get copyWith => _$ContextaError_NotFoundCopyWithImpl<ContextaError_NotFound>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is ContextaError_NotFound&&(identical(other.field0, field0) || other.field0 == field0));
}


@override
int get hashCode {
    return Object.hash(runtimeType,field0);
}

@override
String toString() {
    return 'ContextaError.notFound(field0: $field0)';
}


}

/// @nodoc
abstract mixin class $ContextaError_NotFoundCopyWith<$Res> implements $ContextaErrorCopyWith<$Res> {
  factory $ContextaError_NotFoundCopyWith(ContextaError_NotFound value, $Res Function(ContextaError_NotFound) _then) = _$ContextaError_NotFoundCopyWithImpl;
@override @useResult
$Res call({
 String field0
});




}
/// @nodoc
class _$ContextaError_NotFoundCopyWithImpl<$Res>
    implements $ContextaError_NotFoundCopyWith<$Res> {
  _$ContextaError_NotFoundCopyWithImpl(this._self, this._then);

  final ContextaError_NotFound _self;
  final $Res Function(ContextaError_NotFound) _then;

/// Create a copy of ContextaError
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? field0 = null,}) {
  return _then(ContextaError_NotFound(
null == field0 ? _self.field0 : field0 // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class ContextaError_Conflict extends ContextaError {
  const ContextaError_Conflict(this.field0): super._();
  

@override final  String field0;

/// Create a copy of ContextaError
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$ContextaError_ConflictCopyWith<ContextaError_Conflict> get copyWith => _$ContextaError_ConflictCopyWithImpl<ContextaError_Conflict>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is ContextaError_Conflict&&(identical(other.field0, field0) || other.field0 == field0));
}


@override
int get hashCode {
    return Object.hash(runtimeType,field0);
}

@override
String toString() {
    return 'ContextaError.conflict(field0: $field0)';
}


}

/// @nodoc
abstract mixin class $ContextaError_ConflictCopyWith<$Res> implements $ContextaErrorCopyWith<$Res> {
  factory $ContextaError_ConflictCopyWith(ContextaError_Conflict value, $Res Function(ContextaError_Conflict) _then) = _$ContextaError_ConflictCopyWithImpl;
@override @useResult
$Res call({
 String field0
});




}
/// @nodoc
class _$ContextaError_ConflictCopyWithImpl<$Res>
    implements $ContextaError_ConflictCopyWith<$Res> {
  _$ContextaError_ConflictCopyWithImpl(this._self, this._then);

  final ContextaError_Conflict _self;
  final $Res Function(ContextaError_Conflict) _then;

/// Create a copy of ContextaError
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? field0 = null,}) {
  return _then(ContextaError_Conflict(
null == field0 ? _self.field0 : field0 // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class ContextaError_RateLimited extends ContextaError {
  const ContextaError_RateLimited(this.field0): super._();
  

@override final  String field0;

/// Create a copy of ContextaError
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$ContextaError_RateLimitedCopyWith<ContextaError_RateLimited> get copyWith => _$ContextaError_RateLimitedCopyWithImpl<ContextaError_RateLimited>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is ContextaError_RateLimited&&(identical(other.field0, field0) || other.field0 == field0));
}


@override
int get hashCode {
    return Object.hash(runtimeType,field0);
}

@override
String toString() {
    return 'ContextaError.rateLimited(field0: $field0)';
}


}

/// @nodoc
abstract mixin class $ContextaError_RateLimitedCopyWith<$Res> implements $ContextaErrorCopyWith<$Res> {
  factory $ContextaError_RateLimitedCopyWith(ContextaError_RateLimited value, $Res Function(ContextaError_RateLimited) _then) = _$ContextaError_RateLimitedCopyWithImpl;
@override @useResult
$Res call({
 String field0
});




}
/// @nodoc
class _$ContextaError_RateLimitedCopyWithImpl<$Res>
    implements $ContextaError_RateLimitedCopyWith<$Res> {
  _$ContextaError_RateLimitedCopyWithImpl(this._self, this._then);

  final ContextaError_RateLimited _self;
  final $Res Function(ContextaError_RateLimited) _then;

/// Create a copy of ContextaError
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? field0 = null,}) {
  return _then(ContextaError_RateLimited(
null == field0 ? _self.field0 : field0 // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class ContextaError_Network extends ContextaError {
  const ContextaError_Network(this.field0): super._();
  

@override final  String field0;

/// Create a copy of ContextaError
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$ContextaError_NetworkCopyWith<ContextaError_Network> get copyWith => _$ContextaError_NetworkCopyWithImpl<ContextaError_Network>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is ContextaError_Network&&(identical(other.field0, field0) || other.field0 == field0));
}


@override
int get hashCode {
    return Object.hash(runtimeType,field0);
}

@override
String toString() {
    return 'ContextaError.network(field0: $field0)';
}


}

/// @nodoc
abstract mixin class $ContextaError_NetworkCopyWith<$Res> implements $ContextaErrorCopyWith<$Res> {
  factory $ContextaError_NetworkCopyWith(ContextaError_Network value, $Res Function(ContextaError_Network) _then) = _$ContextaError_NetworkCopyWithImpl;
@override @useResult
$Res call({
 String field0
});




}
/// @nodoc
class _$ContextaError_NetworkCopyWithImpl<$Res>
    implements $ContextaError_NetworkCopyWith<$Res> {
  _$ContextaError_NetworkCopyWithImpl(this._self, this._then);

  final ContextaError_Network _self;
  final $Res Function(ContextaError_Network) _then;

/// Create a copy of ContextaError
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? field0 = null,}) {
  return _then(ContextaError_Network(
null == field0 ? _self.field0 : field0 // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

/// @nodoc


class ContextaError_Internal extends ContextaError {
  const ContextaError_Internal(this.field0): super._();
  

@override final  String field0;

/// Create a copy of ContextaError
/// with the given fields replaced by the non-null parameter values.
@override @JsonKey(includeFromJson: false, includeToJson: false)
@pragma('vm:prefer-inline')
$ContextaError_InternalCopyWith<ContextaError_Internal> get copyWith => _$ContextaError_InternalCopyWithImpl<ContextaError_Internal>(this, _$identity);



@override
bool operator ==(Object other) {
    return identical(this, other) || (other.runtimeType == runtimeType&&other is ContextaError_Internal&&(identical(other.field0, field0) || other.field0 == field0));
}


@override
int get hashCode {
    return Object.hash(runtimeType,field0);
}

@override
String toString() {
    return 'ContextaError.internal(field0: $field0)';
}


}

/// @nodoc
abstract mixin class $ContextaError_InternalCopyWith<$Res> implements $ContextaErrorCopyWith<$Res> {
  factory $ContextaError_InternalCopyWith(ContextaError_Internal value, $Res Function(ContextaError_Internal) _then) = _$ContextaError_InternalCopyWithImpl;
@override @useResult
$Res call({
 String field0
});




}
/// @nodoc
class _$ContextaError_InternalCopyWithImpl<$Res>
    implements $ContextaError_InternalCopyWith<$Res> {
  _$ContextaError_InternalCopyWithImpl(this._self, this._then);

  final ContextaError_Internal _self;
  final $Res Function(ContextaError_Internal) _then;

/// Create a copy of ContextaError
/// with the given fields replaced by the non-null parameter values.
@override @pragma('vm:prefer-inline') $Res call({Object? field0 = null,}) {
  return _then(ContextaError_Internal(
null == field0 ? _self.field0 : field0 // ignore: cast_nullable_to_non_nullable
as String,
  ));
}


}

// dart format on
