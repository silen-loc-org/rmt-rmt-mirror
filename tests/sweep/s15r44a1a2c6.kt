// A companion inside an interface with `Delegates` properties: an `Int` `observable` read and written inside the
// companion and from `main`, and a `String` `vetoable`. Row 15r44a1a2c6.
import kotlin.properties.Delegates

interface I {
    companion object {
        var y: Int by Delegates.observable(3) { p, o, n -> println("${p.name} $o->$n") }
        var s: String by Delegates.vetoable("a") { _, _, new -> new.length < 5 }

        fun bump(): Int {
            y = y + 1
            s = "bb"
            return y
        }
    }
}

fun main() {
    println(I.bump())
    I.y = 10
    I.s = "ccccccc"
    println("${I.y} ${I.s}")
}
