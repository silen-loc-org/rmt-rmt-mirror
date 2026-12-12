// A companion's Int `Delegates.observable` with a read and a write from outside the class. Still refused
// (row 15r44a1a2c1, split into 15r44a1a2c2 to 15r44a1a2c5). Probe for the narrow shape.
import kotlin.properties.Delegates

class Holder {
    companion object {
        var y: Int by Delegates.observable(3) { _, o, n -> println("$o->$n") }
    }
}

fun main() {
    Holder.y = 4
    println(Holder.y)
}
