// A companion's `private` `Delegates.observable` `Int` property, read and written inside the companion by
// `bump` and by `twice`, and `main` through `Holder.bump`. Row 15r44a1a2c9.
import kotlin.properties.Delegates

class Holder {
    companion object {
        private var y: Int by Delegates.observable(3) { p, o, n -> println("${p.name} $o->$n") }

        fun bump(): Int {
            y = y + 1
            return y
        }

        fun twice(): Int {
            bump()
            y = y * 2
            return y
        }
    }
}

fun main() {
    println(Holder.bump())
    println(Holder.twice())
}
