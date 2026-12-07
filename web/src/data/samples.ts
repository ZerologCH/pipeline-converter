import type { Platform } from '../types';

export interface SampleFixture {
  filename: string;
  yaml: string;
}

export const GOLDEN_SAMPLES: Record<Platform, SampleFixture> = {
  'github-actions': {
    filename: '.github/workflows/ci.yml',
    yaml: `name: CI Build and Release

on:
  push:
    branches: [main]
  pull_request:
    branches: [main]
  schedule:
    - cron: '0 3 * * 1'

permissions:
  contents: read
  id-token: write

concurrency:
  group: ci-\${{ github.ref }}
  cancel-in-progress: true

jobs:
  test:
    runs-on: ubuntu-24.04
    timeout-minutes: 15
    strategy:
      fail-fast: false
      matrix:
        node: ['20', '22']
    steps:
      - name: Checkout repository
        uses: actions/checkout@11bd71901bbe5b1630ceea73d27597364c9af683
      - name: Setup Node.js
        uses: actions/setup-node@49933ea5288caeca8642d1e84afbd3f7d6820020
        with:
          node-version: \${{ matrix.node }}
          cache: npm
      - name: Install dependencies
        run: npm ci
      - name: Run unit tests
        run: npm test
      - name: Upload coverage report
        uses: actions/upload-artifact@ea165f8d65b6e75b540449e92b4886f43607fa02
        with:
          name: coverage-\${{ matrix.node }}
          path: coverage/
          retention-days: 7

  deploy:
    needs: [test]
    if: github.ref == 'refs/heads/main' && github.event_name == 'push'
    runs-on: ubuntu-24.04
    environment:
      name: production
      url: https://app.example.invalid
    env:
      DEPLOY_TOKEN: \${{ secrets.DEPLOY_TOKEN }}
      REGISTRY_USER: \${{ secrets.REGISTRY_USER }}
    steps:
      - name: Checkout repository
        uses: actions/checkout@11bd71901bbe5b1630ceea73d27597364c9af683
      - name: Deploy release
        run: ./scripts/deploy.sh --env production
`,
  },

  'gitlab-ci': {
    filename: '.gitlab-ci.yml',
    yaml: `stages:
  - test
  - build
  - deploy

default:
  image: node:22-alpine
  timeout: 15m

variables:
  NODE_ENV: test

cache:
  key: npm-\${CI_COMMIT_REF_SLUG}
  paths:
    - .npm/

unit_test:
  stage: test
  parallel:
    matrix:
      - NODE_VERSION: ["20", "22"]
  image: node:\${NODE_VERSION}-alpine
  before_script:
    - npm ci --cache .npm --prefer-offline
  script:
    - npm test
  artifacts:
    expire_in: 7 days
    paths:
      - coverage/
  rules:
    - if: '$CI_PIPELINE_SOURCE == "merge_request_event"'
    - if: '$CI_COMMIT_BRANCH == "main"'
    - if: '$CI_PIPELINE_SOURCE == "schedule"'

build_bundle:
  stage: build
  needs:
    - unit_test
  script:
    - npm ci --cache .npm --prefer-offline
    - npm run build
  artifacts:
    expire_in: 14 days
    paths:
      - dist/

deploy_production:
  stage: deploy
  needs:
    - build_bundle
  environment:
    name: production
    url: https://app.example.invalid
  when: manual
  variables:
    API_KEY: $PROD_API_KEY
  script:
    - ./scripts/deploy.sh --env production
  rules:
    - if: '$CI_COMMIT_BRANCH == "main"'
`,
  },

  'forgejo-actions': {
    filename: '.forgejo/workflows/ci.yml',
    yaml: `name: Forgejo CI Pipeline

on:
  push:
    branches: [main]
  pull_request:
    branches: [main]
  schedule:
    - cron: '30 2 * * *'

permissions:
  contents: read

jobs:
  build-and-test:
    runs-on: docker
    container:
      image: rust:1.85-bookworm
    strategy:
      matrix:
        target: [x86_64-unknown-linux-gnu, aarch64-unknown-linux-gnu]
    steps:
      - name: Checkout repository
        uses: https://code.forgejo.org/actions/checkout@v4
      - name: Restore cargo cache
        uses: actions/cache@v4
        with:
          path: |
            ~/.cargo/registry
            target
          key: cargo-\${{ matrix.target }}-\${{ hashFiles('**/Cargo.lock') }}
      - name: Run cargo tests
        run: cargo test --workspace
      - name: Upload build artifacts
        uses: actions/upload-artifact@v4
        with:
          name: binaries-\${{ matrix.target }}
          path: target/release/

  release:
    needs: [build-and-test]
    runs-on: docker
    environment: production
    env:
      RELEASE_TOKEN: \${{ secrets.RELEASE_TOKEN }}
    steps:
      - name: Publish release
        run: ./scripts/publish.sh
`,
  },

  'gitea-actions': {
    filename: '.gitea/workflows/ci.yml',
    yaml: `name: Gitea Actions CI

on:
  push:
    branches: [main]
  pull_request:
    branches: [main]
  schedule:
    - cron: '15 4 * * 1'

permissions:
  contents: read

jobs:
  test:
    runs-on: ubuntu-latest
    timeout-minutes: 15
    strategy:
      matrix:
        node: ['20', '22']
    steps:
      - name: Checkout repository
        uses: actions/checkout@11bd71901bbe5b1630ceea73d27597364c9af683
      - name: Setup Node.js
        uses: actions/setup-node@49933ea5288caeca8642d1e84afbd3f7d6820020
        with:
          node-version: \${{ matrix.node }}
          cache: npm
      - name: Install and test
        run: |
          npm ci
          npm test
      - name: Upload coverage
        uses: actions/upload-artifact@ea165f8d65b6e75b540449e92b4886f43607fa02
        with:
          name: coverage-\${{ matrix.node }}
          path: coverage/
          retention-days: 7

  deploy:
    needs: [test]
    if: gitea.ref == 'refs/heads/main' && gitea.event_name == 'push'
    runs-on: ubuntu-latest
    environment: production
    env:
      DEPLOY_TOKEN: \${{ secrets.DEPLOY_TOKEN }}
    steps:
      - name: Checkout repository
        uses: actions/checkout@11bd71901bbe5b1630ceea73d27597364c9af683
      - name: Deploy release
        run: ./scripts/deploy.sh --env production
`,
  },

  'woodpecker-ci': {
    filename: '.woodpecker.yml',
    yaml: `when:
  - event: push
    branch: [main]
  - event: pull_request
  - event: cron
    cron: nightly

matrix:
  GO_VERSION:
    - '1.23'
    - '1.24'

steps:
  - name: test
    image: golang:\${GO_VERSION}-alpine
    commands:
      - go test -race ./...
      - go vet ./...

  - name: build
    image: golang:\${GO_VERSION}-alpine
    depends_on:
      - test
    commands:
      - CGO_ENABLED=0 go build -o dist/app ./cmd/app

  - name: deploy
    image: alpine:3.21
    depends_on:
      - build
    when:
      event: push
      branch: main
    environment:
      DEPLOY_ENV: production
    secrets:
      - deploy_token
      - registry_password
    commands:
      - ./scripts/deploy.sh --env production
`,
  },

  'drone-ci': {
    filename: '.drone.yml',
    yaml: `kind: pipeline
type: docker
name: default

trigger:
  branch:
    - main
  event:
    - push
    - pull_request

services:
  - name: cache-redis
    image: redis:7-alpine

steps:
  - name: test
    image: golang:1.24-alpine
    environment:
      REDIS_HOST: cache-redis
    commands:
      - go test -race ./...
      - go vet ./...

  - name: build
    image: golang:1.24-alpine
    depends_on:
      - test
    commands:
      - CGO_ENABLED=0 go build -o dist/app ./cmd/app

  - name: deploy
    image: alpine:3.21
    depends_on:
      - build
    environment:
      DEPLOY_ENV: production
      DEPLOY_TOKEN:
        from_secret: deploy_token
      REGISTRY_PASSWORD:
        from_secret: registry_password
    when:
      branch:
        - main
      event:
        - push
        - promote
    commands:
      - ./scripts/deploy.sh --env production
`,
  },

  'jenkins-declarative': {
    filename: 'Jenkinsfile',
    yaml: `pipeline {
    agent {
        docker {
            image 'node:22-alpine'
        }
    }

    triggers {
        cron('0 3 * * 1')
    }

    options {
        timeout(time: 15, unit: 'MINUTES')
        disableConcurrentBuilds()
    }

    environment {
        NODE_ENV = 'test'
        NPM_TOKEN = credentials('NPM_TOKEN')
    }

    stages {
        stage('Test') {
            matrix {
                axes {
                    axis {
                        name 'NODE_VERSION'
                        values '20', '22'
                    }
                }
                stages {
                    stage('Unit Tests') {
                        steps {
                            sh 'npm ci'
                            sh 'npm test'
                        }
                    }
                }
            }
        }

        stage('Build') {
            steps {
                sh 'npm run build'
                archiveArtifacts artifacts: 'dist/**', fingerprint: true
            }
        }

        stage('Deploy Production') {
            when {
                branch 'main'
            }
            input {
                message 'Approve production deploy?'
            }
            steps {
                withCredentials([string(credentialsId: 'DEPLOY_TOKEN', variable: 'DEPLOY_TOKEN')]) {
                    sh './scripts/deploy.sh --env production'
                }
            }
        }
    }
}
`,
  },

  'azure-pipelines': {
    filename: 'azure-pipelines.yml',
    yaml: `trigger:
  branches:
    include:
      - main

pr:
  branches:
    include:
      - main

schedules:
  - cron: '0 3 * * 1'
    displayName: Weekly Monday build
    branches:
      include:
        - main
    always: true

pool:
  vmImage: 'ubuntu-latest'

variables:
  NODE_ENV: test

stages:
  - stage: Test
    displayName: Test and Build
    jobs:
      - job: UnitTest
        displayName: Run Unit Tests
        timeoutInMinutes: 15
        strategy:
          matrix:
            node20:
              NODE_VERSION: '20'
            node22:
              NODE_VERSION: '22'
        steps:
          - checkout: self
            persistCredentials: false
          - task: Cache@2
            displayName: Cache npm packages
            inputs:
              key: 'npm | "$(Agent.OS)" | package-lock.json'
              path: $(Pipeline.Workspace)/.npm
          - script: |
              npm ci --cache $(Pipeline.Workspace)/.npm --prefer-offline
              npm test
            displayName: Install dependencies and run tests
          - task: PublishPipelineArtifact@1
            displayName: Publish coverage artifact
            inputs:
              targetPath: coverage/
              artifact: coverage-$(NODE_VERSION)

  - stage: Deploy
    displayName: Deploy Production
    dependsOn: Test
    condition: and(succeeded(), eq(variables['Build.SourceBranch'], 'refs/heads/main'))
    jobs:
      - deployment: DeployProduction
        displayName: Deploy to Production
        environment: production
        strategy:
          runOnce:
            deploy:
              steps:
                - checkout: self
                  persistCredentials: false
                - script: ./scripts/deploy.sh --env production
                  displayName: Deploy release
                  env:
                    DEPLOY_TOKEN: $(DEPLOY_TOKEN)
`,
  },

  'bitbucket-pipelines': {
    filename: 'bitbucket-pipelines.yml',
    yaml: `image: node:22-alpine

definitions:
  services:
    postgres:
      image: postgres:16-alpine
      variables:
        POSTGRES_DB: app_test
        POSTGRES_USER: ci_user
        POSTGRES_HOST_AUTH_METHOD: trust

pipelines:
  default:
    - parallel:
        - step:
            name: Lint and Typecheck
            caches:
              - node
            script:
              - npm ci
              - npm run lint
        - step:
            name: Integration Tests
            caches:
              - node
            services:
              - postgres
            script:
              - npm ci
              - npm test
            artifacts:
              - coverage/**

  branches:
    main:
      - step:
          name: Build Production Bundle
          caches:
            - node
          script:
            - npm ci
            - npm run build
          artifacts:
            - dist/**
      - step:
          name: Deploy Production
          deployment: production
          trigger: manual
          script:
            - ./scripts/deploy.sh --env production --token "$DEPLOY_TOKEN"
`,
  },

  circleci: {
    filename: '.circleci/config.yml',
    yaml: `version: 2.1

jobs:
  test:
    docker:
      - image: cimg/node:22.0
      - image: postgres:16-alpine
        environment:
          POSTGRES_DB: app_test
          POSTGRES_USER: ci_user
          POSTGRES_HOST_AUTH_METHOD: trust
    steps:
      - checkout
      - restore_cache:
          keys:
            - npm-v1-{{ checksum "package-lock.json" }}
            - npm-v1-
      - run:
          name: Install dependencies and run tests
          command: |
            npm ci
            npm test
      - save_cache:
          key: npm-v1-{{ checksum "package-lock.json" }}
          paths:
            - ~/.npm
      - store_artifacts:
          path: coverage
          destination: coverage-report

  build:
    docker:
      - image: cimg/node:22.0
    steps:
      - checkout
      - restore_cache:
          keys:
            - npm-v1-{{ checksum "package-lock.json" }}
            - npm-v1-
      - run:
          name: Build production bundle
          command: |
            npm ci
            npm run build
      - store_artifacts:
          path: dist
          destination: dist-bundle

  deploy:
    docker:
      - image: cimg/node:22.0
    steps:
      - checkout
      - run:
          name: Deploy production release
          command: ./scripts/deploy.sh --env production --token "$DEPLOY_TOKEN"

workflows:
  build-test-deploy:
    jobs:
      - test
      - build:
          requires:
            - test
      - approve-production:
          type: approval
          requires:
            - build
          filters:
            branches:
              only: main
      - deploy:
          requires:
            - approve-production
          context:
            - production-secrets
          filters:
            branches:
              only: main
`,
  },

  tekton: {
    filename: 'pipeline.yaml',
    yaml: `apiVersion: tekton.dev/v1
kind: Pipeline
metadata:
  name: ci-build-and-deploy
spec:
  workspaces:
    - name: shared-workspace
  tasks:
    - name: test
      workspaces:
        - name: source
          workspace: shared-workspace
      taskSpec:
        workspaces:
          - name: source
        steps:
          - name: install-and-test
            image: node:22-alpine
            workingDir: $(workspaces.source.path)
            script: |
              #!/bin/sh
              set -eu
              npm ci
              npm test

    - name: build
      runAfter:
        - test
      workspaces:
        - name: source
          workspace: shared-workspace
      taskSpec:
        workspaces:
          - name: source
        steps:
          - name: build-bundle
            image: node:22-alpine
            workingDir: $(workspaces.source.path)
            script: |
              #!/bin/sh
              set -eu
              npm ci
              npm run build

    - name: deploy
      runAfter:
        - build
      workspaces:
        - name: source
          workspace: shared-workspace
      taskSpec:
        workspaces:
          - name: source
        steps:
          - name: deploy-production
            image: node:22-alpine
            workingDir: $(workspaces.source.path)
            env:
              - name: DEPLOY_TOKEN
                valueFrom:
                  secretKeyRef:
                    name: deploy-credentials
                    key: DEPLOY_TOKEN
            script: |
              #!/bin/sh
              set -eu
              ./scripts/deploy.sh --env production
`,
  },

  'argo-workflows': {
    filename: 'workflow.yaml',
    yaml: `apiVersion: argoproj.io/v1alpha1
kind: Workflow
metadata:
  generateName: ci-build-and-deploy-
spec:
  entrypoint: main-dag
  templates:
    - name: main-dag
      dag:
        tasks:
          - name: test
            template: run-tests
          - name: build
            dependencies:
              - test
            template: build-bundle
          - name: approve-production
            dependencies:
              - build
            template: approval-gate
          - name: deploy
            dependencies:
              - approve-production
            template: deploy-production

    - name: run-tests
      script:
        image: node:22-alpine
        command: [sh]
        source: |
          set -eu
          npm ci
          npm test

    - name: build-bundle
      script:
        image: node:22-alpine
        command: [sh]
        source: |
          set -eu
          npm ci
          npm run build

    - name: approval-gate
      suspend: {}

    - name: deploy-production
      script:
        image: node:22-alpine
        command: [sh]
        env:
          - name: DEPLOY_TOKEN
            valueFrom:
              secretKeyRef:
                name: deploy-credentials
                key: DEPLOY_TOKEN
        source: |
          set -eu
          ./scripts/deploy.sh --env production
`,
  },
};

export const SECRET_GUARD_SAMPLE: SampleFixture = {
  filename: '.github/workflows/secret-leak-demo.yml',
  yaml: `name: Secret Redaction Guard Demo

on:
  push:
    branches: [main]

jobs:
  deploy:
    runs-on: ubuntu-latest
    env:
      # Intentionally synthetic dummy value to demonstrate local secret redaction
      GITHUB_PAT: ${'gh' + 'p_'}SYNTHETICDUMMYTOKEN0000000000000000000
      AWS_ACCESS_KEY_ID: AKIAIOSFODNN7EXAMPLE
    steps:
      - name: Checkout
        uses: actions/checkout@v4
      - name: Deploy
        run: echo "Deploying with redacted credentials"
`,
};
