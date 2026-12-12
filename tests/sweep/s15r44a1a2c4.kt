// A companion's `Delegates.vetoable` `String` property, written and read inside the companion (`bump`) and
// from `main` through `Holder.s`. Row 15r44a1a2c4.
import kotlin.properties.Delegates

class Holder {
    companion object {
        var s: String by Delegates.vetoable("a") { p, o, n -> println("${p.name} $o->$n"); n.length < 5 }

        fun bump(): String {
            s = s + "x"
            return s
        }
    }
}

fun main() {
    println(Holder.bump())
    Holder.s = "bb"
    Holder.s = "too long"
    println("${Holder.s}")
}
