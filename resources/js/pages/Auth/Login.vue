<script setup lang="ts">
import { Head, useForm } from '@inertiajs/vue3';
import BrandMark from '@/components/BrandMark.vue';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Field, FieldError, FieldGroup, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { t, translateFieldError } from '@/i18n';

const form = useForm({ email: '', password: '' });

function updateEmail(value: string | number): void {
    form.email = String(value);
}

function updatePassword(value: string | number): void {
    form.password = String(value);
}

function submit(): void {
    form.post('/login', { onFinish: () => form.reset('password') });
}
</script>

<template>
    <Head :title="t('auth.ownerSignIn')" />
    <main class="flex min-h-screen items-center justify-center bg-background px-6 py-12 text-foreground">
        <Card class="w-full max-w-md">
            <CardHeader>
                <BrandMark class="mb-2" />
                <CardTitle class="text-2xl">{{ t('auth.welcome') }}</CardTitle>
                <CardDescription>{{ t('auth.description') }}</CardDescription>
            </CardHeader>
            <CardContent>
                <form class="flex flex-col gap-6" @submit.prevent="submit">
                    <FieldGroup>
                        <Field :data-invalid="form.errors.email ? 'true' : undefined">
                            <FieldLabel for="email">{{ t('auth.email') }}</FieldLabel>
                            <Input
                                id="email"
                                type="email"
                                autocomplete="username"
                                required
                                :model-value="form.email"
                                :aria-invalid="Boolean(form.errors.email)"
                                @update:model-value="updateEmail"
                            />
                            <FieldError v-if="form.errors.email">{{ translateFieldError('email') }}</FieldError>
                        </Field>
                        <Field :data-invalid="form.errors.password ? 'true' : undefined">
                            <FieldLabel for="password">{{ t('auth.password') }}</FieldLabel>
                            <Input
                                id="password"
                                type="password"
                                autocomplete="current-password"
                                required
                                :model-value="form.password"
                                :aria-invalid="Boolean(form.errors.password)"
                                @update:model-value="updatePassword"
                            />
                            <FieldError v-if="form.errors.password">{{ translateFieldError('password') }}</FieldError>
                        </Field>
                    </FieldGroup>
                    <Button type="submit" :disabled="form.processing">
                        {{ form.processing ? t('auth.signingIn') : t('auth.signIn') }}
                    </Button>
                </form>
            </CardContent>
        </Card>
    </main>
</template>
