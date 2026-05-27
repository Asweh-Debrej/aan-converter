// Flat ESLint config. Strict, but pragmatic for an early-stage app.
import js from '@eslint/js';
import globals from 'globals';
import tseslint from 'typescript-eslint';
import react from 'eslint-plugin-react';
import reactHooks from 'eslint-plugin-react-hooks';
import jsxA11y from 'eslint-plugin-jsx-a11y';
import prettier from 'eslint-config-prettier';

export default tseslint.config(
  {
    ignores: [
      'dist',
      'node_modules',
      'src-tauri/target',
      'src-tauri/gen',
      'coverage',
      '.tauri',
      // Generated shadcn primitives have their own conventions; lint only the
      // composites we author.
      'src/components/ui/**',
      // Config files and one-off scripts are JS or live outside the typed
      // project graph; we lint them lightly via their own block below.
      'eslint.config.js',
      'postcss.config.js',
      'tailwind.config.ts',
      'vite.config.ts',
      'vitest.config.ts',
      'scripts/**',
    ],
  },
  js.configs.recommended,
  ...tseslint.configs.recommendedTypeChecked,
  {
    languageOptions: {
      ecmaVersion: 2022,
      sourceType: 'module',
      globals: { ...globals.browser, ...globals.es2022 },
      parserOptions: {
        project: ['./tsconfig.json', './tsconfig.node.json'],
        tsconfigRootDir: import.meta.dirname,
      },
    },
    plugins: {
      react,
      'react-hooks': reactHooks,
      'jsx-a11y': jsxA11y,
    },
    settings: { react: { version: 'detect' } },
    rules: {
      ...react.configs.recommended.rules,
      ...react.configs['jsx-runtime'].rules,
      ...reactHooks.configs.recommended.rules,
      ...jsxA11y.configs.recommended.rules,
      // We use TS for prop validation.
      'react/prop-types': 'off',
      'react/react-in-jsx-scope': 'off',
      // Allow `_`-prefixed unused vars for intentional signatures.
      '@typescript-eslint/no-unused-vars': ['error', { argsIgnorePattern: '^_', varsIgnorePattern: '^_' }],
      // Tauri APIs returning `any` from JSON IPC are wrapped; downgrade noise.
      '@typescript-eslint/no-explicit-any': 'warn',
    },
  },
  // Test files relax some rules.
  {
    files: ['**/*.test.{ts,tsx}', 'vitest.setup.ts'],
    rules: {
      '@typescript-eslint/no-explicit-any': 'off',
      '@typescript-eslint/no-unsafe-assignment': 'off',
      '@typescript-eslint/no-unsafe-member-access': 'off',
      '@typescript-eslint/no-unsafe-call': 'off',
    },
  },
  prettier,
);
