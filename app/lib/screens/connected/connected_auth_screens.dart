import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

import '../../router/app_router.dart';
import '../../state/auth_controller.dart';
import '../../utils/formatters.dart';
import '../auth/create_profile_screen.dart';
import '../auth/otp_screen.dart';
import '../auth/phone_screen.dart';

class ConnectedPhoneScreen extends ConsumerWidget {
  const ConnectedPhoneScreen({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final auth = ref.watch(authControllerProvider);

    return PhoneScreen(
      isLoading: auth.isLoading,
      errorText: auth.error != null ? formatUserError(auth.error) : null,
      onSubmitPhone: (e164Phone) async {
        await ref.read(authControllerProvider.notifier).requestOtp(e164Phone);
        if (!context.mounted) return;
        final updated = ref.read(authControllerProvider);
        if (updated.error == null) {
          context.go(AppRoutes.authOtp);
        }
      },
    );
  }
}

class ConnectedOtpScreen extends ConsumerWidget {
  const ConnectedOtpScreen({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final auth = ref.watch(authControllerProvider);
    final phone = auth.pendingPhone ?? '';

    return OtpScreen(
      phoneNumber: phone,
      isLoading: auth.isLoading,
      errorText: auth.error != null ? formatUserError(auth.error) : null,
      onVerifyCode: (code) async {
        if (phone.isEmpty) {
          context.go(AppRoutes.authPhone);
          return;
        }
        final result = await ref
            .read(authControllerProvider.notifier)
            .verifyOtp(phone: phone, code: code);
        if (!context.mounted || result == null) return;
        if (result.isNewUser || !result.user.isProfileComplete) {
          context.go(AppRoutes.authProfileSetup);
        } else {
          context.go(AppRoutes.chats);
        }
      },
      onResendCode: () {
        if (phone.isNotEmpty) {
          ref.read(authControllerProvider.notifier).requestOtp(phone);
        }
      },
      onChangePhone: () {
        ref.read(authControllerProvider.notifier).clearError();
        context.go(AppRoutes.authPhone);
      },
    );
  }
}

class ConnectedCreateProfileScreen extends ConsumerStatefulWidget {
  const ConnectedCreateProfileScreen({super.key});

  @override
  ConsumerState<ConnectedCreateProfileScreen> createState() =>
      _ConnectedCreateProfileScreenState();
}

class _ConnectedCreateProfileScreenState
    extends ConsumerState<ConnectedCreateProfileScreen> {
  @override
  void initState() {
    super.initState();
    Future.microtask(
      () => ref.read(authControllerProvider.notifier).clearError(),
    );
  }

  @override
  Widget build(BuildContext context) {
    final auth = ref.watch(authControllerProvider);

    return CreateProfileScreen(
      isLoading: auth.isLoading,
      errorText: auth.error != null ? formatUserError(auth.error) : null,
      onCompleteProfile: (submission) async {
        final updated =
            await ref.read(authControllerProvider.notifier).completeProfile(
                  firstName: submission.firstName,
                  lastName: submission.lastName,
                  username: submission.username,
                  birthday: submission.birthDate,
                  avatarUrl: submission.avatarPath,
                  gender: submission.gender,
                );
        if (!context.mounted || updated == null) return;
        context.go(AppRoutes.chats);
      },
    );
  }
}
