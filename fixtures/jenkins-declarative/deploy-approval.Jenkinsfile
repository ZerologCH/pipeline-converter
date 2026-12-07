// Declarative Jenkinsfile fixture with manual approval input gate and credentials binding
pipeline {
    agent {
        label 'linux-deploy'
    }

    environment {
        APP_ENV = 'production'
        REGISTRY_TOKEN = credentials('REGISTRY_TOKEN')
    }

    stages {
        stage('Verify Build') {
            steps {
                checkout scm
                sh 'make verify'
            }
        }

        stage('Deploy Production') {
            when {
                branch 'main'
            }
            input {
                message 'Approve production deployment?'
                ok 'Deploy'
            }
            steps {
                withCredentials([string(credentialsId: 'DEPLOY_TOKEN', variable: 'DEPLOY_TOKEN')]) {
                    sh 'curl -sSf -H "Authorization: Bearer $DEPLOY_TOKEN" https://deploy.example.ch/release'
                }
            }
        }
    }
}
