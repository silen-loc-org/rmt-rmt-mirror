// A companion object inside an interface with a `Delegates.observable` `Int` property. Row 15r44a1a2c6.
import kotlin.properties.Delegates

interface I {
    companion object {
        var y: Int by Delegates.observable(3) { p, o, n -> println("${p.name} $o->$n") }
    }
}

fun main() {
    I.y = 4
    println("${I.y}")
}
