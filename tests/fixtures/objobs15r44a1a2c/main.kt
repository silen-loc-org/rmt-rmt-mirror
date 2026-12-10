// A `var` of an `object` delegated to `Delegates.observable` and `vetoable`: the copies are made in the
// object's static initializer, and the object writes no `SourceDebugExtension`. Row 15r44a1a2c.
import kotlin.properties.Delegates

object Config {
    var level: Int by Delegates.observable(1) { p, old, new -> println("${p.name} $old $new") }
    var name: String by Delegates.vetoable("a") { _, _, new -> new.length < 5 }
}

fun main() {
    Config.level = 2
    Config.name = "bb"
    Config.name = ""
    println("${Config.level} ${Config.name}")
}
