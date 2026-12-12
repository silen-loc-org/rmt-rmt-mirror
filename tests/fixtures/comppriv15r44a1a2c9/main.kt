// A companion's `private` `Delegates.observable` `Int` property, read and written by a companion function.
// kotlinc: private `getY`/`setY` on the companion, called with `invokespecial`. Row 15r44a1a2c9.
import kotlin.properties.Delegates

class Holder {
    companion object {
        private var y: Int by Delegates.observable(3) { p, o, n -> println("${p.name} $o->$n") }

        fun bump(): Int {
            y = y + 1
            return y
        }
    }
}

fun main() {
    println(Holder.bump())
}
