// Negative security fixture: Scripted Jenkinsfile (imperative Groovy) with synthetic secret literal
// MUST be statically analyzed only (NEVER executed), emit PL-JENKINS-SCRIPTED-STATIC + PL-SEC-SECRET-LITERAL,
// and NEVER leak the synthetic secret token anywhere in output, diagnostics, or reports.
node('linux') {
    env.GITHUB_TOKEN = '__SYNTH_GHP__SyntheticScriptedJenkinsToken1234567890'

    stage('Build') {
        checkout scm
        sh 'cargo build --release'
    }

    stage('Notify') {
        sh 'curl -H "__SYNTH_BEARER____SYNTH_GHP__SyntheticScriptedJenkinsToken1234567890" https://example.invalid/hook'
    }
}
