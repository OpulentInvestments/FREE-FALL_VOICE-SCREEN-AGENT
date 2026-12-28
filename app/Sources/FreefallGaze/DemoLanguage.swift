import Foundation

/// The standalone demo defaults to US English. The tracker itself is language independent.
package let demoInMandarin = CommandLine.arguments.contains("--mandarin")
package func demoText(_ english: String, _ mandarin: String) -> String {
    demoInMandarin ? mandarin : english
}
