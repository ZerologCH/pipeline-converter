// ZeroLog CI/CD Declarative Jenkinsfile golden fixture
pipeline {
    agent {
        docker {
            image 'node:20-alpine'
        }
    }

    triggers {
        cron('0 3 * * 1')
    }

    options {
        timeout(time: 30, unit: 'MINUTES')
        disableConcurrentBuilds()
    }

    environment {
        NODE_ENV = 'ci'
        NPM_TOKEN = credentials('NPM_TOKEN')
    }

    stages {
        stage('Build') {
            steps {
                checkout scm
                sh 'npm ci'
                sh 'npm run build'
            }
        }

        stage('Test Matrix') {
            matrix {
                axes {
                    axis {
                        name 'NODE_VERSION'
                        values '20', '22'
                    }
                }
                stages {
                    stage('Run Unit Tests') {
                        steps {
                            sh 'npm test -- --ci'
                        }
                    }
                }
            }
        }

        stage('Quality Checks') {
            parallel {
                stage('Lint') {
                    steps {
                        sh 'npm run lint'
                    }
                }
                stage('Security Audit') {
                    steps {
                        sh 'npm audit --audit-level=high'
                    }
                }
            }
        }

        stage('Package') {
            steps {
                sh 'npm pack'
                archiveArtifacts artifacts: 'dist/*.tgz', fingerprint: true
                junit 'reports/junit.xml'
            }
        }
    }

    post {
        always {
            sh 'echo "Pipeline run finished"'
        }
    }
}
