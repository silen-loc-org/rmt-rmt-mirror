// A companion object's `Delegates` property: the copies are made in the companion's static
// initializer of the enclosing class. Row 15r44a1a2c1.
import kotlin.properties.Delegates

class Holder {
    companion object {
        var y: Int by Delegates.observable(3) { p, o, n -> println("${p.name} $o->$n") }
        var s: String by Delegates.vetoable("a") { _, _, new -> new.length < 5 }
    }
}

fun main() {
    Holder.y = 4
    Holder.s = "bb"
    Holder.s = ""
    println("${Holder.y} ${Holder.s}")
}
