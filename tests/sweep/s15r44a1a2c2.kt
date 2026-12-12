// A companion's `Delegates.observable` `Int` property, read and written inside the companion and from
// `main` through `Holder.y`. Row 15r44a1a2c2.
import kotlin.properties.Delegates

class Holder {
    companion object {
        var y: Int by Delegates.observable(3) { p, o, n -> println("${p.name} $o->$n") }

        fun bump(): Int {
            y = y + 1
            return y
        }
    }
}

fun main() {
    println(Holder.bump())
    Holder.y = 10
    println("${Holder.y}")
}
